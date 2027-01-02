//! (Rust) what this PC has (for the brain that fits it), and PDFs read in a process of their own.
use std::path::Path;
use zenko_desktop::pcfit::{Pc, best_gpu};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// the graphics cards Windows has a driver for: (name, its own memory)
fn cards() -> Vec<(String, f64)> {
    use windows_sys::Win32::System::Registry::*;
    let get = |key: &[u16], name: &str| -> Option<Vec<u8>> {
        let n = wide(name);
        let mut b = vec![0u8; 1024];
        let mut sz = b.len() as u32;
        let rc = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), n.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), b.as_mut_ptr() as _, &mut sz) };
        (rc == 0).then(|| { b.truncate(sz as usize); b })
    };
    let mut out = vec![];
    for i in 0..16 {
        let k = wide(&format!("SYSTEM\\CurrentControlSet\\Control\\Class\\{{4d36e968-e325-11ce-bfc1-08002be10318}}\\{i:04}"));
        let Some(n) = get(&k, "DriverDesc") else { continue };
        let n: Vec<u16> = n.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        let num = |b: Vec<u8>| b.iter().take(8).rev().fold(0u64, |a, x| a << 8 | *x as u64) as f64;
        let m = get(&k, "HardwareInformation.qwMemorySize").or_else(|| get(&k, "HardwareInformation.MemorySize")).map_or(0.0, num);
        out.push((String::from_utf16_lossy(&n), m));
    }
    out
}

pub fn read() -> Pc {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe { GlobalMemoryStatusEx(&mut m) };
    // Ollama keeps its models in the user's folder unless told otherwise
    let at = std::env::var("OLLAMA_MODELS").ok().filter(|p| Path::new(p).is_dir())
        .or_else(|| std::env::var("USERPROFILE").ok()).unwrap_or_else(|| "C:\\".into());
    let (mut free, p) = (0u64, wide(&at));
    unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(p.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    Pc { ram: m.ullTotalPhys as f64, free: m.ullAvailPhys as f64, cores: std::thread::available_parallelism().map_or(2, |n| n.get()) as _,
         gpu: best_gpu(&cards()), disk: free as f64 }
}

/// `ZenkoRust.exe --pdftext <pdf> <out.json>`: the pages' words written to a file. True when that was asked
pub fn pdf_child() -> bool {
    let a: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if a.len() != 4 || a[1] != "--pdftext" {
        return false;
    }
    std::panic::set_hook(Box::new(|_| {}));
    let r = std::fs::read(&a[2]).map_err(|e| e.to_string()).and_then(|b| zenko_desktop::recall::pdf_pages(&b));
    let j = match r {
        Ok(p) => serde_json::json!({ "pages": p }),
        Err(e) => serde_json::json!({ "error": e }),
    };
    let _ = std::fs::write(&a[3], j.to_string());
    true
}

/// a PDF's pages, read by a second Zenko that may crash or hang without taking her along
pub fn pdf_pages(p: &Path) -> Result<Vec<String>, String> {
    use std::os::windows::process::CommandExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let out = zenko_desktop::voice::ext_dir("pdf_tmp").join(format!("{}_{}.json", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut c = std::process::Command::new(exe).arg("--pdftext").arg(p).arg(&out)
        .creation_flags(crate::voicehost::NO_WINDOW | 0x4000).spawn().map_err(|e| e.to_string())?;
    let t = std::time::Instant::now();
    let done = loop {
        match c.try_wait() {
            Ok(Some(_)) => break true,
            Ok(None) if t.elapsed().as_secs() < 180 => std::thread::sleep(std::time::Duration::from_millis(40)),
            _ => {
                let _ = c.kill();
                let _ = c.wait();
                break false;
            }
        }
    };
    let j: Option<serde_json::Value> = std::fs::read(&out).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let _ = std::fs::remove_file(&out);
    match j {
        Some(j) if j["pages"].is_array() => Ok(j["pages"].as_array().unwrap().iter().map(|p| p.as_str().unwrap_or("").to_string()).collect()),
        Some(j) => Err(j["error"].as_str().unwrap_or("I couldn't read it").to_string()),
        None if !done => Err("it took too long to read".into()),
        None => Err("this PDF is broken or protected".into()),
    }
}

/// a found page shown: a PDF in Edge at its page, anything else in its own app
pub fn open_page(path: &str, page: u32) {
    if path.to_lowercase().ends_with(".pdf") {
        let mut u = String::from("file:///");
        for b in path.replace('\\', "/").bytes() {
            match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'.' | b'-' | b'_' | b'~' | b'(' | b')' => u.push(b as char),
                _ => u += &format!("%{b:02X}"),
            }
        }
        let (verb, exe, arg) = (wide("open"), wide("msedge.exe"), wide(&format!("\"{u}#page={}\"", page.max(1))));
        let r = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), exe.as_ptr(), arg.as_ptr(), std::ptr::null(),
                                                         windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL)
        };
        if r as isize > 32 {
            return;
        }
    }
    crate::toolwins::open_url(path);
}
