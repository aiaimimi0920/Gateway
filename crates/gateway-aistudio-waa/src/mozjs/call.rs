//! Native-function registry and the `mzGoNative` trampoline target.
//!
//! The C++ shim stores a per-context native index in each function created by
//! `mz_new_function` and calls back `mzGoNative(context id, index, call)`.
//! Contexts are bound to the OS thread that created them and SpiderMonkey only
//! runs natives on that thread, so the registry is thread-local: it needs no
//! lock, and because ids come from a process-wide counter a lookup on a wrong
//! thread misses instead of aliasing another context.

use std::cell::RefCell;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::os::raw::c_void;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;

use super::convert::{c_text, from_c, CValues};
use super::{JsError, Value};
use crate::ffi::{self, mz_call, mz_context, mz_value};

/// Rust function callable from JS; an error is thrown into JS.
pub type NativeFn = Rc<dyn Fn(&Call<'_>) -> Result<(), JsError>>;

struct Entry {
    mz: *mut mz_context,
    natives: Vec<NativeFn>,
}

thread_local! {
    static REGISTRY: RefCell<HashMap<usize, Entry>> = RefCell::new(HashMap::new());
}

pub(crate) fn register_context(id: usize, mz: *mut mz_context) {
    REGISTRY.with(|registry| {
        registry.borrow_mut().insert(
            id,
            Entry {
                mz,
                natives: Vec::new(),
            },
        )
    });
}

/// Drops the context's natives outside the registry borrow, because dropping
/// their captured state may run arbitrary destructors.
pub(crate) fn unregister_context(id: usize) {
    let entry = REGISTRY.with(|registry| registry.borrow_mut().remove(&id));
    drop(entry);
}

/// Appends a native and returns its index, as Go's `append(cx.natives, fn)`.
pub(crate) fn push_native(id: usize, native: NativeFn) -> Option<i32> {
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        let entry = registry.get_mut(&id)?;
        entry.natives.push(native);
        i32::try_from(entry.natives.len() - 1).ok()
    })
}

/// Clones the native out so the registry is not borrowed while it runs: natives
/// re-enter the VM and may create further functions (e.g. iframe realms).
fn lookup(id: usize, index: i32) -> Option<(*mut mz_context, NativeFn)> {
    REGISTRY.with(|registry| {
        let registry = registry.borrow();
        let entry = registry.get(&id)?;
        let native = entry.natives.get(usize::try_from(index).ok()?)?;
        Some((entry.mz, native.clone()))
    })
}

/// One native invocation (Go's `mozjs.Call`), valid only during the callback.
pub struct Call<'a> {
    raw: *mut mz_call,
    mz: *mut mz_context,
    _scope: PhantomData<&'a mz_call>,
}

impl Call<'_> {
    /// Returns argument `index`; object handles must be released by the caller.
    pub fn arg(&self, index: u32) -> Value {
        let mut out = mz_value::default();
        // SAFETY: `raw` is the live call passed to `mzGoNative`.
        unsafe {
            if !ffi::mz_call_arg(self.raw, index, &mut out) {
                return Value::Undefined;
            }
            from_c(&out)
        }
    }

    /// Releases a handle held by `value`.
    pub fn release_value(&self, value: &Value) {
        if let Some(handle) = value.handle().filter(|handle| *handle != 0) {
            // SAFETY: `mz` is the live context that owns this call.
            unsafe { ffi::mz_release(self.mz, handle) };
        }
    }

    /// Returns argument `index` as a string, "" for other kinds.
    pub fn arg_string(&self, index: u32) -> String {
        let value = self.arg(index);
        self.release_value(&value);
        match value {
            Value::String(text) => text,
            _ => String::new(),
        }
    }

    /// Returns argument `index` as a number, 0 for other kinds.
    pub fn arg_number(&self, index: u32) -> f64 {
        let value = self.arg(index);
        self.release_value(&value);
        value.number()
    }

    /// Copies argument `index` when it is an ArrayBuffer or a view of one.
    pub fn arg_bytes(&self, index: u32) -> Option<Vec<u8>> {
        let mut data: *mut u8 = std::ptr::null_mut();
        let mut len = 0usize;
        // SAFETY: on success `data` is a malloc buffer of `len` bytes (at least 1 allocated).
        unsafe {
            if !ffi::mz_call_arg_bytes(self.raw, index, &mut data, &mut len) {
                return None;
            }
            let bytes = if data.is_null() {
                Vec::new()
            } else {
                std::slice::from_raw_parts(data, len).to_vec()
            };
            ffi::mz_free(data as *mut c_void);
            Some(bytes)
        }
    }

    /// Sets the return value.
    pub fn ret(&self, value: &Value) -> Result<(), JsError> {
        let values = CValues::new(std::slice::from_ref(value));
        // SAFETY: `values` outlives the call and holds exactly one element.
        if unsafe { ffi::mz_call_return(self.raw, values.as_ptr()) } {
            Ok(())
        } else {
            Err(JsError::already_pending())
        }
    }

    /// Returns a new ArrayBuffer holding `data`.
    pub fn ret_bytes(&self, data: &[u8]) -> Result<(), JsError> {
        let pointer = if data.is_empty() {
            std::ptr::null()
        } else {
            data.as_ptr()
        };
        // SAFETY: the C side copies `data.len()` bytes before returning.
        if unsafe { ffi::mz_call_return_bytes(self.raw, pointer, data.len()) } {
            Ok(())
        } else {
            Err(JsError::already_pending())
        }
    }
}

fn throw_raw(call: *mut mz_call, kind: &str, message: &str) {
    let (kind, message) = (c_text(kind), c_text(message));
    // SAFETY: both strings are NUL-terminated and live across the call.
    unsafe { ffi::mz_call_throw(call, kind.as_ptr().cast(), message.as_ptr().cast()) };
}

fn dispatch(id: usize, index: i32, raw: *mut mz_call) -> Result<(), JsError> {
    let (mz, native) = lookup(id, index).ok_or_else(|| JsError::msg("unknown native function"))?;
    native(&Call {
        raw,
        mz,
        _scope: PhantomData,
    })
}

/// Entry point the C++ `GoTrampoline` calls for every native created by
/// `mz_new_function`. C signature (mozjs.cpp):
/// `extern "C" bool mzGoNative(uintptr_t id, int32_t native, mz_call* call);`
///
/// Returns false after throwing. Panics never unwind into C++: they are caught
/// and rethrown as a JS `Error`.
///
/// # Safety
/// Null is rejected without touching the runtime. Otherwise, only the
/// SpiderMonkey trampoline may call this on the context's owning thread.
/// `call` must be the live, writable invocation for this context and native
/// index, valid until the callback returns.
#[no_mangle]
#[allow(non_snake_case)]
unsafe extern "C" fn mzGoNative(id: usize, native: i32, call: *mut mz_call) -> bool {
    if call.is_null() {
        return false;
    }
    match panic::catch_unwind(AssertUnwindSafe(|| dispatch(id, native, call))) {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            if let Some(exc) = error.exception().filter(|exc| exc.value != 0) {
                if let Some((mz, _)) = lookup(id, native) {
                    unsafe { ffi::mz_release(mz, exc.value) };
                }
            }
            if !error.is_already_pending() {
                match error.thrown() {
                    Some((kind, message)) => throw_raw(call, kind, message),
                    None => throw_raw(call, "Error", &error.to_string()),
                }
            }
            false
        }
        Err(_) => {
            throw_raw(call, "Error", "host native function panicked");
            false
        }
    }
}

#[test]
fn null_native_call_is_rejected_before_accessing_the_runtime() {
    // SAFETY: null is explicitly permitted and never passed into the shim.
    assert!(!unsafe { mzGoNative(0, 0, std::ptr::null_mut()) });
}
