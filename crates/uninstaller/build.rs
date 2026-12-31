// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

fn main() {
    static_vcruntime::metabuild();
    println!("cargo:rerun-if-changed=app.manifest");
    let windows = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if windows {
        let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        // For the tests, too: without it Windows can't even load them.
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{folder}\\app.manifest");
        // What Explorer, antivirus programs and a signature say about the program.
        let mut about = tauri_winres::WindowsResource::new();
        about
            .set_icon("../app/icons/icon.ico")
            .set("ProductName", "Windows All-in-One Utility")
            .set("FileDescription", "Utility Uninstaller")
            .set("CompanyName", "Tahsan Ahmed Rafat")
            .set("OriginalFilename", "utility-uninstaller.exe")
            .set("InternalName", "utility-uninstaller")
            .set(
                "LegalCopyright",
                "Copyright 2026 Tahsan Ahmed Rafat and contributors, Apache-2.0",
            );
        if let Err(error) = about.compile() {
            println!("cargo:warning=no version information: {error}");
        }
    }
}
