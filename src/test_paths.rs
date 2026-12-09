//! Path ownership for repository-local synthetic and opt-in test data.
use std::path::Path;

#[cfg(windows)]
pub(crate) fn repo_scratch() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(".tmp")
}

pub(crate) fn assert_evidence_root(root: &Path) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let scratch = repo.join(".tmp");
    assert_eq!(scratch.canonicalize().unwrap(), scratch);
    let actual = root
        .canonicalize()
        .expect("create the evidence directory first");
    assert!(actual != scratch && actual.starts_with(&scratch));
}
