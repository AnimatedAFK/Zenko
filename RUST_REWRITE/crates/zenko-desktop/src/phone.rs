//! Zenko on the phone (new in the Rust app, not in zenko.py): the desktop half of the phone companion.
//!
//! The phone is a second screen, not a second Zenko. The two talk through a private ntfy.sh topic pair that only
//! they know, and every message is sealed with AES-256-GCM under a key that never leaves the two devices (it
//! travels once, inside the pairing QR code shown on the laptop's own screen).
//!
//! - desktop -> phone, topic `<topic>d`: the agenda (today + 6 days of timetable blocks, emas and deadlines,
//!   plus the next exams and IA dates) whenever it changes, and at least every 2 hours while Zenko runs.
//! - phone -> desktop, topic `<topic>p`: Health Connect summaries (steps, sleep, heart, workouts) and "done"
//!   ticks from the phone's reminder notifications.
//!
//! Wire format: `z1.` + base64url(nonce[12] | AES-GCM(raw deflate(JSON), aad "zenko1")). The pairing code is
//! `ZENKO1:` + base64url(JSON {t, k, n, g, m}). The Android app (android/ in the repo) reads exactly this; the
//! shared test vector in tests/phone.rs is also checked by android/core's tests.

use crate::plan::{iso, parse_iso};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use serde_json::{Map, Value, json};

pub const SERVER: &str = "https://ntfy.sh";
pub const AAD: &[u8] = b"zenko1";
/// ntfy turns longer bodies into attachments (which expire sooner), so agendas stay under this
pub const MAX_BODY: usize = 3900;
pub const AGENDA_DAYS: i64 = 7;
/// exams, IAs and other deadlines further out than the agenda, shown as countdowns on the phone
pub const SOON_DAYS: i64 = 60;

/// the pairing: a random topic (both directions hang off it) and the AES key
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub topic: String,
    pub key: [u8; 32],
}

impl Pair {
    pub fn from_random(bytes: &[u8; 50]) -> Pair {
        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes[..32]);
        // 18 bytes -> 24 url-safe characters; ntfy topics allow [-_A-Za-z0-9]{1,64}
        Pair { topic: format!("zk{}", B64.encode(&bytes[32..50])), key }
    }

    pub fn new() -> Pair {
        let mut b = [0u8; 50];
        getrandom_fill(&mut b);
        Pair::from_random(&b)
    }

    pub fn to_phone(&self) -> String {
        format!("{}d", self.topic)
    }

    pub fn from_phone(&self) -> String {
        format!("{}p", self.topic)
    }

    pub fn to_json(&self) -> Value {
        json!({"topic": self.topic, "key": B64.encode(self.key)})
    }

    pub fn from_json(v: &Value) -> Option<Pair> {
        let topic = v["topic"].as_str()?.to_string();
        let k = B64.decode(v["key"].as_str()?).ok()?;
        if k.len() != 32 || topic.len() < 8 {
            return None;
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&k);
        Some(Pair { topic, key })
    }
}

fn getrandom_fill(b: &mut [u8]) {
    use aes_gcm::aead::rand_core::RngCore;
    aes_gcm::aead::OsRng.fill_bytes(b);
}

/// the text inside the pairing QR code; the Gemini key goes along only when Zenko's online brain has one
pub fn pair_code(p: &Pair, name: &str, gemini_key: &str, model: &str) -> String {
    let mut j = json!({"v": 1, "t": p.topic, "k": B64.encode(p.key), "n": name});
    if !gemini_key.trim().is_empty() {
        j["g"] = json!(gemini_key.trim());
        if !model.trim().is_empty() {
            j["m"] = json!(model.trim());
        }
    }
    format!("ZENKO1:{}", B64.encode(serde_json::to_vec(&j).unwrap_or_default()))
}

/// seal(json) with a given nonce (tests use a fixed one; real messages use `seal`)
pub fn seal_with(key: &[u8; 32], nonce: &[u8; 12], plain: &[u8]) -> String {
    let packed = miniz_oxide::deflate::compress_to_vec(plain, 7);
    let c = Aes256Gcm::new_from_slice(key).expect("32-byte key");
    let ct = c.encrypt(Nonce::from_slice(nonce), Payload { msg: &packed, aad: AAD }).expect("aes-gcm");
    let mut out = nonce.to_vec();
    out.extend_from_slice(&ct);
    format!("z1.{}", B64.encode(out))
}

pub fn seal(key: &[u8; 32], v: &Value) -> String {
    let mut n = [0u8; 12];
    getrandom_fill(&mut n);
    seal_with(key, &n, serde_json::to_string(v).unwrap_or_default().as_bytes())
}

/// open a sealed message; None when it isn't ours (wrong key, damaged, someone else's text)
pub fn open(key: &[u8; 32], s: &str) -> Option<Value> {
    let raw = B64.decode(s.trim().strip_prefix("z1.")?).ok()?;
    if raw.len() < 12 + 16 {
        return None;
    }
    let c = Aes256Gcm::new_from_slice(key).ok()?;
    let packed = c.decrypt(Nonce::from_slice(&raw[..12]), Payload { msg: &raw[12..], aad: AAD }).ok()?;
    let plain = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, 1 << 20).ok()?;
    serde_json::from_slice(&plain).ok()
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        _ => true,
    }
}

fn hm(s: &str) -> Option<i64> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.trim().parse::<i64>().ok()?, m.trim().parse::<i64>().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// a short stable id for timetable items that have no shrine id yet
pub fn tt_key(it: &Value, i: usize) -> String {
    match it["zid"].as_str().filter(|z| !z.is_empty()) {
        Some(z) => z.to_string(),
        None => {
            let s = format!("{}|{}|{}", it["task"].as_str().unwrap_or(""), it["start"].as_str().unwrap_or(""), i);
            let h = s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
            format!("h{:x}", h & 0xffff_ffff_ffff)
        }
    }
}

/// the local day (days since 1970-01-01) of a unix time
fn day_of(t: f64, off: i64) -> i64 {
    (t.floor() as i64 + off).div_euclid(86400)
}

/// unix time of `day` at `min` minutes past local midnight
fn at_of(day: i64, min: i64, off: i64) -> i64 {
    day * 86400 + min * 60 - off
}

/// everything the phone shows: AGENDA_DAYS of timetable blocks, emas and deadlines (with their done state), the
/// anytime emas, and the deadlines coming up after that. Items are sorted by time; ids double as "done" refs.
pub fn agenda(tt: &[Value], deadlines: &[Value], emas: &[Value], now: f64, off: i64, name: &str) -> Value {
    let d0 = day_of(now, off);
    let mut items: Vec<Value> = vec![];
    for day in d0..d0 + AGENDA_DAYS {
        let ds = iso(day);
        for i in crate::tt::tt_today(tt, &ds) {
            let it = &tt[i];
            let Some(st) = it["start"].as_str().and_then(hm) else { continue };
            let mins = it["mins"].as_i64().unwrap_or(30).clamp(1, 900);
            let cat = match it["cat"].as_str().filter(|c| !c.is_empty()) {
                Some(c) => c.to_string(),
                None => if truthy(&it["plan"]) { "study".into() } else { "block".into() },
            };
            items.push(json!({"id": format!("tt:{}:{ds}", tt_key(it, i)), "k": "block", "title": it["task"].as_str().unwrap_or("Block"),
                              "at": at_of(day, st, off), "mins": mins, "cat": cat, "done": crate::tt::tt_done(it, &ds)}));
        }
        for d in deadlines {
            if d["date"].as_str() != Some(ds.as_str()) || !d.is_object() {
                continue;
            }
            let t = d["time"].as_str().and_then(hm);
            let id = d["zid"].as_str().filter(|z| !z.is_empty()).map(String::from)
                .unwrap_or_else(|| format!("{}-{}", ds, d["title"].as_str().unwrap_or("")));
            items.push(json!({"id": format!("dl:{id}"), "k": "deadline", "title": d["title"].as_str().unwrap_or("Deadline"),
                              "at": at_of(day, t.unwrap_or(0), off), "allday": t.is_none(), "mins": 0,
                              "cat": d["kind"].as_str().unwrap_or(""), "done": truthy(&d["done"])}));
        }
    }
    let mut anytime: Vec<Value> = vec![];
    for e in emas {
        let id = match &e["id"] {
            Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        let text = e["text"].as_str().unwrap_or("Reminder");
        let at = e["at"].as_f64().filter(|a| *a != 0.0);
        let done = truthy(&e["done"]);
        match at {
            None => {
                if !done {
                    anytime.push(json!({"id": format!("ema:{id}"), "k": "ema", "title": text, "done": false}));
                }
            }
            Some(a) if e["repeat"] == "daily" => {
                // a daily plaque rings at the same time every day; snoozes move "at" but base_at keeps the time
                let base = e["base_at"].as_f64().filter(|b| *b != 0.0).unwrap_or(a);
                let tod = (base.floor() as i64 + off).rem_euclid(86400) / 60;
                for day in d0..d0 + AGENDA_DAYS {
                    let t = if day == day_of(a, off) { a.floor() as i64 } else { at_of(day, tod, off) };
                    items.push(json!({"id": format!("ema:{id}:{}", iso(day)), "k": "ema", "title": text, "at": t, "mins": 0,
                                      "cat": "Reminder", "daily": true, "done": done && day == d0}));
                }
            }
            Some(a) => {
                let day = day_of(a, off);
                // missed and still open plaques stay visible (on today), done ones only on their own day
                if (day >= d0 && day < d0 + AGENDA_DAYS) || (!done && day < d0) {
                    items.push(json!({"id": format!("ema:{id}"), "k": "ema", "title": text, "at": a.floor() as i64, "mins": 0,
                                      "cat": "Reminder", "done": done, "late": day < d0}));
                }
            }
        }
    }
    items.sort_by(|a, b| {
        let k = |x: &Value| (x["at"].as_i64().unwrap_or(0), x["allday"].as_bool() != Some(true), x["id"].as_str().unwrap_or("").to_string());
        k(a).cmp(&k(b))
    });
    let mut soon: Vec<Value> = deadlines.iter().filter(|d| !truthy(&d["done"])).filter_map(|d| {
        let day = parse_iso(d["date"].as_str()?)?;
        (day >= d0 + AGENDA_DAYS && day < d0 + SOON_DAYS)
            .then(|| json!({"title": d["title"].as_str().unwrap_or("Deadline"), "date": iso(day), "kind": d["kind"].as_str().unwrap_or("")}))
    }).collect();
    soon.sort_by(|a, b| a["date"].as_str().cmp(&b["date"].as_str()));
    soon.truncate(8);
    json!({"t": "agenda", "v": 1, "at": now.floor() as i64, "tz": off, "day": iso(d0), "name": name,
           "items": items, "anytime": anytime, "soon": soon})
}

/// the agenda's fingerprint without its own timestamp (only real changes are re-sent)
pub fn agenda_hash(a: &Value) -> String {
    let mut a = a.clone();
    if let Some(o) = a.as_object_mut() {
        o.shift_remove("at");
    }
    let s = serde_json::to_string(&a).unwrap_or_default();
    format!("{:016x}", s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
}

/// sealed agenda that fits in one ntfy message: later days are dropped until it fits
pub fn seal_agenda(key: &[u8; 32], a: &Value) -> String {
    let mut a = a.clone();
    loop {
        let s = seal(key, &a);
        if s.len() <= MAX_BODY {
            return s;
        }
        let items = a["items"].as_array_mut().map(|v| std::mem::take(v)).unwrap_or_default();
        let last = items.iter().filter_map(|x| x["at"].as_i64()).max().unwrap_or(0);
        let first = items.iter().filter_map(|x| x["at"].as_i64()).min().unwrap_or(0);
        if items.len() <= 1 || last - first < 86400 {
            // one day still too big: keep the soonest open items
            let mut keep: Vec<Value> = items.into_iter().filter(|x| x["done"] != true).collect();
            keep.truncate(keep.len().saturating_sub(4).max(1));
            a["items"] = Value::Array(keep);
            a["soon"] = json!([]);
            if a["items"].as_array().is_some_and(|v| v.len() <= 1) {
                return seal(key, &a);
            }
            continue;
        }
        let cut = last - 86400;
        a["items"] = Value::Array(items.into_iter().filter(|x| x["at"].as_i64().unwrap_or(0) <= cut).collect());
    }
}

/// what the phone's remote can ask for
pub const REMOTE_CMDS: [&str; 10] = ["ping", "start", "pause", "resume", "finish", "stop", "break", "endbreak", "lockin", "unlock"];

/// the laptop's "now" for the phone's remote, from the session / break / lock-in state. Times are in whole seconds;
/// the phone counts on from `at` itself, so this only has to be re-sent when something changes.
pub fn status(sess: Option<(&str, f64, f64, bool, f64, Option<String>)>, brk: Option<(f64, f64)>, lock_until: Option<f64>,
              today_secs: f64, now: f64) -> Value {
    let s = match sess {
        Some((task, planned, elapsed, paused, dist, r)) => {
            let mut o = json!({"task": task, "planned": planned.round() as i64, "elapsed": elapsed.floor() as i64,
                               "paused": paused, "dist": dist.floor() as i64});
            if let Some(r) = r {
                o["ref"] = json!(r);
            }
            o
        }
        None => Value::Null,
    };
    let b = brk.map(|(p, e)| json!({"planned": p.round() as i64, "elapsed": e.floor() as i64})).unwrap_or(Value::Null);
    json!({"t": "status", "v": 1, "at": now.floor() as i64, "s": s, "brk": b,
           "lock": lock_until.map(|u| json!(u.floor() as i64)).unwrap_or(Value::Null), "today": today_secs.floor() as i64})
}

/// what makes a status worth sending again: every change of state, and (while something runs) every 3 minutes so
/// the phone's count never drifts far from the laptop's (sessions stop counting while you're away)
pub fn status_hash(st: &Value) -> String {
    let s = &st["s"];
    let tick = |e: &Value| e.as_i64().map(|e| e / 180);
    let key = json!([s["task"], s["planned"], s["paused"], s["ref"], tick(&s["elapsed"]), st["brk"]["planned"],
                     tick(&st["brk"]["elapsed"]), st["lock"], st["today"].as_i64().map(|t| t / 600)]);
    let k = serde_json::to_string(&key).unwrap_or_default();
    format!("{:016x}", k.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
}

/// what came from the phone
#[derive(Debug, PartialEq)]
pub enum FromPhone {
    Health(Vec<Value>),
    Done(String),
    Hello(String),
    /// the remote: start / pause / resume / finish / stop a focus session, breaks, lock-in, or just "ping"
    Cmd(String, Value),
}

pub fn read_phone(v: &Value) -> Option<FromPhone> {
    match v["t"].as_str()? {
        "health" => Some(FromPhone::Health(v["days"].as_array()?.iter().filter(|d| d["d"].as_str().and_then(parse_iso).is_some()).cloned().collect())),
        "done" => Some(FromPhone::Done(v["ref"].as_str()?.to_string())),
        "hello" => Some(FromPhone::Hello(v["device"].as_str().unwrap_or("phone").to_string())),
        "cmd" => {
            let c = v["c"].as_str()?;
            REMOTE_CMDS.contains(&c).then(|| FromPhone::Cmd(c.to_string(), v.clone()))
        }
        _ => None,
    }
}

/// merge day summaries into phone_health.json's "days" (newest wins, 60 days kept)
pub fn health_merge(store: &mut Value, days: &[Value], now: f64) {
    if !store.is_object() {
        *store = json!({});
    }
    let mut m: Map<String, Value> = store["days"].as_object().cloned().unwrap_or_default();
    for d in days {
        let k = d["d"].as_str().unwrap_or("").to_string();
        let mut d = d.clone();
        if let Some(o) = d.as_object_mut() {
            o.shift_remove("d");
        }
        m.insert(k, d);
    }
    let mut keys: Vec<String> = m.keys().cloned().collect();
    keys.sort();
    let drop = keys.len().saturating_sub(60);
    for k in &keys[..drop] {
        m.shift_remove(k);
    }
    m.sort_keys();
    store["days"] = Value::Object(m);
    store["synced"] = json!(now.floor() as i64);
}

/// the Exercise page's Fitbit line for a day ("" when the phone sent nothing for it)
pub fn health_line(store: &Value, day: &str) -> String {
    let d = &store["days"][day];
    if !d.is_object() {
        return String::new();
    }
    let mut parts: Vec<String> = vec![];
    if let Some(s) = d["steps"].as_i64().filter(|s| *s > 0) {
        parts.push(format!("{} steps", group(s)));
    }
    if let Some(m) = d["sleep_min"].as_i64().filter(|m| *m > 0) {
        parts.push(format!("slept {}h {:02}m", m / 60, m % 60));
    }
    if let Some(h) = d["rhr"].as_i64().filter(|h| *h > 0) {
        parts.push(format!("resting {h} bpm"));
    }
    if let Some(k) = d["kcal"].as_i64().filter(|k| *k > 0) {
        parts.push(format!("{} kcal", group(k)));
    }
    let w: Vec<String> = d["workouts"].as_array().into_iter().flatten()
        .map(|w| format!("{} {}m", w["type"].as_str().unwrap_or("Workout"), w["mins"].as_i64().unwrap_or(0))).collect();
    if !w.is_empty() {
        parts.push(w.join(", "));
    }
    parts.join("  ·  ")
}

fn group(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// chat words that open the pairing page
pub fn is_pair_cmd(low: &str) -> bool {
    let l = low.trim().trim_end_matches(['!', '.', '?']).trim();
    matches!(l, "phone" | "pair phone" | "link phone" | "connect phone" | "pair my phone" | "link my phone" | "connect my phone"
        | "phone app" | "zenko phone" | "pair" | "unpair phone" | "new phone code")
}

/// the QR code as SVG squares (quiet zone of 4)
pub fn qr_svg(text: &str) -> Option<String> {
    let code = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M).ok()?;
    let w = code.width();
    let colors = code.to_colors();
    let n = w + 8;
    let mut path = String::new();
    for y in 0..w {
        for x in 0..w {
            if colors[y * w + x] == qrcode::Color::Dark {
                path.push_str(&format!("M{} {}h1v1h-1z", x + 4, y + 4));
            }
        }
    }
    Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {n} {n}\" shape-rendering=\"crispEdges\">\
<rect width=\"{n}\" height=\"{n}\" fill=\"#f4efe2\"/><path d=\"{path}\" fill=\"#0b0d15\"/></svg>"))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// the pairing page Zenko opens in the browser: the QR code, the same code as text, and three steps
pub fn pair_html(code: &str, with_gemini: bool) -> String {
    let svg = qr_svg(code).unwrap_or_default();
    let gem = if with_gemini {
        "It also hands your phone the Gemini key from Zenko's online brain, so she can answer small questions there."
    } else {
        "Tip: turn on Zenko's online brain (Settings) before pairing, and the phone can answer small questions with it too."
    };
    format!(r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Pair your phone with Zenko</title>
<meta name="viewport" content="width=device-width,initial-scale=1"><meta name="referrer" content="no-referrer">
<style>
:root{{--ink:#0b0d15;--moon:#ece7da;--silver:#8f97a8;--gold:#d4b16a;--gold-hi:#f4e4b4;--line:rgba(212,177,106,.28)}}
*{{box-sizing:border-box}}html,body{{margin:0;min-height:100%;background:radial-gradient(120% 90% at 50% 0%,#1a2046 0%,#0b0d15 60%,#06070b 100%);color:var(--moon);
font:15px/1.6 "Segoe UI",system-ui,sans-serif}}
main{{max-width:880px;margin:0 auto;padding:56px 28px;display:grid;grid-template-columns:340px 1fr;gap:48px;align-items:center}}
.qr{{background:#f4efe2;padding:18px;border-radius:4px;box-shadow:0 0 0 1px var(--line),0 0 0 10px rgba(212,177,106,.06),0 30px 80px rgba(0,0,0,.55)}}
.qr svg{{display:block;width:100%;height:auto}}
h1{{font:400 34px/1.15 Georgia,"Yu Mincho",serif;letter-spacing:.01em;margin:0 0 6px;color:var(--gold-hi)}}
.k{{font:13px/1 Georgia,serif;letter-spacing:.32em;color:var(--gold);text-transform:uppercase;margin-bottom:18px}}
ol{{padding-left:20px;margin:18px 0}}li{{margin:8px 0}}b{{color:var(--gold-hi);font-weight:500}}
p.s{{color:var(--silver);font-size:13px}}
details{{margin-top:16px;color:var(--silver);font-size:13px}}code{{display:block;word-break:break-all;margin-top:8px;padding:10px;border:1px solid var(--line);
background:rgba(12,14,24,.62);color:var(--moon);font:12px/1.5 Consolas,monospace;user-select:all}}
@media(max-width:760px){{main{{grid-template-columns:1fr}}}}
</style></head><body><main>
<div class="qr">{svg}</div>
<div><div class="k">稲荷 · Zenko on your phone</div><h1>Pair your phone</h1>
<ol><li>Get <b>Zenko</b> on your phone from <b>zenkoshrine.vercel.app</b> and open it.</li>
<li>Tap <b>Link your laptop</b>, then <b>Scan the code</b>, and point the camera at this square.</li>
<li>That's it. Everything you plan here appears on the phone, what you tick there is ticked here, and your Fitbit data comes back to the Exercise tab.</li></ol>
<p class="s">The code holds a private channel and a secret key. Everything between the laptop and the phone is locked with it, so keep this page to yourself.
{gem} Say <b>new phone code</b> to Zenko to make a fresh code (the old phone stops syncing).</p>
<details><summary>Can't scan? Paste this code into the phone instead</summary><code>{code}</code></details>
</div></main></body></html>"#, svg = svg, gem = esc(gem), code = esc(code))
}

// ---------------------------------------------------------------- the Companion's side (files, chat, phone messages)

use crate::{Companion, data_dir, read_json, unix_now};
use std::sync::Mutex;

/// a page Zenko wants opened in the browser (the bin's phonenet::tick opens it with the shell)
pub static OPEN: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

pub fn load_pair() -> Option<Pair> {
    Pair::from_json(&read_json("phone.json"))
}

fn save_state(v: &Value) {
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(data_dir().join("phone.json"), crate::py_json_ascii(v));
}

/// remember sync bookkeeping (last sent hash/time, last phone message id) next to the pairing
pub fn state_set(k: &str, v: Value) {
    let mut s = read_json("phone.json");
    if s.is_object() {
        s[k] = v;
        save_state(&s);
    }
}

pub fn state_get(k: &str) -> Value {
    read_json("phone.json")[k].clone()
}

pub fn health_store() -> Value {
    read_json("phone_health.json")
}

impl Companion {
    /// the agenda as the phone gets it right now
    pub fn phone_agenda(&self) -> Value {
        agenda(&self.tt, &crate::plan::load_deadlines(), &self.ema_list(), unix_now(), crate::local_offset_pub(), &self.cfg.s("user_name", ""))
    }

    /// chat "pair phone" / "new phone code": make (or reuse) the pairing and open the QR page
    pub fn phone_pair_reply(&mut self, low: &str) -> String {
        let fresh = low.contains("new") || low.contains("unpair");
        let p = match load_pair() {
            Some(p) if !fresh => p,
            _ => {
                let p = Pair::new();
                save_state(&p.to_json());
                p
            }
        };
        let keys = self.cfg.raw["online_keys"].clone();
        let gem = keys["gemini"].as_str().unwrap_or("").to_string();
        let model = self.cfg.s("online_model", "");
        let code = pair_code(&p, &self.cfg.s("user_name", ""), &gem, if model.starts_with("gemini") { &model } else { "" });
        let path = data_dir().join("phone_pair.html");
        let _ = std::fs::write(&path, pair_html(&code, !gem.trim().is_empty()));
        *OPEN.lock().unwrap() = Some(path);
        if fresh {
            "Kon! A brand-new phone code is open in your browser. Scan it with Zenko on your phone (the old one stops syncing).".into()
        } else {
            "Kon kon~ I opened your pairing code in the browser. Open Zenko on your phone and tap Scan the code!".into()
        }
    }

    /// the remote's view of the laptop right now
    pub fn phone_status(&self) -> Value {
        let today = crate::today_iso();
        let sess = self.session.as_ref().map(|s| {
            let r = s.item.filter(|&i| i < self.tt.len()).map(|i| format!("tt:{}:{today}", tt_key(&self.tt[i], i)));
            (s.task.as_str(), s.planned, s.elapsed, s.paused, s.dist, r)
        });
        let focused = read_json("stats.json").get(&today).and_then(|v| v.as_f64()).unwrap_or(0.0);
        status(sess, self.brk.as_ref().map(|b| (b.planned, b.elapsed)), self.lockin.as_ref().map(|l| l.until), focused, unix_now())
    }

    /// one remote command from the phone (`now` = the app clock the session code runs on). True when it changed
    /// something, so the new status goes straight back.
    pub fn phone_command(&mut self, now: f64, c: &str, v: &Value) -> bool {
        let mins = |d: i64| v["mins"].as_i64().unwrap_or(d).clamp(1, 600);
        match c {
            "start" => {
                if self.session.is_some() {
                    return false;
                }
                // a timetable block ("tt:<key>:<day>") starts as itself, so finishing it ticks the block off
                let item = v["ref"].as_str().and_then(|r| {
                    let mut it = r.splitn(3, ':');
                    match (it.next(), it.next()) {
                        (Some("tt"), Some(k)) => (0..self.tt.len()).find(|&i| tt_key(&self.tt[i], i) == k),
                        _ => None,
                    }
                });
                let task = v["task"].as_str().map(str::trim).filter(|t| !t.is_empty()).map(String::from)
                    .or_else(|| item.and_then(|i| self.tt[i]["task"].as_str().map(String::from)))
                    .unwrap_or_else(|| "Focus".into());
                let m = mins(item.and_then(|i| self.tt[i]["mins"].as_i64()).unwrap_or(25));
                if self.brk.is_some() {
                    self.end_break(now, false);
                }
                self.start_session_item(now, &crate::session::clip(&task, 80), m.min(240) as f64, item);
                true
            }
            "pause" | "resume" => {
                let want = c == "pause";
                match &self.session {
                    Some(s) if s.paused != want => {
                        self.toggle_pause();
                        true
                    }
                    _ => false,
                }
            }
            "finish" | "stop" => {
                if self.session.is_none() {
                    return false;
                }
                self.end_session(now, c == "finish");
                true
            }
            "break" => {
                if self.brk.is_some() {
                    return false;
                }
                self.start_break(now, v["mins"].as_i64().map(|_| mins(5).min(60)));
                true
            }
            "endbreak" => {
                if self.brk.is_none() {
                    return false;
                }
                self.end_break(now, false);
                true
            }
            "lockin" => {
                if self.lockin.is_some() {
                    return false;
                }
                self.lockin_start(now, v["mins"].as_i64().map(|_| mins(50)), false).is_some()
            }
            "unlock" => {
                if self.lockin.is_none() {
                    return false;
                }
                self.lockin_stop(now, false, false);
                true
            }
            "ping" => true,
            _ => false,
        }
    }

    /// one sealed message from the phone, already opened
    pub fn phone_message(&mut self, v: &Value) -> Option<String> {
        match read_phone(v)? {
            FromPhone::Health(days) => {
                let mut st = health_store();
                health_merge(&mut st, &days, unix_now());
                let _ = std::fs::write(data_dir().join("phone_health.json"), crate::py_json_ascii(&st));
                None
            }
            // the remote's commands need the app clock: phonenet hands them to phone_command
            FromPhone::Cmd(..) => None,
            FromPhone::Hello(dev) => {
                state_set("phone", json!(dev));
                Some("Kon! Your phone is linked with me now~ Your plans will show up there.".into())
            }
            FromPhone::Done(r) => {
                let now = unix_now();
                let mut it = r.splitn(3, ':');
                match (it.next(), it.next(), it.next()) {
                    (Some("ema"), Some(id), _) => self.ema_mark(id, true),
                    (Some("tt"), Some(k), Some(day)) => {
                        if let Some(i) = (0..self.tt.len()).find(|&i| tt_key(&self.tt[i], i) == k) {
                            self.tt_mark_day(now, i, true, day);
                        }
                    }
                    (Some("dl"), Some(k), _) => {
                        let mut dls = crate::plan::load_deadlines();
                        let mut hit = false;
                        for d in dls.iter_mut() {
                            let id = d["zid"].as_str().filter(|z| !z.is_empty()).map(String::from)
                                .unwrap_or_else(|| format!("{}-{}", d["date"].as_str().unwrap_or(""), d["title"].as_str().unwrap_or("")));
                            if id == k {
                                d["done"] = json!(true);
                                hit = true;
                            }
                        }
                        if hit {
                            crate::plan::save_deadlines(&mut dls);
                        }
                    }
                    _ => {}
                }
                None
            }
        }
    }
}
