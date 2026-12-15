//! VM thread startup, interpreter evaluation and BotGuard program initialization
//! (port of `newRuntime`, `start`, `newDeliver` and `experimentSignals` from `runtime.go`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use super::{Options, ThreadVm, THREAD_VM};
use crate::event_loop::{set_after_task, set_cleanup, EventLoop, Pending};
use crate::host::{
    bind_thread_agent, clear_thread_agent, handle_of, Agent, OwnedHandle, HOST_SCRIPT_NAME,
};
use crate::input::profile::camou_locale;
use crate::input::Challenge;
use crate::mozjs::{self, Call, Context, Interrupt, JsError, NativeFn, Value};

const PROMPT_JS: &str = include_str!("../../assets/upstream/prompt.js");
const CLEAR_PROMPT_JS: &str = include_str!("../../assets/upstream/clear-prompt.js");
const HELPERS_JS: &str = include_str!("../../assets/upstream/helpers.js");
const NOOP_JS: &str =
    "[((v, x, C, G) => {}), ((v, x) => {}), (v => {}), (v => {}), ((v, x) => {})]";

const VM_HEAP_BYTES: u32 = 1 << 30;
pub(super) const VM_STACK_BYTES: usize = 8 << 20;

/// Parses `ClientExperimentsStateBlob` into the JSON signal tuple `[[values...], [types...]]`
/// and optional stored state string (`runtime.go:experimentSignals`).
pub fn experiment_signals_json(blob: &str) -> Result<(String, Value), JsError> {
    if blob.is_empty() {
        return Ok(("[[],[]]".into(), Value::Undefined));
    }
    let fields: Vec<serde_json::Value> = serde_json::from_str(blob)
        .map_err(|e| JsError::msg(format!("解析 client experiments blob: {e}")))?;
    let mut low = Vec::new();
    let mut high = Vec::new();
    if let Some(entries) = fields.get(5).and_then(serde_json::Value::as_array) {
        for entry in entries {
            let Some(pair) = entry.as_array().filter(|p| p.len() >= 2) else {
                continue;
            };
            let (Some(_), Some(key)) = (pair[0].as_f64(), pair[1].as_f64()) else {
                continue;
            };
            if key <= 53.0 {
                low.push(pair[0].clone());
            } else {
                high.push(pair[0].clone());
            }
        }
    }
    let state = match fields.get(4).and_then(serde_json::Value::as_str) {
        Some(stored) if !stored.is_empty() => Value::String(stored.to_owned()),
        _ => Value::Undefined,
    };
    let mut list = Vec::with_capacity(low.len() + high.len());
    let mut types = Vec::with_capacity(low.len() + high.len());
    for val in low {
        list.push(val);
        types.push(serde_json::json!(1));
    }
    for val in high {
        list.push(val);
        types.push(serde_json::json!(2));
    }
    let encoded = serde_json::to_string(&serde_json::json!([list, types]))
        .map_err(|e| JsError::msg(format!("编码 experiment signals: {e}")))?;
    Ok((encoded, state))
}

pub(super) fn boot_on_thread(
    options: Options,
    source_name: String,
    timezone: String,
    event_loop: Arc<EventLoop>,
    pending: Arc<Pending>,
    interrupt_slot: Arc<Mutex<Option<Arc<Interrupt>>>>,
    complete: impl Fn(Result<(), String>) + Clone + 'static,
) -> Result<(), JsError> {
    mozjs::init()?;
    let camou = camou_locale(&options.profile.locale);
    mozjs::set_camou_locale(&camou[0], &camou[1], &camou[2]);
    let cx = Context::new(VM_HEAP_BYTES, &options.profile.locale)?;
    *interrupt_slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(cx.interrupt_handle());
    // A boot timeout can close the loop before the interrupt handle is published.
    // Once published, concurrent close can interrupt any subsequent script.
    if event_loop.is_closed() {
        return Err(JsError::msg("WAA 启动已取消"));
    }

    let agent = Agent::new(
        cx.clone(),
        event_loop,
        options.profile,
        options.image_loader,
        pending,
        timezone,
    );
    bind_thread_agent(agent.clone());

    let vm = Rc::new(ThreadVm {
        agent: agent.clone(),
        snapshot: Cell::new(0),
        shutdown: Cell::new(0),
        prompt: Cell::new(0),
        clear: Cell::new(0),
        options: Cell::new(0),
        bind: Cell::new(0),
        deliver: Cell::new(0),
        next_result: Cell::new(0.0),
        results: RefCell::new(HashMap::new()),
    });
    THREAD_VM.with(|slot| *slot.borrow_mut() = Some(vm.clone()));

    let after_agent = agent.clone();
    set_after_task(move || after_agent.after_task());
    set_cleanup(move || {
        let dropped_vm = THREAD_VM.with(|slot| slot.borrow_mut().take());
        drop(dropped_vm);
        clear_thread_agent();
        cx.close();
    });

    start_botguard(
        &vm,
        &options.challenge,
        &options.interpreter,
        &source_name,
        complete,
    )
}

fn start_botguard(
    vm: &Rc<ThreadVm>,
    challenge: &Challenge,
    interpreter: &str,
    source_name: &str,
    complete: impl Fn(Result<(), String>) + 'static,
) -> Result<(), JsError> {
    let agent = &vm.agent;
    let cx = &agent.cx;
    let top = agent.install_realm("top", 0)?;
    agent.set_top(top.clone());

    let helpers = OwnedHandle::new(
        cx,
        handle_of(
            agent
                .evaluate(top.global, HELPERS_JS, HOST_SCRIPT_NAME)
                .map_err(|e| e.context("编译 WAA 宿主辅助函数"))?,
        )?,
    );
    agent.array.set(handle_of(cx.get(helpers.get(), "array")?)?);
    vm.options
        .set(handle_of(cx.get(helpers.get(), "options")?)?);
    vm.bind.set(handle_of(cx.get(helpers.get(), "bind")?)?);
    vm.prompt.set(handle_of(agent.evaluate(
        top.global,
        PROMPT_JS,
        HOST_SCRIPT_NAME,
    )?)?);
    vm.clear.set(handle_of(agent.evaluate(
        top.global,
        CLEAR_PROMPT_JS,
        HOST_SCRIPT_NAME,
    )?)?);

    let interp_val = agent
        .evaluate(top.global, interpreter, source_name)
        .map_err(|e| e.context("执行 WAA 解释器"))?;
    cx.release_value(&interp_val);

    let order_val = agent
        .invoke(top.order, 0, &[])
        .map_err(|e| e.context("排列 WAA 顶层全局键"))?;
    cx.release_value(&order_val);

    let object = OwnedHandle::new(
        cx,
        handle_of(
            cx.get(top.global, &challenge.global_name)
                .map_err(|_| JsError::msg("WAA 解释器未定义全局对象"))?,
        )
        .map_err(|_| JsError::msg("WAA 解释器未定义全局对象"))?,
    );
    let initialize = OwnedHandle::new(
        cx,
        handle_of(
            cx.get(object.get(), "a")
                .map_err(|_| JsError::msg("WAA 解释器缺少初始化函数"))?,
        )
        .map_err(|_| JsError::msg("WAA 解释器缺少初始化函数"))?,
    );

    let (signals_json, state0) = experiment_signals_json(&challenge.client_experiments_state_blob)?;
    let signals_val = cx.parse_json(top.global, &signals_json)?;
    let _signals_guard = signals_val.handle().map(|h| OwnedHandle::new(cx, h));

    let vm_weak = Rc::downgrade(vm);
    let callback = OwnedHandle::new(
        cx,
        cx.new_function(
            top.global,
            "",
            2,
            Rc::new(move |call: &Call<'_>| {
                let snapshot = call.arg(0);
                let Some(snap_handle) = snapshot.handle().filter(|&h| h != 0) else {
                    call.release_value(&snapshot);
                    complete(Err("WAA 解释器未返回 snapshot 函数".into()));
                    return Ok(());
                };
                let shutdown = call.arg(1);
                if let Some(vm) = vm_weak.upgrade() {
                    vm.snapshot.set(snap_handle);
                    if let Some(shut_handle) = shutdown.handle().filter(|&h| h != 0) {
                        vm.shutdown.set(shut_handle);
                    } else {
                        call.release_value(&shutdown);
                    }
                    complete(Ok(()));
                } else {
                    call.release_value(&snapshot);
                    call.release_value(&shutdown);
                }
                Ok(())
            }) as NativeFn,
        )?,
    );

    let vm_deliver = Rc::downgrade(vm);
    let deliver = cx.new_function(
        top.global,
        "deliver",
        2,
        Rc::new(move |call: &Call<'_>| {
            let id = call.arg_number(0);
            let value = call.arg(1);
            let text = match &value {
                Value::String(s) => s.clone(),
                Value::Number(n) => format!("{n}"),
                _ => "0".into(),
            };
            call.release_value(&value);
            if let Some(vm) = vm_deliver.upgrade() {
                let finish = vm.results.borrow_mut().remove(&id.to_bits());
                if let Some(finish) = finish {
                    finish(text);
                }
            }
            Ok(())
        }) as NativeFn,
    )?;
    vm.deliver.set(deliver);

    let noop = OwnedHandle::new(cx, handle_of(agent.evaluate(top.global, NOOP_JS, "")?)?);
    let mut callback_guards = Vec::with_capacity(5);
    let mut callbacks = Vec::with_capacity(5);
    for idx in 0..5 {
        let item = cx.get(noop.get(), &idx.to_string())?;
        if let Some(h) = item.handle() {
            callback_guards.push(OwnedHandle::new(cx, h));
        }
        callbacks.push(item);
    }
    let loggers = agent.new_array(&callbacks[1..5])?;
    let _loggers_guard = loggers.handle().map(|h| OwnedHandle::new(cx, h));

    let init_args = [
        Value::String(challenge.program.clone()),
        Value::Object(callback.get()),
        Value::Bool(true),
        Value::Undefined,
        callbacks[0].clone(),
        signals_val,
        state0,
        Value::Bool(false),
        loggers,
    ];
    let init_res = agent
        .invoke(initialize.get(), object.get(), &init_args)
        .map_err(|e| e.context("初始化 WAA program"))?;
    cx.release_value(&init_res);
    drop(callback_guards);
    Ok(())
}
