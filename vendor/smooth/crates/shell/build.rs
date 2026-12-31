//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    static_vcruntime::metabuild();
    println!("cargo:rerun-if-changed=res");
    println!("cargo:rerun-if-env-changed=UTILITY_EDITION");
    let name = if std::env::var("UTILITY_EDITION").is_ok_and(|e| e == "store") { "Desktop Utility & Widgets" } else { "Windows All-in-One Utility" };
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/smooth.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", name)
        .set("FileDescription", "Utility Widgets")
        .set("CompanyName", "Tahsan Ahmed Rafat")
        .set("Comments", "A changed copy of Smooth by fursonek, https://github.com/fursonek/smooth")
        .set("OriginalFilename", "utility-widgets.exe")
        .set("InternalName", "utility-widgets")
        .set("LegalCopyright", &format!("Smooth contributors, GPL-3.0; changed for {name}"));
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
