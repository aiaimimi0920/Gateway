//! Carry Cline task correlation privately through routing, including same-request retries.
use super::{HeaderMap, PipelineContext};

pub(crate) const CONTEXT: &str = "x-gateway-cline-task";

pub(crate) fn valid(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() == 19
        && b[..13].iter().all(u8::is_ascii_digit)
        && b[13] == b'_'
        && b[14..]
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

pub(crate) fn fresh() -> String {
    let mut n = uuid::Uuid::new_v4().as_u128();
    let suffix: String = (0..5)
        .map(|_| {
            let c = b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize];
            n /= 36;
            char::from(c)
        })
        .collect();
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock before Unix epoch")
        .as_millis();
    format!("{millis}_{suffix}")
}

pub(super) fn capture(ctx: &mut PipelineContext, headers: &HeaderMap) {
    let id = headers
        .get("x-task-id")
        .and_then(|h| h.to_str().ok())
        .filter(|id| valid(id))
        .map(str::to_owned)
        .unwrap_or_else(fresh);
    ctx.request_headers.insert(CONTEXT.into(), id);
}
