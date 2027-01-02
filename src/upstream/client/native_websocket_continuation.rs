//! Connection-local Responses history proof. No transcripts, synthesized IDs,
//! global lookup, retry, or recovery after an ambiguous write.
use crate::error::GatewayError;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub(super) struct Completed {
    id: String,
    prefix: Option<Prefix>,
}

pub(super) struct Pending {
    pub(super) incremental: bool,
    pub(super) automatic: bool,
    prefix: Option<Prefix>,
    created_id: Option<String>,
}

#[derive(Clone)]
struct Prefix {
    settings: [u8; 32],
    chain: [u8; 32],
    count: usize,
}

impl Prefix {
    // Chaining fixed-width digests makes item boundaries unambiguous. Only
    // the complete serialized JSON item counts, including opaque tool data.
    fn extend(&mut self, items: &[Value]) -> Option<()> {
        for item in items {
            let mut digest = Sha256::new();
            digest.update(self.chain);
            serde_json::to_writer(&mut digest, item).ok()?;
            self.chain = digest.finalize().into();
            self.count = self.count.checked_add(1)?;
        }
        Some(())
    }

    fn new(body: &Value) -> Option<Self> {
        let mut settings = Sha256::new();
        for (k, v) in body.as_object()? {
            if !matches!(k.as_str(), "input" | "previous_response_id") {
                serde_json::to_writer(&mut settings, &(k, v)).ok()?;
            }
        }
        Some(Self {
            settings: settings.finalize().into(),
            chain: [0; 32],
            count: 0,
        })
    }
}

pub(super) fn missing() -> GatewayError {
    GatewayError::bad_request(
        "Previous response unavailable on this connection. Send full input with previous_response_id set to null.",
    ).with_code("previous_response_not_found")
}

fn compact(items: &[Value]) -> bool {
    items.iter().any(|item| {
        matches!(
            item["type"].as_str(),
            Some("compaction" | "compaction_trigger")
        )
    })
}

pub(super) fn validate(body: &Value, previous: Option<&Completed>) -> Result<(), GatewayError> {
    let parent = &body["previous_response_id"];
    if parent.is_null() {
        return Ok(());
    }
    if !previous.is_some_and(|p| parent.as_str() == Some(p.id.as_str()))
        || !body["conversation"].is_null()
        || body["input"].as_array().is_some_and(|items| compact(items))
    {
        return Err(missing());
    }
    Ok(())
}

pub(super) fn prepare(body: &mut Value, previous: Option<&Completed>, enabled: bool) -> Pending {
    let explicit = body["previous_response_id"].is_string();
    let prefix = enabled.then(|| plan(body, previous)).flatten();
    let incremental = body["previous_response_id"].is_string();
    Pending {
        incremental,
        automatic: incremental && !explicit,
        prefix,
        created_id: None,
    }
}

// JSON numbers beyond the native integer ranges can round through f64. Such
// a comparison cannot prove an unchanged tool schema or prefix. Keep the full
// wire in that case, even if a parsed pair of documents looks identical.
fn lossy_number(value: &Value) -> bool {
    match value {
        Value::Array(values) => values.iter().any(lossy_number),
        Value::Object(map) => map.values().any(lossy_number),
        Value::Number(n) => n.is_f64(),
        _ => false,
    }
}

fn plan(body: &mut Value, previous: Option<&Completed>) -> Option<Prefix> {
    let input = body["input"].as_array()?;
    if body["store"] != false
        || body["generate"] == false
        || !body["conversation"].is_null()
        || !body["context_management"].is_null()
        || body["truncation"] == "auto"
        || compact(input)
        || lossy_number(body)
    {
        return None;
    }
    let mut next = Prefix::new(body)?;
    let prior = previous
        .and_then(|p| p.prefix.as_ref())
        .filter(|p| p.settings == next.settings);
    if body["previous_response_id"].is_string() {
        // Explicit deltas are already minimal. Never expand, deduplicate or
        // normalize them, even if the caller repeats an earlier input.
        next = prior?.clone();
        next.extend(input)?;
        return Some(next);
    }
    let compare =
        prior.filter(|p| body.get("previous_response_id").is_none() && input.len() > p.count);
    if let (Some(prior), Some(previous)) = (compare, previous) {
        next.extend(&input[..prior.count])?;
        let matches = next.chain == prior.chain;
        next.extend(&input[prior.count..])?;
        if matches {
            body["input"].as_array_mut()?.drain(..prior.count);
            body["previous_response_id"] = Value::String(previous.id.clone());
        }
    } else {
        // Explicit null, history replacement and repeated identical requests
        // are full requests. They can establish a fresh baseline on success.
        next.extend(input)?;
    }
    Some(next)
}

impl Pending {
    pub(super) fn created(&mut self, response: &Value) -> bool {
        let Some(id) = response.get("id") else {
            return true;
        };
        let Some(id) = valid_id(id) else {
            return false;
        };
        if let Some(first) = &self.created_id {
            return first == id;
        }
        self.created_id = Some(id.into());
        true
    }

    pub(super) fn complete(&mut self, response: &Value) -> Option<Completed> {
        if response["status"] != "completed"
            || !response["error"].is_null()
            || !response["incomplete_details"].is_null()
        {
            return None;
        }
        let id = valid_id(&response["id"])?;
        if self.created_id.as_ref().is_some_and(|first| first != id) {
            return None;
        }
        let prefix = self.prefix.take().and_then(|mut p| {
            let output = response["output"].as_array()?;
            if output.is_empty() || compact(output) || output.iter().any(lossy_number) {
                return None;
            }
            p.extend(output)?;
            Some(p)
        });
        Some(Completed {
            id: id.into(),
            prefix,
        })
    }
}

fn valid_id(id: &Value) -> Option<&str> {
    id.as_str()
        .filter(|id| !id.is_empty() && id.len() <= 256 && id.bytes().all(|b| b.is_ascii_graphic()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn first() -> (Value, Completed) {
        let mut request = json!({"store":false, "instructions":"one", "input":[{"role":"user","content":"read"}]});
        let call =
            json!({"type":"function_call","id":"fc_test","arguments":"{}","call_id":"call_1"});
        let completed = prepare(&mut request, None, true)
            .complete(&json!({"status":"completed","id":"resp_first","output":[call]}))
            .unwrap();
        let input = request["input"].as_array_mut().unwrap();
        input.push(call);
        input.push(json!({"type":"function_call_output","call_id":"call_1","output":"100\n"}));
        (request, completed)
    }

    #[test]
    fn websocket_delta_proves_exact_output_and_keeps_tool_results_across_turns() {
        let (original, p) = first();
        let mut request = original.clone();
        let mut pending = prepare(&mut request, Some(&p), true);
        assert!(pending.incremental);
        assert_eq!(request["previous_response_id"], "resp_first");
        assert_eq!(request["input"], json!([original["input"][2]]));
        assert!(validate(&request, None).is_err());
        assert!(validate(&request, Some(&p)).is_ok());
        let output = json!({"type":"message","role":"assistant","content":[]});
        let next = pending
            .complete(&json!({"id":"resp_next","status":"completed","output":[output]}))
            .unwrap();
        assert!(validate(&request, Some(&next)).is_err());
        let mut third = original;
        third["input"]
            .as_array_mut()
            .unwrap()
            .extend([output, json!({"role":"user","content":"read"})]);
        assert!(prepare(&mut third, Some(&next), true).incremental);
        assert_eq!(third["input"].as_array().unwrap().len(), 1);
        assert_eq!(third["previous_response_id"], "resp_next");
    }

    #[test]
    fn websocket_delta_never_guesses_or_changes_a_full_reset() {
        let (request, p) = first();
        let mut disabled = request.clone();
        assert!(!prepare(&mut disabled, Some(&p), false).incremental);
        assert_eq!(disabled, request);
        for case in 0..11 {
            let mut body = request.clone();
            match case {
                0 => body["instructions"] = json!("two"),
                1 => body["input"][1]["arguments"] = json!("{ }"),
                2 => body["input"][0]["content"] = json!("revised"),
                3 => body["previous_response_id"] = Value::Null,
                4 => body["input"].as_array_mut().unwrap().truncate(2),
                5 => body["input"].as_array_mut().unwrap().truncate(1),
                6 => body["input"][2]["type"] = json!("compaction"),
                7 => body["store"] = json!(true),
                8 => body["conversation"] = json!("another"),
                9 => body["input"][2]["custom_number"] = json!(1.1),
                _ => body["truncation"] = json!("auto"),
            }
            let original = body.clone();
            assert!(!prepare(&mut body, Some(&p), true).incremental);
            assert_eq!(body, original);
        }
        for response in [
            json!({"status":"failed","id":"resp_failed"}),
            json!({"status":"completed","output":[]}),
            json!({"status":"completed","id":""}),
            json!({"status":"completed","id":"resp_first","error":{"code":"invalid"}}),
        ] {
            assert!(prepare(&mut request.clone(), None, true)
                .complete(&response)
                .is_none());
        }
        let mut turn = prepare(&mut request.clone(), None, true);
        assert!(turn.created(&json!({"id":"resp_a"})));
        assert!(!turn.created(&json!({"id":"resp_b"})));
        assert!(turn
            .complete(&json!({"status":"completed","id":"resp_b"}))
            .is_none());
    }
}
