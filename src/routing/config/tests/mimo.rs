use super::*;
use crate::protocol::mimo::{METERED, METERED_BASE, PLAN, PLAN_BASE};

fn provider(id: &str, base: &str, enabled: bool) -> serde_json::Value {
    json!({"id":id,"preset":id,"base_url":base,"explicit_credentials_only":true,
        "supported_models":["fixture-model"],"credentials":[{"id":"one","api_key":if id==PLAN {"tp-fixture"} else {"sk-fixture"},
        "enabled":enabled,"supported_models":["fixture-model"]}]})
}

#[test]
fn mimo_shared_model_does_not_fall_back_to_metered_when_plan_exhausted() {
    for (plan_enabled, rule, expected) in [
        (true, vec![METERED], vec![METERED]),
        (true, vec![METERED, PLAN], vec![PLAN]),
        (false, vec![METERED, PLAN], vec![]),
        (false, vec![], vec![]),
    ] {
        let rules = if rule.is_empty() {
            vec![]
        } else {
            vec![json!({"pattern":"fixture-model","provider_ids":rule})]
        };
        let doc = json!({"providers":[provider(METERED,METERED_BASE,true),provider(PLAN,PLAN_BASE,plan_enabled)],"model_routes":rules});
        let store = make_store_from_yaml(&doc.to_string());
        let candidates = store.resolve_candidates(Some("fixture-model"));
        assert_eq!(
            candidates
                .iter()
                .map(|c| c.provider_account_id.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        for c in candidates {
            assert_eq!(
                c.payload.api_key,
                if c.provider_account_id == PLAN {
                    "tp-fixture"
                } else {
                    "sk-fixture"
                }
            );
        }
    }
}

#[test]
fn mimo_parent_and_account_cannot_switch_billing_host() {
    for (id, base, other) in [
        (PLAN, PLAN_BASE, METERED_BASE),
        (METERED, METERED_BASE, PLAN_BASE),
    ] {
        let wrong = provider(id, other, true);
        assert!(compile_provider(serde_json::from_value(wrong).unwrap()).is_err());
        let mut p = provider(id, base, true);
        p["credentials"][0]["base_url"] = json!(other);
        assert!(compile_provider(serde_json::from_value(p).unwrap()).is_err());
        let mut wrong_key = provider(id, base, true);
        wrong_key["credentials"][0]["api_key"] = json!(if id == PLAN {
            "sk-fixture"
        } else {
            "ttp-fixture"
        });
        assert!(compile_provider(serde_json::from_value(wrong_key).unwrap()).is_err());
        let native = provider(id, &base.replace("/v1", "/anthropic"), true);
        let compiled = compile_provider(serde_json::from_value(native).unwrap()).unwrap();
        assert_eq!(
            compiled.credential_pool[0].payload.adapter,
            "anthropic_compatible"
        );
    }
}
