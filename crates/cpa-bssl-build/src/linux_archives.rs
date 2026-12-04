//! Keep Linux BoringSSL archive names disjoint from the OpenSSL dynamic lookup.
use std::{fs, path::Path};

pub(super) fn emit(source: &Path, platform_subdir: &str, out: &Path) {
    let source = source.join("build");
    let isolated = out.join("gateway-cpa-bssl-link");
    fs::create_dir_all(&isolated).expect("create isolated BoringSSL link directory");
    for lib in ["crypto", "ssl"] {
        let filename = format!("lib{lib}.a");
        let archive = [
            source.join(lib).join(platform_subdir).join(&filename),
            source.join(platform_subdir).join(&filename),
            source.join(&filename),
        ]
        .into_iter()
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("missing CPA BoringSSL archive {filename} in {source:?}"));
        let alias = format!("gateway_cpa_bssl_{lib}");
        fs::copy(&archive, isolated.join(format!("lib{alias}.a")))
            .unwrap_or_else(|error| panic!("stage CPA BoringSSL archive {archive:?}: {error}"));
        println!("cargo:rustc-link-lib=static={alias}");
    }
    // Deliberately do not emit any directory containing libssl.a or libcrypto.a.
    println!("cargo:rustc-link-search=native={}", isolated.display());
}
