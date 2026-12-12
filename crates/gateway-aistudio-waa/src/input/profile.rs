//! Host profile parsing, locale/timezone helpers and per-realm profile projection
//! (port of `Profile`, `realmProfile` and `locationProfile` from `host.go` plus `locale.go`).

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

/// Window properties shared between `iframe` realms and the top page (`frameWindowNames`).
const FRAME_WINDOW_NAMES: &[&str] = &[
    "outerWidth",
    "outerHeight",
    "screenX",
    "screenY",
    "screenLeft",
    "screenTop",
    "devicePixelRatio",
    "mozInnerScreenX",
];

/// Host fingerprint and page state values supplied by the caller (`waa.Profile`).
#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub page_url: String,
    pub locale: String,
    pub time_zone: String,
    pub window: Map<String, Value>,
    pub navigator: Map<String, Value>,
    pub screen: Map<String, Value>,
    pub document: Map<String, Value>,
    pub globals: Map<String, Value>,
    pub local_storage: BTreeMap<String, String>,
    pub has_focus: bool,
    pub trusted_types: bool,
    /// Page navigation start as Unix timestamp in nanoseconds (`None` when zero/omitted).
    pub navigation_start_nanos: Option<i128>,
}

impl Profile {
    /// Parses a JSON object using case-insensitive field matching like Go's `encoding/json`.
    pub fn from_value(raw: &Value) -> Result<Self, String> {
        let object = raw
            .as_object()
            .ok_or_else(|| "profile 不是 JSON 对象".to_string())?;
        let get = |name: &str| {
            object.get(name).or_else(|| {
                object
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(name))
                    .map(|(_, v)| v)
            })
        };
        let string = |name: &str| -> Result<String, String> {
            match get(name) {
                None | Some(Value::Null) => Ok(String::new()),
                Some(Value::String(text)) => Ok(text.clone()),
                Some(_) => Err(format!("profile.{name} 不是字符串")),
            }
        };
        let flag = |name: &str| -> Result<bool, String> {
            match get(name) {
                None | Some(Value::Null) => Ok(false),
                Some(Value::Bool(value)) => Ok(*value),
                Some(_) => Err(format!("profile.{name} 不是布尔值")),
            }
        };
        let map = |name: &str| -> Result<Map<String, Value>, String> {
            match get(name) {
                None | Some(Value::Null) => Ok(Map::new()),
                Some(Value::Object(entries)) => Ok(entries.clone()),
                Some(_) => Err(format!("profile.{name} 不是对象")),
            }
        };
        let local_storage = match get("LocalStorage") {
            None | Some(Value::Null) => BTreeMap::new(),
            Some(Value::Object(entries)) => {
                let mut out = BTreeMap::new();
                for (key, value) in entries {
                    let text = value
                        .as_str()
                        .ok_or_else(|| "profile.LocalStorage 值不是字符串".to_string())?;
                    out.insert(key.clone(), text.to_owned());
                }
                out
            }
            Some(_) => return Err("profile.LocalStorage 不是对象".into()),
        };
        let nav_raw = string("NavigationStart")?;
        let navigation_start_nanos = parse_navigation_start(&nav_raw)?;
        Ok(Self {
            page_url: string("PageURL")?,
            locale: string("Locale")?,
            time_zone: string("TimeZone")?,
            window: map("Window")?,
            navigator: map("Navigator")?,
            screen: map("Screen")?,
            document: map("Document")?,
            globals: map("Globals")?,
            local_storage,
            has_focus: flag("HasFocus")?,
            trusted_types: flag("TrustedTypes")?,
            navigation_start_nanos,
        })
    }
}

/// Parses an optional RFC 3339 timestamp; Go's zero `time.Time` (`0001-01-01T00:00:00Z`)
/// and empty strings map to `None`.
pub fn parse_navigation_start(raw: &str) -> Result<Option<i128>, String> {
    if raw.is_empty() || raw == "0001-01-01T00:00:00Z" {
        return Ok(None);
    }
    let parsed = OffsetDateTime::parse(raw, &Rfc3339)
        .map_err(|error| format!("解析 NavigationStart: {error}"))?;
    if parsed.year() <= 1 {
        return Ok(None);
    }
    Ok(Some(parsed.unix_timestamp_nanos()))
}

/// Computes `(timeOrigin_ms, elapsed_ms)` for a realm, matching Go's
/// `float64(realmStarted.UnixMilli())` and `float64(time.Since(realmStarted).Microseconds()) / 1000.0`.
pub fn realm_timing(realm: &str, navigation_start_nanos: Option<i128>) -> (f64, f64) {
    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_nanos() as i128;
    let started_nanos = match (realm, navigation_start_nanos) {
        ("top", Some(ts)) => ts,
        _ => now_nanos,
    };
    let time_origin_ms = started_nanos.div_euclid(1_000_000) as f64;
    let since_micros = ((now_nanos - started_nanos) / 1_000) as f64;
    (time_origin_ms, since_micros / 1000.0)
}

/// Returns `[language, REGION, locale]` for Camoufox (`locale.go`).
pub fn camou_locale(locale: &str) -> [String; 3] {
    let (language, region) = locale.split_once('-').unwrap_or((locale, ""));
    [
        language.to_ascii_lowercase(),
        region.to_ascii_uppercase(),
        locale.to_owned(),
    ]
}

/// Normalizes and validates an IANA timezone identifier before passing it to SpiderMonkey ICU.
/// Empty input defaults to `"UTC"` as in `runtime.go`; malformed or path-like names are rejected
/// before crossing FFI, while SpiderMonkey's ICU checks membership in the tz database.
pub fn normalize_timezone(zone: &str) -> Result<String, String> {
    if zone.is_empty() {
        return Ok("UTC".into());
    }
    let valid_char = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'+' | b'/');
    if zone.len() > 128
        || zone.starts_with('/')
        || zone.ends_with('/')
        || zone
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        || !zone.bytes().all(valid_char)
    {
        return Err(format!("无效时区: {zone}"));
    }
    Ok(zone.to_owned())
}

/// Builds the per-realm `profileJSON` payload consumed by `dom.js` (`host.go:realmProfile`).
pub fn realm_profile(profile: &Profile, realm: &str) -> Value {
    let mut values = serde_json::Map::new();
    if !profile.navigator.is_empty() {
        values.insert("navigator".into(), Value::Object(profile.navigator.clone()));
    }
    if !profile.screen.is_empty() {
        values.insert("screen".into(), Value::Object(profile.screen.clone()));
    }
    let mut window = serde_json::Map::new();
    if realm == "top" {
        window.extend(profile.window.clone());
        if !profile.document.is_empty() {
            values.insert("document".into(), Value::Object(profile.document.clone()));
        }
        if let Some(width) = profile.window.get("innerWidth") {
            let height = profile
                .window
                .get("innerHeight")
                .cloned()
                .unwrap_or(Value::Null);
            values.insert(
                "visualViewport".into(),
                json!({ "width": width, "height": height }),
            );
        }
    } else {
        for &name in FRAME_WINDOW_NAMES {
            if let Some(value) = profile.window.get(name) {
                window.insert(name.into(), value.clone());
            }
        }
        let mut document = serde_json::Map::new();
        for name in ["cookie", "lastModified"] {
            if let Some(value) = profile.document.get(name) {
                document.insert(name.into(), value.clone());
            }
        }
        if !document.is_empty() {
            values.insert("document".into(), Value::Object(document));
        }
    }
    let mut result = serde_json::Map::new();
    result.insert("hasFocus".into(), Value::Bool(profile.has_focus));
    result.insert("window".into(), Value::Object(window));
    result.insert("values".into(), Value::Object(values));
    if realm == "top" && !profile.globals.is_empty() {
        result.insert("globals".into(), Value::Object(profile.globals.clone()));
    }
    if !profile.local_storage.is_empty() {
        let storage = profile
            .local_storage
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect();
        result.insert("localStorage".into(), Value::Object(storage));
    }
    if realm == "top" && !profile.page_url.is_empty() {
        result.insert("location".into(), location_profile(&profile.page_url));
    }
    Value::Object(result)
}

/// Splits a page URL into `Location` fields (`host.go:locationProfile`).
pub fn location_profile(raw: &str) -> Value {
    let (protocol, rest) = raw.split_once("//").unwrap_or((raw, ""));
    let (host, mut path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    let hash = match path.find('#') {
        Some(index) => {
            let tail = &path[index..];
            path = &path[..index];
            tail
        }
        None => "",
    };
    let search = match path.find('?') {
        Some(index) => {
            let tail = &path[index..];
            path = &path[..index];
            tail
        }
        None => "",
    };
    json!({
        "href": raw,
        "origin": format!("{protocol}//{host}"),
        "protocol": protocol,
        "host": host,
        "hostname": host,
        "port": "",
        "pathname": path,
        "search": search,
        "hash": hash,
    })
}
