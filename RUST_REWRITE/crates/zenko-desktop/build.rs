fn main() {
    // Puts Zenko's icon (resource id 1) and version info into ZenkoRust.exe, so Explorer, the taskbar,
    // shortcuts and "Apps & features" all show her. Works for MSVC (rc.exe) and for GNU / cross builds
    // (x86_64-w64-mingw32-windres). A build without a resource compiler still succeeds, with a warning.
    println!("cargo:rerun-if-changed=../../assets/icons/zenko.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("../../assets/icons/zenko.ico", "1");
        res.set("ProductName", "Zenko");
        res.set("FileDescription", "Zenko, your fox focus buddy");
        res.set("CompanyName", "Zenko");
        if let Err(e) = res.compile() {
            println!("cargo:warning=no icon embedded in ZenkoRust.exe: {e}");
        }
    }
}
