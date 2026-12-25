//! The phone companion's network side (phone.rs has the logic): every minute the agenda is rebuilt and, when it
//! changed (or every 2 hours anyway, ntfy keeps messages 12 h), sealed and posted to the phone's topic. The remote's
//! status (focus session, break, lock-in) goes the same way within a few seconds of any change. The phone's topic is
//! listened to on one long-lived streaming request (ntfy's /json stream), so a tap on the phone's remote reaches
//! Zenko in about a second; Fitbit summaries and "done" ticks come the same way. Posts run on short-lived threads.
//! The phone's copy of everything (phonesync.rs) is answered on the same lines. ntfy.sh allows 250 messages a day, so the
//! status and the copy are only sent while a phone is there.

use crate::net::{Req, request};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use zenko_desktop::Companion;
use zenko_desktop::phone::{self, Pair};
use zenko_desktop::phonesync::{self, Joiner};

static BUSY_DOC: AtomicBool = AtomicBool::new(false);
/// answers for the phone's copy of everything, oldest first (each one builds on the one before it)
static OUTBOX: Mutex<Vec<String>> = Mutex::new(vec![]);
/// unix time a phone last said something: status and changes are only sent while one is there
static PHONE_AT: Mutex<f64> = Mutex::new(0.0);
/// last look for changes to pass on (app clock)
static DOC_CLOCK: Mutex<f64> = Mutex::new(0.0);
static BUSY_POST: AtomicBool = AtomicBool::new(false);
static BUSY_STATUS: AtomicBool = AtomicBool::new(false);
static LISTENING: AtomicBool = AtomicBool::new(false);
/// (ntfy message id, ntfy time, opened message)
static INBOX: Mutex<Vec<(String, i64, Value)>> = Mutex::new(vec![]);
/// (last agenda check, last status check)
static CLOCK: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));
/// the status hash the phone has
static SENT_STATUS: Mutex<String> = Mutex::new(String::new());
/// message ids already handled (the stream can repeat the last one after a reconnect)
static SEEN: Mutex<Vec<String>> = Mutex::new(vec![]);
/// remote commands older than this (a laptop that was asleep) are ignored
const CMD_MAX_AGE: i64 = 120;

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
        if send(&topic, &body) {
            phone::state_set("sent_hash", json!(hash));
            phone::state_set("sent_at", json!(zenko_desktop::unix_now().floor() as i64));
        }
        BUSY_POST.store(false, Ordering::SeqCst);
    });
}

fn send(topic: &str, body: &str) -> bool {
    let url = format!("{}/{topic}", phone::SERVER);
    // "Cache: yes" is ntfy's default; no title/tags so the phone app's own notifications never show raw text
    let r = request(&Req { url: &url, method: "POST", ua: UA, body: body.as_bytes(), timeout_ms: 20000,
                           headers: "Content-Type: text/plain", ..Default::default() }, &mut |_| true);
    matches!(r, Ok(s) if s < 300)
}

fn post_status(topic: String, body: String, hash: String) {
    if BUSY_STATUS.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        if send(&topic, &body) {
            *SENT_STATUS.lock().unwrap() = hash;
        }
        BUSY_STATUS.store(false, Ordering::SeqCst);
    });
}

/// send what is in the outbox, in order; pieces that don't get through are dropped (the phone notices the gap and asks)
fn post_docs(topic: String, bodies: Vec<String>) {
    OUTBOX.lock().unwrap().extend(bodies);
    if BUSY_DOC.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        loop {
            let next = {
                let mut q = OUTBOX.lock().unwrap();
                if q.is_empty() { None } else { Some(q.remove(0)) }
            };
            let Some(b) = next else { break };
            if !send(&topic, &b) {
                std::thread::sleep(std::time::Duration::from_secs(6));
                if !send(&topic, &b) {
                    OUTBOX.lock().unwrap().clear();
                }
            }
        }
        BUSY_DOC.store(false, Ordering::SeqCst);
    });
}

/// one line of the ntfy stream: our sealed messages go to the inbox
fn take_line(p: &Pair, joiner: &mut Joiner, line: &str) {
    let Ok(m) = serde_json::from_str::<Value>(line) else { return };
    if m["event"] != "message" {
        return;
    }
    let id = m["id"].as_str().unwrap_or("").to_string();
    if let Some(v) = joiner.take(m["message"].as_str().unwrap_or("")).and_then(|s| phone::open(&p.key, &s)) {
        INBOX.lock().unwrap().push((id.clone(), m["time"].as_i64().unwrap_or(0), v));
    }
    // half a long message: a restart must fetch it from the start again
    if !id.is_empty() && !joiner.waiting() {
        phone::state_set("since", json!(id));
    }
}

/// the listener: one streaming request at a time, reconnecting (with a growing pause when offline) for as long as
/// Zenko runs; a new pairing is picked up on the next reconnect
fn listen() {
    if LISTENING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let mut wait = 3u64;
        loop {
            let Some(p) = phone::load_pair() else {
                std::thread::sleep(std::time::Duration::from_secs(20));
                continue;
            };
            let since = phone::state_get("since").as_str().filter(|s| !s.is_empty()).unwrap_or("12h").to_string();
            let url = format!("{}/{}/json?since={since}", phone::SERVER, p.from_phone());
            let mut buf: Vec<u8> = vec![];
            let mut got_any = false;
            let mut joiner = Joiner::default();
            let started = std::time::Instant::now();
            // ntfy sends a keepalive every 45 s, so a read that waits 100 s means the line is dead
            let _ = request(&Req { url: &url, ua: UA, timeout_ms: 100_000, ..Default::default() }, &mut |b| {
                got_any = true;
                buf.extend_from_slice(b);
                while let Some(n) = buf.iter().position(|&c| c == b'\n') {
                    let line: Vec<u8> = buf.drain(..=n).collect();
                    take_line(&p, &mut joiner, &String::from_utf8_lossy(&line));
                }
                // re-pairing: drop this line and listen on the new topic
                buf.len() < 1 << 20 && phone::load_pair().is_some_and(|q| q.topic == p.topic)
            });
            if got_any && started.elapsed().as_secs() > 30 {
                wait = 3;
            } else {
                wait = (wait * 2).min(120);
            }
            std::thread::sleep(std::time::Duration::from_secs(wait));
        }
    });
}

/// called from the main loop every tick
pub fn tick(fox: &mut Companion, t: f64) {
    if let Some(p) = phone::OPEN.lock().unwrap().take() {
        shell_open(&p);
    }
    let mut changed = false;
    let mut syncs: Vec<Value> = vec![];
    let wall = zenko_desktop::unix_now().floor() as i64;
    for (id, time, v) in std::mem::take(&mut *INBOX.lock().unwrap()) {
        {
            let mut seen = SEEN.lock().unwrap();
            if !id.is_empty() {
                if seen.contains(&id) {
                    continue;
                }
                seen.push(id);
                let n = seen.len();
                if n > 64 {
                    seen.drain(..n - 64);
                }
            }
        }
        if wall - time <= CMD_MAX_AGE && v["t"] != "health" {
            *PHONE_AT.lock().unwrap() = wall as f64;
        }
        if phonesync::is_sync(&v) {
            syncs.push(v);
            changed = true; // the status is the hello back
            continue;
        }
        if let Some(phone::FromPhone::Cmd(c, cv)) = phone::read_phone(&v) {
            if wall - time <= CMD_MAX_AGE {
                changed |= fox.phone_command(t, &c, &cv);
            }
            continue;
        }
        if let Some(line) = fox.phone_message(&v) {
            fox.say(&line, 8.0);
        }
    }
    let there = wall as f64 - *PHONE_AT.lock().unwrap() < phonesync::PHONE_THERE;
    let due_doc = there && {
        let mut c = DOC_CLOCK.lock().unwrap();
        let d = t - *c >= 10.0;
        if d || !syncs.is_empty() {
            *c = t;
        }
        d
    };
    if !syncs.is_empty() || due_doc {
        if let Some(p) = phone::load_pair() {
            let msg = if syncs.is_empty() { fox.phone_push() } else { fox.phone_sync(&syncs) };
            if let Some(m) = msg {
                post_docs(p.to_phone(), phonesync::seal_pieces(&p.key, &m));
            }
        }
    }
    let (due_push, due_status) = {
        let mut c = CLOCK.lock().unwrap();
        let a = t - c.0 >= 60.0 || c.0 == 0.0;
        let b = changed || t - c.1 >= 4.0 || c.1 == 0.0;
        if a {
            c.0 = t;
        }
        if b {
            c.1 = t;
        }
        (a, b)
    };
    if !due_push && !due_status {
        return;
    }
    let Some(p) = phone::load_pair() else { return };
    listen();
    if due_push {
        let a = fox.phone_agenda();
        let h = phone::agenda_hash(&a);
        let sent_at = phone::state_get("sent_at").as_f64().unwrap_or(0.0);
        if phone::state_get("sent_hash").as_str() != Some(h.as_str()) || zenko_desktop::unix_now() - sent_at > 7200.0 {
            post(p.to_phone(), phone::seal_agenda(&p.key, &a), h);
        }
    }
    if due_status {
        let st = fox.phone_status();
        let h = phone::status_hash(&st);
        // a ping (or any command) always answers, even when nothing changed
        if changed || (there && *SENT_STATUS.lock().unwrap() != h) {
            post_status(p.to_phone(), phone::seal(&p.key, &st), h);
        }
    }
}
