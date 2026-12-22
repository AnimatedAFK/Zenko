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
        // Windows only gives child windows see-through layers (the living wallpaper needs one on Windows 11) to apps
        // that say they know Windows 8 and later; the ids are Windows 8, 8.1 and 10/11
        res.set_manifest(r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/>
    <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
</assembly>"#);
        if let Err(e) = res.compile() {
            println!("cargo:warning=no icon embedded in ZenkoRust.exe: {e}");
        }
    }
}
