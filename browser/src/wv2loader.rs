//! Single-exe WebView2 for GNU (cross-compiled) builds. The MSVC build links Microsoft's static loader, but the GNU
//! toolchain can only import WebView2Loader.dll, and Windows then refuses to start the exe when that dll isn't beside
//! it. Here the five loader functions webview2-com imports are defined by us (their `__imp_` pointers), so the dll
//! import disappears; on first use the loader (embedded below) is written to %LOCALAPPDATA%\ZenkoBrowser and loaded.
#![allow(non_upper_case_globals, non_snake_case)]
use std::ffi::c_void;
use std::sync::OnceLock;

static DLL: &[u8] = include_bytes!("../assets/WebView2Loader.dll");
const E_FAIL: i32 = 0x8000_4005u32 as i32;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
}

fn module() -> usize {
    static M: OnceLock<usize> = OnceLock::new();
    *M.get_or_init(|| {
        let base = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let dir = base.join("ZenkoBrowser");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("WebView2Loader.dll");
        if std::fs::metadata(&p).map(|m| m.len() != DLL.len() as u64).unwrap_or(true) {
            let tmp = dir.join("WebView2Loader.dll.tmp");
            if std::fs::write(&tmp, DLL).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
        let w: Vec<u16> = p.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
        unsafe { LoadLibraryW(w.as_ptr()) as usize }
    })
}

fn proc(name: &[u8]) -> *mut c_void {
    let m = module();
    if m == 0 {
        return std::ptr::null_mut();
    }
    unsafe { GetProcAddress(m as *mut c_void, name.as_ptr()) }
}

type P = *const u16;
macro_rules! shim {
    ($imp:ident, $name:ident, $cname:literal, ($($a:ident : $t:ty),*)) => {
        unsafe extern "system" fn $name($($a: $t),*) -> i32 {
            let f = proc(concat!($cname, "\0").as_bytes());
            if f.is_null() {
                return E_FAIL;
            }
            let f: unsafe extern "system" fn($($t),*) -> i32 = std::mem::transmute(f);
            f($($a),*)
        }
        #[no_mangle]
        #[used]
        pub static $imp: unsafe extern "system" fn($($t),*) -> i32 = $name;
    };
}

shim!(__imp_CompareBrowserVersions, compare_browser_versions, "CompareBrowserVersions", (a: P, b: P, r: *mut i32));
shim!(__imp_CreateCoreWebView2Environment, create_env, "CreateCoreWebView2Environment", (h: *mut c_void));
shim!(__imp_CreateCoreWebView2EnvironmentWithOptions, create_env_opts, "CreateCoreWebView2EnvironmentWithOptions",
      (folder: P, data: P, opts: *mut c_void, h: *mut c_void));
shim!(__imp_GetAvailableCoreWebView2BrowserVersionString, version_string, "GetAvailableCoreWebView2BrowserVersionString",
      (folder: P, out: *mut *mut u16));
shim!(__imp_GetAvailableCoreWebView2BrowserVersionStringWithOptions, version_string_opts,
      "GetAvailableCoreWebView2BrowserVersionStringWithOptions", (folder: P, opts: *mut c_void, out: *mut *mut u16));
