use super::*;
use rquest::header::{HeaderMap, HeaderValue, COOKIE, SET_COOKIE};
use serde_json::{json, Value};

fn bundle() -> Value {
    json!({"schemaVersion":1,"provider":"flow-web","authUser":"0","cookies":[{
        "name":"__Secure-1PSID","value":"synthetic-secret","domain":".google.com","path":"/",
        "secure":true,"httpOnly":true,"sameSite":"Lax","expires":-1
    }]})
}

#[test]
fn flow_web_cookie_bundle_is_scoped_bounded_and_redacted() {
    let cookie_jar =
        session::FlowCookies::from_bundle(&serde_json::to_vec(&bundle()).unwrap()).unwrap();
    let mut headers = HeaderMap::new();
    cookie_jar
        .apply("https://flow.google.com/projects", &mut headers)
        .unwrap();
    assert_eq!(headers[COOKIE], "__Secure-1PSID=synthetic-secret");
    for target in [
        "https://evil.invalid",
        "https://gemini.google.com",
        "http://flow.google.com",
        "https://user@flow.google.com",
    ] {
        assert!(cookie_jar.apply(target, &mut headers).is_err());
    }
    for (field, value) in [
        ("domain", json!(".evil.invalid")),
        ("value", json!("private\r\nCookie: injected")),
        ("expires", json!(1)),
        ("secure", json!(false)),
        ("path", json!("/other")),
    ] {
        let mut material = bundle();
        material["cookies"][0][field] = value;
        let error = session::FlowCookies::from_bundle(&serde_json::to_vec(&material).unwrap())
            .err()
            .unwrap();
        assert!(!error.message.contains("synthetic-secret"));
        assert!(!error.message.contains("injected"));
    }
    for (field, value) in [
        ("provider", json!("gemini-web")),
        ("authUser", json!("1")),
        ("origins", json!([])),
    ] {
        let mut material = bundle();
        material[field] = value;
        assert!(
            session::FlowCookies::from_bundle(&serde_json::to_vec(&material).unwrap()).is_err()
        );
    }
    assert!(session::FlowCookies::from_bundle(&vec![b'x'; 32769]).is_err());
}

#[test]
fn flow_web_cookie_rotation_preserves_paths_and_deletions() {
    let mut cookies =
        session::FlowCookies::from_bundle(&serde_json::to_vec(&bundle()).unwrap()).unwrap();
    let mut update = HeaderMap::new();
    update.append(
        SET_COOKIE,
        HeaderValue::from_static(
            "__Secure-1PSID=rotated; Domain=google.com; Path=/; Secure; HttpOnly",
        ),
    );
    update.append(
        SET_COOKIE,
        HeaderValue::from_static("rpc=path-private; Path=/_/; Secure"),
    );
    cookies
        .receive("https://flow.google.com/projects", &update)
        .unwrap();
    let mut headers = HeaderMap::new();
    cookies
        .apply("https://flow.google.com/projects", &mut headers)
        .unwrap();
    assert_eq!(headers[COOKIE], "__Secure-1PSID=rotated");
    cookies
        .apply("https://flow.google.com/_/rpc", &mut headers)
        .unwrap();
    assert!(headers[COOKIE]
        .to_str()
        .unwrap()
        .starts_with("rpc=path-private;"));
    let stored = cookies.bundle_bytes().unwrap();
    let restored = session::FlowCookies::from_bundle(&stored).unwrap();
    restored
        .apply("https://flow.google.com/projects", &mut headers)
        .unwrap();
    assert_eq!(headers[COOKIE], "__Secure-1PSID=rotated");
    restored
        .apply("https://flow.google.com/_/rpc", &mut headers)
        .unwrap();
    assert!(headers[COOKIE]
        .to_str()
        .unwrap()
        .starts_with("rpc=path-private;"));
    update.clear();
    update.insert(
        SET_COOKIE,
        HeaderValue::from_static("__Secure-1PSID=; Domain=google.com; Path=/; Secure; Max-Age=0"),
    );
    cookies
        .receive("https://flow.google.com/projects", &update)
        .unwrap();
    cookies
        .apply("https://flow.google.com/projects", &mut headers)
        .unwrap();
    assert!(headers.get(COOKIE).is_none());
}

#[test]
fn flow_web_bootstrap_and_credits_match_only_the_current_rpc() {
    let boot = wire::bootstrap(
        r#"{"FdrFJe":"-123","SNlM0e":"private\u003d"} boq_labs-ai-sandbox-frontend_20261101.01_p0"#,
    )
    .unwrap();
    assert_eq!(boot.sid, "-123");
    assert_eq!(boot.at.as_deref(), Some("private="));
    let form: std::collections::HashMap<_, _> =
        url::form_urlencoded::parse(wire::form(FlowRead::Credits, boot.at.as_deref()).as_bytes())
            .into_owned()
            .collect();
    assert_eq!(form["at"], "private=");
    assert_eq!(
        serde_json::from_str::<Value>(&form["f.req"]).unwrap(),
        json!([[["nzlxg", "[]", null, "generic"]]])
    );
    let text = format!(
        ")]}}'\n123\n{}\n",
        json!([[
            "wrb.fr",
            "nzlxg",
            "[200,\"tier\"]",
            null,
            null,
            null,
            "generic"
        ]])
    );
    let read = |s: &str| wire::response(FlowRead::Credits, s).and_then(|v| snapshot::credits(&v));
    assert_eq!(read(&text).unwrap(), 200);
    for value in [
        json!([["wrb.fr", "wrong", "[200]"]]),
        json!([["er", "nzlxg", null, null, null, 401]]),
        json!([["wrb.fr", "nzlxg", null, null, null, 7]]),
        json!([["wrb.fr", "nzlxg", "[true,\"private\"]"]]),
        json!([["wrb.fr", "nzlxg", "[-1]"]]),
        json!([["wrb.fr", "nzlxg", "[null,123]"]]),
        json!([["wrb.fr", "nzlxg", "[\"unexpected\",123]"]]),
        json!([[
            "wrb.fr",
            "nzlxg",
            "[12]",
            null,
            null,
            "PUBLIC_ERROR_UNSAFE_GENERATION"
        ]]),
    ] {
        assert!(read(&value.to_string()).is_err());
    }
    assert!(wire::bootstrap("Sign in").is_err());
}

#[test]
fn flow_web_in_band_denials_are_not_parse_errors_or_automatic_login_failures() {
    let kind = "type.googleapis.com/google.internal.labs.aisandbox.proto.common.v1.PublicAitkError";
    for (status, expected) in [
        (
            json!([7, "PUBLIC_ERROR_UNUSUAL_ACTIVITY: private"]),
            "flow_web_unusual_activity",
        ),
        (
            json!([
                7,
                "private",
                [[
                    "type.googleapis.com/google.rpc.ErrorInfo",
                    ["PUBLIC_ERROR_UNUSUAL_ACTIVITY", "private"]
                ]]
            ]),
            "flow_web_unusual_activity",
        ),
        (
            json!([7, "private", [["type.googleapis.com/google.rpc.ErrorInfo",
            ["OTHER", "private", {"data":"PUBLIC_ERROR_UNUSUAL_ACTIVITY"}]]]]),
            "flow_web_access_denied",
        ),
        (json!([7, "NOT_UNUSUAL_ACTIVITY"]), "flow_web_access_denied"),
        (
            json!([3, null, [["PUBLIC_ERROR_UNUSUAL_ACTIVITY"]]]),
            "flow_web_unusual_activity",
        ),
        (
            json!([3, null, [["PUBLIC_ERROR_UNUSUAL_ACTIVITY", "private"]]]),
            "flow_web_rpc_rejected",
        ),
        (
            json!([3, null, [["private PUBLIC_ERROR_UNUSUAL_ACTIVITY"]]]),
            "flow_web_rpc_rejected",
        ),
        (
            json!([
                3,
                null,
                [[
                    "type.googleapis.com/google.rpc.ErrorInfo",
                    ["private PUBLIC_ERROR_UNUSUAL_ACTIVITY"]
                ]]
            ]),
            "flow_web_rpc_rejected",
        ),
        (
            json!([7, null, [["PUBLIC_ERROR_UNUSUAL_ACTIVITY"], [kind, [11]]]]),
            "flow_web_model_access_denied",
        ),
        (
            json!([7, "private", [[kind, "CDE="]]]),
            "flow_web_unusual_activity",
        ),
        (
            json!([7, "private", [[kind, [49]]]]),
            "flow_web_unusual_activity",
        ),
        (
            json!([7, "private", [[kind, [11]]]]),
            "flow_web_model_access_denied",
        ),
        (
            json!([8, "private", [[kind, [32]]]]),
            "flow_web_quota_exhausted",
        ),
        (json!([7, "private"]), "flow_web_access_denied"),
        (json!([4, "private"]), "flow_web_deadline_exceeded"),
        (json!([8, "private"]), "flow_web_resource_exhausted"),
        (json!([14, "private"]), "flow_web_upstream_unavailable"),
        (json!([429, "private"]), "flow_web_rate_limited"),
        (json!([16, "private"]), "flow_web_login_required"),
        (json!([3, "private"]), "flow_web_rpc_rejected"),
        (
            json!([7, "private", [[kind, "malformed"]]]),
            "flow_web_access_denied",
        ),
    ] {
        let text = json!([["wrb.fr", "nzlxg", null, null, null, status]]).to_string();
        let error = wire::response(FlowRead::Credits, &text).unwrap_err();
        assert_eq!(error.code.as_deref(), Some(expected));
        assert!(error
            .message
            .starts_with(&format!("Google Flow RPC {}：", status[0])));
        assert!(!error.message.contains("private"));
        assert!(!error.retryable);
        assert!(matches!(error.fallback_hint, FallbackHint::Abort { .. }));
    }
    let er_login = json!([["er", "nzlxg", 16]]).to_string();
    assert_eq!(
        wire::response(FlowRead::Credits, &er_login)
            .unwrap_err()
            .code
            .as_deref(),
        Some("flow_web_login_required")
    );
    for (rpc, other) in [("nzlxg", "HTrJv"), ("HTrJv", "nzlxg")] {
        let text = json!([
            ["wrb.fr", rpc, null, null, null, [7, "unusual_activity"]],
            ["wrb.fr", other, "[42,2]"]
        ])
        .to_string();
        let error = snapshot::decode(FlowRead::Models, &text).unwrap_err();
        assert_eq!(error.code.as_deref(), Some("flow_web_unusual_activity"));
        let er_batch = json!([["er", rpc, 16], ["wrb.fr", other, "[42,2]"]]).to_string();
        assert_eq!(
            snapshot::decode(FlowRead::Models, &er_batch)
                .unwrap_err()
                .code
                .as_deref(),
            Some("flow_web_login_required")
        );
    }
}

#[tokio::test]
async fn flow_web_generation_fails_closed_before_network_or_browser_without_retry() {
    let client = crate::upstream::client::UpstreamClient::new(1);
    let payload: ProviderAccountPayload = serde_json::from_value(json!({
        "base_url":"https://flow.google.com", "adapter":"flow_web_compatible", "api_key":"",
        "call_flow":{"special_adapter":"flow_web","fingerprint_adapter":"session"}
    }))
    .unwrap();
    let request = crate::protocol::gemini_business::normalize_image_generations(
        json!({"prompt":"fixture","model":"unverified-flow-model"}),
    )
    .unwrap();
    let error = client
        .execute_json_passthrough(
            "test",
            crate::routing::candidate::ProviderExecutionMode::DirectHttp,
            &payload,
            &request,
            "unverified-flow-model",
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(
        error.code.as_deref(),
        Some("flow_web_fresh_proof_unavailable")
    );
    assert!(!error.retryable);
    assert!(matches!(error.fallback_hint, FallbackHint::Abort { .. }));
}

#[tokio::test]
async fn flow_web_rejects_foreign_origin_before_loading_credentials() {
    let payload: ProviderAccountPayload = serde_json::from_value(json!({
        "base_url":"https://flow.google.com.evil.invalid", "adapter":"flow_web_compatible", "api_key":""
    })).unwrap();
    let error = read_credits(&rquest::Client::new(), &payload)
        .await
        .unwrap_err();
    assert_eq!(error.code.as_deref(), Some("flow_web_origin_invalid"));
}

#[test]
fn flow_web_preserves_ordinary_cookie_security_flags_on_https_only_transport() {
    let mut material = bundle();
    let mut ordinary = material["cookies"][0].clone();
    ordinary["name"] = json!("SID");
    ordinary["value"] = json!("synthetic-ordinary");
    ordinary["secure"] = json!(false);
    material["cookies"].as_array_mut().unwrap().push(ordinary);
    let mut jar =
        session::FlowCookies::from_bundle(&serde_json::to_vec(&material).unwrap()).unwrap();
    let mut headers = HeaderMap::new();
    jar.apply("https://flow.google.com/projects", &mut headers)
        .unwrap();
    assert!(headers[COOKIE]
        .to_str()
        .unwrap()
        .contains("SID=synthetic-ordinary"));
    assert!(jar
        .apply("http://flow.google.com/projects", &mut headers)
        .is_err());
    let mut updates = HeaderMap::new();
    updates.insert(
        SET_COOKIE,
        HeaderValue::from_static("SID=rotated; Domain=google.com; Path=/; HttpOnly"),
    );
    jar.receive("https://flow.google.com/projects", &updates)
        .unwrap();
    let snapshot: Value = serde_json::from_slice(&jar.bundle_bytes().unwrap()).unwrap();
    let sid = snapshot["cookies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "SID")
        .unwrap();
    assert_eq!(sid["secure"], false);
    assert_eq!(sid["value"], "rotated");
}

#[test]
fn flow_web_credits_keep_zero_reset_and_missing_distinct() {
    let data = json!([0, 1, 2, null, null, 500, [1797479873, 341000000]]);
    let parsed = snapshot::balance(&data).unwrap();
    let result = serde_json::to_value(parsed).unwrap();
    assert_eq!(result["available"], "0");
    assert!(result["resetAt"].as_str().unwrap().ends_with(".341Z"));
    let fallback = json!([null, 1, null, null, null, 12345, [0]]);
    let parsed = snapshot::balance(&fallback).unwrap();
    assert_eq!(
        serde_json::to_value(parsed).unwrap(),
        json!({"kind":"credits","available":"12345"})
    );
    for data in [
        json!([null]),
        json!([-1, 1, 2, 3, 4, 50]),
        json!([0.5]),
        json!([false]),
    ] {
        assert!(snapshot::balance(&data).is_err());
    }
}

#[test]
fn flow_web_project_reads_are_bound_to_operation_and_whitelist_fields() {
    let id = uuid::Uuid::new_v4().to_string();
    let data = json!([[[id, "Project A", "private-opaque"], [id, "duplicate"]]]);
    let frame = json!([["wrb.fr", "UpteDb", data.to_string(), null, null, null]]).to_string();
    let snapshot = snapshot::decode(FlowRead::Projects, &frame).unwrap();
    assert_eq!(
        serde_json::to_value(snapshot).unwrap(),
        json!({"kind":"projects","projects":[{"id":id,"title":"Project A"}],"truncated":false})
    );
    assert!(wire::response(FlowRead::Credits, &frame).is_err());
    assert!(wire::response(FlowRead::Projects, &format!("{frame}\n{frame}")).is_err());
    for bad in [json!([]), json!([null]), json!([[["not-an-id", id]]])] {
        assert!(snapshot::projects(&bad).is_err());
    }
    let empty = snapshot::projects(&json!([[]])).unwrap();
    assert_eq!(serde_json::to_value(empty).unwrap()["projects"], json!([]));
    let rows = (0..60)
        .map(|_| json!([uuid::Uuid::new_v4().to_string(), "https://private.invalid"]))
        .collect::<Vec<_>>();
    let many = snapshot::projects(&json!([rows])).unwrap();
    let result = serde_json::to_value(many).unwrap();
    assert_eq!(result["truncated"], true);
    assert_eq!(result["projects"].as_array().unwrap().len(), 50);
    assert!(!result.to_string().contains("private"));
}

#[test]
fn flow_web_models_use_only_matching_tier_in_same_batch() {
    let body: std::collections::HashMap<_, _> =
        url::form_urlencoded::parse(wire::form(FlowRead::Models, None).as_bytes())
            .into_owned()
            .collect();
    assert_eq!(
        serde_json::from_str::<Value>(&body["f.req"]).unwrap(),
        json!([[
            ["HTrJv", "[]", null, "generic"],
            ["nzlxg", "[]", null, "generic"]
        ]])
    );
    let prices = json!([[1, [[null, 99]]], [2, [[null, 0]]]]);
    let model = json!(["model_a", null, null, null, prices]);
    let img = json!(["Images", [model], true, "private"]);
    let vid = json!([
        "Videos",
        [["variant", null, null, null, [[2, [[null, 12]]]]]],
        false
    ]);
    let catalog = json!([[
        null,
        null,
        null,
        vec![0; 5000],
        [vid],
        [img],
        null,
        [["audio"]]
    ]]);
    let frame = json!(["wrb.fr", "HTrJv", catalog.to_string()]);
    let credit = json!(["wrb.fr", "nzlxg", "[25,2]"]);
    let decode = |rows: Value| snapshot::decode(FlowRead::Models, &rows.to_string());
    let parsed = decode(json!([credit, frame])).unwrap();
    assert_eq!(
        serde_json::to_value(parsed).unwrap(),
        json!({
            "kind":"models","available":"25","families":[
                {"kind":"image","title":"Images","enabled":true,"variants":[{"id":"model_a","credits":0}]},
                {"kind":"video","title":"Videos","enabled":false,"variants":[{"id":"variant","credits":12}]}
            ]
        })
    );
    assert!(decode(json!([frame])).is_err());
    assert!(decode(json!([frame, credit, credit])).is_err());
    assert!(decode(json!([frame, credit, frame])).is_err());
    assert!(decode(json!([frame, ["wrb.fr", "nzlxg", "[false,2]"]])).is_err());
}

#[test]
fn flow_web_models_never_guess_missing_quotes_or_surface_malformed_catalogs() {
    let parse = |usages: Value| {
        catalog::parse(
            &json!([[null, null, null, null, [["Family", usages]]]]),
            &json!([42, 2]),
        )
    };
    for rates in [
        json!([[1, [[null, 4]]]]),
        json!([[2, [null, []]]]),
        json!([[2, [[null, -1]]]]),
        json!([[2, [[null, 5]]], [2, [[null, 7]]]]),
        json!([[2, [[null, 5], [null, 9]]]]),
    ] {
        let result = parse(json!([["one", null, null, null, rates]])).unwrap();
        let serialized = serde_json::to_value(result).unwrap();
        assert_eq!(
            serialized["families"][0]["variants"][0],
            json!({"id":"one"})
        );
    }
    for bad in [
        json!([]),
        json!([["https://private.invalid"]]),
        json!([["a"], ["a"]]),
        json!([null]),
    ] {
        assert!(parse(bad).is_err());
    }
    let huge = json!([[null, null, null, vec![Value::Null; 33000], [], []]]);
    let frame = json!([["wrb.fr", "HTrJv", huge.to_string()]]);
    assert!(wire::response(FlowRead::Models, &frame.to_string()).is_err());
}
