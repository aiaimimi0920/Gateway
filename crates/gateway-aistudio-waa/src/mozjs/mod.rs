//! Safe wrapper over the SpiderMonkey shim (port of upstream `mozjs/mozjs.go`):
//! a thread-bound context, root-table handles, evaluation, Rust natives,
//! microtasks and cross-thread interrupts.
#![cfg_attr(waa_unlinked, allow(dead_code))]

mod call;
mod convert;
mod value;

use std::cell::Cell;
use std::os::raw::c_char;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub use call::{Call, NativeFn};
use convert::{c_text, from_c, take_c_string, CValues};
pub use value::{Exception, Handle, JsError, Value};

use crate::ffi::{self, mz_context, mz_exception, mz_value};

/// Stack reserved below the measured thread stack for host frames (Go `stackSlack`).
const STACK_SLACK: usize = 256 << 10;
const MIN_STACK_QUOTA: usize = 512 << 10;

static INIT: OnceLock<Result<(), String>> = OnceLock::new();
static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

/// Initializes SpiderMonkey once per process.
pub fn init() -> Result<(), JsError> {
    let outcome = INIT.get_or_init(|| {
        // SAFETY: returns null on success or a static diagnostic string.
        let reason = unsafe { ffi::mz_init() };
        if reason.is_null() {
            return Ok(());
        }
        // SAFETY: non-null diagnostics are static NUL-terminated strings (not freed).
        let text = unsafe { std::ffi::CStr::from_ptr(reason) }.to_string_lossy();
        Err(format!("初始化 SpiderMonkey: {text}"))
    });
    outcome.clone().map_err(JsError::msg)
}

/// Sets this thread's Camoufox language, region and navigator.language.
pub fn set_camou_locale(language: &str, region: &str, locale: &str) {
    let (language, region, locale) = (c_text(language), c_text(region), c_text(locale));
    // SAFETY: NUL-terminated inputs that live across the call.
    unsafe {
        ffi::mz_set_camou_locale(
            language.as_ptr().cast(),
            region.as_ptr().cast(),
            locale.as_ptr().cast(),
        )
    };
}

/// Monotonic milliseconds with microsecond precision.
pub fn now() -> f64 {
    // SAFETY: pure clock read.
    unsafe { ffi::mz_now() }
}

/// Cross-thread interrupt switch. The loop thread clears the pointer under
/// the lock before freeing the context, so a late interrupt cannot touch freed memory.
pub struct Interrupt {
    raw: Mutex<usize>,
    requested: AtomicBool,
}

impl Interrupt {
    /// Requests termination of running script; callable from any thread.
    pub fn request(&self) {
        self.requested.store(true, Ordering::Release);
        let raw = self.raw.lock().unwrap_or_else(|poison| poison.into_inner());
        if *raw != 0 {
            // SAFETY: the pointer stays valid while the lock is held and non-zero.
            unsafe { ffi::mz_request_interrupt(*raw as *mut mz_context) };
        }
    }

    pub fn is_requested(&self) -> bool {
        self.requested.load(Ordering::Acquire)
    }

    fn clear(&self) {
        *self.raw.lock().unwrap_or_else(|poison| poison.into_inner()) = 0;
    }
}

/// JSContext bound to the OS thread that created it.
pub struct Context {
    raw: *mut mz_context,
    id: usize,
    closed: Cell<bool>,
    interrupt: Arc<Interrupt>,
}

impl Context {
    /// Creates a context on the current thread (Go `NewContext`).
    pub fn new(heap_bytes: u32, locale: &str) -> Result<Rc<Context>, JsError> {
        init()?;
        // SAFETY: queries the current thread's stack reservation.
        let stack = unsafe { ffi::mz_thread_stack_size() };
        let quota = stack.saturating_sub(STACK_SLACK).max(MIN_STACK_QUOTA);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let locale = c_text(locale);
        // SAFETY: NUL-terminated locale; returns null on failure.
        let raw = unsafe { ffi::mz_context_new(id, heap_bytes, quota, locale.as_ptr().cast()) };
        if raw.is_null() {
            return Err(JsError::msg("创建 SpiderMonkey 上下文失败"));
        }
        call::register_context(id, raw);
        let interrupt = Arc::new(Interrupt {
            raw: Mutex::new(raw as usize),
            requested: AtomicBool::new(false),
        });
        Ok(Rc::new(Context {
            raw,
            id,
            closed: Cell::new(false),
            interrupt,
        }))
    }

    pub fn interrupt_handle(&self) -> Arc<Interrupt> {
        self.interrupt.clone()
    }

    pub fn is_interrupted(&self) -> bool {
        self.interrupt.is_requested()
    }

    /// Destroys the context; later calls fail or do nothing.
    pub fn close(&self) {
        if self.closed.replace(true) {
            return;
        }
        self.interrupt.clear();
        call::unregister_context(self.id);
        // SAFETY: closed exactly once, on the owning thread.
        unsafe { ffi::mz_context_free(self.raw) };
    }

    fn live(&self) -> Result<*mut mz_context, JsError> {
        if self.closed.get() {
            Err(JsError::msg("SpiderMonkey 上下文已关闭"))
        } else {
            Ok(self.raw)
        }
    }

    /// Takes the exception left by a failed call (Go `takeError`).
    fn take_error(&self) -> JsError {
        let mut raw = mz_exception::default();
        // SAFETY: fills `raw` with malloc strings that are freed by take_c_string.
        unsafe {
            if !ffi::mz_take_exception(self.raw, &mut raw) {
                return JsError::msg("SpiderMonkey 调用失败");
            }
            JsError::from_exception(Exception {
                message: take_c_string(raw.message),
                stack: take_c_string(raw.stack),
                filename: take_c_string(raw.filename),
                line: raw.line,
                column: raw.column,
                value: raw.value,
            })
        }
    }

    fn checked(&self, ok: bool) -> Result<(), JsError> {
        if ok {
            Ok(())
        } else {
            Err(self.take_error())
        }
    }

    fn handle_result(&self, handle: Handle) -> Result<Handle, JsError> {
        if handle == 0 {
            Err(self.take_error())
        } else {
            Ok(handle)
        }
    }

    pub fn release(&self, handle: Handle) {
        if handle != 0 && !self.closed.get() {
            // SAFETY: live context; unknown handles are ignored by the shim.
            unsafe { ffi::mz_release(self.raw, handle) };
        }
    }

    pub fn release_value(&self, value: &Value) {
        if let Some(handle) = value.handle() {
            self.release(handle);
        }
    }

    pub fn new_global(&self, same: Handle, timezone: &str) -> Result<Handle, JsError> {
        let zone = c_text(timezone);
        // SAFETY: live context, NUL-terminated zone.
        let handle = unsafe { ffi::mz_global_new(self.live()?, same, zone.as_ptr().cast()) };
        self.handle_result(handle)
    }

    pub fn evaluate(
        &self,
        global: Handle,
        source: &str,
        filename: &str,
        line: u32,
    ) -> Result<Value, JsError> {
        let (text, name) = (c_text(source), c_text(filename));
        let mut out = mz_value::default();
        // SAFETY: buffers outlive the call; `out` is filled on success.
        let ok = unsafe {
            ffi::mz_evaluate(
                self.live()?,
                global,
                text.as_ptr().cast(),
                source.len(),
                name.as_ptr().cast(),
                line,
                &mut out,
            )
        };
        self.checked(ok)?;
        // SAFETY: filled by a successful call.
        Ok(unsafe { from_c(&out) })
    }

    pub fn call(&self, function: Handle, this: Handle, args: &[Value]) -> Result<Value, JsError> {
        let values = CValues::new(args);
        let argc = i32::try_from(values.len()).map_err(|_| JsError::msg("too many arguments"))?;
        let mut out = mz_value::default();
        // SAFETY: `values` outlives the call.
        let ok = unsafe {
            ffi::mz_call_function(
                self.live()?,
                function,
                this,
                values.as_ptr(),
                argc,
                &mut out,
            )
        };
        self.checked(ok)?;
        // SAFETY: filled by a successful call.
        Ok(unsafe { from_c(&out) })
    }

    pub fn get(&self, object: Handle, name: &str) -> Result<Value, JsError> {
        let name = c_text(name);
        let mut out = mz_value::default();
        // SAFETY: NUL-terminated name; `out` filled on success.
        let ok =
            unsafe { ffi::mz_get_property(self.live()?, object, name.as_ptr().cast(), &mut out) };
        self.checked(ok)?;
        // SAFETY: filled by a successful call.
        Ok(unsafe { from_c(&out) })
    }

    pub fn set(&self, object: Handle, name: &str, value: &Value) -> Result<(), JsError> {
        let name = c_text(name);
        let values = CValues::new(std::slice::from_ref(value));
        // SAFETY: inputs outlive the call.
        let ok = unsafe {
            ffi::mz_set_property(self.live()?, object, name.as_ptr().cast(), values.as_ptr())
        };
        self.checked(ok)
    }

    pub fn new_object(&self, global: Handle) -> Result<Handle, JsError> {
        // SAFETY: live context.
        let handle = unsafe { ffi::mz_new_object(self.live()?, global) };
        self.handle_result(handle)
    }

    pub fn parse_json(&self, global: Handle, text: &str) -> Result<Value, JsError> {
        let bytes = c_text(text);
        let mut out = mz_value::default();
        // SAFETY: buffer outlives the call; length excludes the terminator.
        let ok = unsafe {
            ffi::mz_parse_json(
                self.live()?,
                global,
                bytes.as_ptr().cast(),
                text.len(),
                &mut out,
            )
        };
        self.checked(ok)?;
        // SAFETY: filled by a successful call.
        Ok(unsafe { from_c(&out) })
    }

    /// Creates a JS function in `global`'s realm that calls `native`.
    pub fn new_function(
        &self,
        global: Handle,
        name: &str,
        nargs: u32,
        native: NativeFn,
    ) -> Result<Handle, JsError> {
        let raw = self.live()?;
        let index = call::push_native(self.id, native)
            .ok_or_else(|| JsError::msg("native registry unavailable"))?;
        let name = c_text(name);
        // SAFETY: NUL-terminated name; the index refers to the entry just pushed.
        let handle =
            unsafe { ffi::mz_new_function(raw, global, name.as_ptr().cast(), nargs, index) };
        self.handle_result(handle)
    }

    pub fn install_host_natives(&self, target: Handle) -> Result<(), JsError> {
        // SAFETY: live context.
        let ok = unsafe { ffi::mz_install_host_natives(self.live()?, target) };
        self.checked(ok)
    }

    pub fn install_window_natives(&self, global: Handle) -> Result<(), JsError> {
        // SAFETY: live context.
        let ok = unsafe { ffi::mz_install_window_natives(self.live()?, global) };
        self.checked(ok)
    }

    pub fn flush_rejections(&self, function: Handle) -> Result<(), JsError> {
        // SAFETY: live context.
        let ok = unsafe { ffi::mz_flush_rejections(self.live()?, function) };
        self.checked(ok)
    }

    pub fn set_throw_location(&self, filename: &str, line: u32, column: u32) {
        let name = c_text(filename);
        if let Ok(raw) = self.live() {
            // SAFETY: NUL-terminated name copied by the shim.
            unsafe {
                ffi::mz_set_throw_location(raw, name.as_ptr().cast::<c_char>(), line, column)
            };
        }
    }

    pub fn run_jobs(&self) {
        // SAFETY: live context.
        self.with_live(|raw| unsafe { ffi::mz_run_jobs(raw) });
    }

    pub fn clear_kept_objects(&self) {
        // SAFETY: live context.
        self.with_live(|raw| unsafe { ffi::mz_clear_kept_objects(raw) });
    }

    pub fn set_microtask_reporter(&self, function: Handle) {
        // SAFETY: live context.
        self.with_live(|raw| unsafe { ffi::mz_set_microtask_reporter(raw, function) });
    }

    pub fn set_trusted_types(&self, registry: Handle, block_strings: bool) {
        // SAFETY: live context.
        self.with_live(|raw| unsafe { ffi::mz_set_trusted_types(raw, registry, block_strings) });
    }

    fn with_live(&self, action: impl FnOnce(*mut mz_context)) {
        if let Ok(raw) = self.live() {
            action(raw);
        }
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        self.close();
    }
}
