// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

/// What Explorer, antivirus programs and a signature say about the program.
fn main() {
    static_vcruntime::metabuild();
    println!("cargo:rerun-if-changed=../app/icons/icon.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    let windows = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if !windows {
        return;
    }
    let mut about = tauri_winres::WindowsResource::new();
    about
        .set_icon("../app/icons/icon.ico")
        .set_manifest(include_str!("app.manifest"))
        .set("ProductName", "Windows All-in-One Utility")
        .set("FileDescription", "Utility Updater")
        .set("CompanyName", "Tahsan Ahmed Rafat")
        .set("OriginalFilename", "utility-updater.exe")
        .set("InternalName", "utility-updater")
        .set(
            "LegalCopyright",
            "Copyright 2026 Tahsan Ahmed Rafat and contributors, Apache-2.0",
        );
    if let Err(error) = about.compile() {
        // It works without, for those who build without the resource compiler.
        println!("cargo:warning=no version information: {error}");
    }
}
