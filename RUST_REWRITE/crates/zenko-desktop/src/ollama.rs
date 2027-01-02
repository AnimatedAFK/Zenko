//! (Rust) Talking to today's Ollama. zenko.py was written for an Ollama that quietly cut a question that was too long;
//! since it changed its engine it refuses one that doesn't fit the model's window (4096 tokens unless asked otherwise)
//! with HTTP 400. So the app asks for a window that fits, tries again when Ollama says no, opens Ollama when it's
//! installed but closed, and says in plain words what is missing. All of it is on once `modern(..)` was called (the
//! app does, at its start); without it brain.rs behaves exactly like zenko.py, which the golden tests compare.
use serde_json::{Value, json};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

/// opens the installed Ollama without a window; false when it isn't installed
pub type Starter = fn() -> bool;

static STARTER: RwLock<Option<Starter>> = RwLock::new(None);
/// when it was last opened (whoever waits for it holds this)
static STARTED: Mutex<Option<Instant>> = Mutex::new(None);
/// why the brain couldn't answer the last time
static WHY: RwLock<String> = RwLock::new(String::new());
/// how long a just opened Ollama gets
const START_S: u64 = 25;
/// what a request may grow to
const MAX_CTX: i64 = 16384;

/// the app keeps every request at this window, so that Ollama needn't load the model again for a longer one (0: off)
pub static FLOOR: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

pub const NOT_INSTALLED: &str = "Ollama isn't installed on this PC yet (right-click me > Smart brain setup)";
pub const NOT_RUNNING: &str = "Ollama is installed but isn't answering. Open Ollama from the Start menu, then ask me again";
pub const NO_MODEL: &str = "Ollama is running but has no model yet. Right-click me > Smart brain setup > Get the brain (once)";

pub fn modern(s: Starter) {
    *STARTER.write().unwrap() = Some(s);
}

pub fn is_modern() -> bool {
    STARTER.read().unwrap().is_some()
}

/// what stopped the brain the last time ("" when nothing did)
pub fn why() -> String {
    WHY.read().unwrap().clone()
}

pub fn set_why(s: &str) {
    *WHY.write().unwrap() = s.to_string();
}

/// OLLAMA_HOST as the address to call: "0.0.0.0" listens everywhere but is reached at 127.0.0.1
pub fn host_url(h: &str) -> Option<String> {
    let h = h.trim().trim_matches('"').trim_end_matches('/');
    if h.is_empty() {
        return None;
    }
    let (scheme, rest) = h.split_once("://").unwrap_or(("http", h));
    let (host, port) = match rest.rsplit_once(':') {
        Some((a, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => (a, p),
        _ => (rest, if rest == h { "11434" } else if scheme == "https" { "443" } else { "80" }),
    };
    let host = if matches!(host, "" | "0.0.0.0" | "[::]" | "::" | "localhost") { "127.0.0.1" } else { host };
    Some(format!("{scheme}://{host}:{port}"))
}

fn unreachable(e: &str) -> bool {
    !e.starts_with("HTTP Error")
}

/// GET /api/tags, opening Ollama first when it's closed and `start` allows it
pub fn tags(start: bool) -> Result<Value, String> {
    let ask = |t: f64| crate::brain::ollama_raw("/api/tags", None, t);
    let first = ask(if start { 5.0 } else { 1.5 });
    let Some(starter) = *STARTER.read().unwrap() else { return first.map_err(|e| e.1) };
    match first {
        Ok(v) => return Ok(v),
        Err((_, e)) if !start || !unreachable(&e) => return Err(plain(0, &e, "")),
        Err(_) => {}
    }
    let mut last = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    // someone else may have opened it while this one waited for the lock
    if let Ok(v) = ask(1.5) {
        return Ok(v);
    }
    if last.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
        if !starter() {
            return Err(NOT_INSTALLED.into());
        }
        *last = Some(Instant::now());
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(START_S) {
            std::thread::sleep(Duration::from_millis(500));
            if let Ok(v) = ask(2.0) {
                return Ok(v);
            }
        }
    }
    Err(NOT_RUNNING.into())
}

/// the models that can chat, the ones on this PC before Ollama's cloud ones (they need an account)
pub fn chat_models(tags: &Value) -> Vec<String> {
    let mut v: Vec<String> = tags["models"].as_array().into_iter().flatten()
        .filter(|m| m["capabilities"].as_array().is_none_or(|c| c.is_empty() || c.iter().any(|x| x == "completion")))
        .filter_map(|m| m["name"].as_str().map(String::from))
        .filter(|n| !n.contains("embed")).collect();
    v.sort_by_key(|n| n.contains("cloud"));
    v
}

/// a careful guess at how many tokens a request needs, its answer included
fn need(p: &Value) -> i64 {
    let toks = |s: &str| {
        let ascii = s.bytes().filter(|b| b.is_ascii()).count() as i64;
        ascii / 3 + (s.chars().count() as i64 - ascii)
    };
    let mut n = p["options"]["num_predict"].as_i64().unwrap_or(500) + 64;
    for m in p["messages"].as_array().into_iter().flatten() {
        n += toks(m["content"].as_str().unwrap_or("")) + 8;
        n += 2048 * m["images"].as_array().map_or(0, |a| a.len()) as i64;
    }
    n
}

fn window(n: i64) -> i64 {
    [8192, MAX_CTX].into_iter().find(|w| n <= *w).unwrap_or(MAX_CTX)
}

/// asks for a big enough window when Ollama's usual one is too small
pub fn fit(p: &mut Value) {
    let n = need(p).max(FLOOR.load(std::sync::atomic::Ordering::Relaxed));
    let has = p["options"]["num_ctx"].as_i64().unwrap_or(4096);
    if n > has {
        if !p["options"].is_object() {
            p["options"] = json!({});
        }
        p["options"]["num_ctx"] = window(n).into();
    }
}

/// "request (7682 tokens) exceeds the available context size (4096 tokens)": (needed, there is)
fn too_long(msg: &str) -> Option<(i64, i64)> {
    if !msg.contains("exceeds the available context") {
        return None;
    }
    let mut it = msg.split(|c: char| !c.is_ascii_digit()).filter_map(|s| s.parse::<i64>().ok());
    Some((it.next()?, it.next()?))
}

/// what was said before goes first, then the middle of the longest message
fn cut(p: &mut Value, keep: f64) {
    let Some(ms) = p["messages"].as_array_mut() else { return };
    if ms.len() > 2 {
        let sys = ms.first().is_some_and(|m| m["role"] == "system") as usize;
        let last = ms.len() - 1;
        if last > sys {
            ms.drain(sys..last);
            return;
        }
    }
    let Some(m) = ms.iter_mut().max_by_key(|m| m["content"].as_str().map_or(0, |s| s.chars().count())) else { return };
    let c: Vec<char> = m["content"].as_str().unwrap_or("").chars().collect();
    let left = (c.len() as f64 * keep.clamp(0.1, 0.9)) as usize;
    let (a, b) = (left * 7 / 10, left * 3 / 10);
    m["content"] = format!("{}\n[...]\n{}", c[..a].iter().collect::<String>(), c[c.len() - b..].iter().collect::<String>()).into();
}

/// POST /api/chat, mending what can be mended: a question too long for the window, a model that went away, a thinking
/// model that used its whole answer up on thinking
pub fn chat(p: Value, timeout: f64) -> Result<Value, String> {
    let mut p = p;
    if p.get("think").is_none() {
        p["think"] = false.into();
    }
    if p.get("keep_alive").is_none() && FLOOR.load(std::sync::atomic::Ordering::Relaxed) > 0 {
        p["keep_alive"] = "15m".into();
    }
    fit(&mut p);
    let mut renamed = false;
    let mut started = false;
    let mut err = String::new();
    for _ in 0..6 {
        match crate::brain::ollama_raw("/api/chat", Some(&p), timeout) {
            Ok(j) => {
                let m = &j["message"];
                let np = p["options"]["num_predict"].as_i64().unwrap_or(500);
                if m["content"].as_str().unwrap_or("").trim().is_empty() && !m["thinking"].as_str().unwrap_or("").is_empty() && np < 2500 {
                    p["options"]["num_predict"] = 2500.into();
                    fit(&mut p);
                    err = "it thought for too long without answering".into();
                    continue;
                }
                set_why("");
                return Ok(j);
            }
            Err((st, msg)) => {
                let model = p["model"].as_str().unwrap_or("").to_string();
                err = plain(st, &msg, &model);
                if let Some((n, have)) = too_long(&msg) {
                    let np = p["options"]["num_predict"].as_i64().unwrap_or(500);
                    let want = window(n + np + 64);
                    let asked = p["options"]["num_ctx"].as_i64().unwrap_or(0);
                    if want > have && asked < want {
                        p["options"]["num_ctx"] = want.into();
                    } else {
                        cut(&mut p, (have - np.min(have / 3)) as f64 / n.max(1) as f64 * 0.95);
                    }
                } else if st == 404 && !renamed {
                    renamed = true;
                    let names = chat_models(&tags(false)?);
                    match crate::brain::pick_model(&names, &model) {
                        Some(m) if m != model => p["model"] = m.into(),
                        _ => break,
                    }
                } else if st == 400 && msg.contains("think") && p.get("think").is_some() {
                    p.as_object_mut().unwrap().remove("think");
                } else if st == 0 && !started && msg.contains("12029") {
                    // closed since the models were listed (an update does that)
                    started = true;
                    tags(true)?;
                } else {
                    break;
                }
            }
        }
    }
    set_why(&err);
    Err(err)
}

/// an error in words that say what to do. st 0: Ollama wasn't reached at all
pub fn plain(st: u32, msg: &str, model: &str) -> String {
    let l = msg.to_lowercase();
    if st == 0 {
        return if l.contains("timed out") || l.contains("12002") {
            "it took too long. Close a few big programs, or pick a smaller brain in Smart brain setup".into()
        } else if NOT_INSTALLED == msg || NOT_RUNNING == msg {
            msg.into()
        } else {
            NOT_RUNNING.into()
        };
    }
    if l.contains("memory") || l.contains("unable to allocate") || l.contains("failed to allocate") {
        format!("there isn't enough free memory for {model}. Close a few big programs, or pick a smaller brain in Smart brain setup")
    } else if model.contains("cloud") && matches!(st, 401 | 402 | 403 | 429 | 502) {
        format!("{model} runs on Ollama's own servers and they said no. Get a brain of your own in Smart brain setup, it runs on this PC")
    } else if st == 404 {
        format!("the model {model} isn't on this PC. Get it in Smart brain setup")
    } else if l.contains("exceeds the available context") {
        "that was too long for the model to read in one go".into()
    } else if msg.is_empty() {
        format!("Ollama had an error, number {st}. Close and open Ollama, then try again")
    } else {
        format!("Ollama said: {}", crate::session::clip(msg, 160))
    }
}
