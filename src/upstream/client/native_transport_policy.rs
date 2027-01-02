//! Explicit operator opt-in, intersected with the final authenticated target.
//! A provider name, model, base URL substring or client header grants nothing.
use crate::protocol::call_flow::ResponsesTarget;
use reqwest::Request;

pub(super) const DELTA: &str = "GATEWAY_RESPONSES_WS_DELTA_TARGETS";
pub(super) const ZSTD: &str = "GATEWAY_RESPONSES_ZSTD_TARGETS";

pub(super) fn allowed(request: &Request, setting: &str, provider: Option<ResponsesTarget>) -> bool {
    let targets = match std::env::var(setting) {
        Ok(value) => value,
        Err(std::env::VarError::NotPresent) => String::new(),
        Err(_) => return false,
    };
    permits(request, &targets, provider)
}

fn permits(request: &Request, targets: &str, provider: Option<ResponsesTarget>) -> bool {
    let url = request.url();
    let headers = request.headers();
    if !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || headers.contains_key("host")
        || headers.contains_key("api-key")
        || headers.contains_key("x-api-key")
        || headers.get_all("authorization").iter().count() != 1
        || !headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .is_some_and(|v| !v.trim().is_empty())
    {
        return false;
    }
    let target = match (url.scheme(), url.host_str(), url.port(), url.path()) {
        ("https", Some("api.openai.com"), None, "/v1/responses") => {
            ("openai", ResponsesTarget::Openai)
        }
        ("https", Some("chatgpt.com"), None, "/backend-api/codex/responses")
            if headers
                .get("chatgpt-account-id")
                .is_some_and(|v| !v.as_bytes().is_empty()) =>
        {
            ("codex", ResponsesTarget::Codex)
        }
        // The integration harness never contacts an official or paid upstream.
        #[cfg(debug_assertions)]
        ("http" | "https", Some("127.0.0.1"), Some(_), "/v1/responses") => {
            ("loopback", ResponsesTarget::Loopback)
        }
        _ => return false,
    };
    // Either scope may opt in. When both are set, require agreement. An
    // explicit process-wide "off" remains an emergency stop for all routes.
    if targets.trim().is_empty() {
        return provider == Some(target.1);
    }
    let mut matched = false;
    for entry in targets.split(',').map(str::trim) {
        if !matches!(entry, "openai" | "codex") && !(cfg!(debug_assertions) && entry == "loopback")
        {
            return false;
        }
        matched |= entry == target.0;
    }
    matched && provider.is_none_or(|p| p == target.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_transport_opt_in_requires_exact_target_and_real_auth_headers() {
        let client = reqwest::Client::new();
        let request = |url: &str| client.post(url).bearer_auth("test").build().unwrap();
        let openai = request("https://api.openai.com/v1/responses");
        assert!(permits(&openai, "codex, openai", None));
        assert!(!permits(&openai, "", None));
        assert!(!permits(&openai, "all,codex", None));
        assert!(permits(&openai, "", Some(ResponsesTarget::Openai)));
        assert!(!permits(&openai, "off", Some(ResponsesTarget::Openai)));
        assert!(!permits(
            &openai,
            "off,openai",
            Some(ResponsesTarget::Openai)
        ));
        assert!(!permits(&openai, "openai", Some(ResponsesTarget::Off)));
        assert!(!permits(&openai, "openai", Some(ResponsesTarget::Codex)));
        let mut codex = request("https://chatgpt.com/backend-api/codex/responses");
        assert!(!permits(&codex, "codex", None));
        codex
            .headers_mut()
            .insert("chatgpt-account-id", "selected".parse().unwrap());
        assert!(permits(&codex, "codex", None));
        assert!(permits(&codex, "", Some(ResponsesTarget::Codex)));
        assert!(!permits(&codex, "openai", None));
        assert!(!permits(&codex, "openai", Some(ResponsesTarget::Codex)));
        for url in [
            "https://api.openai.com.example.net/v1/responses",
            "http://api.openai.com/v1/responses",
            "https://api.openai.com:444/v1/responses",
            "https://unused@api.openai.com/v1/responses",
            "https://api.openai.com/v1/responses/compact",
            "https://proxy.invalid/chatgpt.com/backend-api/codex/responses",
            "https://other.invalid/v1/responses?host=api.openai.com",
        ] {
            assert!(!permits(&request(url), "openai,codex", None));
            assert!(!permits(&request(url), "", Some(ResponsesTarget::Openai)));
        }
    }
}
