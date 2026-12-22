//! Offline decoding operates on copies; attachment bytes and frame order are authoritative.
use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub(super) fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
// A tiny array element may expand into a large Value. Bound analysis, not the attachment.
fn analysis_budget(bytes: &[u8]) -> bool {
    let (mut quoted, mut escaped, mut nodes) = (false, false, 0);
    for &b in bytes {
        if escaped {
            escaped = false;
            continue;
        }
        match b {
            b'\\' if quoted => escaped = true,
            b'"' => quoted = !quoted,
            b',' | b'[' | b'{' | b':' if !quoted => {
                nodes += 1;
                if nodes > 262144 {
                    return false;
                }
            }
            _ => (),
        }
    }
    true
}
pub(super) fn segments(body: &Value) -> Option<Value> {
    let object = body.as_object()?;
    let mut sections = vec![];
    let mut prefix = Sha256::new();
    let mut append = |name: String, v: &Value| -> Option<()> {
        if sections.len() >= 16384 {
            return None;
        }
        let mut sorted = v.clone();
        sorted.sort_all_objects();
        let bytes = serde_json::to_vec(&sorted).ok()?;
        prefix.update((name.len() as u64).to_be_bytes());
        prefix.update(&name);
        prefix.update((bytes.len() as u64).to_be_bytes());
        prefix.update(&bytes);
        sections.push(json!({"name":name,"length":bytes.len(),"hash":digest(&bytes),"prefix":hex::encode(prefix.clone().finalize())}));
        Some(())
    };
    let ordered = [
        "system",
        "instructions",
        "systemInstruction",
        "system_instruction",
        "tools",
        "functions",
        "messages",
        "input",
        "contents",
        "prompt",
        "previous_response_id",
        "prompt_cache_key",
        "cachedContent",
        "session_id",
        "conversation",
        "context_management",
    ];
    for name in ordered {
        let Some(value) = object.get(name) else {
            continue;
        };
        match value.as_array() {
            Some(list) if !list.is_empty() => {
                for (i, item) in list.iter().enumerate() {
                    let mut kind = item
                        .get("type")
                        .or_else(|| item.get("role"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !matches!(
                        kind,
                        "system"
                            | "developer"
                            | "tool"
                            | "function_call_output"
                            | "function_call"
                            | "compaction"
                            | "assistant"
                            | "user"
                            | "model"
                    ) {
                        kind = "";
                    }
                    if ["/content/0/type", "/parts/0/functionResponse"]
                        .iter()
                        .any(|k| {
                            item.pointer(k)
                                .is_some_and(|v| v == "tool_result" || v.is_object())
                        })
                    {
                        kind = "tool_result";
                    }
                    if name == "tools" || name == "functions" {
                        for field in [
                            "/input_schema",
                            "/parameters",
                            "/function/parameters",
                            "/functionDeclarations",
                            "/function_declarations",
                        ] {
                            if let Some(schema) = item.pointer(field) {
                                append(format!("{name}[{i}].schema{field}"), schema)?;
                            }
                        }
                    }
                    append(format!("{name}[{i}]{kind}"), item)?;
                }
            }
            _ => append(name.to_owned(), value)?,
        }
    }
    let mut fields: Vec<_> = object
        .keys()
        .filter(|key| !ordered.contains(&key.as_str()))
        .collect();
    fields.sort();
    for key in fields {
        append(format!("parameter.{key}"), &object[key])?;
    }
    Some(Value::Array(sections))
}
fn usage(v: &Value, out: &mut Value) {
    for p in [
        "/usage",
        "/response/usage",
        "/message/usage",
        "/usageMetadata",
        "/response/usageMetadata",
        "/usage_metadata",
    ] {
        let Some(u) = v.pointer(p) else { continue };
        if let Some(reason) = u.get("cache_miss_reason").and_then(Value::as_str) {
            match reason {
                "input_too_short" => out["missReason"] = json!("provider_reports_short_input"),
                "cold_start" => out["missReason"] = json!("provider_reports_cold_start"),
                _ => (),
            }
        }
        if out["fields"].is_null() {
            out["fields"] = json!([]);
        }
        out["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"path":p,"value":u}));
        for (name, keys) in [
            (
                "read",
                &[
                    "/input_tokens_details/cached_tokens",
                    "/prompt_tokens_details/cached_tokens",
                    "/cache_read_input_tokens",
                    "/cacheReadInputTokens",
                    "/cached_tokens",
                    "/cachedContentTokenCount",
                    "/cached_content_token_count",
                ][..],
            ),
            (
                "creation",
                &["/cache_creation_input_tokens", "/cacheCreationInputTokens"][..],
            ),
        ] {
            if let Some(value) = keys.iter().find_map(|key| u.pointer(key)) {
                out[name] = match value.as_u64() {
                    Some(0) => json!("zero"),
                    Some(_) => json!("positive"),
                    None => json!("invalid"),
                };
                out[format!("{name}Tokens")] = value.clone();
            }
        }
    }
    if let Some(kind) = v["type"].as_str().filter(|s| {
        matches!(
            *s,
            "error"
                | "response.completed"
                | "response.failed"
                | "response.incomplete"
                | "message_stop"
        )
    }) {
        out["terminal"] = json!(kind);
    }
}
fn observe(bytes: &[u8], out: &mut Value) -> bool {
    if let Ok(value) = serde_json::from_slice::<Value>(bytes) {
        usage(&value, out);
        return true;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut parts = Vec::new();
    let mut seen = false;
    let mut ok = true;
    for line in text.lines().chain([""]) {
        if let Some(data) = line.strip_prefix("data:") {
            parts.push(data.strip_prefix(' ').unwrap_or(data));
        }
        if line.is_empty() && !parts.is_empty() {
            let data = parts.join("\n");
            parts.clear();
            seen = true;
            if data.trim() == "[DONE]" {
                out["terminal"] = json!("[DONE]");
            } else if let Ok(v) = serde_json::from_str::<Value>(&data) {
                usage(&v, out);
            } else {
                ok = false;
            }
        }
    }
    seen && ok
}

pub(super) fn build(record: &capture::Record) -> anyhow::Result<(Value, Vec<u8>)> {
    let mut meta = record.meta.clone();
    let mut issues = record.issues.clone();
    let mut raw = Vec::new();
    let mut parts = vec![];
    let mut events = vec![];
    let mut attempt = 0;
    let mut awaiting_wire = false;
    let mut sends = 0;
    let mut ranges: BTreeMap<(&str, usize), Vec<_>> = BTreeMap::new();
    let mut sizes = vec![];
    for e in &record.events {
        // Quota-gated senders can build a plan before admission. An admitted
        // attempt may also fail before a wire body (e.g. a rejected WS upgrade).
        if e.stage == "send_start" {
            attempt += 1;
            awaiting_wire = true;
        } else if e.stage == "wire" {
            sends += 1;
            if !awaiting_wire {
                attempt += 1;
            }
            awaiting_wire = false;
        } else if e.stage == "attempt_result" && e.meta["success"] == false {
            // A successful handoff may still be lazy: native Responses WS only
            // writes response.create on the first poll of the returned stream.
            awaiting_wire = false;
        }
        let index = match e.stage {
            "entry" | "client" => 0,
            "plan" if awaiting_wire => attempt,
            "plan" | "route" => attempt + 1,
            _ => attempt,
        };
        let mut event = json!({"stage":e.stage,"at":e.at,"attempt":index,"meta":e.meta});
        if matches!(e.stage, "entry" | "plan" | "wire" | "client" | "upstream") {
            let range = raw.len()..raw.len() + e.bytes.len();
            raw.extend_from_slice(&e.bytes);
            ranges
                .entry((e.stage, index))
                .or_default()
                .push(range.clone());
            event["attachment"] = json!(parts.len());
            parts.push(json!({"stage":e.stage,"attempt":index,"at":e.at,"offset":range.start,"bytes":range.len(),"sha256":digest(&e.bytes),"state":"retained"}));
        }
        events.push(event);
    }
    let mut evidence = json!({});
    let ws = meta["method"] == "WS";
    for ((stage, index), frames) in &ranges {
        let mut bytes = Vec::new();
        for range in frames {
            bytes.extend_from_slice(&raw[range.clone()]);
        }
        let mut item =
            json!({"stage":stage,"attempt":index,"bytes":bytes.len(),"sha256":digest(&bytes)});
        if !analysis_budget(&bytes) {
            issues.push("analysis_limit_raw_preserved");
        } else if matches!(*stage, "entry" | "plan" | "wire") {
            if let Some(segments) = serde_json::from_slice::<Value>(&bytes)
                .ok()
                .and_then(|v| segments(&v))
            {
                item["segments"] = segments;
            } else {
                issues.push("prefix_unavailable");
            }
        } else {
            let mut result = json!({"read":"missing","creation":"missing"});
            let framed = (ws && *stage == "client")
                || (*stage == "upstream"
                    && events.iter().any(|v| {
                        v["stage"] == "wire"
                            && v["attempt"] == *index
                            && v["meta"]["method"] == "WS"
                    }));
            let ok = if framed {
                let mut ok = true;
                for range in frames {
                    ok &= observe(&raw[range.clone()], &mut result);
                }
                ok
            } else {
                observe(&bytes, &mut result)
            };
            if !ok {
                issues.push("response_decode_incomplete");
            }
            if framed && result.get("terminal").is_none() {
                issues.push("websocket_missing_terminal");
            }
            if !framed
                && bytes
                    .split(|b| *b == b'\n')
                    .any(|line| line.starts_with(b"data:"))
                && result.get("terminal").is_none()
                && meta["protocol"] != "gemini"
            {
                issues.push("sse_missing_terminal");
            }
            item["usage"] = result;
        }
        evidence[*stage] = json!(true);
        sizes.push(item);
    }
    for stage in ["entry", "plan", "wire", "upstream", "client"] {
        if evidence[stage].is_null() {
            issues.push(match stage {
                "entry" => "missing_entry",
                "plan" => "missing_plan",
                "wire" => "missing_wire",
                "upstream" => "missing_upstream",
                _ => "missing_client",
            });
        }
    }
    for id in 1..=attempt {
        if !ranges.contains_key(&("wire", id)) {
            issues.push("attempt_without_wire");
        }
        if !ranges.contains_key(&("plan", id)) {
            issues.push("attempt_without_plan");
        }
        if !ranges.contains_key(&("upstream", id)) {
            issues.push("attempt_without_response");
        }
    }
    if !events.iter().any(|e| e["stage"] == "route") {
        issues.push("route_unavailable");
    }
    issues.sort_unstable();
    issues.dedup();
    meta["state"] = json!(if issues.is_empty() {
        "retained"
    } else {
        "partial"
    });
    meta["issues"] = json!(issues);
    meta["attempts"] = json!(attempt);
    meta["observedSends"] = json!(sends);
    meta["auditId"] = json!(record.id);
    meta["normalization"]=json!("v1: named sections then sorted parameters; recursive sorted JSON object keys, ordered arrays, UTF-8 compact serde_json, SHA256(length64be || name || length64be || value) cumulative; application frames, not token boundaries");
    meta["attachments"] = Value::Array(parts);
    meta["events"] = Value::Array(events);
    meta["stages"] = Value::Array(sizes);
    Ok((meta, raw))
}
