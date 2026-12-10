//! The phone companion's network side (phone.rs has the logic): every minute the agenda is rebuilt and, when it
//! changed (or every 2 hours anyway, ntfy keeps messages 12 h), sealed and posted to the phone's topic. Every 90 s
//! the phone's topic is polled for Fitbit summaries and "done" ticks. All requests run on short-lived threads.

use crate::net::{Req, request};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use zenko_desktop::Companion;
use zenko_desktop::phone::{self, Pair};

static BUSY_POST: AtomicBool = AtomicBool::new(false);
static BUSY_POLL: AtomicBool = AtomicBool::new(false);
static INBOX: Mutex<Vec<(String, Value)>> = Mutex::new(vec![]);
static CLOCK: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));

const UA: &str = "Zenko-desktop";

fn shell_open(p: &std::path::Path) {
    let w: Vec<u16> = p.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), w.as_ptr(), std::ptr::null(),
                                                     std::ptr::null(), windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
    }
}

fn post(topic: String, body: String, hash: String) {
    if BUSY_POST.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let url = format!("{}/{topic}", phone::SERVER);
        // "Cache: yes" is ntfy's default; no title/tags so the phone app's own notifications never show raw text
        let r = request(&Req { url: &url, method: "POST", ua: UA, body: body.as_bytes(), timeout_ms: 20000,
                               headers: "Content-Type: text/plain", ..Default::default() }, &mut |_| true);
        if matches!(r, Ok(s) if s < 300) {
            phone::state_set("sent_hash", json!(hash));
            phone::state_set("sent_at", json!(zenko_desktop::unix_now().floor() as i64));
        }
        BUSY_POST.store(false, Ordering::SeqCst);
    });
}

fn poll(p: Pair) {
    if BUSY_POLL.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let since = phone::state_get("since").as_str().filter(|s| !s.is_empty()).unwrap_or("12h").to_string();
        let url = format!("{}/{}/json?poll=1&since={since}", phone::SERVER, p.from_phone());
        let mut body = vec![];
        let r = request(&Req { url: &url, ua: UA, timeout_ms: 20000, ..Default::default() }, &mut |b| {
            body.extend_from_slice(b);
            body.len() < 4 << 20
        });
        if matches!(r, Ok(s) if s < 300) {
            let mut last = None;
            let mut got = vec![];
            for line in String::from_utf8_lossy(&body).lines() {
                let Ok(m) = serde_json::from_str::<Value>(line) else { continue };
                if m["event"] != "message" {
                    continue;
                }
                last = m["id"].as_str().map(String::from);
                if let Some(v) = phone::open(&p.key, m["message"].as_str().unwrap_or("")) {
                    got.push((m["id"].as_str().unwrap_or("").to_string(), v));
                }
            }
            if let Some(id) = last {
                phone::state_set("since", json!(id));
            }
            INBOX.lock().unwrap().extend(got);
        }
        BUSY_POLL.store(false, Ordering::SeqCst);
    });
}

/// called from the main loop every tick
pub fn tick(fox: &mut Companion, t: f64) {
    if let Some(p) = phone::OPEN.lock().unwrap().take() {
        shell_open(&p);
    }
    for (_, v) in std::mem::take(&mut *INBOX.lock().unwrap()) {
        if let Some(line) = fox.phone_message(&v) {
            fox.say(&line, 8.0);
        }
    }
    let (due_push, due_poll) = {
        let mut c = CLOCK.lock().unwrap();
        let a = t - c.0 >= 60.0 || c.0 == 0.0;
        let b = t - c.1 >= 90.0 || c.1 == 0.0;
        if a {
            c.0 = t;
        }
        if b {
            c.1 = t;
        }
        (a, b)
    };
    if !due_push && !due_poll {
        return;
    }
    let Some(p) = phone::load_pair() else { return };
    if due_push {
        let a = fox.phone_agenda();
        let h = phone::agenda_hash(&a);
        let sent_at = phone::state_get("sent_at").as_f64().unwrap_or(0.0);
        if phone::state_get("sent_hash").as_str() != Some(h.as_str()) || zenko_desktop::unix_now() - sent_at > 7200.0 {
            post(p.to_phone(), phone::seal_agenda(&p.key, &a), h);
        }
    }
    if due_poll {
        poll(p);
    }
}
