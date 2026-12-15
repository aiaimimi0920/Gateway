//! BotGuard WAA VM lifecycle on an embedded SpiderMonkey context
//! (port of upstream `runtime.go`).
#![cfg_attr(waa_unlinked, allow(dead_code))]

mod boot;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(test)]
pub use boot::experiment_signals_json;

use crate::event_loop::{EventLoop, Pending};
use crate::host::{handle_of, Agent, OwnedHandle};
use crate::image_loader::ImageLoader;
use crate::input::profile::{normalize_timezone, Profile};
use crate::input::Challenge;
use crate::mozjs::{Handle, Interrupt, JsError, Value};

/// Internal runtime failure distinguishing deadline expiry from execution errors.
#[derive(Debug)]
pub enum VmError {
    Failed(String),
    TimedOut,
}

impl std::fmt::Display for VmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VmError::Failed(reason) => f.write_str(reason),
            VmError::TimedOut => f.write_str("WAA runtime timed out"),
        }
    }
}

impl From<JsError> for VmError {
    fn from(err: JsError) -> Self {
        VmError::Failed(err.to_string())
    }
}

/// Inputs required to boot a BotGuard VM (`runtime.go:Options`).
pub struct Options {
    pub challenge: Challenge,
    pub interpreter: String,
    pub profile: Profile,
    pub image_loader: Option<ImageLoader>,
}

/// Thread-bound handles owned by the VM event-loop thread.
pub(super) struct ThreadVm {
    pub(super) agent: Rc<Agent>,
    pub(super) snapshot: Cell<Handle>,
    pub(super) shutdown: Cell<Handle>,
    pub(super) prompt: Cell<Handle>,
    pub(super) clear: Cell<Handle>,
    pub(super) options: Cell<Handle>,
    pub(super) bind: Cell<Handle>,
    pub(super) deliver: Cell<Handle>,
    pub(super) next_result: Cell<f64>,
    pub(super) results: RefCell<HashMap<u64, Box<dyn FnOnce(String) + Send>>>,
}

thread_local! {
    pub(super) static THREAD_VM: RefCell<Option<Rc<ThreadVm>>> = const { RefCell::new(None) };
}

fn with_vm<R>(action: impl FnOnce(&Rc<ThreadVm>) -> R) -> Option<R> {
    let vm = THREAD_VM.with(|slot| slot.borrow().clone())?;
    Some(action(&vm))
}

/// Normalizes CRLF and lone CR to LF as Firefox `HTMLTextAreaElement.value` does (`runtime.go:textareaValue`).
pub fn textarea_value(value: &str) -> String {
    value.replace("\r\n", "\n").replace('\r', "\n")
}

fn recv_until<T>(rx: &mpsc::Receiver<T>, deadline: Instant) -> Result<T, VmError> {
    let Some(left) = deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
    else {
        return Err(VmError::TimedOut);
    };
    match rx.recv_timeout(left) {
        Ok(value) => Ok(value),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(VmError::TimedOut),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err(VmError::Failed("WAA 事件循环已退出".into()))
        }
    }
}

/// Handle to a running BotGuard VM on its dedicated OS thread (`runtime.go:Runtime`).
pub struct Runtime {
    event_loop: Arc<EventLoop>,
    pending: Arc<Pending>,
    image_loader: Option<ImageLoader>,
    interrupt: Arc<Mutex<Option<Arc<Interrupt>>>>,
    operation_mu: Mutex<()>,
    closed: AtomicBool,
}

impl Runtime {
    /// Boots the Firefox host, runs the interpreter and initializes the challenge program.
    pub fn new(deadline: Instant, options: Options) -> Result<Self, VmError> {
        if options.interpreter.is_empty() {
            return Err(VmError::Failed("WAA 解释器为空".into()));
        }
        if options.challenge.program.is_empty() || options.challenge.global_name.is_empty() {
            return Err(VmError::Failed("WAA challenge 缺少 program".into()));
        }
        let source_name = if options.challenge.interpreter_url.is_empty() {
            format!(
                "https://www.google.com/js/bg/{}.js",
                options.challenge.interpreter_hash
            )
        } else {
            options.challenge.interpreter_url.clone()
        };
        let timezone = normalize_timezone(&options.profile.time_zone).map_err(VmError::Failed)?;
        let event_loop = EventLoop::spawn("waa-vm", boot::VM_STACK_BYTES)
            .map_err(|e| VmError::Failed(format!("启动 WAA 线程: {e}")))?;
        let pending = Arc::new(Pending::default());
        let interrupt_slot: Arc<Mutex<Option<Arc<Interrupt>>>> = Arc::new(Mutex::new(None));

        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);
        let ready_once = Arc::new(AtomicBool::new(false));
        let complete = {
            let ready_once = ready_once.clone();
            move |outcome: Result<(), String>| {
                if !ready_once.swap(true, Ordering::SeqCst) {
                    let _ = ready_tx.send(outcome);
                }
            }
        };

        let loop_for_job = event_loop.clone();
        let image_loader = options.image_loader.clone();
        let pending_for_job = pending.clone();
        let interrupt_for_job = interrupt_slot.clone();
        let posted = event_loop.post(Box::new(move || {
            let complete_err = complete.clone();
            if let Err(err) = boot::boot_on_thread(
                options,
                source_name,
                timezone,
                loop_for_job,
                pending_for_job,
                interrupt_for_job,
                complete,
            ) {
                complete_err(Err(err.to_string()));
            }
        }));
        if !posted {
            event_loop.close();
            return Err(VmError::Failed("WAA 事件循环未启动".into()));
        }

        let runtime = Self {
            event_loop,
            pending,
            image_loader,
            interrupt: interrupt_slot,
            operation_mu: Mutex::new(()),
            closed: AtomicBool::new(false),
        };
        match recv_until(&ready_rx, deadline) {
            Ok(Ok(())) => Ok(runtime),
            Ok(Err(msg)) => {
                runtime.close();
                Err(VmError::Failed(msg))
            }
            Err(err) => {
                runtime.close();
                Err(err)
            }
        }
    }

    /// Waits for outstanding `loadImage` probes issued by the VM (`runtime.go:Settle`).
    pub fn settle(&self, deadline: Instant) -> Result<(), VmError> {
        if self.pending.wait_until(deadline) {
            Ok(())
        } else {
            Err(VmError::TimedOut)
        }
    }

    /// Writes `prompt` into `<ms-prompt-box>` and optionally clicks Run (`runtime.go:FillPrompt`).
    pub fn fill_prompt(
        &self,
        deadline: Instant,
        prompt: &str,
        submit: bool,
    ) -> Result<(), VmError> {
        let _guard = self.operation_mu.lock().unwrap_or_else(|p| p.into_inner());
        self.fill_prompt_locked(deadline, prompt, submit)
    }

    fn fill_prompt_locked(
        &self,
        deadline: Instant,
        prompt: &str,
        submit: bool,
    ) -> Result<(), VmError> {
        let normalized = textarea_value(prompt);
        let (tx, rx) = mpsc::sync_channel::<Result<(), VmError>>(1);
        let posted = self.event_loop.post(Box::new(move || {
            if Instant::now() >= deadline {
                let _ = tx.send(Err(VmError::TimedOut));
                return;
            }
            let outcome = with_vm(|vm| {
                let args = [Value::String(normalized.clone()), Value::Bool(submit)];
                match vm.agent.invoke(vm.prompt.get(), 0, &args) {
                    Ok(value) => {
                        let matched =
                            matches!(&value, Value::String(actual) if actual == &normalized);
                        vm.agent.cx.release_value(&value);
                        if matched {
                            Ok(())
                        } else {
                            Err(VmError::Failed("页面提示词状态未同步".into()))
                        }
                    }
                    Err(err) => {
                        vm.agent.release_err(&err);
                        Err(VmError::Failed(format!("写入页面提示词: {err}")))
                    }
                }
            })
            .unwrap_or_else(|| Err(VmError::Failed("WAA runtime 已关闭".into())));
            let _ = tx.send(outcome);
        }));
        if !posted {
            return Err(VmError::Failed("WAA runtime 已关闭".into()));
        }
        recv_until(&rx, deadline)?
    }

    /// Synchronizes `prompt`, generates a snapshot proof bound to `digest`, and clears
    /// the prompt box afterwards (`runtime.go:Proof`).
    pub fn proof(&self, deadline: Instant, digest: &str, prompt: &str) -> Result<String, VmError> {
        let _guard = self.operation_mu.lock().unwrap_or_else(|p| p.into_inner());
        struct ClearOnExit<'a>(&'a EventLoop);
        impl Drop for ClearOnExit<'_> {
            fn drop(&mut self) {
                self.0.post(Box::new(|| {
                    with_vm(|vm| match vm.agent.invoke(vm.clear.get(), 0, &[]) {
                        Ok(val) => vm.agent.cx.release_value(&val),
                        Err(err) => vm.agent.release_err(&err),
                    });
                }));
            }
        }
        let _clear = ClearOnExit(&self.event_loop);
        self.fill_prompt_locked(deadline, prompt, false)?;
        self.snapshot_with(deadline, Value::String(digest.to_owned()))
    }

    fn snapshot_with(&self, deadline: Instant, digest: Value) -> Result<String, VmError> {
        let (tx, rx) = mpsc::sync_channel::<Result<String, VmError>>(1);
        let once = Arc::new(AtomicBool::new(false));
        let once_for_cancel = once.clone();
        let finish = move |res: Result<String, VmError>| {
            if !once.swap(true, Ordering::SeqCst) {
                let _ = tx.send(res);
            }
        };
        let key_slot = Arc::new(Mutex::new(None::<u64>));
        let key_for_job = key_slot.clone();
        let once_for_job = once_for_cancel.clone();
        let posted = self.event_loop.post(Box::new(move || {
            if once_for_job.load(Ordering::SeqCst) || Instant::now() >= deadline {
                finish(Err(VmError::TimedOut));
                return;
            }
            let Some(()) = with_vm(|vm| {
                let id = vm.next_result.get() + 1.0;
                vm.next_result.set(id);
                let key = id.to_bits();
                *key_for_job.lock().unwrap_or_else(|p| p.into_inner()) = Some(key);
                let finish_ok = finish.clone();
                vm.results
                    .borrow_mut()
                    .insert(key, Box::new(move |value| finish_ok(Ok(value))));

                let invoke_checked =
                    |fn_handle, args: &[Value]| match vm.agent.invoke(fn_handle, 0, args) {
                        Ok(val) => Ok(val),
                        Err(err) => {
                            let msg = err.to_string();
                            vm.agent.release_err(&err);
                            Err(JsError::msg(msg))
                        }
                    };
                let step = (|| -> Result<(), JsError> {
                    let cx = &vm.agent.cx;
                    let bound = OwnedHandle::new(
                        cx,
                        handle_of(invoke_checked(
                            vm.bind.get(),
                            &[Value::Object(vm.deliver.get()), Value::Number(id)],
                        )?)?,
                    );
                    let opts = OwnedHandle::new(
                        cx,
                        handle_of(invoke_checked(
                            vm.options.get(),
                            std::slice::from_ref(&digest),
                        )?)?,
                    );
                    let val = invoke_checked(
                        vm.snapshot.get(),
                        &[Value::Object(bound.get()), Value::Object(opts.get())],
                    )
                    .map_err(|err| JsError::msg(format!("执行 WAA snapshot: {err}")))?;
                    cx.release_value(&val);
                    Ok(())
                })();
                if let Err(err) = step {
                    vm.results.borrow_mut().remove(&key);
                    finish(Err(VmError::Failed(err.to_string())));
                }
            }) else {
                finish(Err(VmError::Failed("WAA runtime 已关闭".into())));
                return;
            };
        }));
        if !posted {
            return Err(VmError::Failed("WAA runtime 已关闭".into()));
        }
        match recv_until(&rx, deadline) {
            Ok(res) => res,
            Err(err) => {
                once_for_cancel.store(true, Ordering::SeqCst);
                // Always enqueue cleanup onto the FIFO event loop so any key registered
                // right after a deadline check is deterministically evicted in order.
                let _ = self.event_loop.post(Box::new(move || {
                    if let Some(key) = key_slot.lock().unwrap_or_else(|p| p.into_inner()).take() {
                        with_vm(|vm| {
                            vm.results.borrow_mut().remove(&key);
                        });
                    }
                }));
                Err(err)
            }
        }
    }

    /// Invokes BotGuard's shutdown hook, closes the event loop and interrupts
    /// runaway scripts if the VM thread fails to exit within 1 s (`runtime.go:Close`).
    pub fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(loader) = &self.image_loader {
            loader.close();
        }
        let (done_tx, done_rx) = mpsc::sync_channel::<()>(1);
        let mut shutdown_stalled = false;
        if self.event_loop.post(Box::new(move || {
            with_vm(|vm| {
                let shutdown = vm.shutdown.get();
                if shutdown != 0 {
                    match vm.agent.invoke(shutdown, 0, &[]) {
                        Ok(val) => vm.agent.cx.release_value(&val),
                        Err(err) => vm.agent.release_err(&err),
                    }
                }
            });
            let _ = done_tx.send(());
        })) {
            shutdown_stalled = done_rx.recv_timeout(Duration::from_secs(1)).is_err();
        }
        self.event_loop.close();
        if shutdown_stalled || !self.event_loop.wait_exited(Duration::from_secs(1)) {
            let interrupt = self
                .interrupt
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            for _ in 0..40 {
                if let Some(interrupt) = &interrupt {
                    interrupt.request();
                }
                if self.event_loop.wait_exited(Duration::from_millis(25)) {
                    break;
                }
            }
        }
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.close();
    }
}
