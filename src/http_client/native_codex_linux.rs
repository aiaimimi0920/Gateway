//! Avoid parsing the system CA bundle for every accepted HTTP connection.
//! Keep reqwest pools, proxy selection, cookies and recovery generations per owner.
use native_tls::TlsConnector;
use parking_lot::Mutex;
use std::os::unix::fs::MetadataExt;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    device: u64,
    inode: u64,
    changed: (i64, i64),
}

fn stamp(path: &str, directory: bool) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    if (directory && !meta.is_dir()) || (!directory && !meta.is_file()) {
        return None;
    }
    Some(Stamp {
        device: meta.dev(),
        inode: meta.ino(),
        changed: (meta.ctime(), meta.ctime_nsec()),
    })
}

// Restrict reuse to the standard Debian layout where OpenSSL and native-tls's
// additional openssl-probe lookup resolve to the same bundle and directory.
// These paths are invalidation signals only; never replace native verification.
fn system_roots() -> Option<[Stamp; 2]> {
    if ["SSL_CERT_DIR", "SSL_CERT_FILE", "OPENSSL_CONF"]
        .iter()
        .any(|key| std::env::var_os(key).is_some())
        || ["/etc/pki/tls/certs", "/etc/security/certificates"]
            .iter()
            .any(|path| std::path::Path::new(path).try_exists().unwrap_or(true))
    {
        return None;
    }
    let file = stamp("/etc/ssl/certs/ca-certificates.crt", false)?;
    let dir = stamp("/etc/ssl/certs", true)?;
    (file == stamp("/usr/lib/ssl/cert.pem", false)? && dir == stamp("/usr/lib/ssl/certs", true)?)
        .then_some([file, dir])
}

struct Entry {
    roots: [Stamp; 2],
    created: Instant,
    tls: TlsConnector,
}

static CACHE: Mutex<Option<Entry>> = Mutex::new(None);

fn connector() -> Option<TlsConnector> {
    // Only called on a pool miss. Single-flight the expensive OpenSSL setup;
    // do not hold this lock across DNS, a handshake or any other network I/O.
    let mut cache = CACHE.lock();
    let roots = system_roots();
    if let Some(entry) = cache.as_ref() {
        // Bound reuse even for individual hashed CA file changes that do not
        // update the directory or bundle. Never fall back to a stale entry.
        if Some(entry.roots) == roots && entry.created.elapsed() < Duration::from_secs(60) {
            return Some(entry.tls.clone());
        }
    }
    *cache = None;
    let roots = roots?;
    // reqwest 0.12.28 without native-tls-alpn uses this exact default builder.
    // On Linux native-tls 0.2.18 creates fresh SSL objects without setting a
    // prior session. No TLS session or HTTP connection is checked out here.
    let tls = TlsConnector::new().ok()?;
    if system_roots() != Some(roots) {
        return None;
    }
    *cache = Some(Entry {
        roots,
        created: Instant::now(),
        tls: tls.clone(),
    });
    Some(tls)
}

pub(super) fn configure(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    match connector() {
        Some(tls) => builder.use_preconfigured_tls(tls),
        None => builder.use_native_tls(),
    }
}
