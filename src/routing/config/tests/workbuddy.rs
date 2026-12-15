use super::*;
use crate::protocol::workbuddy::{region, REGIONS};
#[test]
fn workbuddy_compiles_exact_regional_accounts_and_rejects_overrides() {
    for r in REGIONS {
        let secret = json!({"realm":r.id().strip_prefix("workbuddy-").unwrap(),"uid":"fixture","accessToken":"fixture-token"}).to_string();
        let provider = json!({"preset":r.id(),"id":"sample","base_url":r.base(),"explicit_credentials_only":true,
            "supported_models":["fixture"],"credentials":[{"id":"sample-one","api_key":secret,"supported_models":["fixture"]}]});
        let store =
            make_store_from_yaml(&json!({"providers":[provider],"model_routes":[]}).to_string());
        let candidates = store.resolve_candidates(Some("fixture"));
        assert_eq!(candidates.len(), 1);
        assert_eq!(region(&candidates[0].payload), Some(r));
        let mut empty = provider.clone();
        empty["credentials"] = json!([]);
        compile_provider(serde_json::from_value(empty).unwrap()).unwrap();
        for (field, value) in [
            ("base_url", json!("https://example.invalid/v2")),
            ("auth_mode", json!("bearer")),
            ("headers", json!({"x-user-id":"different"})),
            ("refresh_token", json!("unexpected")),
            ("api_key", json!("fake")),
            ("extra_body", json!({"stream":false})),
        ] {
            let mut wrong = provider.clone();
            wrong["credentials"][0][field] = value;
            assert!(
                compile_provider(serde_json::from_value(wrong).unwrap()).is_err(),
                "{field}"
            );
        }
        let mut wrong = provider.clone();
        wrong["base_url"] = json!("https://www.workbuddy.cn.invalid/v2");
        assert!(compile_provider(serde_json::from_value(wrong).unwrap()).is_err());
    }
}
