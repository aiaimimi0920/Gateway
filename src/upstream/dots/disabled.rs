//! Feature-disabled builds retain a fail-closed routing surface, not the ASB client.
use super::*;

#[derive(Default)]
pub(crate) struct Runtime {
    _private: (),
}

impl Runtime {
    pub(crate) fn continuation_pin(
        &self,
        request: &CanonicalRelayRequest,
        _caller_scope: &str,
    ) -> Result<Option<ContinuationPin>, GatewayError> {
        if request
            .previous_response_id
            .as_deref()
            .is_some_and(|id| id.starts_with("resp_dots_"))
            || request
                .messages
                .iter()
                .rev()
                .take_while(|message| message.role == crate::protocol::canonical::MessageRole::Tool)
                .filter_map(|m| m.tool_call_id.as_deref())
                .any(|id| id.starts_with("call_dots_"))
            || request.raw_body["input"].as_array().is_some_and(|items| {
                items
                    .iter()
                    .any(crate::protocol::dots::reasoning::claims_receipt)
            })
        {
            return Err(disabled());
        }
        Ok(None)
    }

    pub(crate) async fn execute_json(
        &self,
        _http: &rquest::Client,
        _timeout: Duration,
        _provider_account_id: &str,
        _payload: &ProviderAccountPayload,
        _request: &CanonicalRelayRequest,
        _model: &str,
    ) -> Result<serde_json::Value, GatewayError> {
        Err(disabled())
    }

    pub(crate) async fn execute(
        &self,
        _http: &rquest::Client,
        _timeout: Duration,
        _provider_account_id: &str,
        _payload: &ProviderAccountPayload,
        _request: &CanonicalRelayRequest,
        _model: &str,
    ) -> Result<CanonicalRelayResponse, GatewayError> {
        Err(disabled())
    }

    pub(crate) async fn execute_stream(
        &self,
        _http: &rquest::Client,
        _timeout: Duration,
        _provider_account_id: &str,
        _payload: &ProviderAccountPayload,
        _request: &CanonicalRelayRequest,
        _model: &str,
    ) -> Result<UpstreamStreamingResponse, GatewayError> {
        Err(disabled())
    }
}

pub(crate) async fn fetch_models(
    _http: &rquest::Client,
    _timeout: Duration,
    _payload: &ProviderAccountPayload,
) -> Result<Vec<String>, GatewayError> {
    Err(disabled())
}

fn disabled() -> GatewayError {
    invalid("dots_not_compiled", "当前构建未启用 Dots。")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dots_disabled_pin_rejects_only_explicit_dots_or_trailing_dots_outputs() {
        let runtime = Runtime::default();
        let normalize = |body| crate::protocol::responses::normalize_responses(body).unwrap();
        let ordinary = normalize(json!({"model":"fixture","input":[
            {"type":"function_call_output","call_id":"call_dots_old","output":"old"},
            {"role":"user","content":"new"}
        ]}));
        assert!(runtime.continuation_pin(&ordinary, "").unwrap().is_none());
        let pending = normalize(json!({"model":"fixture","input":[
            {"type":"function_call_output","call_id":"call_dots_pending","output":"new"}
        ]}));
        assert_eq!(
            runtime
                .continuation_pin(&pending, "")
                .unwrap_err()
                .code
                .as_deref(),
            Some("dots_not_compiled")
        );
        for (previous, disabled) in [("resp_dots_old", true), ("resp_another", false)] {
            let request = normalize(json!({
                "model":"fixture","input":"new","previous_response_id":previous
            }));
            assert_eq!(runtime.continuation_pin(&request, "").is_err(), disabled);
        }
        let receipt = normalize(json!({"model":"fixture","input":[
            {"type":"reasoning","id":"rs_resp_dots_old_0","summary":[{"type":"summary_text","text":"summary"}]},
            {"role":"user","content":"new"}
        ]}));
        assert_eq!(
            runtime
                .continuation_pin(&receipt, "")
                .unwrap_err()
                .code
                .as_deref(),
            Some("dots_not_compiled")
        );
        let mut malformed = receipt;
        malformed.raw_body["input"][0]["status"] = json!("incomplete");
        assert_eq!(
            runtime
                .continuation_pin(&malformed, "")
                .unwrap_err()
                .code
                .as_deref(),
            Some("dots_not_compiled")
        );
        for item in [
            json!({"type":"reasoning","id":"rs_another","summary":[]}),
            json!({"type":"message","id":"rs_resp_dots_not_a_receipt",
                "role":"user","content":"new"}),
        ] {
            let request = normalize(json!({"model":"fixture","input":[item]}));
            assert!(runtime.continuation_pin(&request, "").unwrap().is_none());
        }
    }
}
