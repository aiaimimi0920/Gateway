//! Keep request intent separate from upstream evidence. Never log arbitrary labels.
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind};
use serde_json::Value;
use std::sync::Arc;

pub(crate) type Report = Arc<parking_lot::Mutex<Option<&'static str>>>;

pub(crate) fn actual(body: &Value) -> Option<&'static str> {
    match body.get("service_tier")?.as_str()? {
        "default" => Some("default"),
        "priority" => Some("priority"),
        "fast" => Some("fast"),
        "ultrafast" => Some("ultrafast"),
        "flex" => Some("flex"),
        _ => None,
    }
}

pub(crate) fn requested(req: &CanonicalRelayRequest) -> Option<&'static str> {
    if req.endpoint_kind != EndpointKind::Responses {
        return None;
    }
    if req.raw_body["service_tier"] == "auto" {
        Some("auto")
    } else {
        actual(&req.raw_body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn service_tier_evidence_rejects_unrecognized_labels() {
        for tier in ["auto", "private", "unknown"] {
            assert_eq!(actual(&json!({"service_tier":tier})), None);
        }
    }
}
