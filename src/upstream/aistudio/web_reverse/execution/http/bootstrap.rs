//! Public page context and WAA challenge; the interpreter digest is checked before any JS execution.
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use super::auth::{matching_cookies, request_headers, Bundle, ORIGIN, RPC, USER_AGENT};
use super::transport::{Exchange, Reply, Stage, DEFAULT_CAP};
use super::wire::parse_wire;
use super::Fail;

const WAA_URL: &str = "https://waa-pa.clients6.google.com/$rpc/google.internal.waa.v1.Waa/Create";
// These are the public webpage WAA project/request keys, not a user's cloud API credentials.
const WAA_KEY: &str = "AIzaSyBGb5fGAyC-pRcRU6MUHb__b_vKha71HRE";
const WAA_REQUEST: &str = r#"["lmnUSbltwc5ULv48iKLX"]"#;

fn varint(out: &mut Vec<u8>, mut n: u64) {
    while n >= 128 {
        out.push((n & 127) as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

/// Re-encode GetLoggingContext's positional fields as protobuf, base64 for a `-Bin` header.
pub(super) fn logging_extension(fields: &Value) -> Result<String, Fail> {
    let invalid = || Fail("aistudio_http_logging_context_invalid");
    let fields = fields
        .as_array()
        .filter(|f| f.len() <= 128)
        .ok_or_else(invalid)?;
    let mut bytes = Vec::new();
    for (index, value) in fields.iter().enumerate() {
        let field = index as u64 + 1;
        match value {
            Value::Null => {}
            Value::String(text) => {
                if text.len() > 8192 {
                    return Err(invalid());
                }
                varint(&mut bytes, field << 3 | 2);
                varint(&mut bytes, text.len() as u64);
                bytes.extend_from_slice(text.as_bytes());
            }
            Value::Bool(flag) => {
                varint(&mut bytes, field << 3);
                varint(&mut bytes, u64::from(*flag));
            }
            Value::Number(number) => {
                // Number.isSafeInteger accepts 1.0 and 1e0, not fractions or rounded large IDs.
                const SAFE: f64 = 9_007_199_254_740_991.0;
                let n = number
                    .as_f64()
                    .filter(|n| (-SAFE..=SAFE).contains(n) && n.fract() == 0.0)
                    .ok_or_else(invalid)? as i64;
                varint(&mut bytes, field << 3);
                varint(&mut bytes, n as u64); // Two's complement, like BigInt.asUintN(64).
            }
            _ => return Err(invalid()),
        }
    }
    Ok(STANDARD.encode(bytes))
}

fn challenge_fields(outer: &Value) -> Result<Value, Fail> {
    if let Some(encoded) = outer
        .get(1)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        use base64::alphabet::STANDARD as ALPHABET;
        use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
        const LENIENT: GeneralPurpose = GeneralPurpose::new(
            &ALPHABET,
            GeneralPurposeConfig::new()
                .with_decode_allow_trailing_bits(true)
                .with_decode_padding_mode(DecodePaddingMode::Indifferent),
        );
        let failed = || Fail("aistudio_http_request_failed");
        let cleaned: String = encoded
            .chars()
            .filter(|c| !matches!(c, '\r' | '\n'))
            .collect();
        let mut bytes = LENIENT.decode(cleaned).map_err(|_| failed())?;
        bytes.iter_mut().for_each(|b| *b = b.wrapping_add(97));
        let parsed: Value = serde_json::from_slice(&bytes).map_err(|_| failed())?;
        return match parsed {
            Value::Array(_) => Ok(parsed),
            _ => Err(Fail("aistudio_http_challenge_invalid")),
        };
    }
    match outer.get(0) {
        Some(fields @ Value::Array(_)) => Ok(fields.clone()),
        _ => Err(Fail("aistudio_http_challenge_invalid")),
    }
}

fn first_string(value: Option<&Value>) -> Option<&str> {
    value?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .find(|s| !s.is_empty())
}

fn interpreter_url(raw: Option<&str>) -> Result<url::Url, Fail> {
    let raw = raw.ok_or(Fail("aistudio_http_request_failed"))?;
    let raw = if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw.to_owned()
    };
    let url = url::Url::parse(&raw).map_err(|_| Fail("aistudio_http_request_failed"))?;
    if url.origin().ascii_serialization() != "https://www.google.com"
        || !url.path().starts_with("/js/bg/")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Fail("aistudio_http_interpreter_url_rejected"));
    }
    Ok(url)
}

fn toggles(page: &str) -> Option<Value> {
    let marker = r#"window["_F_toggles_default_MakerSuite"] = ["#;
    let rest = &page[page.find(marker)? + marker.len()..];
    let list = &rest[..rest.find(']')?];
    if list.is_empty() {
        return None;
    }
    // Number("") is 0 in JavaScript; keep the same admission for empty slots.
    let values = list.split(',').filter_map(|v| {
        let v = v.trim();
        if v.is_empty() {
            return Some(json!(0));
        }
        v.parse::<i64>()
            .ok()
            .filter(|n| n.unsigned_abs() < 1 << 53)
            .map(|n| json!(n))
    });
    Some(Value::Array(values.collect()))
}

fn page_globals(page: &str) -> Map<String, Value> {
    let mut globals = Map::new();
    if let Some(list) = toggles(page) {
        globals.insert("_F_toggles_default_MakerSuite".into(), list);
    }
    for name in ["_F_cssRowKey", "_F_combinedSignature"] {
        let marker = format!("var {name} = '");
        // Later assignments win, as in the page itself.
        for (start, _) in page.match_indices(&marker) {
            let rest = &page[start + marker.len()..];
            if let Some(end) = rest.find('\'') {
                globals.insert(name.into(), json!(&rest[..end]));
            }
        }
    }
    globals
}

fn shanghai_last_modified() -> String {
    let offset = time::UtcOffset::from_hms(8, 0, 0).expect("valid UTC+8 offset");
    let now = time::OffsetDateTime::now_utc().to_offset(offset);
    format!(
        "{}/{}/{} {:02}:{:02}:{:02}",
        now.month() as u8,
        now.day(),
        now.year(),
        now.hour(),
        now.minute(),
        now.second(),
    )
}

fn utc_navigation_start() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        now.year(),
        now.month() as u8,
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
        now.millisecond(),
    )
}

fn profile(bundle: &Bundle, page: &Reply, model: &str) -> Value {
    let trusted = page
        .headers
        .get_all("content-security-policy")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|csp| {
            csp.match_indices("require-trusted-types-for")
                .any(|(start, name)| {
                    let rest = &csp[start + name.len()..];
                    let value = rest.trim_start();
                    value.len() < rest.len() && value.starts_with("'script'")
                })
        });
    let cookies: Vec<String> = matching_cookies(bundle, &format!("{ORIGIN}/"))
        .into_iter()
        .filter(|c| !c.http_only)
        .map(|c| format!("{}={}", c.name, c.value))
        .collect();
    let model = model.strip_prefix("models/").unwrap_or(model);
    json!({
        "PageURL": format!("{ORIGIN}/prompts/new_chat?model={model}"),
        "Locale": "zh-CN", "TimeZone": "Asia/Shanghai", "HasFocus": true,
        "NavigationStart": utc_navigation_start(),
        "TrustedTypes": trusted, "Globals": page_globals(&page.text),
        "Window": {"outerWidth": 1440, "outerHeight": 900, "innerWidth": 1440, "innerHeight": 843, "screenX": 0,
            "screenY": 0, "screenLeft": 0, "screenTop": 0, "devicePixelRatio": 1, "mozInnerScreenX": 0},
        "Navigator": {"userAgent": USER_AGENT, "appCodeName": "Mozilla", "appName": "Netscape",
            "appVersion": "5.0 (Windows)", "platform": "Win32", "oscpu": "Windows NT 10.0; Win64; x64",
            "language": "zh-CN", "languages": ["zh-CN", "zh"], "hardwareConcurrency": 4, "product": "Gecko",
            "maxTouchPoints": 0, "doNotTrack": "unspecified", "globalPrivacyControl": false},
        "Screen": {"width": 1920, "height": 1080, "availWidth": 1920, "availHeight": 1040, "availLeft": 0,
            "availTop": 0, "colorDepth": 24, "pixelDepth": 24},
        "Document": {"cookie": cookies.join("; "), "lastModified": shanghai_last_modified()},
    })
}

pub(super) struct Prepared {
    pub(super) headers: Vec<(&'static str, String)>,
    pub(super) input: Value,
}

pub(super) struct PageContext<'a> {
    pub(super) bundle: &'a Bundle,
    pub(super) page: &'a Reply,
    pub(super) key: &'a str,
    pub(super) visit: &'a str,
}

pub(super) async fn prepare_proof(
    send: &impl Exchange,
    context: PageContext<'_>,
    prompt: &str,
    model: &str,
) -> Result<Prepared, Fail> {
    let PageContext {
        bundle,
        page,
        key,
        visit,
    } = context;
    let mut headers = request_headers(bundle, key, visit, RPC)?;
    let logging = send
        .send(
            Stage::Rpc,
            &format!("{RPC}GetLoggingContext"),
            &headers,
            Some("[]".into()),
            DEFAULT_CAP,
        )
        .await?;
    let extension = logging_extension(&parse_wire(&logging.text)?)?;
    if !extension.is_empty() {
        headers.push(("X-Goog-Ext-519733851-Bin", extension));
    }
    let waa_headers = request_headers(bundle, WAA_KEY, visit, WAA_URL)?;
    let challenge = send
        .send(
            Stage::Rpc,
            WAA_URL,
            &waa_headers,
            Some(WAA_REQUEST.into()),
            DEFAULT_CAP,
        )
        .await?;
    let outer = parse_wire(&challenge.text)?;
    let fields = challenge_fields(&outer)?;
    let interpreter = match first_string(fields.get(1)) {
        Some(inline) => inline.to_owned(),
        None => {
            let url = interpreter_url(first_string(fields.get(2)))?;
            let fetch = [
                ("User-Agent", USER_AGENT.to_owned()),
                ("Referer", format!("{ORIGIN}/")),
                ("Accept", "*/*".to_owned()),
            ];
            send.send(Stage::Interpreter, url.as_str(), &fetch, None, DEFAULT_CAP)
                .await?
                .text
        }
    };
    let digest = URL_SAFE_NO_PAD.encode(Sha256::digest(interpreter.as_bytes()));
    if fields.get(3).and_then(Value::as_str) != Some(digest.as_str()) {
        return Err(Fail("aistudio_http_interpreter_digest_mismatch"));
    }
    let input = json!({"challenge": outer, "interpreter": interpreter, "profile": profile(bundle, page, model), "prompt": prompt});
    Ok(Prepared { headers, input })
}
