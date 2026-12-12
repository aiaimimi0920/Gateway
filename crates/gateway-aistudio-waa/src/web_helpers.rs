//! Pure host helpers for SubtleCrypto digests, WHATWG TextDecoder, WHATWG URL
//! and Closure listener-map randomization (ports of `realm.go`, `url.go` and `host.go` helpers).

use encoding_rs::Encoding;
use serde_json::{json, Value};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};
use url::{quirks, Url};

/// Computes a `SubtleCrypto.digest` hash (`realm.go:digestBytes`).
pub fn digest_bytes(name: &str, data: &[u8]) -> Vec<u8> {
    match name {
        "SHA-1" => Sha1::digest(data).to_vec(),
        "SHA-384" => Sha384::digest(data).to_vec(),
        "SHA-512" => Sha512::digest(data).to_vec(),
        _ => Sha256::digest(data).to_vec(),
    }
}

/// Resolves a WHATWG Encoding label to its canonical lowercase name, or `""`
/// when unsupported or mapped to the `"replacement"` encoding (`realm.go:encodingName`).
pub fn encoding_name(label: &str) -> String {
    let trimmed = label.trim_matches(|c: char| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' '));
    match Encoding::for_label_no_replacement(trimmed.as_bytes()) {
        Some(encoding) => encoding.name().to_ascii_lowercase(),
        None => String::new(),
    }
}

/// Decodes bytes with a WHATWG encoding without stripping a leading BOM (`dom.js`
/// handles `ignoreBOM` / `bomSeen` itself). When `fatal` is true, malformed byte
/// sequences return `Err(())` so the caller throws a JS `TypeError` (`realm.go:decodeText`).
pub fn decode_text(name: &str, data: &[u8], fatal: bool) -> Result<String, ()> {
    let encoding = Encoding::for_label_no_replacement(name.trim().as_bytes()).ok_or(())?;
    if fatal {
        encoding
            .decode_without_bom_handling_and_without_replacement(data)
            .map(|cow| cow.into_owned())
            .ok_or(())
    } else {
        Ok(encoding.decode_without_bom_handling(data).0.into_owned())
    }
}

/// Serializes a parsed WHATWG URL into the DOM `URL` record expected by `dom.js` (`url.go:urlRecord`).
/// Note: `url::quirks` implements Servo's WebIDL `URL` getters/setters per the WHATWG URL Standard,
/// matching `nlnwa/whatwg-url` on special schemes, credentials, ports, paths, queries and fragments.
fn url_record(address: &Url) -> Value {
    json!({
        "href": quirks::href(address),
        "origin": url_origin(address),
        "protocol": quirks::protocol(address),
        "username": quirks::username(address),
        "password": quirks::password(address),
        "host": quirks::host(address),
        "hostname": quirks::hostname(address),
        "port": quirks::port(address),
        "pathname": quirks::pathname(address),
        "search": quirks::search(address),
        "hash": quirks::hash(address),
    })
}

/// Returns the WHATWG origin string, or `"null"` for opaque origins (`url.go:urlOrigin`).
fn url_origin(address: &Url) -> String {
    match address.scheme() {
        "http" | "https" | "ws" | "wss" | "ftp" => {
            format!("{}//{}", quirks::protocol(address), quirks::host(address))
        }
        "blob" => match Url::parse(quirks::pathname(address)) {
            Ok(inner) if matches!(inner.scheme(), "http" | "https") => url_origin(&inner),
            _ => "null".into(),
        },
        _ => "null".into(),
    }
}

/// Parses `input` against an optional `base` URL (`url.go:parseURL`).
pub fn parse_url(input: &str, base: Option<&str>) -> Option<Value> {
    let parsed = match base {
        None => Url::parse(input).ok()?,
        Some(base_raw) => {
            let base_url = Url::parse(base_raw).ok()?;
            base_url.join(input).ok()?
        }
    };
    Some(url_record(&parsed))
}

/// Applies one DOM `URL` property setter (`url.go:updateURL`). Invalid `href`
/// assignments return `None` (causing `dom.js` to throw `TypeError`), while invalid
/// component setters leave the previous value intact per WHATWG URL setter rules.
pub fn update_url(href: &str, field: &str, value: &str) -> Option<Value> {
    let mut address = Url::parse(href).ok()?;
    match field {
        "href" => address = Url::parse(value).ok()?,
        "protocol" => {
            let _ = quirks::set_protocol(&mut address, value);
        }
        "username" => {
            let _ = quirks::set_username(&mut address, value);
        }
        "password" => {
            let _ = quirks::set_password(&mut address, value);
        }
        "host" => {
            let _ = quirks::set_host(&mut address, value);
        }
        "hostname" => {
            let _ = quirks::set_hostname(&mut address, value);
        }
        "port" => {
            let _ = quirks::set_port(&mut address, value);
        }
        "pathname" => quirks::set_pathname(&mut address, value),
        "search" => quirks::set_search(&mut address, value),
        "hash" => quirks::set_hash(&mut address, value),
        _ => {}
    }
    Some(url_record(&address))
}

/// Generates an RFC 4122 version-4 UUID using OS randomness (`url.go:randomUUID`).
pub fn random_uuid() -> String {
    let mut bytes = [0u8; 16];
    let _ = getrandom::getrandom(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3],
        bytes[4], bytes[5],
        bytes[6], bytes[7],
        bytes[8], bytes[9],
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
    )
}

/// Samples an unbiased integer in `0..1_000_000` for `closure_lm_<id>`.
pub fn random_closure_id() -> u32 {
    const LIMIT: u32 = 1_000_000;
    const ZONE: u32 = u32::MAX - (u32::MAX % LIMIT);
    let mut buf = [0u8; 4];
    while getrandom::getrandom(&mut buf).is_ok() {
        let sample = u32::from_le_bytes(buf);
        if sample < ZONE {
            return sample % LIMIT;
        }
    }
    0
}

/// Replaces every `closure_lm_\d+` occurrence in `shape` with `closure_lm_<id>`
/// (`host.go:closureListenerMapPattern.ReplaceAllLiteralString`).
pub fn replace_closure_listener_maps(shape: &str, id: u32) -> String {
    const PREFIX: &str = "closure_lm_";
    let replacement = format!("{PREFIX}{id}");
    let mut out = String::with_capacity(shape.len());
    let mut rest = shape;
    while let Some(pos) = rest.find(PREFIX) {
        let after_prefix = &rest[pos + PREFIX.len()..];
        let digits = after_prefix.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            out.push_str(&rest[..pos]);
            out.push_str(&replacement);
            rest = &after_prefix[digits..];
        } else {
            out.push_str(&rest[..pos + PREFIX.len()]);
            rest = after_prefix;
        }
    }
    out.push_str(rest);
    out
}
