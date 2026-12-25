//! zenko.py Speaker + SapiVoice: Windows' built-in speech engine (SAPI ISpVoice through its raw vtable, like the
//! ctypes code), on a background thread, and `piper:` natural voices through zenko.py's PIPER_WORKER helper run with
//! the PC's own Python (as zenko.py does even when it runs as Zenko.exe).

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, CoCreateInstance, CoInitializeEx,
                                      CoTaskMemFree};
use windows_sys::core::GUID;

const CLSID_SPVOICE: GUID = GUID::from_u128(0x96749377_3391_11D2_9EE3_00C04F797396);
const IID_ISPVOICE: GUID = GUID::from_u128(0x6C44DF74_72B9_4992_A1EC_EF996E0422D4);
const CLSID_CAT: GUID = GUID::from_u128(0xA910187F_0C7A_45AC_92CC_59EDAFB77B53);
const IID_CAT: GUID = GUID::from_u128(0x2D3D3845_39AF_4850_BBF9_40B49780011D);
const VOICE_KEYS: [&str; 2] = [r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Speech\Voices",
                               r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Speech_OneCore\Voices"];

type P = *mut c_void;

unsafe fn vt(obj: P, i: usize) -> *const c_void {
    unsafe { *(*(obj as *const *const *const c_void)).add(i) }
}

unsafe fn release(obj: P) {
    if !obj.is_null() {
        let f: unsafe extern "system" fn(P) -> u32 = unsafe { std::mem::transmute(vt(obj, 2)) };
        unsafe { f(obj) };
    }
}

unsafe fn create(clsid: &GUID, iid: &GUID) -> Option<P> {
    let mut o: P = std::ptr::null_mut();
    let hr = unsafe { CoCreateInstance(clsid, std::ptr::null_mut(), CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER, iid, &mut o) };
    (hr == 0 && !o.is_null()).then_some(o)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// _sapi_tokens: [(short name, token)] for every voice, SAPI then OneCore; the caller releases them
unsafe fn tokens() -> Vec<(String, P)> {
    let mut out: Vec<(String, P)> = vec![];
    for key in VOICE_KEYS {
        let Some(cat) = (unsafe { create(&CLSID_CAT, &IID_CAT) }) else { continue };
        unsafe {
            let set_id: unsafe extern "system" fn(P, *const u16, i32) -> i32 = std::mem::transmute(vt(cat, 15));
            let k = wide(key);
            if set_id(cat, k.as_ptr(), 0) != 0 {
                release(cat);
                continue;
            }
            let enum_t: unsafe extern "system" fn(P, *const u16, *const u16, *mut P) -> i32 = std::mem::transmute(vt(cat, 18));
            let mut en: P = std::ptr::null_mut();
            if enum_t(cat, std::ptr::null(), std::ptr::null(), &mut en) != 0 || en.is_null() {
                release(cat);
                continue;
            }
            let next: unsafe extern "system" fn(P, u32, *mut P, *mut u32) -> i32 = std::mem::transmute(vt(en, 3));
            loop {
                let mut tok: P = std::ptr::null_mut();
                let mut got = 0u32;
                if next(en, 1, &mut tok, &mut got) != 0 || got == 0 {
                    break;
                }
                let gsv: unsafe extern "system" fn(P, *const u16, *mut *mut u16) -> i32 = std::mem::transmute(vt(tok, 6));
                let mut pn: *mut u16 = std::ptr::null_mut();
                let mut name = String::new();
                if gsv(tok, std::ptr::null(), &mut pn) == 0 && !pn.is_null() {
                    let mut n = 0;
                    while *pn.add(n) != 0 {
                        n += 1;
                    }
                    name = String::from_utf16_lossy(std::slice::from_raw_parts(pn, n));
                    CoTaskMemFree(pn as *const c_void);
                }
                let short = name.split(" - ").next().unwrap_or("").trim().to_string();
                if !short.is_empty() && !out.iter().any(|(s, _)| s.to_lowercase() == short.to_lowercase()) {
                    out.push((short, tok));
                } else {
                    release(tok);
                }
            }
            release(en);
            release(cat);
        }
    }
    out
}

fn run(name: String, rate: i32, rx: std::sync::mpsc::Receiver<String>) {
    unsafe {
        CoInitializeEx(std::ptr::null(), 0);
        let Some(v) = create(&CLSID_SPVOICE, &IID_ISPVOICE) else { return };
        if !name.is_empty() {
            let toks = tokens();
            let l = name.to_lowercase();
            let pick = toks.iter().find(|(n, _)| n.to_lowercase() == l).or_else(|| toks.iter().find(|(n, _)| n.to_lowercase().contains(&l)));
            if let Some((_, t)) = pick {
                let set_voice: unsafe extern "system" fn(P, P) -> i32 = std::mem::transmute(vt(v, 18));
                set_voice(v, *t);
            }
            for (_, t) in toks {
                release(t);
            }
        }
        let set_rate: unsafe extern "system" fn(P, i32) -> i32 = std::mem::transmute(vt(v, 28));
        set_rate(v, rate.clamp(-10, 10));
        let speak: unsafe extern "system" fn(P, *const u16, u32, *mut u32) -> i32 = std::mem::transmute(vt(v, 20));
        let set_volume: unsafe extern "system" fn(P, u16) -> i32 = std::mem::transmute(vt(v, 30));
        for item in rx {
            if item.is_empty() {
                // hush(): what is being said stops
                speak(v, [0u16].as_ptr(), 1 | 2, std::ptr::null_mut());
                continue;
            }
            // the voice volume (Dec 2026), checked before every line
            set_volume(v, zenko_desktop::sound::VOICE_PCT.load(std::sync::atomic::Ordering::Relaxed).min(100) as u16);
            let w = wide(&item);
            let fl = 1 | 2 | if item.starts_with('<') { 8 } else { 0 }; // async + purge (+XML)
            speak(v, w.as_ptr(), fl, std::ptr::null_mut());
        }
        release(v);
    }
}

/// Speaker.status for a natural voice: loading | downloading | ready | failed
pub static STATUS: Mutex<String> = Mutex::new(String::new());

/// Speaker._start for 'piper:<id>': piper_worker.py <id> VOICE_DIR <length scale>, one line per thing to say
fn run_piper(id: String, speed: i32, rx: std::sync::mpsc::Receiver<String>) {
    use std::io::{BufRead, Write};
    use std::os::windows::process::CommandExt;
    let Some(py) = crate::ears::system_python() else {
        *STATUS.lock().unwrap() = "failed".into();
        return;
    };
    let path = zenko_desktop::voice::ext_dir("helpers").join("piper_worker.py");
    let _ = std::fs::write(&path, zenko_desktop::voice::data()["PIPER_WORKER"].as_str().unwrap_or(""));
    let vd = zenko_desktop::data_dir().join("voices");
    let _ = std::fs::create_dir_all(&vd);
    let ls = format!("{:.2}", 1.0 / (1.0 + 0.12 * speed as f64));
    let log = std::fs::File::create(zenko_desktop::voice::ext_dir("helpers").join("voice_log.txt")).map(std::process::Stdio::from)
        .unwrap_or_else(|_| std::process::Stdio::null());
    let child = std::process::Command::new(py).arg(path).arg(id).arg(vd).arg(ls).stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped()).stderr(log).creation_flags(crate::voicehost::NO_WINDOW).spawn();
    let Ok(mut child) = child else {
        *STATUS.lock().unwrap() = "failed".into();
        return;
    };
    *STATUS.lock().unwrap() = "loading".into();
    let out = child.stdout.take();
    std::thread::spawn(move || {
        if let Some(o) = out {
            for line in std::io::BufReader::new(o).lines().map_while(Result::ok) {
                let st = match line.trim() {
                    "DOWNLOADING" => "downloading",
                    "READY" => "ready",
                    _ => continue,
                };
                *STATUS.lock().unwrap() = st.into();
            }
        }
        let mut g = STATUS.lock().unwrap();
        if *g != "ready" {
            *g = "failed".into();
        }
    });
    let mut stdin = child.stdin.take();
    for item in rx {
        let ok = stdin.as_mut().map(|s| s.write_all(format!("{item}\n").as_bytes()).and_then(|_| s.flush()).is_ok()).unwrap_or(false);
        if !ok {
            break;
        }
    }
    let _ = child.kill();
}

static SPK: Mutex<Option<((String, i32), Sender<String>)>> = Mutex::new(None);

/// (Rust) the names Windows gives its French voices
const FRENCH: [&str; 9] = ["hortense", "julie", "paul", "caroline", "claude", "nathalie", "guillaume", "harmonie", "french"];

static FR: Mutex<Option<Sender<String>>> = Mutex::new(None);

/// read French aloud with this PC's French voice, a little slowly; false when it has none
pub fn say_french(text: &str) -> bool {
    let mut g = FR.lock().unwrap();
    if g.is_none() {
        // (the voices are looked up on their own thread: COM is set up there)
        let name = std::thread::spawn(|| {
            unsafe { CoInitializeEx(std::ptr::null(), 0) };
            let toks = unsafe { tokens() };
            let n = toks.iter().map(|t| t.0.clone()).find(|n| FRENCH.iter().any(|f| n.to_lowercase().split_whitespace().any(|w| w == *f)));
            for (_, t) in toks {
                unsafe { release(t) };
            }
            n
        }).join().ok().flatten();
        let Some(name) = name else { return false };
        let (tx, rx) = channel();
        std::thread::spawn(move || run(name, -2, rx));
        *g = Some(tx);
    }
    let line: String = text.trim_start_matches('<').chars().take(600).collect();
    if g.as_ref().is_some_and(|tx| tx.send(line).is_err()) {
        *g = None;
    }
    true
}

/// her speech was muted: the line being said stops now (a natural voice's helper is closed; it opens again when needed)
pub fn hush() {
    let mut g = SPK.lock().unwrap();
    let Some(((voice, _), tx)) = g.as_ref() else { return };
    if voice.starts_with("piper:") {
        *g = None;
    } else {
        let _ = tx.send(String::new());
    }
}

/// Speaker.say(text, voice, speed, pitch)
pub fn say(text: &str, voice: &str, speed: i64, pitch: i64) {
    if text.is_empty() {
        return;
    }
    let speed = speed.clamp(-3, 3) as i32;
    let name = voice.strip_prefix("win:").unwrap_or("").to_string();
    let key = (voice.to_string(), speed);
    let mut g = SPK.lock().unwrap();
    if g.as_ref().is_none_or(|(k, _)| *k != key) {
        let (tx, rx) = channel();
        if let Some(id) = voice.strip_prefix("piper:") {
            let id = id.to_string();
            std::thread::spawn(move || run_piper(id, speed, rx));
        } else {
            *STATUS.lock().unwrap() = "ready".into();
            std::thread::spawn(move || run(name, speed * 2, rx));
        }
        *g = Some((key, tx));
    }
    let url = regex::Regex::new(r"https?://\S+").unwrap();
    let nl = regex::Regex::new(r"[\r\n•]+").unwrap();
    let clean = url.replace_all(text, "");
    let clean: String = nl.replace_all(&clean, ". ").chars().take(600).collect();
    let line = if pitch != 0 && !voice.starts_with("piper:") {
        let esc = clean.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        format!("<pitch absmiddle=\"{}\">{}</pitch>", pitch.clamp(0, 10), esc)
    } else {
        clean
    };
    let line = line.trim().to_string();
    if !line.is_empty() {
        if let Some((_, tx)) = g.as_ref() {
            if tx.send(line).is_err() {
                *g = None; // the helper stopped: started again next time
            }
        }
    }
}
