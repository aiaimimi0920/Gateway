//! Search-family wire transformations. This layer has no runtime, account, or HTTP client owner.
use gateway_core::error::GatewayError;
use serde_json::Value;

pub fn pack_api(body: &Value) -> Value {
    let mut body = body.clone();
    if let Value::Object(map) = &mut body {
        map.remove("model");
        map.remove("stream");
    }
    body
}

pub fn pack_search(body: &Value, query_field: &str) -> Value {
    let mut body = pack_api(body);
    if let Some(map) = body.as_object_mut() {
        let alias = match query_field {
            "q" => "query",
            "query" => "q",
            _ => return body,
        };
        if !map.contains_key(query_field) {
            if let Some(value) = map.remove(alias) {
                map.insert(query_field.into(), value);
            }
        }
    }
    body
}

pub fn pack_fetch(body: &Value, urls_field: &str) -> Value {
    let mut body = pack_api(body);
    if let Some(map) = body.as_object_mut() {
        match urls_field {
            "urls" if !map.contains_key("urls") => {
                if let Some(Value::String(url)) = map.remove("url") {
                    map.insert("urls".into(), Value::Array(vec![Value::String(url)]));
                }
            }
            "url" if !map.contains_key("url") => {
                if let Some(Value::Array(urls)) = map.remove("urls") {
                    if let Some(first) = urls
                        .into_iter()
                        .find(|value| value.as_str().is_some_and(|text| !text.trim().is_empty()))
                    {
                        map.insert("url".into(), first);
                    }
                }
            }
            _ => {}
        }
    }
    body
}

pub fn extract_query(body: &Value) -> Vec<(String, String)> {
    let Some(map) = body.as_object() else {
        return Vec::new();
    };
    map.iter()
        .filter_map(|(key, value)| match value {
            Value::String(s) => Some((key.clone(), s.clone())),
            Value::Bool(b) => Some((key.clone(), b.to_string())),
            Value::Number(n) => Some((key.clone(), n.to_string())),
            _ => None,
        })
        .collect()
}

pub fn research_id(body: &Value) -> Option<&str> {
    body.get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// Reader accepts one target. The target is request data, never the upstream origin.
pub fn pack_jina_reader(body: &Value) -> Result<Value, GatewayError> {
    if body
        .get("urls")
        .is_some_and(|urls| !urls.as_array().is_some_and(|urls| urls.len() == 1))
        || (body.get("url").is_some() && body.get("urls").is_some())
    {
        return Err(GatewayError::bad_request(
            "Jina Reader requires exactly one url or a single-item urls array.",
        ));
    }
    let packed = pack_fetch(body, "url");
    let url = packed
        .get("url")
        .and_then(Value::as_str)
        .and_then(|value| url::Url::parse(value).ok());
    if !url.is_some_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    }) {
        return Err(GatewayError::bad_request(
            "Jina Reader requires an HTTP(S) URL without embedded credentials.",
        ));
    }
    Ok(packed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn search_keeps_explicit_provider_field_and_removes_gateway_controls() {
        let body = json!({"model":"route","stream":false,"q":"alias","query":"explicit","num":1});
        assert_eq!(
            pack_search(&body, "query"),
            json!({"q":"alias","query":"explicit","num":1})
        );
        assert_eq!(
            pack_search(&json!({"query":"alias","num":1}), "q"),
            json!({"q":"alias","num":1})
        );
    }

    #[test]
    fn reader_preserves_one_valid_target_and_rejects_ambiguous_or_unsafe_inputs() {
        assert_eq!(
            pack_jina_reader(&json!({"urls":["https://example.com/"],"stream":false})).unwrap(),
            json!({"url":"https://example.com/"})
        );
        for body in [
            json!({"urls":[]}),
            json!({"urls":["https://example.com/","https://example.org/"]}),
            json!({"url":"https://example.com/","urls":["https://example.org/"]}),
            json!({"url":"https://user:password@example.com/"}),
            json!({"url":"file:///local"}),
        ] {
            assert!(pack_jina_reader(&body).is_err());
        }
    }

    #[test]
    fn research_query_uses_only_scalars_and_id_is_trimmed() {
        let body = json!({"count":2,"flag":true,"id":" r1 ","ignore":{"a":1},"null":null});
        let query = extract_query(&body);
        assert_eq!(query.len(), 3);
        assert!(query.contains(&("count".into(), "2".into())));
        assert!(query.contains(&("flag".into(), "true".into())));
        assert_eq!(research_id(&body), Some("r1"));
    }
}
