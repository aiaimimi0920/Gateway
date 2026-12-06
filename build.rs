fn main() {
    println!("cargo:rerun-if-changed=build_support/windows.rc");
    println!("cargo:rerun-if-changed=apps/desktop/src-tauri/icons/icon.ico");
    // Suppress missing crypto.pdb probes (LNK4099) from prebuilt BoringSSL objects on MSVC/lld-link.
    #[cfg(target_env = "msvc")]
    println!("cargo:rustc-link-arg=/IGNORE:4099");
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
