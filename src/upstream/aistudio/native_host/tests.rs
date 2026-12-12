use super::*;

const VALID: &[u8] = br#"{"challenge":[],"interpreter":"test","profile":{},"prompt":"offline"}"#;

#[test]
fn invalid_envelopes_never_start_the_engine_or_echo_private_input() {
    let oversized = vec![b' '; INPUT_LIMIT + 1];
    let long = format!(
        r#"{{"challenge":[],"profile":{{}},"interpreter":"x","prompt":"{}"}}"#,
        "雪".repeat((9 << 20) / 3 + 1)
    );
    for bytes in [
        &b"{private"[..],
        b"{}{}",
        &[0xff],
        b"{}",
        &oversized,
        long.as_bytes(),
        br#"{"challenge":[],"profile":{},"interpreter":"x","prompt":"private","prompt":""}"#,
        br#"{"challenge":[],"profile":{},"interpreter":"x","prompt":"ok","Prompt":"extra"}"#,
    ] {
        assert_eq!(
            reply(bytes, true, |_| unreachable!()),
            (1, json!({"ok":false}))
        );
    }
}

#[test]
fn only_bounded_proofs_succeed_and_errors_are_distinct() {
    let failed = json!({"ok":false});
    for proof in [
        String::new(),
        "no-bang".into(),
        format!("!{}", "a".repeat(OUTPUT_LIMIT)),
    ] {
        assert_eq!(reply(VALID, true, |_| Ok(proof)), (1, failed.clone()));
    }
    assert_eq!(
        reply(VALID, true, |_| Err(ProofError::Failed)),
        (1, failed.clone())
    );
    assert_eq!(
        reply(VALID, true, |_| Err(ProofError::TimedOut)),
        (1, json!({"ok":false, "timedOut":true}))
    );
    assert_eq!(reply(VALID, false, |_| unreachable!()), (2, failed));
    assert_eq!(
        reply(VALID, true, |bytes| {
            assert_eq!(bytes, VALID);
            Ok("!ok".into())
        }),
        (0, json!({"ok":true,"proof":"!ok"}))
    );
}
