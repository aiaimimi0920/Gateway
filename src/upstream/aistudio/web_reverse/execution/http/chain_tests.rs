//! Offline request orchestration. Only the HTTP exchange and native runtime are doubles.
use std::cell::RefCell;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::super::{bootstrap::logging_extension, studio_tests::bundle, transport::Reply};
use super::{page_key, run_with, Duration, Exchange, Fail, Stage, StudioRequest};

const STEPS: &[&str] = &[
    "new_chat",
    "ListModels",
    "GetUserPreferences",
    "GetLoggingContext",
    "Create",
    "proof",
    "GenerateContent",
];
const INTERPRETER: &str = "fixture-interpreter";
const PROOF: &str = "!fresh-fixture-proof";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Case {
    Text,
    Media,
    Oversized,
    MissingRuntime,
    MissingModel,
    DigestMismatch,
    ProofFailure,
    GenerationDenied,
    Incomplete,
}

struct Fixture<'a> {
    case: Case,
    calls: &'a RefCell<Vec<String>>,
}

impl Exchange for Fixture<'_> {
    fn remaining(&self) -> Result<Duration, Fail> {
        Ok(Duration::from_secs(30))
    }

    async fn send(
        &self,
        stage: Stage,
        address: &str,
        headers: &[(&str, String)],
        body: Option<String>,
        _cap: usize,
    ) -> Result<Reply, Fail> {
        let method = address.rsplit('/').next().unwrap();
        self.calls.borrow_mut().push(method.to_owned());
        assert_eq!(body.is_some(), stage == Stage::Rpc);
        let text = match (stage, method) {
            (Stage::Bootstrap, "new_chat") => r#""WIu0Nc":"fixture-key""#.into(),
            (Stage::Rpc, "ListModels") if self.case == Case::MissingModel => "[[]]".into(),
            (Stage::Rpc, "ListModels") => json!([[["models/fixture"]]]).to_string(),
            (Stage::Rpc, "GetUserPreferences") => "[]".into(),
            (Stage::Rpc, "GetLoggingContext") => json!([1.0, "context"]).to_string(),
            (Stage::Rpc, "Create") => {
                let digest = if self.case == Case::DigestMismatch {
                    "wrong-digest".to_owned()
                } else {
                    URL_SAFE_NO_PAD.encode(Sha256::digest(INTERPRETER.as_bytes()))
                };
                json!([[
                    "message",
                    [INTERPRETER],
                    [],
                    digest,
                    "program",
                    "global",
                    null,
                    "state"
                ]])
                .to_string()
            }
            (Stage::Rpc, "GenerateContent") => {
                let wire: Value = serde_json::from_str(&body.unwrap()).unwrap();
                assert_eq!(wire[4], PROOF);
                assert!(headers
                    .iter()
                    .any(|(name, value)| *name == "X-Goog-Ext-519733851-Bin" && !value.is_empty()));
                if self.case == Case::GenerationDenied {
                    return Err(Fail("aistudio_http_permission_denied"));
                }
                let finish = (self.case != Case::Incomplete).then_some(1);
                let candidate = json!([[[[null, "answer"]], "model"], finish]);
                json!([[[[candidate]]]]).to_string()
            }
            _ => panic!("unexpected HTTP stage or method"),
        };
        Ok(Reply {
            text,
            headers: Default::default(),
        })
    }
}

async fn execute(case: Case, expected: &[&str]) -> Result<Value, Fail> {
    let calls = RefCell::new(Vec::new());
    let mut body = json!({"contents": [{"role": "user", "parts": [{"text": "nonce"}]}]});
    if case == Case::Media {
        body["contents"][0]["parts"]
            .as_array_mut()
            .unwrap()
            .push(json!({"inlineData": {"mimeType": "application/pdf", "data": "YQ=="}}));
    }
    if case == Case::Oversized {
        body["system_instruction"] = json!({"parts": [{"text": "x".repeat(9 * 1024 * 1024)}]});
    }
    let cookies = bundle();
    let request = StudioRequest {
        cookies: &cookies,
        body: &body,
        model: "fixture",
        timeout: Duration::from_secs(30),
        output_format: None,
    };
    let result = run_with(
        request,
        || case != Case::MissingRuntime,
        |_| {
            Ok(Fixture {
                case,
                calls: &calls,
            })
        },
        async |input: &Value| {
            calls.borrow_mut().push("proof".to_owned());
            assert_eq!(input["interpreter"], INTERPRETER);
            let binding = if case == Case::Media {
                "nonce YQ=="
            } else {
                "nonce"
            };
            assert_eq!(input["prompt"], binding);
            if case == Case::ProofFailure {
                return Err(Fail("aistudio_http_waa_failed"));
            }
            Ok(PROOF.to_owned())
        },
    )
    .await;
    assert_eq!(calls.into_inner(), expected, "{case:?}");
    result
}

#[test]
fn page_uses_the_first_nonempty_unescaped_key() {
    let page = r#""WIu0Nc":"", "WIu0Nc":"a\b", "WIu0Nc":"first", "WIu0Nc":"last""#;
    assert_eq!(page_key(page), Some("first"));
    for invalid in [
        r#""WIu0Nc":"""#,
        r#""WIu0Nc":"a\b""#,
        r#""WIu0Nc":"unfinished"#,
    ] {
        assert_eq!(page_key(invalid), None);
    }
}

#[test]
fn logging_numbers_must_be_signed_javascript_safe_integers() {
    const MAX: i64 = 9_007_199_254_740_991;
    let expected = logging_extension(&json!([1, -1, MAX, -MAX])).unwrap();
    let floats = json!([1.0, -1.0, MAX as f64, -MAX as f64]);
    assert_eq!(logging_extension(&floats).unwrap(), expected);
    for invalid in [
        json!([1.5]),
        json!([MAX + 1]),
        json!([-9_007_199_254_740_992.0]),
    ] {
        assert_eq!(
            logging_extension(&invalid),
            Err(Fail("aistudio_http_logging_context_invalid"))
        );
    }
}

#[tokio::test]
async fn local_admission_fails_before_network_or_proof() {
    for (case, code) in [
        (Case::MissingRuntime, "aistudio_http_waa_helper_missing"),
        (Case::Oversized, "aistudio_http_input_limit"),
    ] {
        assert_eq!(execute(case, &[]).await, Err(Fail(code)));
    }
}

#[tokio::test]
async fn unavailable_model_or_unverified_interpreter_never_reaches_native_code() {
    assert_eq!(
        execute(Case::MissingModel, &STEPS[..2]).await,
        Err(Fail("aistudio_http_model_unavailable"))
    );
    assert_eq!(
        execute(Case::DigestMismatch, &STEPS[..5]).await,
        Err(Fail("aistudio_http_interpreter_digest_mismatch"))
    );
}

#[tokio::test]
async fn proof_failure_never_sends_generation() {
    assert_eq!(
        execute(Case::ProofFailure, &STEPS[..6]).await,
        Err(Fail("aistudio_http_waa_failed"))
    );
}

#[tokio::test]
async fn one_generation_uses_the_proof_bound_to_text_and_inline_bytes() {
    for case in [Case::Text, Case::Media] {
        let response = execute(case, STEPS).await.unwrap();
        let candidate = &response["candidates"][0];
        assert_eq!(candidate["content"]["parts"][0]["text"], "answer");
        assert_eq!(candidate["finishReason"], "STOP");
    }
}

#[tokio::test]
async fn rejected_or_incomplete_generation_is_terminal_and_never_replayed() {
    for (case, code) in [
        (Case::GenerationDenied, "aistudio_http_permission_denied"),
        (Case::Incomplete, "aistudio_http_response_incomplete"),
    ] {
        assert_eq!(execute(case, STEPS).await, Err(Fail(code)));
    }
}
