//! Dots continuation narrows authorized candidates, never widens account eligibility.
use super::*;
use crate::upstream::dots::ContinuationPin;
use serde_json::json;

fn store() -> RouteConfigStore {
    let credentials: Vec<_> = (0..8)
        .map(|i| {
            json!({
                "id":format!("dots-{i}"),"api_key":"synthetic","supported_models":["actual-model"]
            })
        })
        .collect();
    RouteConfigStore::from_document(
        serde_json::from_value(json!({
        "providers":[{"id":"dots-account","preset":"dots","base_url":crate::protocol::dots::BASE_URL,
            "explicit_credentials_only":true,"supported_models":["actual-model"],
                "credentials":credentials}],
            "aliases":{"public-model":"actual-model"}
        }))
        .unwrap(),
    )
    .unwrap()
}

fn context() -> PipelineContext {
    PipelineContext::new(
        crate::protocol::responses::normalize_responses(json!({
            "model":"public-model","input":"continue"
        }))
        .unwrap(),
        Some("synthetic-caller".into()),
    )
}

fn pin() -> ContinuationPin {
    ContinuationPin {
        provider_account_id: "dots-account".into(),
        credential_id: Some("dots-7".into()),
        model: "actual-model".into(),
    }
}

fn candidate() -> RouteCandidate {
    let mut candidate = store().resolve_candidates(Some("public-model")).remove(0);
    candidate.payload.credential_id = Some("dots-7".into());
    candidate.provider_credential_id = Some("dots-7".into());
    candidate.upstream_model = Some("actual-model".into());
    candidate
}

#[test]
fn dots_route_pin_rejects_account_credential_adapter_model_and_policy_drift() {
    let ctx = context();
    let good = candidate();
    let mut candidates = vec![good.clone()];
    super::super::dots::retain(&ctx, &mut candidates, &pin()).unwrap();
    for field in ["provider", "credential", "adapter", "model"] {
        let mut bad = good.clone();
        match field {
            "provider" => bad.provider_account_id = "other".into(),
            "credential" => bad.payload.credential_id = Some("dots-0".into()),
            "adapter" => bad.adapter = "openai_compatible".into(),
            _ => bad.upstream_model = Some("different-model".into()),
        }
        let error = super::super::dots::retain(&ctx, &mut vec![bad], &pin()).unwrap_err();
        assert_eq!(error.http_status, Some(409), "{field}");
        assert!(!error.retryable);
        assert!(matches!(
            error.fallback_hint,
            crate::error::FallbackHint::Abort { .. }
        ));
    }
    let mut denied = context();
    denied.route_policy_config = Some(
        serde_json::from_value(json!({
            "allowedProviderAccountIds":["other"]
        }))
        .unwrap(),
    );
    assert!(super::super::dots::retain(&denied, &mut vec![good], &pin()).is_err());
}

#[test]
fn dots_hosted_pin_preserves_billing_projection_alignment() {
    let mut ctx = context();
    let good = candidate();
    let mut wrong = good.clone();
    wrong.payload.credential_id = Some("dots-0".into());
    ctx.candidates = vec![wrong, good];
    ctx.projected_access_candidates = ["source-other", "source-pinned"]
        .iter()
        .map(|source| crate::db::ProjectedPlatformAccessRow {
            requesting_access_key_id: "caller".into(),
            source_access_key_id: (*source).into(),
            platform_access_id: format!("access-{source}"),
            provider_account_id: "dots-account".into(),
            model_code: "public-model".into(),
            endpoint_kind: "responses".into(),
            upstream_model: Some("actual-model".into()),
            platform_tier: "high".into(),
            operator_weight: 100,
            routing_priority: 10,
        })
        .collect();
    super::super::dots::retain_projected(&mut ctx, &pin()).unwrap();
    assert_eq!(ctx.candidates.len(), 1);
    assert_eq!(
        ctx.candidates[0].payload.credential_id.as_deref(),
        Some("dots-7")
    );
    assert_eq!(ctx.projected_access_candidates.len(), 1);
    assert_eq!(
        ctx.projected_access_candidates[0].source_access_key_id,
        "source-pinned"
    );
}

#[test]
fn dots_preferred_pin_survives_eight_account_round_robin_without_bypassing_membership() {
    let routes = store();
    let snapshot = routes.snapshot();
    let constraint = snapshot.account_group_constraint(None).unwrap();
    for _ in 0..16 {
        let result = snapshot.resolve_candidates_admitted_with_preferred(
            Some("public-model"),
            &constraint,
            &|_, _, _| true,
            false,
            Some(&("dots-account".into(), "dots-7".into())),
        );
        let mut candidates = result.candidates;
        super::super::dots::retain(&context(), &mut candidates, &pin()).unwrap();
        assert!(candidates
            .iter()
            .all(|c| c.payload.credential_id.as_deref() == Some("dots-7")));
    }
    let result = snapshot.resolve_candidates_admitted_with_preferred(
        Some("public-model"),
        &constraint,
        &|_, credential, _| credential != "dots-7",
        false,
        Some(&("dots-account".into(), "dots-7".into())),
    );
    assert!(
        super::super::dots::retain(&context(), &mut result.candidates.clone(), &pin()).is_err()
    );
}

#[cfg(feature = "line-dots-cloud-session-api")]
#[tokio::test]
async fn dots_missing_continuation_fails_route_before_candidate_database_or_balance_reservation() {
    let state = make_state_with_route_store(store());
    let mut ctx = context();
    ctx.canonical_req.previous_response_id = Some("resp_dots_missing".into());
    ctx.canonical_req.raw_body["previous_response_id"] = json!("resp_dots_missing");
    ctx.session = Some(crate::auth::session::AuthenticatedSession {
        project_id: "project".into(),
        tenant_id: "tenant".into(),
        api_key_id: None,
        user_id: None,
        credential_ref: None,
        scopes: vec![],
        user_credential_id: None,
        access_key_id: Some("hosted-key".into()),
        access_key_kind: Some("auto_route".into()),
    });
    let error = Box::pin(run(&mut ctx, &state)).await.unwrap_err();
    assert_eq!(error.code.as_deref(), Some("dots_continuation_missing"));
    assert_eq!(error.http_status, Some(409));
    assert!(ctx.candidates.is_empty());
    assert!(ctx.quota_credential_id.is_none());
    assert_eq!(ctx.quota_pre_deducted_tokens, 0);
}
