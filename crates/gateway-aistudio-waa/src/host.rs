//! Realm installation, Firefox DOM/host wiring and Rust host native functions
//! (port of upstream `host.go`).
#![cfg_attr(waa_unlinked, allow(dead_code))]

use std::cell::{Cell, RefCell};
use std::io::Read;
use std::rc::Rc;
use std::sync::{mpsc, Arc, OnceLock};
use std::time::Duration;

use flate2::read::GzDecoder;

use crate::event_loop::{EventLoop, Pending};
use crate::input::profile::{realm_profile, realm_timing, Profile};
use crate::mozjs::{self, Call, Context, Handle, JsError, NativeFn, Value};
use crate::web_helpers::{
    decode_text, digest_bytes, encoding_name, parse_url, random_closure_id, random_uuid,
    replace_closure_listener_maps, update_url,
};

/// Origin filename given to SpiderMonkey for host bootstrap scripts so they are
/// omitted from JS stack traces and caller attribution (`host.go:hostScriptName`).
pub const HOST_SCRIPT_NAME: &str = "self-hosted";

const DOM_IDL_JS: &str = include_str!("../assets/upstream/dom/idl.js");
const DOM_PARTS_JS: [&str; 5] = [
    include_str!("../assets/upstream/dom/tree_events.js"),
    include_str!("../assets/upstream/dom/fetch_url.js"),
    include_str!("../assets/upstream/dom/properties_storage.js"),
    include_str!("../assets/upstream/dom/methods.js"),
    include_str!("../assets/upstream/dom/constructors.js"),
];
const REALM_HOST_JS: &str = include_str!("../assets/upstream/realm-host.js");
const SMHOST_JS: &str = include_str!("../assets/upstream/smhost.js");
const FIREFOX_SHAPE_GZ: &[u8] = include_bytes!("../assets/upstream/firefox152.json.gz");

static FIREFOX_SHAPE_JSON: OnceLock<Result<String, String>> = OnceLock::new();

/// Decompresses the embedded `firefox152.json.gz` table once per process.
pub fn firefox_shape_json() -> Result<&'static str, JsError> {
    let cached = FIREFOX_SHAPE_JSON.get_or_init(|| {
        let mut decoder = GzDecoder::new(FIREFOX_SHAPE_GZ);
        let mut text = String::new();
        decoder
            .read_to_string(&mut text)
            .map(|_| text)
            .map_err(|error| format!("读取 Firefox 形状表: {error}"))
    });
    cached.as_deref().map_err(|msg| JsError::msg(msg.clone()))
}

/// RAII root-table handle guard releasing temporary JS objects on scope exit.
pub struct OwnedHandle<'a>(pub &'a Context, pub Handle);

impl<'a> OwnedHandle<'a> {
    pub fn new(cx: &'a Context, handle: Handle) -> Self {
        Self(cx, handle)
    }

    pub fn get(&self) -> Handle {
        self.1
    }
}

impl Drop for OwnedHandle<'_> {
    fn drop(&mut self) {
        self.0.release(self.1);
    }
}

/// Extracts an object handle from a JS value, releasing nothing (`host.go:handleOf`).
pub fn handle_of(value: Value) -> Result<Handle, JsError> {
    value
        .handle()
        .filter(|&h| h != 0)
        .ok_or_else(|| JsError::msg("结果不是对象"))
}

/// Image probe job sent from the VM thread to the scoped loader pool.
pub struct ImageLoadRequest {
    pub address: String,
    pub finish: Box<dyn FnOnce(bool) + Send + 'static>,
}

/// Decrements `Pending` on drop so cancelled jobs never strand `Settle`.
struct PendingGuard(Option<Arc<Pending>>);

impl Drop for PendingGuard {
    fn drop(&mut self) {
        if let Some(pending) = self.0.take() {
            pending.done();
        }
    }
}

/// Primitive argument posted back from timer or image tasks onto the VM thread.
#[derive(Clone, Copy)]
enum TaskArg {
    Undefined,
    Bool(bool),
}

impl TaskArg {
    fn into_value(self) -> Value {
        match self {
            TaskArg::Undefined => Value::Undefined,
            TaskArg::Bool(flag) => Value::Bool(flag),
        }
    }
}

/// One installed Realm (`host.go:realmHost`).
pub struct RealmHost {
    pub global: Handle,
    pub dispatch: Handle,
    pub report: Handle,
    pub order: Handle,
}

thread_local! {
    static THREAD_AGENT: RefCell<Option<Rc<Agent>>> = const { RefCell::new(None) };
}

pub fn bind_thread_agent(agent: Rc<Agent>) {
    THREAD_AGENT.with(|slot| *slot.borrow_mut() = Some(agent));
}

pub fn clear_thread_agent() {
    let prev = THREAD_AGENT.with(|slot| slot.borrow_mut().take());
    drop(prev);
}

/// Shared host state across all Realms of one SpiderMonkey context (`host.go:agent`).
/// Mutable fields use `Cell` or short-lived `RefCell` borrows that are never held
/// across JS invocations, so re-entrant native callbacks cannot conflict.
pub struct Agent {
    pub cx: Rc<Context>,
    pub event_loop: Arc<EventLoop>,
    pub profile: Profile,
    pub image_loader: Option<mpsc::Sender<ImageLoadRequest>>,
    pub pending: Arc<Pending>,
    pub timezone: String,
    depth: Cell<usize>,
    shared: Cell<Handle>,
    track: Cell<Handle>,
    notify: Cell<Handle>,
    pub array: Cell<Handle>,
    top: RefCell<Option<Rc<RealmHost>>>,
    realms: RefCell<Vec<Rc<RealmHost>>>,
}

impl Agent {
    pub fn new(
        cx: Rc<Context>,
        event_loop: Arc<EventLoop>,
        profile: Profile,
        image_loader: Option<mpsc::Sender<ImageLoadRequest>>,
        pending: Arc<Pending>,
        timezone: String,
    ) -> Rc<Self> {
        Rc::new(Self {
            cx,
            event_loop,
            profile,
            image_loader,
            pending,
            timezone,
            depth: Cell::new(0),
            shared: Cell::new(0),
            track: Cell::new(0),
            notify: Cell::new(0),
            array: Cell::new(0),
            top: RefCell::new(None),
            realms: RefCell::new(Vec::new()),
        })
    }

    pub fn set_top(&self, realm: Rc<RealmHost>) {
        *self.top.borrow_mut() = Some(realm);
    }

    pub fn top(&self) -> Option<Rc<RealmHost>> {
        self.top.borrow().clone()
    }

    fn realm(&self, index: usize) -> Option<Rc<RealmHost>> {
        self.realms.borrow().get(index).cloned()
    }

    /// Calls a JS function and runs a microtask checkpoint when the outermost frame exits.
    pub fn invoke(&self, function: Handle, this: Handle, args: &[Value]) -> Result<Value, JsError> {
        self.depth.set(self.depth.get() + 1);
        let result = self.cx.call(function, this, args);
        let remaining = self.depth.get() - 1;
        self.depth.set(remaining);
        if remaining == 0 {
            self.cx.run_jobs();
        }
        result
    }

    /// Evaluates source in `global` and runs a microtask checkpoint at depth 0.
    pub fn evaluate(&self, global: Handle, source: &str, name: &str) -> Result<Value, JsError> {
        self.depth.set(self.depth.get() + 1);
        let result = self.cx.evaluate(global, source, name, 1);
        let remaining = self.depth.get() - 1;
        self.depth.set(remaining);
        if remaining == 0 {
            self.cx.run_jobs();
        }
        result
    }

    /// Releases any exception value handle attached to `err`.
    pub fn release_err(&self, err: &JsError) {
        if let Some(exc) = err.exception() {
            self.cx.release(exc.value);
        }
    }

    /// Reports an uncaught callback exception through the owning realm's `report`.
    pub fn report(&self, realm: &RealmHost, err: &JsError) {
        let Some(exc) = err.exception().filter(|exc| exc.value != 0) else {
            return;
        };
        let _guard = OwnedHandle::new(&self.cx, exc.value);
        self.cx
            .set_throw_location(&exc.filename, exc.line, exc.column);
        match self.invoke(realm.report, 0, &[Value::Object(exc.value)]) {
            Ok(val) => self.cx.release_value(&val),
            Err(inner) => self.release_err(&inner),
        }
    }

    /// Dispatches a scheduled timer or image load callback inside `realm`.
    fn dispatch(&self, realm: &RealmHost, id: f64, arg: Value) {
        match self.invoke(realm.dispatch, 0, &[Value::Number(id), arg]) {
            Ok(val) => self.cx.release_value(&val),
            Err(err) => self.report(realm, &err),
        }
    }

    /// Flushes Promise rejections (`unhandledrejection` / `rejectionhandled`) and
    /// clears `WeakRef` kept-objects at the end of every event-loop task (`host.go:afterTask`).
    pub fn after_task(&self) {
        let track = self.track.get();
        if track != 0 {
            self.depth.set(self.depth.get() + 1);
            let flushed = self.cx.flush_rejections(track);
            self.depth.set(self.depth.get() - 1);
            if let Err(err) = flushed {
                self.release_err(&err);
            }
            match self.invoke(self.notify.get(), 0, &[]) {
                Ok(val) => self.cx.release_value(&val),
                Err(err) => self.release_err(&err),
            }
        }
        self.cx.clear_kept_objects();
    }

    /// Allocates a top-realm JS Array containing `items` without running microtasks.
    pub fn new_array(&self, items: &[Value]) -> Result<Value, JsError> {
        self.depth.set(self.depth.get() + 1);
        let result = self.cx.call(self.array.get(), 0, items);
        self.depth.set(self.depth.get() - 1);
        result
    }

    /// Creates a `Window` global and installs the Firefox DOM and host bindings (`host.go:installRealm`).
    pub fn install_realm(
        self: &Rc<Self>,
        name: &str,
        same: Handle,
    ) -> Result<Rc<RealmHost>, JsError> {
        let cx = &self.cx;
        let global = cx
            .new_global(same, &self.timezone)
            .map_err(|e| e.context(&format!("新建 WAA {name} Realm")))?;
        cx.install_window_natives(global)?;
        let dom_factory = OwnedHandle::new(
            cx,
            handle_of(
                self.evaluate(global, DOM_IDL_JS, HOST_SCRIPT_NAME)
                    .map_err(|e| e.context("编译 WAA DOM 宿主"))?,
            )?,
        );
        let mut part_guards = Vec::with_capacity(DOM_PARTS_JS.len());
        let mut part_args = Vec::with_capacity(DOM_PARTS_JS.len());
        for source in DOM_PARTS_JS {
            let handle = handle_of(
                self.evaluate(global, source, HOST_SCRIPT_NAME)
                    .map_err(|e| e.context("编译 WAA DOM 模块"))?,
            )?;
            part_guards.push(OwnedHandle::new(cx, handle));
            part_args.push(Value::Object(handle));
        }
        let install_dom = OwnedHandle::new(
            cx,
            handle_of(
                self.invoke(dom_factory.get(), 0, &part_args)
                    .map_err(|e| e.context("组装 WAA DOM 宿主"))?,
            )?,
        );
        drop(part_guards);
        let install = OwnedHandle::new(
            cx,
            handle_of(
                self.evaluate(global, REALM_HOST_JS, HOST_SCRIPT_NAME)
                    .map_err(|e| e.context("编译 WAA Realm 宿主"))?,
            )?,
        );
        let build = OwnedHandle::new(
            cx,
            handle_of(
                self.evaluate(global, SMHOST_JS, HOST_SCRIPT_NAME)
                    .map_err(|e| e.context("编译 WAA 宿主接口"))?,
            )?,
        );
        let realm_index = self.realms.borrow().len();
        let natives = OwnedHandle::new(cx, cx.new_object(global)?);
        cx.install_host_natives(natives.get())?;
        self.install_rust_natives(global, natives.get(), name, realm_index)?;

        let config = OwnedHandle::new(cx, cx.new_object(global)?);
        let profile_json = serde_json::to_string(&realm_profile(&self.profile, name))
            .map_err(|e| JsError::msg(format!("编码 profileJSON: {e}")))?;
        let (time_origin, elapsed_ms) = realm_timing(name, self.profile.navigation_start_nanos);
        let started = mozjs::now() - elapsed_ms;
        cx.set(config.get(), "realm", &Value::String(name.into()))?;
        cx.set(
            config.get(),
            "trustedTypes",
            &Value::Bool(self.profile.trusted_types),
        )?;
        cx.set(config.get(), "profileJSON", &Value::String(profile_json))?;
        cx.set(config.get(), "timeOrigin", &Value::Number(time_origin))?;
        cx.set(config.get(), "started", &Value::Number(started))?;
        if self.shared.get() == 0 {
            let shape = replace_closure_listener_maps(firefox_shape_json()?, random_closure_id());
            cx.set(config.get(), "shapeJSON", &Value::String(shape))?;
        }
        let shared_arg = match self.shared.get() {
            0 => Value::Undefined,
            handle => Value::Object(handle),
        };
        let build_args = [
            Value::Object(natives.get()),
            Value::Object(install_dom.get()),
            Value::Object(install.get()),
            Value::Object(config.get()),
            shared_arg,
        ];
        let result = OwnedHandle::new(
            cx,
            handle_of(
                self.invoke(build.get(), 0, &build_args)
                    .map_err(|e| e.context(&format!("安装 WAA {name} 宿主")))?,
            )?,
        );
        let dispatch = handle_of(cx.get(result.get(), "dispatch")?)?;
        let report = handle_of(cx.get(result.get(), "report")?)?;
        let order = handle_of(cx.get(result.get(), "orderGlobal")?)?;
        if self.shared.get() == 0 {
            self.install_agent(result.get())?;
        }
        let realm = Rc::new(RealmHost {
            global,
            dispatch,
            report,
            order,
        });
        self.realms.borrow_mut().push(realm.clone());
        Ok(realm)
    }

    fn install_agent(&self, result: Handle) -> Result<(), JsError> {
        let cx = &self.cx;
        let shared = handle_of(cx.get(result, "shared")?)?;
        self.shared.set(shared);
        self.track.set(handle_of(cx.get(result, "track")?)?);
        self.notify.set(handle_of(cx.get(result, "notify")?)?);
        let reporter = handle_of(cx.get(result, "reportMicrotask")?)?;
        cx.set_microtask_reporter(reporter);
        let registry = OwnedHandle::new(cx, handle_of(cx.get(shared, "registry")?)?);
        let trusted = handle_of(cx.get(registry.get(), "trusted")?)?;
        cx.set_trusted_types(trusted, self.profile.trusted_types);
        Ok(())
    }

    fn define_native(
        &self,
        global: Handle,
        target: Handle,
        name: &str,
        arity: u32,
        func: impl Fn(&Call<'_>) -> Result<(), JsError> + 'static,
    ) -> Result<(), JsError> {
        let handle = OwnedHandle::new(
            &self.cx,
            self.cx
                .new_function(global, name, arity, Rc::new(func) as NativeFn)?,
        );
        self.cx.set(target, name, &Value::Object(handle.get()))
    }

    fn install_rust_natives(
        self: &Rc<Self>,
        global: Handle,
        target: Handle,
        realm_name: &str,
        realm_index: usize,
    ) -> Result<(), JsError> {
        let loop_ref = self.event_loop.clone();
        self.define_native(global, target, "schedule", 2, move |call| {
            let (delay, id) = (call.arg_number(0), call.arg_number(1));
            // HTML timers clamp positive delays cleanly; NaN and negative delays fire immediately.
            let wait = if !delay.is_finite() || delay <= 0.0 {
                Duration::ZERO
            } else {
                Duration::from_nanos((delay.min(2_147_483_647.0) * 1_000_000.0) as u64)
            };
            loop_ref.schedule(
                wait,
                Box::new(move || dispatch_on_thread(realm_index, id, TaskArg::Undefined)),
            );
            Ok(())
        })?;
        self.define_native(global, target, "digest", 2, |call| {
            let name = call.arg_string(0);
            let bytes = call.arg_bytes(1).unwrap_or_default();
            call.ret_bytes(&digest_bytes(&name, &bytes));
            Ok(())
        })?;
        self.define_native(global, target, "encodingName", 1, |call| {
            call.ret(&Value::String(encoding_name(&call.arg_string(0))));
            Ok(())
        })?;
        self.define_native(global, target, "decodeText", 3, |call| {
            let name = call.arg_string(0);
            let data = call.arg_bytes(1).unwrap_or_default();
            let fatal_arg = call.arg(2);
            let fatal = fatal_arg.boolean();
            call.release_value(&fatal_arg);
            match decode_text(&name, &data, fatal) {
                Ok(text) => {
                    call.ret(&Value::String(text));
                    Ok(())
                }
                Err(()) => Err(JsError::throw(
                    "TypeError",
                    "TextDecoder.decode: Decoding failed.",
                )),
            }
        })?;
        self.define_native(global, target, "parseURL", 2, |call| {
            let input = call.arg_string(0);
            let base_val = call.arg(1);
            let record = match &base_val {
                Value::String(base) => parse_url(&input, Some(base.as_str())),
                _ => parse_url(&input, None),
            };
            call.release_value(&base_val);
            call.ret(&url_json(record));
            Ok(())
        })?;
        self.define_native(global, target, "updateURL", 3, |call| {
            let record = update_url(
                &call.arg_string(0),
                &call.arg_string(1),
                &call.arg_string(2),
            );
            call.ret(&url_json(record));
            Ok(())
        })?;
        self.define_native(global, target, "randomUUID", 0, |call| {
            call.ret(&Value::String(random_uuid()));
            Ok(())
        })?;
        self.define_native(global, target, "randomBytes", 1, |call| {
            let requested = call.arg_number(0);
            let size = if !requested.is_finite() || requested <= 0.0 {
                0
            } else {
                (requested as usize).min(16 << 20)
            };
            let mut data = vec![0u8; size];
            let _ = getrandom::getrandom(&mut data);
            call.ret_bytes(&data);
            Ok(())
        })?;
        if let Some(sender) = &self.image_loader {
            let sender = sender.clone();
            let pending = self.pending.clone();
            let loop_img = self.event_loop.clone();
            self.define_native(global, target, "loadImage", 2, move |call| {
                let (address, id) = (call.arg_string(0), call.arg_number(1));
                pending.add();
                let guard = PendingGuard(Some(pending.clone()));
                let loop_done = loop_img.clone();
                let req = ImageLoadRequest {
                    address,
                    finish: Box::new(move |loaded| {
                        drop(guard);
                        loop_done.schedule(
                            Duration::ZERO,
                            Box::new(move || {
                                dispatch_on_thread(realm_index, id, TaskArg::Bool(loaded))
                            }),
                        );
                    }),
                };
                let _ = sender.send(req);
                Ok(())
            })?;
        }
        if realm_name == "top" {
            let agent = Rc::downgrade(self);
            self.define_native(global, target, "createIframeWindow", 0, move |call| {
                let agent = agent
                    .upgrade()
                    .ok_or_else(|| JsError::msg("WAA 宿主已释放"))?;
                let top_global = agent.top().map(|r| r.global).unwrap_or(0);
                let frame = agent.install_realm("frame", top_global)?;
                call.ret(&Value::Object(frame.global));
                Ok(())
            })?;
        }
        Ok(())
    }
}

fn dispatch_on_thread(realm_index: usize, id: f64, arg: TaskArg) {
    let pair = THREAD_AGENT.with(|slot| {
        let agent = slot.borrow().clone()?;
        let realm = agent.realm(realm_index)?;
        Some((agent, realm))
    });
    if let Some((agent, realm)) = pair {
        agent.dispatch(&realm, id, arg.into_value());
    }
}

fn url_json(record: Option<serde_json::Value>) -> Value {
    match record {
        Some(value) => Value::String(value.to_string()),
        None => Value::Null,
    }
}
