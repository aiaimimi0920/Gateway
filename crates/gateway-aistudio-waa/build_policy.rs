use std::{io, path::Path};

use sha2::{Digest, Sha256};

/// PROFILE may be "debug" for a custom profile that inherits dev. Inspect the
/// actual <profile>/build/<package-hash>/out, and deny unfamiliar layouts.
pub fn allow_offline_stub(out: &Path, ci: bool, packaged: bool) -> bool {
    !ci && !packaged
        && out.ends_with("out")
        && out
            .ancestors()
            .nth(2)
            .is_some_and(|p| p.ends_with("debug/build"))
}

pub fn verify_digest(mut input: impl io::Read, expected: &str) -> Result<(), String> {
    let mut digest = Sha256::new();
    io::copy(&mut input, &mut digest).map_err(|error| format!("read: {error}"))?;
    let actual = hex::encode(digest.finalize());
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch: expected {expected}, got {actual}"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_stub_only_for_local_debug_without_package_kind() {
        let debug = Path::new("target/debug/build/waa-hash/out");
        assert!(allow_offline_stub(debug, false, false));
        assert!(!allow_offline_stub(debug, true, false));
        assert!(!allow_offline_stub(debug, false, true));
        for path in [
            "target/release/build/waa/out",
            "target/devtest/build/waa/out",
            "debug/out",
        ] {
            assert!(!allow_offline_stub(Path::new(path), false, false));
        }
    }

    #[test]
    fn changed_archive_or_library_is_not_a_cache_miss() {
        let expected = hex::encode(Sha256::digest(b"library"));
        assert!(verify_digest(&b"library"[..], &expected).is_ok());
        assert!(verify_digest(&b"changed"[..], &expected)
            .unwrap_err()
            .contains("SHA-256 mismatch"));
    }
}
