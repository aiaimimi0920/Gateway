fn main() {
    // build.rs runs on the host; only the target determines the binary format.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        println!("cargo:rerun-if-changed=build.rs");
        return;
    }
    println!("cargo:rerun-if-changed=build_support/windows.rc");
    println!("cargo:rerun-if-changed=apps/desktop/src-tauri/icons/icon.ico");
    // Suppress missing crypto.pdb probes (LNK4099) from prebuilt BoringSSL objects on MSVC/lld-link.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/IGNORE:4099");
    }
    // Only the headless EXE owns this resource; Web UI embedding lives in crates/gateway-embedded-ui.
    #[cfg(not(test))]
    embed_resource::compile_for(
        "build_support/windows.rc",
        ["gateway"],
        embed_resource::NONE,
    )
    .manifest_required()
    .expect("failed to embed the shared Gateway Windows icon");
}
