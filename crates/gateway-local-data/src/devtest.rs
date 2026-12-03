//! Compile-time build-kind marker and strictly opt-in hand-test isolation.
//! Normal and default devtest binaries share identical .ng data resolution.
use std::io;
use std::path::{Path, PathBuf};

pub fn devtest_build() -> bool {
    option_env!("GATEWAY_BUILD_KIND") == Some("devtest") || isolated_build()
}

pub fn isolated_build() -> bool {
    option_env!("GATEWAY_DEVTEST_ISOLATED") == Some("1")
}

pub fn default_api_port() -> u16 {
    4200
}

pub(crate) fn resolve_root(
    executable: &Path,
    home: Option<&Path>,
    explicit: Option<&Path>,
    isolated: bool,
) -> io::Result<PathBuf> {
    if !isolated || explicit.is_some() {
        return super::resolve(executable, home, explicit);
    }
    // Only explicit -Isolated builds ignore portable/live .ng roots.
    home.filter(|path| path.is_absolute())
        .map(|path| path.join(".ng-devtest-4300"))
        .ok_or_else(|| io::Error::other("Cannot resolve the current user's home directory"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_devtest_uses_standard_ng_root_while_opt_in_isolated_uses_sandbox() {
        let home = std::env::temp_dir();
        let executable = home.join("fixture-package-nonexistent-ng/gateway.exe");
        assert_eq!(
            resolve_root(&executable, Some(&home), None, false).unwrap(),
            home.join(".ng")
        );
        assert_eq!(
            resolve_root(&executable, Some(&home), None, true).unwrap(),
            home.join(".ng-devtest-4300")
        );
        let explicit = home.join("isolated-test-data");
        assert_eq!(
            resolve_root(&executable, Some(&home), Some(&explicit), true).unwrap(),
            explicit
        );
        assert!(resolve_root(&executable, Some(&home), Some(Path::new("relative")), true).is_err());
        assert_eq!(default_api_port(), 4200);
    }
}
