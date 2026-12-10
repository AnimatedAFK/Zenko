fn main() {
    // Puts the torii icon and version info into ZenkoBrowser.exe (only when building on Windows with MSVC).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
        && cfg!(windows)
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/zenko_browser.ico", "1");
        res.set("ProductName", "Zenko Browser");
        res.set("FileDescription", "Zenko Browser");
        let _ = res.compile();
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
