use serde_json::{json, Value};
fn stage<'a>(meta: &'a Value, name: &str) -> &'a Value {
    meta["stages"]
        .as_array()
        .and_then(|a| {
            a.iter().rev().find(|v| {
                v["stage"] == name
                    && (matches!(name, "entry" | "client") || v["attempt"] == meta["attempts"])
            })
        })
        .unwrap_or(&Value::Null)
}
fn headers<'a>(meta: &'a Value, names: &[&str]) -> Option<Vec<&'a Value>> {
    let wire = meta["events"]
        .as_array()?
        .iter()
        .rev()
        .find(|v| v["stage"] == "wire" && v["attempt"] == meta["attempts"])?;
    let list = wire["meta"]["headers"].as_array()?;
    let mut subset: Vec<_> = list
        .iter()
        .filter(|pair| pair[0].as_str().is_some_and(|k| names.contains(&k)))
        .collect();
    subset.sort_by_key(|v| v[0].as_str());
    Some(subset)
}
fn event<'a>(meta: &'a Value, name: &str) -> &'a Value {
    meta["events"]
        .as_array()
        .and_then(|a| a.iter().rev().find(|v| v["stage"] == name))
        .map(|v| &v["meta"])
        .unwrap_or(&Value::Null)
}
fn diff(a: &Value, b: &Value) -> Value {
    let (Some(left), Some(right)) = (a["segments"].as_array(), b["segments"].as_array()) else {
        return json!({"kind":"unknown"});
    };
    let same = left
        .iter()
        .zip(right)
        .take_while(|(x, y)| x["prefix"] == y["prefix"])
        .count();
    let kind = if a["sha256"] == b["sha256"] {
        "identical"
    } else if same == left.len() && same == right.len() {
        "serialization_only"
    } else if right.len() > left.len() && {
        let end = same + right.len() - left.len();
        right[same..end].iter().all(|item| {
            item["name"].as_str().is_some_and(|s| {
                ["input[", "messages[", "contents["]
                    .iter()
                    .any(|p| s.starts_with(p))
            })
        }) && left[same..]
            .iter()
            .zip(&right[end..])
            .all(|(a, b)| a["name"] == b["name"] && a["hash"] == b["hash"])
    } {
        "append"
    } else {
        "changed"
    };
    json!({"kind":kind,"sharedSegments":same,"firstBefore":left.get(same).map(|v|&v["name"]),"firstAfter":right.get(same).map(|v|&v["name"])})
}
pub(super) fn report(now: &Value, before: Option<&Value>) -> Value {
    let mut result = json!({"entryToPlan":diff(stage(now,"entry"),stage(now,"plan")),"planToWire":diff(stage(now,"plan"),stage(now,"wire")),"entryToWire":diff(stage(now,"entry"),stage(now,"wire"))});
    let mut reasons = Vec::new();
    let usage = &stage(now, "upstream")["usage"];
    let client = &stage(now, "client")["usage"];
    let zero = usage["read"] == "zero";
    result["baselineAvailable"] = json!(before.is_some());
    result["finalUpstreamRead"] = usage["read"].clone();
    result["finalClientRead"] = client["read"].clone();
    if usage.is_null() {
        reasons.push("final_response_unavailable");
    } else if usage["read"] == "missing"
        || usage["read"] == "invalid"
        || usage["readTokens"] != client["readTokens"]
    {
        reasons.push("usage_missing_or_different");
    }
    if zero && usage["creation"] == "positive" {
        reasons.push("cache_creation_observed");
    }
    if now["observedSends"].as_u64().unwrap_or(0) > 1 {
        reasons.push("multiple_sends");
    }
    if now["events"].as_array().is_some_and(|events| {
        events
            .iter()
            .any(|e| e["stage"] == "attempt_result" && e["meta"]["retry"] == true)
    }) {
        reasons.push("retry_observed");
    }
    if let Some(prev) = before {
        let mut first = None;
        for name in ["entry", "plan", "wire"] {
            let d = diff(stage(prev, name), stage(now, name));
            if first.is_none() && matches!(d["kind"].as_str(), Some("changed" | "append")) {
                first = Some(name);
            }
            result[name] = d;
        }
        result["firstChangedStage"] = json!(first);
        result["routeChanged"] = json!((!event(prev, "route").is_null()
            && !event(now, "route").is_null())
        .then(|| event(prev, "route") != event(now, "route")));
        result["sessionChanged"] = json!((!prev["session"].is_null() && !now["session"].is_null())
            .then(|| prev["session"] != now["session"]));
        for (name, keys) in [
            (
                "authenticationChanged",
                &["authorization", "cookie", "x-api-key", "x-goog-api-key"][..],
            ),
            (
                "cacheHeadersChanged",
                &[
                    "session-id",
                    "session_id",
                    "thread-id",
                    "thread_id",
                    "x-session-id",
                    "x-claude-code-session-id",
                    "cache-control",
                    "anthropic-beta",
                    "openai-beta",
                ][..],
            ),
        ] {
            result[name] = json!(headers(prev, keys)
                .zip(headers(now, keys))
                .map(|(a, b)| a != b));
        }
        if zero {
            if result["sessionChanged"] == true {
                reasons.push("session_changed");
            }
            if result["routeChanged"] == true {
                reasons.push("route_or_account_changed");
            }
            if result["cacheHeadersChanged"] == true {
                reasons.push("cache_headers_changed");
            }
            if result["entry"]["kind"] == "changed" {
                reasons.push("entry_prefix_changed");
            }
            if matches!(
                result["entry"]["kind"].as_str(),
                Some("identical" | "serialization_only")
            ) && matches!(first, Some("plan" | "wire"))
                || (result["entry"]["kind"] == "append"
                    && (result["plan"]["kind"] == "changed" || result["wire"]["kind"] == "changed"))
            {
                reasons.push("gateway_transformation_changed");
            }
        }
    }
    if zero {
        if let Some(reason) = usage["missReason"].as_str() {
            reasons.push(reason);
        }
        if now["path"]
            .as_str()
            .is_some_and(|s| s.ends_with("/compact"))
            || stage(now, "entry")["segments"].as_array().is_some_and(|v| {
                v.iter().any(|s| {
                    s["name"]
                        .as_str()
                        .is_some_and(|n| n.ends_with("]compaction"))
                })
            })
        {
            reasons.push("explicit_compaction");
        }
        reasons.push("upstream_reported_zero");
    }
    result["candidates"] = json!(reasons);
    result["cause"] = json!("unknown");
    result
}
