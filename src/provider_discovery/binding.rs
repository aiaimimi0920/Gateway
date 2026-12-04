//! Portable, versioned verifier for the exact URL and key used by a discovery receipt.
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::{
    hmac,
    rand::{generate, SystemRandom},
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::LazyLock};
use subtle::ConstantTimeEq;

const PREFIX: &str = "argon2id1:";
const SALT_LEN: usize = 16;
const TAG_LEN: usize = 32;
const RECEIPT_LEN: usize = SALT_LEN + TAG_LEN;
const MAX_VERIFIED_RECEIPTS: usize = 2048;

struct VerificationCache {
    key: hmac::Key,
    entries: parking_lot::Mutex<BTreeSet<[u8; 32]>>,
}

static VERIFIED: LazyLock<Option<VerificationCache>> = LazyLock::new(|| {
    Some(VerificationCache {
        key: hmac::Key::generate(hmac::HMAC_SHA256, &SystemRandom::new()).ok()?,
        entries: Default::default(),
    })
});

impl VerificationCache {
    fn identity(&self, receipt: &str, url: &str, key: &str) -> [u8; 32] {
        let mut mac = hmac::Context::with_key(&self.key);
        for field in [receipt, url.trim_end_matches('/'), key] {
            mac.update(&(field.len() as u64).to_le_bytes());
            mac.update(field.as_bytes());
        }
        let mut identity = [0; 32];
        identity.copy_from_slice(mac.sign().as_ref());
        identity
    }

    fn remember(&self, identity: [u8; 32]) {
        let mut entries = self.entries.lock();
        if entries.len() == MAX_VERIFIED_RECEIPTS {
            entries.pop_first();
        }
        entries.insert(identity);
    }
}

pub fn binding(url: &str, key: &str) -> anyhow::Result<String> {
    let salt = generate::<[u8; SALT_LEN]>(&SystemRandom::new())
        .map_err(|_| anyhow::anyhow!("Discovery binding randomness unavailable"))?
        .expose();
    let tag = derive(url, key, &salt)?;
    let mut encoded = [0; RECEIPT_LEN];
    encoded[..SALT_LEN].copy_from_slice(&salt);
    encoded[SALT_LEN..].copy_from_slice(&tag);
    Ok(format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(encoded)))
}

pub(super) fn verifies(stored: &str, url: &str, key: &str) -> bool {
    if let Some(encoded) = stored.strip_prefix(PREFIX) {
        let mut decoded = [0; RECEIPT_LEN];
        if encoded.len() != (RECEIPT_LEN * 4).div_ceil(3)
            || URL_SAFE_NO_PAD.decode_slice(encoded, &mut decoded) != Ok(RECEIPT_LEN)
        {
            return false;
        }
        // Configuration inspection and commit can compile the same receipt repeatedly.
        // Cache only successful checks, with no plaintext or portable fingerprint.
        let memo = VERIFIED
            .as_ref()
            .map(|cache| (cache, cache.identity(stored, url, key)));
        if memo
            .as_ref()
            .is_some_and(|(cache, id)| cache.entries.lock().contains(id))
        {
            return true;
        }
        let (salt, tag) = decoded.split_at(SALT_LEN);
        let matches = derive(url, key, salt)
            .is_ok_and(|candidate| bool::from(candidate.as_slice().ct_eq(tag)));
        if matches {
            if let Some((cache, id)) = memo {
                cache.remember(id);
            }
        }
        return matches;
    }

    // Read old receipts unchanged; only a new discovery issues a binding.
    if stored.len() != 64
        || !stored
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
    {
        return false;
    }
    let mut legacy = Sha256::new();
    legacy.update(url.trim_end_matches('/'));
    legacy.update(b"\0");
    legacy.update(key);
    bool::from(
        format!("{:x}", legacy.finalize())
            .as_bytes()
            .ct_eq(stored.as_bytes()),
    )
}

fn derive(url: &str, key: &str, salt: &[u8]) -> anyhow::Result<[u8; TAG_LEN]> {
    // Fixed work factors keep a stored receipt from supplying unbounded KDF parameters.
    let params = Params::new(19 * 1024, 2, 1, Some(TAG_LEN))
        .map_err(|_| anyhow::anyhow!("Invalid discovery binding parameters"))?;
    let mut context = Sha256::new();
    context.update(b"neuro-gateway/provider-discovery/argon2id1\0");
    context.update(url.trim_end_matches('/'));
    let mut kdf_salt = [0; SALT_LEN + 32];
    kdf_salt[..SALT_LEN].copy_from_slice(salt);
    kdf_salt[SALT_LEN..].copy_from_slice(&context.finalize());
    let mut tag = [0; TAG_LEN];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(key.as_bytes(), &kdf_salt, &mut tag)
        .map_err(|_| anyhow::anyhow!("Cannot derive discovery binding"))?;
    Ok(tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://fixture.test/a";
    const KEY: &str = "fixture-key";

    #[test]
    fn new_receipts_are_salted_portable_and_bound_to_key_and_address() {
        let first = binding(BASE, KEY).unwrap();
        let second = binding(BASE, KEY).unwrap();
        assert!(first.starts_with(PREFIX));
        assert_ne!(first, second);
        assert!(verifies(&first, &format!("{BASE}/"), KEY));
        assert!(verifies(&first, BASE, KEY));
        assert!(verifies(&second, BASE, KEY));
        assert!(!verifies(&first, "https://fixture.test/b", KEY));
        assert!(!verifies(&first, BASE, "fixture-other"));
        assert!(!verifies(&first[1..], BASE, KEY));
        assert!(!verifies(&format!("{PREFIX}{}", "!".repeat(64)), BASE, KEY));
    }

    #[test]
    fn existing_receipts_still_verify_without_rewriting() {
        let legacy = "4761ca38a3115bd5ee2207d0e94c70f2bd331aa29a5981e7a58c8c8fe6fe79f3";
        assert!(verifies(legacy, "https://fixture.test/a/", KEY));
        assert!(!verifies(legacy, BASE, "fixture-other"));
    }

    #[test]
    fn argon2id1_wire_vector_remains_compatible() {
        // Independent Argon2id v19 vector with a fixed test salt (00..0f).
        let saved = "argon2id1:AAECAwQFBgcICQoLDA0OD18hxO5IfgXbNmjCm3DvASZG--zRIE5oi39sCArwNQuk";
        assert!(verifies(saved, BASE, KEY));
    }
}
