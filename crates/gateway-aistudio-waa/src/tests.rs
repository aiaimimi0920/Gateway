use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::json;

use crate::host::firefox_shape_json;
use crate::input::profile::{
    camou_locale, location_profile, normalize_timezone, parse_navigation_start, realm_profile,
    Profile,
};
use crate::input::{Challenge, ProofRequest};
use crate::mozjs::Value as JsVal;
use crate::runtime::{experiment_signals_json, textarea_value};
use crate::web_helpers::{
    decode_text, digest_bytes, encoding_name, parse_url, random_uuid,
    replace_closure_listener_maps, update_url,
};
use crate::{interpreter_hash, run_proof, ProofError};

fn obfuscate_fields(fields_json: &str) -> String {
    let shifted: Vec<u8> = fields_json.bytes().map(|b| b.wrapping_sub(97)).collect();
    STANDARD.encode(shifted)
}

#[test]
fn challenge_parses_plain_and_obfuscated_forms_and_normalizes_url() {
    let interp = "window._bg = { a() {} };";
    let hash = interpreter_hash(interp.as_bytes());
    let plain = json!([[
        "msg-1",
        [null, interp],
        ["//www.google.com/js/bg/test.js"],
        hash,
        "prog-bytes",
        "_bg",
        null,
        "[[1]]"
    ]]);
    let parsed = Challenge::parse(plain.to_string().as_bytes()).unwrap();
    assert_eq!(parsed.message_id, "msg-1");
    assert_eq!(parsed.interpreter_javascript, interp);
    assert_eq!(
        parsed.interpreter_url,
        "https://www.google.com/js/bg/test.js"
    );
    assert_eq!(parsed.interpreter_hash, hash);
    assert_eq!(parsed.program, "prog-bytes");
    assert_eq!(parsed.global_name, "_bg");
    assert_eq!(parsed.client_experiments_state_blob, "[[1]]");

    let fields = plain[0].to_string();
    let obfuscated = json!([null, obfuscate_fields(&fields)]);
    let parsed_obf = Challenge::parse(obfuscated.to_string().as_bytes()).unwrap();
    assert_eq!(parsed_obf, parsed);

    assert!(Challenge::parse(b"[]").is_err());
    assert!(Challenge::parse(br#"[[ "only-one" ]]"#).is_err());
    let missing_prog = json!([["id", [interp], [], hash, "", "_bg", null, ""]]);
    assert!(Challenge::parse(missing_prog.to_string().as_bytes()).is_err());
}

#[test]
fn locale_timezone_textarea_and_profile_projection_match_upstream() {
    assert_eq!(camou_locale("zh-CN"), ["zh", "CN", "zh-CN"]);
    assert_eq!(camou_locale("en"), ["en", "", "en"]);
    assert_eq!(normalize_timezone("").unwrap(), "UTC");
    assert_eq!(
        normalize_timezone("Asia/Shanghai").unwrap(),
        "Asia/Shanghai"
    );
    assert_eq!(normalize_timezone("Etc/GMT+8").unwrap(), "Etc/GMT+8");
    assert!(normalize_timezone("../etc/passwd").is_err());
    assert!(normalize_timezone("/UTC").is_err());
    assert_eq!(textarea_value("a\r\nb\rc\n"), "a\nb\nc\n");
    assert!(parse_navigation_start("").unwrap().is_none());
    assert!(parse_navigation_start("0001-01-01T00:00:00Z")
        .unwrap()
        .is_none());
    assert!(parse_navigation_start("2026-11-01T12:00:00.250Z")
        .unwrap()
        .is_some());

    let loc = location_profile("https://aistudio.google.com/prompts/new_chat?model=gemini#frag");
    assert_eq!(loc["origin"], "https://aistudio.google.com");
    assert_eq!(loc["pathname"], "/prompts/new_chat");
    assert_eq!(loc["search"], "?model=gemini");
    assert_eq!(loc["hash"], "#frag");

    let profile = Profile::from_value(&json!({
        "PageURL": "https://aistudio.google.com/prompts/new_chat",
        "HasFocus": true,
        "Window": { "innerWidth": 1440, "innerHeight": 843, "outerWidth": 1440, "secret": 1 },
        "Document": { "cookie": "a=b", "lastModified": "now", "title": "Studio" },
        "Globals": { "_F_cssRowKey": "k" },
        "LocalStorage": { "k1": "v1" }
    }))
    .unwrap();
    let top = realm_profile(&profile, "top");
    assert_eq!(
        top["values"]["visualViewport"],
        json!({ "width": 1440, "height": 843 })
    );
    assert_eq!(top["globals"]["_F_cssRowKey"], "k");
    assert!(top.get("location").is_some());

    let frame = realm_profile(&profile, "frame");
    assert!(frame["window"].get("innerWidth").is_none());
    assert_eq!(frame["window"]["outerWidth"], 1440);
    assert_eq!(
        frame["values"]["document"],
        json!({ "cookie": "a=b", "lastModified": "now" })
    );
    assert!(frame.get("globals").is_none());
    assert!(frame.get("location").is_none());
}

#[test]
fn web_helpers_cover_digests_encodings_urls_and_shape_table() {
    assert_eq!(digest_bytes("SHA-1", b"abc").len(), 20);
    assert_eq!(digest_bytes("SHA-256", b"abc").len(), 32);
    assert_eq!(digest_bytes("SHA-384", b"abc").len(), 48);
    assert_eq!(digest_bytes("SHA-512", b"abc").len(), 64);

    assert_eq!(encoding_name(" UTF-8 "), "utf-8");
    assert_eq!(encoding_name("latin1"), "windows-1252");
    assert_eq!(encoding_name("replacement"), "");
    assert_eq!(encoding_name("not-an-encoding"), "");
    assert_eq!(
        decode_text("utf-16le", &[0xff, 0xfe, b'A', 0x00], true).unwrap(),
        "\u{feff}A"
    );
    assert!(decode_text("utf-8", &[0xff], true).is_err());
    assert_eq!(decode_text("utf-8", &[0xff], false).unwrap(), "\u{fffd}");

    let parsed = parse_url("/js/bg/a.js?x=1#h", Some("https://www.google.com/base")).unwrap();
    assert_eq!(parsed["href"], "https://www.google.com/js/bg/a.js?x=1#h");
    assert_eq!(parsed["origin"], "https://www.google.com");
    let blob = parse_url("blob:https://aistudio.google.com/550e8400", None).unwrap();
    assert_eq!(blob["origin"], "https://aistudio.google.com");
    let data = parse_url("data:text/plain,hi", None).unwrap();
    assert_eq!(data["origin"], "null");
    assert!(parse_url("://invalid", None).is_none());

    let updated = update_url("https://aistudio.google.com/a", "search", "q=1").unwrap();
    assert_eq!(updated["href"], "https://aistudio.google.com/a?q=1");
    assert!(update_url("https://aistudio.google.com/a", "href", "not a url").is_none());

    let uuid = random_uuid();
    assert_eq!(uuid.len(), 36);
    assert_eq!(&uuid[14..15], "4");

    assert_eq!(
        replace_closure_listener_maps("a closure_lm_123 b closure_lm_x closure_lm_9", 42),
        "a closure_lm_42 b closure_lm_x closure_lm_42"
    );
    let shape = firefox_shape_json().unwrap();
    assert!(shape.contains("\"interfaces\""));
}

#[test]
fn experiment_signals_and_request_envelope_are_validated() {
    let (empty_json, empty_state) = experiment_signals_json("").unwrap();
    assert_eq!(empty_json, "[[],[]]");
    assert_eq!(empty_state, JsVal::Undefined);

    let blob = json!([
        null,
        null,
        null,
        null,
        "saved-state",
        [[10, 53], [20, 54], [30, 1]]
    ])
    .to_string();
    let (signals, state) = experiment_signals_json(&blob).unwrap();
    assert_eq!(signals, "[[10,30,20],[1,1,2]]");
    assert_eq!(state, JsVal::String("saved-state".into()));

    let interp = "var _g = {};";
    let hash = interpreter_hash(interp.as_bytes());
    let valid = json!({
        "challenge": [["m", [interp], [], hash, "prog", "_g", null, ""]],
        "interpreter": interp,
        "profile": { "Locale": "zh-CN", "TimeZone": "Asia/Shanghai" },
        "prompt": "Hello"
    });
    assert!(ProofRequest::parse(valid.to_string().as_bytes()).is_ok());

    let bad_hash = json!({
        "challenge": [["m", [interp], [], "wrong", "prog", "_g", null, ""]],
        "interpreter": interp,
        "profile": {},
        "prompt": "Hello"
    });
    assert!(ProofRequest::parse(bad_hash.to_string().as_bytes()).is_err());
    assert_eq!(run_proof(b"{}", &|_| false), Err(ProofError::Failed));
    if !crate::runtime_linked() {
        assert_eq!(
            run_proof(valid.to_string().as_bytes(), &|_| false),
            Err(ProofError::Failed)
        );
    }
}

#[test]
#[cfg_attr(waa_unlinked, ignore = "requires linked SpiderMonkey")]
fn linked_spidermonkey_bare_globals_are_isolated_without_a_provider_host() {
    // Fixed offline expressions only: no site scripts, host callbacks or external input.
    let cx = crate::mozjs::Context::new(32 * 1024 * 1024, "en-US").unwrap();
    let first = cx.new_global(0, "UTC").unwrap();
    let second = cx.new_global(0, "UTC").unwrap();
    let value = cx
        .evaluate(first, "globalThis.localOnly = 6 * 7", "arithmetic.js", 1)
        .unwrap();
    assert_eq!(value, JsVal::Number(42.0));
    let isolated = cx.evaluate(second,
        "typeof localOnly === 'undefined' && typeof document === 'undefined' && typeof fetch === 'undefined'",
        "isolation.js", 1).unwrap();
    assert_eq!(isolated, JsVal::Bool(true));
    cx.release(first);
    cx.release(second);
    cx.close();
    assert!(cx.new_global(0, "UTC").is_err());
}

#[test]
#[cfg_attr(waa_unlinked, ignore = "requires linked SpiderMonkey")]
fn linked_spidermonkey_executes_full_firefox152_dom_and_proof_lifecycle() {
    assert!(crate::runtime_linked());
    let interp = r#"
      window._g = {
        a(program, ready, flag, undef, noop0, signals, stored) {
          const img = new Image();
          img.src = "https://www.gstatic.com/probe.png";
          setTimeout(() => {
            ready(
              (deliver, opts) => {
                const text = document.querySelector("ms-prompt-box").querySelector("textarea").value;
                const uaOk = navigator.userAgent.includes("Firefox/152.0");
                const locOk = location.origin === "https://aistudio.google.com";
                deliver("!proof:" + program + ":" + text + ":" + opts[0].content.slice(0, 8) + ":" + uaOk + ":" + locOk);
              },
              () => {}
            );
          }, 5);
        }
      };
    "#;
    let hash = interpreter_hash(interp.as_bytes());
    let req = json!({
        "challenge": [["msg", [interp], [], hash, "prog42", "_g", null, ""]],
        "interpreter": interp,
        "profile": {
            "PageURL": "https://aistudio.google.com/prompts/new_chat?model=gemini-3.5-flash-lite",
            "Locale": "zh-CN",
            "TimeZone": "Asia/Shanghai",
            "HasFocus": true,
            "Navigator": { "userAgent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:152.0) Gecko/20100101 Firefox/152.0" },
            "Window": { "innerWidth": 1440, "innerHeight": 843, "outerWidth": 1440, "outerHeight": 900 }
        },
        "prompt": "real-prompt\r\nline2"
    });
    let seen_image = std::sync::atomic::AtomicBool::new(false);
    let proof = crate::run_proof_detailed(req.to_string().as_bytes(), &|url| {
        if url == "https://www.gstatic.com/probe.png" {
            seen_image.store(true, std::sync::atomic::Ordering::SeqCst);
            true
        } else {
            false
        }
    })
    .unwrap_or_else(|(kind, detail)| {
        panic!("SpiderMonkey VM proof lifecycle should succeed: {kind:?}: {detail}")
    });
    assert!(seen_image.load(std::sync::atomic::Ordering::SeqCst));
    assert!(
        proof.starts_with("!proof:prog42:real-prompt\nline2:"),
        "unexpected proof: {proof}"
    );
    assert!(
        proof.ends_with(":true:true"),
        "unexpected proof flags: {proof}"
    );
}
