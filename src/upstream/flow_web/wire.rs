//! Current flow.google.com batchexecute control RPC, not the legacy Labs bearer API.
use super::{failure, videos, FlowRead};
use crate::error::GatewayError;
use base64::{
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
    Engine,
};
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

pub(super) struct Bootstrap {
    pub build: String,
    pub sid: String,
    pub at: Option<String>,
}

pub(super) fn bootstrap(html: &str) -> Result<Bootstrap, GatewayError> {
    static BUILD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"boq_labs-ai-sandbox-frontend_[A-Za-z0-9_.-]{1,256}").unwrap()
    });
    static SID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""FdrFJe"\s*:\s*"(-?[0-9]{1,32})""#).unwrap());
    static AT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""SNlM0e"\s*:\s*("(?:[^"\\]|\\.){1,4096}")"#).unwrap());
    let invalid = || {
        failure(
            "flow_web_bootstrap_invalid",
            "Flow HTTP 页面缺少必要运行参数，请重新登录或检查网页协议变化。",
        )
    };
    Ok(Bootstrap {
        build: BUILD.find(html).ok_or_else(invalid)?.as_str().into(),
        sid: SID.captures(html).ok_or_else(invalid)?[1].into(),
        at: AT
            .captures(html)
            .and_then(|m| serde_json::from_str::<String>(&m[1]).ok()),
    })
}

pub(super) fn form(operation: FlowRead, at: Option<&str>) -> String {
    let args = match operation.project() {
        Some(id) => json!([format!("projects/{id}"), null, null, null, [1]]).to_string(),
        None => "[]".to_owned(),
    };
    let requests: Vec<_> = operation
        .rpc_ids()
        .split(',')
        .map(|rpc| json!([rpc, args, null, "generic"]))
        .collect();
    encode_form(&requests, at)
}

pub(super) fn encode_form(requests: &[Value], at: Option<&str>) -> String {
    let packed = json!([requests]).to_string();
    let mut form = url::form_urlencoded::Serializer::new(String::new());
    form.append_pair("f.req", &packed);
    if let Some(at) = at {
        form.append_pair("at", at);
    }
    form.finish()
}

pub(super) fn byte_limit(rpc: &str) -> usize {
    if rpc == videos::RPC {
        4 * 1024 * 1024
    } else {
        1024 * 1024
    }
}

pub(super) fn response(operation: FlowRead, text: &str) -> Result<Value, GatewayError> {
    let limit = match operation {
        // The full model catalog currently has over 10,000 nested fields.
        FlowRead::Models => 32768,
        FlowRead::Videos(_) | FlowRead::Video { .. } => 65536,
        _ => 4096,
    };
    decode_rpc(operation.rpc(), text, limit)
}

pub(super) fn models_and_credits(text: &str) -> Result<(Value, Value), GatewayError> {
    let mut batch = decode_batch(&[("HTrJv", 32768), ("nzlxg", 4096)], text)?;
    let credits = batch.pop().unwrap();
    let models = batch.pop().unwrap();
    Ok((models, credits))
}

// A Boq status may carry a typed public reason as JSPB or as a protobuf Any.
// Never expose Status.message, opaque detail bytes, account data or arbitrary reason text.
pub(super) fn public_error(status: &Value) -> Option<u8> {
    let mut details = status.get(2)?.as_array()?.iter().filter(|entry| {
        entry
            .get(0)
            .and_then(Value::as_str)
            == Some("type.googleapis.com/google.internal.labs.aisandbox.proto.common.v1.PublicAitkError")
    });
    let value = details.next()?.get(1)?;
    if details.next().is_some() {
        return None;
    }
    if let Some([code]) = value.as_array().map(Vec::as_slice) {
        return u8::try_from(code.as_u64()?).ok();
    }
    let encoded = value.as_str().filter(|s| s.len() <= 4)?;
    let raw = STANDARD
        .decode(encoded)
        .or_else(|_| STANDARD_NO_PAD.decode(encoded))
        .ok()?;
    match raw.as_slice() {
        [8, code @ 0..=127] => Some(*code),
        _ => None,
    }
}

// Some denials only carry a public name in Status.message, ErrorInfo.reason
// or a single-element public detail. Never scan arbitrary payloads or metadata.
fn unusual_activity(status: &Value) -> bool {
    let recognized = |word: &str| {
        [
            "UNUSUAL_ACTIVITY",
            "PUBLIC_ERROR_UNUSUAL_ACTIVITY",
            "PUBLIC_ERROR_UNUSUAL_ACTIVITY_TOO_MUCH_TRAFFIC",
        ]
        .iter()
        .any(|known| word.eq_ignore_ascii_case(known))
    };
    if status[1].as_str().is_some_and(|message| {
        message
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(recognized)
    }) {
        return true;
    }
    status[2].as_array().is_some_and(|entries| {
        entries.iter().any(|detail| {
            if let Some([reason]) = detail.as_array().map(Vec::as_slice) {
                return reason == "PUBLIC_ERROR_UNUSUAL_ACTIVITY";
            }
            detail[0] == "type.googleapis.com/google.rpc.ErrorInfo"
                && detail[1][0].as_str().is_some_and(recognized)
        })
    })
}

fn rejected(status: &Value) -> GatewayError {
    let code = status.get(0).unwrap_or(status).as_u64();
    let reason = public_error(status);
    let unusual = (
        "flow_web_unusual_activity",
        "因异常活动拒绝请求，已停止；不代表登录已失效。",
    );
    let (kind, message) = match (reason, code) {
        (Some(49 | 50), _) => unusual,
        (None, _) if unusual_activity(status) => unusual,
        (Some(2 | 32 | 34 | 48), _) => ("flow_web_quota_exhausted", "账号或模型额度已用尽。"),
        (Some(11), _) => (
            "flow_web_model_access_denied",
            "当前账号未获该模型的使用权限。",
        ),
        // A bare RESOURCE_EXHAUSTED does not establish an exhausted credit balance.
        (None, Some(8)) => (
            "flow_web_resource_exhausted",
            "资源受限，无法判定是限流还是额度耗尽。",
        ),
        (None, Some(429)) => ("flow_web_rate_limited", "请求受到限流。"),
        (None, Some(4)) => ("flow_web_deadline_exceeded", "上游处理超时，结果未确认。"),
        (None, Some(14)) => ("flow_web_upstream_unavailable", "上游服务暂不可用。"),
        (None, Some(16 | 401)) => ("flow_web_login_required", "会话未通过认证，请重新登录。"),
        (None, Some(7 | 403)) => ("flow_web_access_denied", "访问被拒绝，未认定为登录失效。"),
        _ => ("flow_web_rpc_rejected", "请求被拒绝，未自动重试。"),
    };
    // Console probes show the RPC status separately from their outer HTTP 200.
    let stage = match code {
        Some(n @ (1..=16 | 400..=599)) => format!("Google Flow RPC {n}"),
        _ => "Google Flow RPC".to_owned(),
    };
    failure(kind, &format!("{stage}：{message}"))
}

pub(super) fn decode_rpc(rpc: &str, text: &str, limit: usize) -> Result<Value, GatewayError> {
    decode_batch(&[(rpc, limit)], text).map(|mut out| out.pop().unwrap())
}

fn decode_batch(rpcs: &[(&str, usize)], text: &str) -> Result<Vec<Value>, GatewayError> {
    let invalid = || {
        failure(
            "flow_web_rpc_invalid",
            "Flow HTTP 响应格式无效，未推断请求结果。",
        )
    };
    let max_bytes = rpcs
        .iter()
        .map(|(rpc, _)| byte_limit(rpc))
        .max()
        .unwrap_or(1024 * 1024);
    if text.len() > max_bytes {
        return Err(invalid());
    }
    let mut payloads: Vec<Option<Value>> = vec![None; rpcs.len()];
    for line in text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('['))
    {
        let frame: Value = serde_json::from_str(line).map_err(|_| invalid())?;
        let rows = frame.as_array().ok_or_else(invalid)?;
        for row in rows {
            let row_rpc = row.get(1).and_then(Value::as_str);
            if row.get(0).and_then(Value::as_str) == Some("er") {
                return Err(
                    if row_rpc.is_some_and(|id| rpcs.iter().any(|(rpc, _)| *rpc == id)) {
                        let detail = row
                            .get(5)
                            .filter(|v| !v.is_null())
                            .or_else(|| row.get(2))
                            .unwrap_or(&Value::Null);
                        rejected(detail)
                    } else {
                        rejected(&Value::Null)
                    },
                );
            }
            if row.get(0).and_then(Value::as_str) != Some("wrb.fr") {
                continue;
            }
            let Some(slot) = row_rpc.and_then(|id| rpcs.iter().position(|(rpc, _)| *rpc == id))
            else {
                continue;
            };
            if payloads[slot].is_some() {
                return Err(invalid());
            }
            if let Some(status) = row.get(5).filter(|v| !v.is_null()) {
                return Err(rejected(status));
            }
            payloads[slot] = Some(
                serde_json::from_str::<Value>(
                    row.get(2).and_then(Value::as_str).ok_or_else(invalid)?,
                )
                .map_err(|_| invalid())?,
            );
        }
    }
    let mut resolved = Vec::with_capacity(rpcs.len());
    for ((rpc, limit), payload) in rpcs.iter().zip(payloads) {
        let payload = payload.ok_or_else(invalid)?;
        let mut pending = vec![&payload];
        let mut visited = 0;
        while let Some(value) = pending.pop() {
            visited += 1;
            if visited + pending.len() > *limit {
                return Err(invalid());
            }
            match value {
                // Project media include per-task errors and free text. Reject RPC
                // errors above; interpret task state only at its schema position.
                Value::String(s)
                    if *rpc != videos::RPC
                        && (s.starts_with("PUBLIC_ERROR_") || s.starts_with("ERROR_")) =>
                {
                    return Err(invalid())
                }
                Value::Array(items) => pending.extend(items),
                Value::Object(items) => pending.extend(items.values()),
                _ => {}
            }
        }
        resolved.push(payload);
    }
    Ok(resolved)
}
