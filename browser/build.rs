fn main() {
    // Puts the icon (resource id 1) and version info into ZenkoBrowser.exe: MSVC (rc.exe) and GNU / cross builds
    // (x86_64-w64-mingw32-windres) alike. Before 0.5.2 only MSVC-on-Windows builds got it, so the cross-built
    // exes had no icon at all (blank exe, shortcut, taskbar and window icon, since win_icon() loads resource 1).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/zenko_browser.ico", "1");
        res.set("ProductName", "Zenko Browser");
        res.set("FileDescription", "Zenko Browser");
        if let Err(e) = res.compile() {
            println!("cargo:warning=no icon embedded in ZenkoBrowser.exe: {e}");
        }
    }
    // GNU builds: an empty libWebView2Loader.dll.a found before Microsoft's import library, so the exe doesn't import
    // WebView2Loader.dll at all (src/wv2loader.rs loads an embedded copy when WebView2 is first used).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("wv2shim");
        let _ = std::fs::create_dir_all(&out);
        let _ = std::fs::write(out.join("libWebView2Loader.dll.a"), b"!<arch>\n");
        println!("cargo:rustc-link-search=native={}", out.display());
    }
    println!("cargo:rerun-if-changed=assets/zenko_browser.ico");
    println!("cargo:rerun-if-changed=ui");
}
