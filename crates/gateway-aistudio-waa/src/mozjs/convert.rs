//! Conversions between [`Value`] and the C `mz_value` / string representations.

use std::os::raw::{c_char, c_void};

use super::Value;
use crate::ffi::{self, mz_value};

/// Returns a NUL-terminated byte copy, like Go's `C.CString`. Interior NULs are
/// kept: length-taking entry points see every byte, NUL-terminated ones stop early.
pub(crate) fn c_text(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len() + 1);
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(0);
    bytes
}

/// Argument array for the C side; the string buffers it points into live as
/// long as this value, mirroring Go's `cValues` + deferred `free`.
pub(crate) struct CValues {
    values: Vec<mz_value>,
    _strings: Vec<Vec<u8>>,
}

impl CValues {
    pub(crate) fn new(values: &[Value]) -> Self {
        let mut strings = Vec::new();
        let converted = values
            .iter()
            .map(|value| {
                let mut item = mz_value::default();
                match value {
                    Value::Undefined => {}
                    Value::Null => item.kind = ffi::MZ_NULL,
                    Value::Bool(flag) => {
                        item.kind = ffi::MZ_BOOL;
                        item.boolean = *flag;
                    }
                    Value::Number(number) => {
                        item.kind = ffi::MZ_NUMBER;
                        item.number = *number;
                    }
                    Value::String(text) => {
                        // Moving the Vec into `strings` keeps its heap buffer address.
                        let buffer = c_text(text);
                        item.kind = ffi::MZ_STRING;
                        item.str = buffer.as_ptr() as *mut c_char;
                        item.len = text.len();
                        strings.push(buffer);
                    }
                    Value::Object(handle) => {
                        item.kind = ffi::MZ_HANDLE;
                        item.handle = *handle;
                    }
                }
                item
            })
            .collect();
        Self {
            values: converted,
            _strings: strings,
        }
    }

    pub(crate) fn as_ptr(&self) -> *const mz_value {
        if self.values.is_empty() {
            std::ptr::null()
        } else {
            self.values.as_ptr()
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.values.len()
    }
}

/// Converts a C-produced value and frees its string (Go's `fromC`).
///
/// # Safety
/// `raw` must come from a successful `mz_*` call that filled it.
pub(crate) unsafe fn from_c(raw: &mz_value) -> Value {
    match raw.kind {
        ffi::MZ_NULL => Value::Null,
        ffi::MZ_BOOL => Value::Bool(raw.boolean),
        ffi::MZ_NUMBER => Value::Number(raw.number),
        ffi::MZ_STRING => {
            let text = if raw.str.is_null() {
                String::new()
            } else {
                let bytes = std::slice::from_raw_parts(raw.str as *const u8, raw.len);
                String::from_utf8_lossy(bytes).into_owned()
            };
            ffi::mz_free(raw.str as *mut c_void);
            Value::String(text)
        }
        ffi::MZ_HANDLE => Value::Object(raw.handle),
        _ => Value::Undefined,
    }
}

/// Copies a NUL-terminated malloc string and frees it (Go's `C.GoString` + `mz_free`).
///
/// # Safety
/// `pointer` must be null or a NUL-terminated string allocated by the C side.
pub(crate) unsafe fn take_c_string(pointer: *mut c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }
    let text = std::ffi::CStr::from_ptr(pointer)
        .to_string_lossy()
        .into_owned();
    ffi::mz_free(pointer as *mut c_void);
    text
}
