//! Locates the prebuilt SpiderMonkey MSVC static libraries described by
//! `spidermonkey.lock.json` and emits link directives for them.
//!
//! Resolution order: `GATEWAY_SPIDERMONKEY_DIR` → `<target>/spidermonkey/<version>/`
//! cache → verified download of the locked release archive (online builds only).
//! Unlinked builds are limited to unsupported targets and explicitly offline
//! local debug builds with an absent cache. Invalid artifacts are always fatal.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod build_policy;

const LOCK_FILE: &str = "spidermonkey.lock.json";
const DIR_ENV: &str = "GATEWAY_SPIDERMONKEY_DIR";
const OFFLINE_ENV: &str = "CARGO_NET_OFFLINE";

struct Lock {
    version: String,
    url: String,
    sha256: String,
    libs: BTreeMap<String, String>,
    system_libs: Vec<String>,
}

fn main() {
    println!("cargo::rustc-check-cfg=cfg(waa_unlinked)");
    println!("cargo::rerun-if-changed={LOCK_FILE}");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build_policy.rs");
    println!("cargo::rerun-if-env-changed=CI");
    println!("cargo::rerun-if-env-changed=GITHUB_ACTIONS");
    println!("cargo::rerun-if-env-changed=RUNNER_TEMP");
    println!("cargo::rerun-if-env-changed=GATEWAY_BUILD_KIND");
    println!("cargo::rerun-if-env-changed={DIR_ENV}");
    println!("cargo::rerun-if-env-changed={OFFLINE_ENV}");
    println!("cargo::rerun-if-env-changed=CARGO_TARGET_DIR");
    let lock = read_lock();
    if !is_msvc_x64() {
        return unlinked("only x86_64-pc-windows-msvc links SpiderMonkey");
    }
    match resolve(&lock) {
        Ok(Some(dir)) => emit_link(&lock, &dir),
        Ok(None) => unlinked("offline local debug build and no SpiderMonkey cache"),
        Err(reason) => panic!("gateway-aistudio-waa cannot link SpiderMonkey: {reason}"),
    }
}

fn is_msvc_x64() -> bool {
    let var = |name: &str| env::var(name).unwrap_or_default();
    var("CARGO_CFG_TARGET_OS") == "windows"
        && var("CARGO_CFG_TARGET_ARCH") == "x86_64"
        && var("CARGO_CFG_TARGET_ENV") == "msvc"
}

fn unlinked(reason: &str) {
    println!("cargo::warning=gateway-aistudio-waa built without SpiderMonkey: {reason}; WAA proofs will fail at runtime");
    println!("cargo::rustc-cfg=waa_unlinked");
}

fn read_lock() -> Lock {
    let text = fs::read_to_string(LOCK_FILE).expect("read spidermonkey.lock.json");
    let value: serde_json::Value =
        serde_json::from_str(&text).expect("parse spidermonkey.lock.json");
    let text_field = |name: &str| value[name].as_str().unwrap_or_default().trim().to_string();
    let lock = Lock {
        version: text_field("version"),
        url: text_field("url"),
        sha256: text_field("sha256").to_ascii_lowercase(),
        libs: serde_json::from_value(value["libSha256"].clone()).expect("invalid libSha256"),
        system_libs: serde_json::from_value(value["systemLibs"].clone())
            .expect("invalid systemLibs"),
    };
    // The version becomes a cache directory name, so it must not traverse paths.
    let safe = |name: &str| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    };
    assert!(
        safe(&lock.version) && lock.version != "." && lock.version != "..",
        "invalid lock version"
    );
    assert!(lock.url.starts_with("https://"), "invalid lock URL");
    let valid_digest =
        |digest: &str| digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit());
    assert!(valid_digest(&lock.sha256), "invalid archive SHA-256");
    assert!(
        lock.libs
            .keys()
            .map(String::as_str)
            .eq(["aistudio_mozjs_shim", "js_static", "jsrust"])
            && lock.libs.values().all(|hash| valid_digest(hash))
            && !lock.system_libs.is_empty()
            && lock.system_libs.iter().all(|name| safe(name)),
        "invalid lock library list or SHA-256"
    );
    lock
}

fn resolve(lock: &Lock) -> Result<Option<PathBuf>, String> {
    if let Some(dir) = env::var_os(DIR_ENV).filter(|value| !value.is_empty()) {
        let dir = PathBuf::from(dir);
        // An explicit override that is wrong must fail loudly instead of silently unlinking.
        assert!(dir.is_absolute(), "{DIR_ENV} must be an absolute directory");
        check_libs(lock, &dir)?;
        return Ok(Some(dir));
    }
    // Rust cache pruning can retain the version directory without the native
    // libraries. Keep Actions downloads job-local, outside every Cargo target.
    let actions = env::var("GITHUB_ACTIONS").is_ok_and(|value| value == "true");
    let root = if actions {
        env::var_os("RUNNER_TEMP")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .ok_or("GitHub Actions requires an absolute RUNNER_TEMP")?
    } else {
        target_dir()?
    };
    let cache = root.join("spidermonkey").join(&lock.version);
    if cache
        .try_exists()
        .map_err(|error| format!("inspect cache: {error}"))?
    {
        check_libs(lock, &cache)?;
        return Ok(Some(cache));
    }
    if let Some(manifest) = env::var_os("CARGO_MANIFEST_DIR")
        .filter(|_| !actions)
        .map(PathBuf::from)
    {
        if let Some(workspace_root) = manifest.parent().and_then(Path::parent) {
            let shared = workspace_root
                .join("target")
                .join("spidermonkey")
                .join(&lock.version);
            if shared != cache
                && shared
                    .try_exists()
                    .map_err(|error| format!("inspect shared cache: {error}"))?
            {
                check_libs(lock, &shared)?;
                return Ok(Some(shared));
            }
        }
    }
    if env::var(OFFLINE_ENV).is_ok_and(|value| value == "true") {
        let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?);
        if build_policy::allow_offline_stub(
            &out,
            env::var_os("CI").is_some(),
            env::var_os("GATEWAY_BUILD_KIND").is_some(),
        ) {
            println!("cargo::rerun-if-changed={}", cache.display());
            return Ok(None);
        }
        return Err("offline build and the locked release is not cached".into());
    }
    download(lock, &cache)?;
    Ok(Some(cache))
}

/// Verify cached/overridden libraries against the repository lock, not the
/// mutable receipt in the same directory as the libraries.
fn check_libs(lock: &Lock, dir: &Path) -> Result<(), String> {
    for (name, expected) in &lock.libs {
        let file = dir.join("lib").join(format!("{name}.lib"));
        let input =
            fs::File::open(&file).map_err(|error| format!("open {}: {error}", file.display()))?;
        build_policy::verify_digest(input, expected)
            .map_err(|error| format!("{}: {error}", file.display()))?;
    }
    Ok(())
}

/// Derives the workspace target directory from `OUT_DIR`
/// (`<target>[/<triple>]/<profile>/build/<pkg>-<hash>/out`).
fn target_dir() -> Result<PathBuf, String> {
    if let Some(dir) = env::var_os("CARGO_TARGET_DIR").filter(|value| !value.is_empty()) {
        let dir = PathBuf::from(dir);
        if dir.is_absolute() {
            return Ok(dir);
        }
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?);
    let build = out
        .ancestors()
        .find(|path| path.file_name().is_some_and(|name| name == "build"));
    let mut dir = build
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or("unexpected OUT_DIR layout")?;
    let triple = env::var("TARGET").unwrap_or_default();
    if dir.file_name().is_some_and(|name| name == triple.as_str()) {
        dir = dir.parent().ok_or("unexpected OUT_DIR layout")?;
    }
    Ok(dir.to_path_buf())
}

fn system_tool(name: &str) -> Result<PathBuf, String> {
    let root = env::var_os("SystemRoot").ok_or("SystemRoot is not set")?;
    let tool = PathBuf::from(root).join("System32").join(name);
    tool.is_file()
        .then_some(tool)
        .ok_or_else(|| format!("{name} not found in System32"))
}

/// Downloads, verifies and extracts the archive. Extraction happens in a
/// sibling staging directory that is renamed into place, so an interrupted
/// build never leaves a half-populated cache that `check_libs` would accept.
fn download(lock: &Lock, cache: &Path) -> Result<(), String> {
    let parent = cache.parent().ok_or("invalid cache directory")?;
    fs::create_dir_all(parent).map_err(|error| format!("create cache parent: {error}"))?;
    let stamp = format!("{}-{}", lock.version, std::process::id());
    let archive = parent.join(format!(".download-{stamp}.zip"));
    let staging = parent.join(format!(".staging-{stamp}"));
    let result = fetch_and_extract(lock, &archive, &staging).and_then(|root| {
        check_libs(lock, &root)?;
        fs::rename(&root, cache).or_else(|error| {
            // Another build may have populated the cache concurrently.
            check_libs(lock, cache).map_err(|_| format!("install cache: {error}"))
        })
    });
    let _ = fs::remove_file(&archive);
    let _ = fs::remove_dir_all(&staging);
    result
}

fn fetch_and_extract(lock: &Lock, archive: &Path, staging: &Path) -> Result<PathBuf, String> {
    let curl = system_tool("curl.exe")?;
    let status = Command::new(curl)
        .args([
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--proto",
            "=https",
            "--max-time",
            "900",
            "--output",
        ])
        .arg(archive)
        .arg(&lock.url)
        .status()
        .map_err(|error| format!("run curl.exe: {error}"))?;
    if !status.success() {
        return Err(format!("curl.exe failed with {status}"));
    }
    let input = fs::File::open(archive).map_err(|error| format!("open archive: {error}"))?;
    build_policy::verify_digest(input, &lock.sha256)
        .map_err(|error| format!("archive: {error}"))?;
    let _ = fs::remove_dir_all(staging);
    fs::create_dir_all(staging).map_err(|error| format!("create staging: {error}"))?;
    let status = Command::new(system_tool("tar.exe")?)
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(staging)
        .status()
        .map_err(|error| format!("run tar.exe: {error}"))?;
    if !status.success() {
        return Err(format!("tar.exe failed with {status}"));
    }
    archive_root(staging)
}

/// Accepts archives with `lib/` at the root or inside one top-level folder.
fn archive_root(staging: &Path) -> Result<PathBuf, String> {
    if staging.join("lib").is_dir() {
        return Ok(staging.to_path_buf());
    }
    let entries: Vec<PathBuf> = fs::read_dir(staging)
        .map_err(|error| format!("list staging: {error}"))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    match entries.as_slice() {
        [only] if only.join("lib").is_dir() => Ok(only.clone()),
        _ => Err("archive has no lib/ directory".into()),
    }
}

fn emit_link(lock: &Lock, dir: &Path) {
    let lib_dir = dir.join("lib");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR missing"));
    stage_jsrust(
        &lib_dir.join("jsrust.lib"),
        &out_dir.join("jsrust_host.lib"),
    )
    .unwrap_or_else(|error| panic!("gateway-aistudio-waa stage jsrust.lib failed: {error}"));
    println!("cargo::rustc-link-search=native={}", out_dir.display());
    println!("cargo::rustc-link-search=native={}", lib_dir.display());
    for name in lock.libs.keys() {
        println!(
            "cargo::rerun-if-changed={}",
            lib_dir.join(format!("{name}.lib")).display()
        );
        let linked = if name == "jsrust" {
            "jsrust_host"
        } else {
            name.as_str()
        };
        println!("cargo::rustc-link-lib=static={linked}");
    }
    for name in &lock.system_libs {
        println!("cargo::rustc-link-lib=dylib={name}");
    }
}

/// Mozilla builds `jsrust.lib` as a Rust `staticlib`, embedding a dummy
/// `rust_eh_personality` stub that collides with our own `libstd` at link time.
/// Renaming the NUL-delimited symbol in a staged copy preserves COFF archive
/// offsets and sorted symbol directory order without mutating the cached asset.
fn stage_jsrust(src: &Path, dst: &Path) -> Result<(), String> {
    const NEEDLE: &[u8] = b"\0rust_eh_personality\0";
    const REPLACEMENT: &[u8] = b"\0rust_eh_personalit0\0";
    let mut bytes = fs::read(src).map_err(|error| format!("read {}: {error}", src.display()))?;
    let mut cursor = 0;
    while let Some(offset) = bytes[cursor..]
        .windows(NEEDLE.len())
        .position(|window| window == NEEDLE)
    {
        let start = cursor + offset;
        bytes[start..start + REPLACEMENT.len()].copy_from_slice(REPLACEMENT);
        cursor = start + REPLACEMENT.len() - 1;
    }
    fs::write(dst, bytes).map_err(|error| format!("write {}: {error}", dst.display()))
}
