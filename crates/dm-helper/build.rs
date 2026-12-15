//! Embeds dm-helper's `requireAdministrator` manifest (ARCHITECTURE.md 4.3) and limits
//! the loader's search for the executable's own imports to System32.

fn main() {
    println!("cargo:rerun-if-changed=dm-helper.rc");
    println!("cargo:rerun-if-changed=dm-helper.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // The manifest comes from the resource only; the linker must not add its own.
    println!("cargo:rustc-link-arg-bin=dm-helper=/MANIFEST:NO");
    // LOAD_LIBRARY_SEARCH_SYSTEM32 for the loader's resolution of static imports.
    println!("cargo:rustc-link-arg-bin=dm-helper=/DEPENDENTLOADFLAG:0x800");
    embed_resource::compile_for("dm-helper.rc", ["dm-helper"], embed_resource::NONE)
        .manifest_required()
        .expect("the dm-helper manifest resource must compile");
}
