//! JS values crossing the boundary and the errors produced by `mz_*` calls.

use std::fmt;

/// Root-table handle of a JS value; 0 means undefined.
pub type Handle = u32;

/// Cross-boundary JS value (Go's `mozjs.Value`): primitives by kind, everything
/// else as a root-table handle the receiver must release.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    #[default]
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Object(Handle),
}

impl Value {
    /// Returns the handle of an object value.
    pub fn handle(&self) -> Option<Handle> {
        match self {
            Value::Object(handle) => Some(*handle),
            _ => None,
        }
    }

    /// Returns the number, or 0 for other kinds (Go's zero `Value.Number`).
    pub fn number(&self) -> f64 {
        match self {
            Value::Number(number) => *number,
            _ => 0.0,
        }
    }

    /// Returns the boolean, or false for other kinds (Go's zero `Value.Bool`).
    pub fn boolean(&self) -> bool {
        matches!(self, Value::Bool(true))
    }
}

/// A JS exception taken from the context (Go's `mozjs.Error`).
#[derive(Clone, Debug, Default)]
pub struct Exception {
    pub message: String,
    pub stack: String,
    pub filename: String,
    pub line: u32,
    pub column: u32,
    /// Handle of the thrown value; owned by whoever holds the error.
    pub value: Handle,
}

/// Error of a VM operation. It keeps the original JS exception or requested
/// throw through added context, the way Go's `errors.As` sees through `%w`.
#[derive(Clone, Debug)]
pub struct JsError {
    message: String,
    exception: Option<Exception>,
    throw: Option<(String, String)>,
    already_pending: bool,
}

impl JsError {
    /// Plain host-side failure.
    pub fn msg(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            exception: None,
            throw: None,
            already_pending: false,
        }
    }

    pub(crate) fn already_pending() -> Self {
        Self {
            message: "SpiderMonkey exception already pending".into(),
            exception: None,
            throw: None,
            already_pending: true,
        }
    }

    pub fn is_already_pending(&self) -> bool {
        self.already_pending
    }

    /// Asks the native trampoline to throw `message` with the global error
    /// constructor named `kind` (Go's `mozjs.ThrowError`).
    pub fn throw(kind: &str, message: &str) -> Self {
        Self {
            message: format!("{kind}: {message}"),
            exception: None,
            throw: Some((kind.into(), message.into())),
            already_pending: false,
        }
    }

    pub(crate) fn from_exception(exception: Exception) -> Self {
        let message = if exception.stack.is_empty() {
            exception.message.clone()
        } else {
            format!("{}\n{}", exception.message, exception.stack)
        };
        Self {
            message,
            exception: Some(exception),
            throw: None,
            already_pending: false,
        }
    }

    /// Prefixes the message, like `fmt.Errorf("prefix: %w", err)`.
    pub fn context(mut self, prefix: &str) -> Self {
        self.message = format!("{prefix}: {}", self.message);
        self
    }

    pub fn exception(&self) -> Option<&Exception> {
        self.exception.as_ref()
    }

    pub fn thrown(&self) -> Option<(&str, &str)> {
        self.throw
            .as_ref()
            .map(|(kind, message)| (kind.as_str(), message.as_str()))
    }
}

impl fmt::Display for JsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for JsError {}
