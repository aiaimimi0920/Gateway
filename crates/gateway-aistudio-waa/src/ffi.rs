//! Raw bindings for the `mz_*` C ABI declared in `assets/mozjs.h`.
//!
//! The implementation (`mozjs.cpp`) is compiled with SpiderMonkey in the
//! external `spidermonkey-msvc-static` repository. Under `cfg(waa_unlinked)`
//! the same signatures are generated as Rust stubs that are never reached
//! (`run_proof` returns before creating a runtime), so the safe wrapper is
//! still type-checked while no `mz_*` symbol is referenced at link time.
#![allow(non_camel_case_types, dead_code)]

use std::marker::{PhantomData, PhantomPinned};
use std::os::raw::{c_char, c_int, c_void};

/// `MZ_*` kinds of [`mz_value`], identical to the C enum.
pub const MZ_UNDEFINED: i32 = 0;
pub const MZ_NULL: i32 = 1;
pub const MZ_BOOL: i32 = 2;
pub const MZ_NUMBER: i32 = 3;
pub const MZ_STRING: i32 = 4;
pub const MZ_HANDLE: i32 = 5;

/// Opaque per-thread JSContext with its root table (`mz_context`).
#[repr(C)]
pub struct mz_context {
    _data: [u8; 0],
    _marker: PhantomData<(*mut u8, PhantomPinned)>,
}

/// Opaque arguments/return slot of one native call (`mz_call`).
#[repr(C)]
pub struct mz_call {
    _data: [u8; 0],
    _marker: PhantomData<(*mut u8, PhantomPinned)>,
}

/// Cross-boundary value: strings are UTF-8 (`str`/`len`, malloc-owned when
/// returned by C), objects and other non-primitives are root-table handles.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct mz_value {
    pub kind: i32,
    pub boolean: bool,
    pub number: f64,
    pub str: *mut c_char,
    pub len: usize,
    pub handle: u32,
}

/// Pending exception taken by `mz_take_exception`; strings are malloc-owned.
#[repr(C)]
pub struct mz_exception {
    pub message: *mut c_char,
    pub stack: *mut c_char,
    pub filename: *mut c_char,
    pub line: u32,
    pub column: u32,
    pub value: u32,
}

// The C layout on x86_64 MSVC/SysV: int32, bool, pad, double, ptr, size_t, uint32, pad.
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(std::mem::size_of::<mz_value>() == 40);
    assert!(std::mem::offset_of!(mz_value, number) == 8);
    assert!(std::mem::offset_of!(mz_value, handle) == 32);
    assert!(std::mem::size_of::<mz_exception>() == 40);
    assert!(std::mem::offset_of!(mz_exception, value) == 32);
};

impl Default for mz_value {
    fn default() -> Self {
        Self {
            kind: MZ_UNDEFINED,
            boolean: false,
            number: 0.0,
            str: std::ptr::null_mut(),
            len: 0,
            handle: 0,
        }
    }
}

impl Default for mz_exception {
    fn default() -> Self {
        let null = std::ptr::null_mut();
        Self {
            message: null,
            stack: null,
            filename: null,
            line: 0,
            column: 0,
            value: 0,
        }
    }
}

#[cfg(waa_unlinked)]
fn unlinked() -> ! {
    panic!("SpiderMonkey is not linked into this build")
}

/// Declares every function once: as `extern "C"` imports when linked, or as
/// unreachable Rust stubs with identical signatures under `waa_unlinked`.
macro_rules! mz_api {
    ($(fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)?;)*) => {
        #[cfg(not(waa_unlinked))]
        extern "C" {
            $(pub fn $name($($arg: $ty),*) $(-> $ret)?;)*
        }
        $(
            #[cfg(waa_unlinked)]
            #[allow(unused_variables, clippy::missing_safety_doc)]
            pub unsafe fn $name($($arg: $ty),*) $(-> $ret)? { unlinked() }
        )*
    };
}

mz_api! {
    fn mz_init() -> *const c_char;
    fn mz_context_new(id: usize, heap_bytes: u32, stack_quota: usize, locale: *const c_char) -> *mut mz_context;
    fn mz_context_free(mz: *mut mz_context);
    fn mz_set_camou_locale(language: *const c_char, region: *const c_char, locale: *const c_char);
    fn mz_global_new(mz: *mut mz_context, same: u32, timezone: *const c_char) -> u32;
    fn mz_release(mz: *mut mz_context, handle: u32);
    fn mz_free(pointer: *mut c_void);
    fn mz_evaluate(mz: *mut mz_context, global: u32, source: *const c_char, len: usize, filename: *const c_char, line: u32, out: *mut mz_value) -> bool;
    fn mz_call_function(mz: *mut mz_context, function: u32, thisv: u32, args: *const mz_value, argc: c_int, out: *mut mz_value) -> bool;
    fn mz_get_property(mz: *mut mz_context, object: u32, name: *const c_char, out: *mut mz_value) -> bool;
    fn mz_set_property(mz: *mut mz_context, object: u32, name: *const c_char, value: *const mz_value) -> bool;
    fn mz_new_object(mz: *mut mz_context, global: u32) -> u32;
    fn mz_parse_json(mz: *mut mz_context, global: u32, json: *const c_char, len: usize, out: *mut mz_value) -> bool;
    fn mz_new_function(mz: *mut mz_context, global: u32, name: *const c_char, nargs: u32, native: i32) -> u32;
    fn mz_install_host_natives(mz: *mut mz_context, target: u32) -> bool;
    fn mz_install_window_natives(mz: *mut mz_context, global: u32) -> bool;
    fn mz_set_trusted_types(mz: *mut mz_context, registry: u32, block_strings: bool);
    fn mz_call_arg(call: *mut mz_call, index: u32, out: *mut mz_value) -> bool;
    fn mz_call_arg_bytes(call: *mut mz_call, index: u32, data: *mut *mut u8, len: *mut usize) -> bool;
    fn mz_call_return(call: *mut mz_call, value: *const mz_value) -> bool;
    fn mz_call_return_bytes(call: *mut mz_call, data: *const u8, len: usize) -> bool;
    fn mz_call_throw(call: *mut mz_call, kind: *const c_char, message: *const c_char);
    fn mz_take_exception(mz: *mut mz_context, out: *mut mz_exception) -> bool;
    fn mz_set_throw_location(mz: *mut mz_context, filename: *const c_char, line: u32, column: u32);
    fn mz_run_jobs(mz: *mut mz_context);
    fn mz_clear_kept_objects(mz: *mut mz_context);
    fn mz_set_microtask_reporter(mz: *mut mz_context, report: u32);
    fn mz_flush_rejections(mz: *mut mz_context, function: u32) -> bool;
    fn mz_request_interrupt(mz: *mut mz_context);
    fn mz_now() -> f64;
    fn mz_gc(mz: *mut mz_context);
    fn mz_thread_stack_size() -> usize;
}
