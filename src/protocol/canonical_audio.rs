//! Zero-copy binary carrier for `/v1/audio/transcriptions` multipart uploads.
//!
//! Avoids Base64-encoding uploaded audio bytes into `CanonicalRelayRequest.raw_body`
//! and Base64-encoding outbound multipart buffers into `RequestPlan.body`, while
//! guaranteeing deterministic slot cleanup via [`RawAudioUploadScopeGuard`] on Drop.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use bytes::Bytes;
use serde_json::{json, Map, Value};

pub const RAW_AUDIO_UPLOAD_ID_KEY: &str = "__gateway_audio_upload_id";
pub const RAW_REQUEST_BODY_SLOT_KEY: &str = "__gateway_raw_body_slot";
pub const RAW_REQUEST_BODY_CONTENT_TYPE_KEY: &str = "__gateway_raw_body_content_type";

const MAX_PREPARED_BODIES_PER_SCOPE: usize = 4;

/// Zero-copy binary representation of an uploaded audio file and its source
/// multipart payload.
#[derive(Debug, Clone)]
pub struct RawAudioUpload {
    /// Original raw multipart HTTP body bytes when the request has a single
    /// unmodified `file` upload suitable for zero-copy passthrough.
    pub raw_body_bytes: Option<Bytes>,
    /// Original `Content-Type` header (`multipart/form-data; boundary=...`).
    pub raw_content_type: Option<String>,
    /// Original `model` form field supplied by the caller, if any.
    pub original_model: Option<String>,
    /// Number of top-level form fields parsed into `raw_body` at ingress.
    pub original_field_count: usize,
    /// Extracted binary audio file slice.
    pub file_bytes: Bytes,
    /// Uploaded file name from `Content-Disposition`, if present.
    pub file_name: Option<String>,
    /// Uploaded MIME type (defaults to `"application/octet-stream"`).
    pub mime_type: String,
}

impl RawAudioUpload {
    /// Return `(content_type, raw_body_bytes)` when the outbound target model
    /// and top-level form map match the original upload, enabling zero-copy
    /// multipart passthrough without rebuilding boundaries.
    pub fn passthrough_multipart(
        &self,
        target_model: &str,
        raw_body_map: &Map<String, Value>,
    ) -> Option<(String, Bytes)> {
        if self.original_model.as_deref() != Some(target_model) {
            return None;
        }
        if raw_body_map.len() != self.original_field_count {
            return None;
        }
        if raw_body_map.get("model").and_then(Value::as_str) != Some(target_model) {
            return None;
        }
        let content_type = self.raw_content_type.as_ref()?;
        let bytes = self.raw_body_bytes.as_ref()?;
        Some((content_type.clone(), bytes.clone()))
    }
}

struct ScopeEntry {
    upload: Arc<RawAudioUpload>,
    prepared_bodies: Vec<(u64, String, Bytes)>,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static SCOPES: OnceLock<Mutex<HashMap<u64, ScopeEntry>>> = OnceLock::new();

fn scopes() -> &'static Mutex<HashMap<u64, ScopeEntry>> {
    SCOPES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// RAII guard bound to the HTTP request scope. Dropping the guard immediately
/// releases both the uploaded audio bytes and any prepared multipart buffers.
#[derive(Debug)]
pub struct RawAudioUploadScopeGuard {
    scope_id: u64,
}

impl RawAudioUploadScopeGuard {
    pub fn scope_id(&self) -> u64 {
        self.scope_id
    }
}

impl Drop for RawAudioUploadScopeGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = scopes().lock() {
            guard.remove(&self.scope_id);
        }
    }
}

pub fn register_raw_audio_upload(upload: RawAudioUpload) -> RawAudioUploadScopeGuard {
    let scope_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let mut guard = scopes().lock().unwrap_or_else(|e| e.into_inner());
    guard.insert(
        scope_id,
        ScopeEntry {
            upload: Arc::new(upload),
            prepared_bodies: Vec::new(),
        },
    );
    RawAudioUploadScopeGuard { scope_id }
}

pub fn lookup_raw_audio_upload(scope_id: u64) -> Option<Arc<RawAudioUpload>> {
    let guard = scopes().lock().unwrap_or_else(|e| e.into_inner());
    guard.get(&scope_id).map(|entry| Arc::clone(&entry.upload))
}

pub fn raw_audio_upload_scope_id(raw_body: &Value) -> Option<u64> {
    raw_body.get("file")?.get(RAW_AUDIO_UPLOAD_ID_KEY)?.as_u64()
}

pub fn raw_audio_upload_from_body(raw_body: &Value) -> Option<Arc<RawAudioUpload>> {
    lookup_raw_audio_upload(raw_audio_upload_scope_id(raw_body)?)
}

/// Store a prepared outbound binary body inside an active upload scope and
/// return its lightweight JSON descriptor for `RequestPlan.body`.
pub fn store_prepared_raw_body(scope_id: u64, content_type: String, bytes: Bytes) -> Option<Value> {
    let mut guard = scopes().lock().unwrap_or_else(|e| e.into_inner());
    let entry = guard.get_mut(&scope_id)?;
    let slot_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    if entry.prepared_bodies.len() >= MAX_PREPARED_BODIES_PER_SCOPE {
        entry.prepared_bodies.remove(0);
    }
    entry
        .prepared_bodies
        .push((slot_id, content_type.clone(), bytes));
    Some(json!({
        RAW_AUDIO_UPLOAD_ID_KEY: scope_id,
        RAW_REQUEST_BODY_SLOT_KEY: slot_id,
        RAW_REQUEST_BODY_CONTENT_TYPE_KEY: content_type,
    }))
}

pub fn lookup_prepared_raw_body(value: &Value) -> Option<(String, Bytes)> {
    let map = value.as_object()?;
    let scope_id = map.get(RAW_AUDIO_UPLOAD_ID_KEY)?.as_u64()?;
    let slot_id = map.get(RAW_REQUEST_BODY_SLOT_KEY)?.as_u64()?;
    let guard = scopes().lock().unwrap_or_else(|e| e.into_inner());
    let entry = guard.get(&scope_id)?;
    entry
        .prepared_bodies
        .iter()
        .find(|(id, _, _)| *id == slot_id)
        .map(|(_, content_type, bytes)| (content_type.clone(), bytes.clone()))
}
