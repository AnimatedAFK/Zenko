//! zenko.py's smart brains (stage 5b): Ollama on this PC (_ollama_json, ollama_models, brain_names, pick_model,
//! pick_vision, ollama_vision, summarise_llm) and the optional online brain (ONLINE, online_set/ready/name,
//! _post_json, online_chat for Gemini / Groq / OpenRouter, online_test), the IB-terms rule (ib_msgs), and reading
//! the brain's JSON (json_latex_fix, parse_brain). The prompts come from zenko.py itself (data/brain.json made by
//! tools/make_brain_data.py). Errors are the strings zenko.py's exceptions carry ("RATE", "KEY: ...", "HTTP 404 ...").

use crate::session::clip;
use crate::web::{self, Req};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::{Mutex, OnceLock};

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).unwrap())
    }};
}

pub fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("../data/brain.json")).expect("brain.json"))
}

pub fn text(k: &str) -> &'static str {
    data()[k].as_str().unwrap_or("")
}

/// OLLAMA (FOX_OLLAMA points it elsewhere for tests)
pub fn ollama_base() -> String {
    if let Ok(u) = std::env::var("FOX_OLLAMA") {
        return u;
    }
    if crate::ollama::is_modern()
        && let Some(u) = std::env::var("OLLAMA_HOST").ok().and_then(|h| crate::ollama::host_url(&h)) {
        return u;
    }
    text("OLLAMA").to_string()
}

// ---- the online brain's state (ONLINE) -----------------------------------------------------------------------------
#[derive(Clone, Debug, Default)]
pub struct Online {
    pub on: bool,
    pub provider: String,
    pub keys: serde_json::Map<String, Value>,
    pub model: String,
    pub cool: f64,
    pub gem_model: Option<String>,
    pub last_err: String,
}

static ONLINE: Mutex<Option<Online>> = Mutex::new(None);

pub fn online() -> Online {
    ONLINE.lock().unwrap().clone().unwrap_or_else(|| Online { provider: "gemini".into(), ..Default::default() })
}

pub fn online_do<R>(f: impl FnOnce(&mut Online) -> R) -> R {
    let mut g = ONLINE.lock().unwrap();
    if g.is_none() {
        *g = Some(Online { provider: "gemini".into(), ..Default::default() });
    }
    f(g.as_mut().unwrap())
}

/// online_set(cfg)
pub fn online_set(cfg: &Value) {
    let provs = data()["ONLINE_PROVIDERS"].as_array().cloned().unwrap_or_default();
    let p = cfg["online_provider"].as_str().unwrap_or("");
    let ok = provs.iter().any(|x| x[0] == p);
    online_do(|o| {
        o.on = crate::plan::truthy(&cfg["online_on"]);
        o.provider = if ok { p.to_string() } else { "gemini".into() };
        o.keys = cfg["online_keys"].as_object().cloned().unwrap_or_default();
        o.model = cfg["online_model"].as_str().unwrap_or("").trim().to_string();
    });
}

/// online_ready(): on, has a key, not cooling down after a rate limit
pub fn online_ready() -> bool {
    let o = online();
    o.on && o.keys.get(&o.provider).and_then(|v| v.as_str()).is_some_and(|k| !k.trim().is_empty()) && crate::unix_now() >= o.cool
}

/// online_name()
pub fn online_name() -> String {
    let o = online();
    if o.provider == "gemini" {
        return if !o.model.is_empty() { o.model } else { o.gem_model.unwrap_or_else(|| "Gemini".into()) };
    }
    if !o.model.is_empty() {
        return o.model;
    }
    data()["OPENAI_LIKE"][&o.provider][1].as_str().unwrap_or("").rsplit('/').next().unwrap_or("").to_string()
}

/// ib_msgs(messages): the IB terminology rule in the system message (once)
pub fn ib_msgs(messages: &[Value]) -> Vec<Value> {
    let mut msgs: Vec<Value> = messages.to_vec();
    if msgs.iter().any(|m| m["content"].as_str().unwrap_or("").contains("Terminology rule:")) {
        return msgs;
    }
    let rule = text("IB_RULE");
    if msgs.first().is_some_and(|m| m["role"] == "system") {
        let c = msgs[0]["content"].as_str().unwrap_or("").to_string();
        msgs[0]["content"] = format!("{c}\n\n{rule}").into();
    } else {
        msgs.insert(0, json!({"role": "system", "content": rule}));
    }
    msgs
}

fn img_mime(b64: &str) -> &'static str {
    if b64.starts_with("/9j/") { "image/jpeg" } else { "image/png" }
}

/// one request: (status, body), or Err(what went wrong on the way)
fn send(url: &str, method: &str, body: Option<&[u8]>, headers: &str, ua: &str, timeout: f64, no_proxy: bool) -> Result<(u32, Vec<u8>), String> {
    let r = Req { url: url.into(), method: method.into(), ua: ua.into(), headers: headers.into(), body: body.unwrap_or_default().to_vec(),
                  timeout_ms: (timeout * 1000.0) as i32, no_proxy };
    let mut out = vec![];
    match web::fetch(&r, &mut |b, _| {
        out.extend_from_slice(b);
        true
    }) {
        Ok(st) => Ok((st, out)),
        Err(e) => match e.strip_prefix("HTTP Error ").and_then(|c| c.split(':').next()).and_then(|c| c.trim().parse::<u32>().ok()) {
            Some(code) => Ok((code, out)),
            None => Err(e),
        },
    }
}

/// _post_json(url, body, headers, timeout)
fn post_json(url: &str, body: &Value, headers: &[(&str, String)], timeout: f64) -> Result<Value, String> {
    let mut h = "content-type: application/json".to_string();
    for (k, v) in headers {
        h += &format!("\r\n{k}: {v}");
    }
    let raw = crate::squarelink::py_dumps(body);
    let (st, b) = send(url, "POST", Some(raw.as_bytes()), &h, "Zenko", timeout, false)?;
    if st >= 400 {
        let detail = match serde_json::from_slice::<Value>(&b) {
            Ok(d) => match d["error"]["message"].as_str().filter(|s| !s.is_empty()) {
                Some(m) => m.to_string(),
                None => py_str(&d),
            },
            Err(_) => String::new(),
        };
        if st == 429 {
            online_do(|o| o.cool = crate::unix_now() + 90.0);
            return Err("RATE".into());
        }
        if st == 401 || st == 403 {
            return Err(format!("KEY: {}", clip(if detail.is_empty() { "the key was refused" } else { &detail }, 120)));
        }
        return Err(format!("HTTP {st} {}", clip(&detail, 160)));
    }
    serde_json::from_slice(&b).map_err(|e| format!("Expecting value: {e}"))
}

/// str(a JSON value) as Python prints the dict
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => format!("'{s}'"),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True".into() } else { "False".into() },
        Value::Number(n) => n.to_string(),
        Value::Array(a) => format!("[{}]", a.iter().map(py_str).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("'{k}': {}", py_str(v))).collect::<Vec<_>>().join(", ")),
    }
}

/// _strip_think(t)
pub fn strip_think(t: &str) -> String {
    let t = rx!(r"(?s)<think>.*?</think>").replace_all(t, "").to_string();
    let t = match t.split_once("</think>") {
        Some((_, b)) => b.to_string(),
        None => t,
    };
    t.trim().to_string()
}

/// online_chat(messages, json_mode, search, timeout, max_tokens, temperature) -> (text, web sources)
pub fn online_chat(messages: &[Value], json_mode: bool, search: bool, timeout: f64, max_tokens: i64, temperature: f64)
                   -> Result<(String, Vec<(String, String)>), String> {
    if !online_ready() {
        return Err("OFFLINE".into());
    }
    let o = online();
    let key = o.keys[&o.provider].as_str().unwrap_or("").trim().to_string();
    let mut ms = Value::Array(ib_msgs(messages));
    crate::memory::strip_msgs(&mut ms, true); // what she remembers about you stays on this PC
    let messages = ms.as_array().cloned().unwrap_or_default();
    if o.provider == "gemini" {
        let system = messages.iter().filter(|m| m["role"] == "system").map(|m| m["content"].as_str().unwrap_or("").to_string())
            .collect::<Vec<_>>().join("\n\n");
        let mut contents: Vec<Value> = vec![];
        for m in messages.iter().filter(|m| m["role"] != "system") {
            let c = m["content"].as_str().filter(|s| !s.is_empty()).unwrap_or(" ");
            let mut parts = vec![json!({"text": c})];
            for im in m["images"].as_array().cloned().unwrap_or_default() {
                let s = im.as_str().unwrap_or("");
                parts.push(json!({"inline_data": {"mime_type": img_mime(s), "data": s}}));
            }
            let role = if m["role"] == "assistant" { "model" } else { "user" };
            if contents.last().is_some_and(|l| l["role"] == role) {
                contents.last_mut().unwrap()["parts"].as_array_mut().unwrap().extend(parts);
            } else {
                contents.push(json!({"role": role, "parts": parts}));
            }
        }
        let mut gcfg = json!({"temperature": temperature, "maxOutputTokens": max_tokens.max(1024)});
        if json_mode && !search {
            gcfg["responseMimeType"] = "application/json".into();
        }
        let mut body = json!({"contents": contents, "generationConfig": gcfg});
        if !system.is_empty() {
            body["system_instruction"] = json!({"parts": [{"text": system}]});
        }
        if search {
            body["tools"] = json!([{"google_search": {}}]);
        }
        let gm = data()["GEMINI_MODELS"].as_array().cloned().unwrap_or_default();
        let models: Vec<String> = if !o.model.is_empty() { vec![o.model.clone()] } else {
            let mut v: Vec<String> = o.gem_model.iter().cloned().collect();
            v.extend(gm.iter().filter_map(|m| m.as_str()).filter(|m| Some(m.to_string()) != o.gem_model).map(String::from));
            v
        };
        let mut last: Option<String> = None;
        for mdl in models {
            let url = format!("{}/v1beta/models/{mdl}:generateContent",
                              std::env::var("FOX_GEMINI_BASE").unwrap_or_else(|_| "https://generativelanguage.googleapis.com".into()));
            let hdr = [("x-goog-api-key", key.clone())];
            let j = match post_json(&url, &body, &hdr, timeout) {
                Ok(j) => j,
                Err(e) if e.starts_with("HTTP 404") || (e.starts_with("HTTP 400") && body.get("tools").is_some()) => {
                    last = Some(e.clone());
                    if e.starts_with("HTTP 400") {
                        body.as_object_mut().unwrap().remove("tools");
                        match post_json(&url, &body, &hdr, timeout) {
                            Ok(j) => j,
                            Err(e2) => {
                                last = Some(e2);
                                continue;
                            }
                        }
                    } else {
                        continue;
                    }
                }
                Err(e) => return Err(e),
            };
            let cand = j["candidates"].get(0).cloned().unwrap_or(json!({}));
            let txt: String = cand["content"]["parts"].as_array().cloned().unwrap_or_default().iter()
                .filter(|p| !crate::plan::truthy(&p["thought"])).map(|p| p["text"].as_str().unwrap_or("").to_string()).collect();
            let mut srcs = vec![];
            for ch in cand["groundingMetadata"]["groundingChunks"].as_array().cloned().unwrap_or_default() {
                let w = &ch["web"];
                if let Some(u) = w["uri"].as_str().filter(|u| !u.is_empty()) {
                    srcs.push((w["title"].as_str().filter(|t| !t.is_empty()).unwrap_or("web").to_string(), u.to_string()));
                }
            }
            if !txt.trim().is_empty() {
                online_do(|x| x.gem_model = Some(mdl.clone()));
                srcs.truncate(4);
                return Ok((strip_think(&txt), srcs));
            }
            last = Some("EMPTY".into());
        }
        return Err(last.unwrap_or_else(|| "EMPTY".into()));
    }
    let ol = &data()["OPENAI_LIKE"][&o.provider];
    let (url, text_model, vis_model) = (ol[0].as_str().unwrap_or(""), ol[1].as_str().unwrap_or(""), ol[2].as_str().unwrap_or(""));
    let has_img = messages.iter().any(|m| m["images"].as_array().is_some_and(|a| !a.is_empty()));
    let out: Vec<Value> = messages.iter().map(|m| {
        let content = m["content"].as_str().unwrap_or("");
        match m["images"].as_array().filter(|a| !a.is_empty()) {
            Some(ims) => {
                let mut parts = vec![json!({"type": "text", "text": content})];
                for im in ims {
                    let s = im.as_str().unwrap_or("");
                    parts.push(json!({"type": "image_url", "image_url": {"url": format!("data:{};base64,{s}", img_mime(s))}}));
                }
                json!({"role": m["role"], "content": parts})
            }
            None => json!({"role": m["role"], "content": content}),
        }
    }).collect();
    let model = if !o.model.is_empty() { o.model.clone() } else if has_img { vis_model.into() } else { text_model.into() };
    let mut body = json!({"model": model, "messages": out, "temperature": temperature, "max_tokens": max_tokens});
    if json_mode {
        body["response_format"] = json!({"type": "json_object"});
    }
    let url = std::env::var("FOX_OPENAI_BASE").map(|b| format!("{b}/{}", o.provider)).unwrap_or_else(|_| url.to_string());
    let j = post_json(&url, &body, &[("authorization", format!("Bearer {key}"))], timeout)?;
    let txt = j["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string();
    if txt.trim().is_empty() {
        return Err("EMPTY".into());
    }
    Ok((strip_think(&txt), vec![]))
}

/// online_test(): (ok, message)
pub fn online_test() -> (bool, String) {
    match online_chat(&[json!({"role": "user", "content": "Reply with just: kon kon"})], false, false, 30.0, 50, 0.3) {
        Ok((t, _)) => (true, format!("Connected to {}~ ({})", online_name(), clip(t.trim(), 40))),
        Err(e) if e == "RATE" => (false, "The free limit is used up for now. Try again in a minute.".into()),
        Err(e) if e.starts_with("KEY") => (false, "That key didn't work. Copy it again from the sign-up page (it's one long line).".into()),
        Err(e) => (false, format!("Couldn't reach it ({}). Your school network might block it; I'll use your PC's models instead.", clip(&e, 80))),
    }
}

// ---- Ollama --------------------------------------------------------------------------------------------------------
/// _ollama_json(path, payload, timeout); payload["online"] = true lets the online brain answer first
pub fn ollama_json(path: &str, payload: Option<Value>, timeout: f64) -> Result<Value, String> {
    let mut payload = payload;
    if path == "/api/chat"
        && let Some(p) = payload.as_mut()
        && p.is_object() {
        let want_online = p.as_object_mut().unwrap().remove("online").is_some_and(|v| crate::plan::truthy(&v));
        if want_online && online_ready() {
            let msgs = p["messages"].as_array().cloned().unwrap_or_default();
            let np = p["options"]["num_predict"].as_f64().unwrap_or(1000.0) as i64;
            let temp = p["options"]["temperature"].as_f64().unwrap_or(0.3);
            match online_chat(&msgs, crate::plan::truthy(&p["format"]), false, (timeout + 30.0).min(120.0), np + 200, temp) {
                Ok((txt, srcs)) => {
                    let s: Vec<Value> = srcs.into_iter().map(|(a, b)| json!([a, b])).collect();
                    return Ok(json!({"message": {"role": "assistant", "content": txt}, "online": true, "sources": s}));
                }
                Err(e) => {
                    online_do(|o| o.last_err = e.clone());
                    if p["model"] == "online" {
                        return Err(e);
                    }
                }
            }
        }
    }
    if path == "/api/chat"
        && let Some(p) = payload.as_mut()
        && let Some(ms) = p["messages"].as_array().filter(|a| !a.is_empty()).cloned()
        && !ms.iter().any(|m| m["images"].as_array().is_some_and(|a| !a.is_empty()) || m["images"].as_str().is_some_and(|s| !s.is_empty())) {
        p["messages"] = Value::Array(ib_msgs(&ms));
        crate::memory::strip_msgs(&mut p["messages"], false);
    }
    let mut j = if path == "/api/chat" && crate::ollama::is_modern() {
        crate::ollama::chat(payload.unwrap_or(Value::Null), timeout)?
    } else {
        ollama_raw(path, payload.as_ref(), timeout).map_err(|(st, e)| if st >= 400 { format!("HTTP Error {st}: {}", http_reason(st)) } else { e })?
    };
    if let Some(c) = j["message"]["content"].as_str().map(strip_think) {
        j["message"]["content"] = c.into();
    }
    if let Some(r) = j["response"].as_str().map(strip_think) {
        j["response"] = r.into();
    }
    Ok(j)
}

/// one request to Ollama: its JSON, or (HTTP status, what it said); status 0 when there was no answer at all
pub fn ollama_raw(path: &str, payload: Option<&Value>, timeout: f64) -> Result<Value, (u32, String)> {
    let data = payload.map(crate::squarelink::py_dumps);
    let (st, b) = send(&(ollama_base() + path), if data.is_some() { "POST" } else { "GET" }, data.as_deref().map(|s| s.as_bytes()),
                       "content-type: application/json", "Python-urllib/3.12", timeout, true).map_err(|e| (0, e))?;
    if st >= 400 {
        let said = serde_json::from_slice::<Value>(&b).ok().map(|j| match &j["error"] {
            Value::String(s) => s.clone(),
            o => o["message"].as_str().unwrap_or("").to_string(),
        });
        return Err((st, said.unwrap_or_default()));
    }
    serde_json::from_slice(&b).map_err(|e| (0, format!("Expecting value: {e}")))
}

fn http_reason(st: u32) -> &'static str {
    match st {
        400 => "Bad Request",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "",
    }
}

/// ollama_models(): installed model names, or None when Ollama isn't running
pub fn ollama_models() -> Option<Vec<String>> {
    if crate::ollama::is_modern() {
        return models_now(true);
    }
    let j = ollama_json("/api/tags", None, 1.5).ok()?;
    if !j.is_object() {
        return None;
    }
    Some(j["models"].as_array().cloned().unwrap_or_default().iter().map(|m| m["name"].as_str().unwrap_or("").to_string()).collect())
}

/// (Rust) the models that can chat. `start`: open Ollama first when it's closed (takes seconds, so only on a thread)
pub fn models_now(start: bool) -> Option<Vec<String>> {
    match crate::ollama::tags(start) {
        Ok(j) => {
            let v = crate::ollama::chat_models(&j);
            crate::ollama::set_why(if v.is_empty() { crate::ollama::NO_MODEL } else { "" });
            Some(v)
        }
        Err(e) => {
            crate::ollama::set_why(&e);
            None
        }
    }
}

/// brain_names(): like ollama_models, but ["online"] when only the online brain is there
pub fn brain_names() -> Option<Vec<String>> {
    let names = ollama_models();
    if online_ready() && names.as_ref().is_none_or(|n| n.is_empty()) {
        return Some(vec!["online".into()]);
    }
    names
}

/// pick_model(names, wanted)
pub fn pick_model(names: &[String], wanted: &str) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    if names.iter().any(|n| n == wanted) {
        return Some(wanted.to_string());
    }
    let base = wanted.split(':').next().unwrap_or("");
    let local: Vec<&String> = { let l: Vec<&String> = names.iter().filter(|n| !n.contains("cloud")).collect(); if l.is_empty() { names.iter().collect() } else { l } };
    let good: Vec<&&String> = local.iter().filter(|n| n.split(':').next() == Some(base)).collect();
    if let Some(g) = good.first() {
        return Some((**g).clone());
    }
    let good: Vec<&&String> = local.iter().filter(|n| !rx!(r"vl|vision|llava|embed|moondream").is_match(n)).collect();
    if let Some(g) = good.first() {
        return Some((**g).clone());
    }
    Some(local[0].clone())
}

/// pick_vision(names, wanted)
pub fn pick_vision(names: &[String], wanted: &str) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    if !wanted.is_empty() && names.iter().any(|n| n == wanted) {
        return Some(wanted.into());
    }
    let base = wanted.split(':').next().unwrap_or("");
    if let Some(h) = names.iter().find(|n| !base.is_empty() && n.split(':').next() == Some(base)) {
        return Some(h.clone());
    }
    for fam in data()["VISION_FAMILIES"].as_array().cloned().unwrap_or_default() {
        let fam = fam.as_str().unwrap_or("");
        for n in names {
            let (b, tag) = n.split_once(':').unwrap_or((n, ""));
            if b == fam && !n.contains("cloud") && !((fam == "gemma3" || fam == "gemma4") && (tag.starts_with("1b") || tag.starts_with("270m"))) {
                return Some(n.clone());
            }
        }
    }
    // (Rust) the newer families that see pictures (brain.json's list is zenko.py's)
    for fam in ["qwen3.5", "bonsai-2"] {
        if let Some(n) = names.iter().find(|n| n.split(':').next() == Some(fam) && !n.contains("cloud")) {
            return Some(n.clone());
        }
    }
    None
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

pub fn b64encode(data: &[u8]) -> String {
    b64(data)
}

/// ollama_vision(prompt, pngs, model, timeout, system, fmt)
pub fn ollama_vision(prompt: &str, pngs: &[Vec<u8>], model: &str, timeout: f64, system: Option<&str>, fmt: Option<Value>) -> Result<String, String> {
    let names = ollama_models().ok_or("NO_OLLAMA")?;
    let mut model = model.to_string();
    if !names.contains(&model) {
        let base = model.split(':').next().unwrap_or("").to_string();
        let cand: Vec<&String> = names.iter().filter(|n| n.split(':').next() == Some(base.as_str())).collect();
        model = match cand.first() {
            Some(c) => (*c).clone(),
            None => pick_vision(&names, "").ok_or_else(|| format!("NO_VISION:{model}"))?,
        };
    }
    let mut msgs = vec![];
    if let Some(s) = system {
        msgs.push(json!({"role": "system", "content": s}));
    }
    msgs.push(json!({"role": "user", "content": prompt, "images": pngs.iter().map(|p| b64(p)).collect::<Vec<_>>()}));
    let mut payload = json!({"model": model, "messages": msgs, "stream": false, "options": {"temperature": 0.1, "num_predict": 700}});
    if let Some(f) = fmt {
        payload["format"] = f;
    }
    let j = ollama_json("/api/chat", Some(payload), timeout)?;
    Ok(j["message"]["content"].as_str().unwrap_or("").trim().to_string())
}

/// summarise_llm(question, docs, model, style): the brain answers from the pages it was given
pub fn summarise_llm(question: &str, docs: &[crate::lookup::Doc], model: &str, style: &str) -> Result<String, String> {
    let mut src = vec![];
    let mut room: usize = 5200;
    for (i, d) in docs.iter().take(5).enumerate() {
        let chunk: String = d.text.chars().take(1600.min(room)).collect();
        if chunk.is_empty() {
            continue;
        }
        src.push(format!("[{}] {}\n{chunk}", i + 1, d.title));
        room = room.saturating_sub(chunk.chars().count());
        if room < 300 {
            break;
        }
    }
    let sys_msg = format!("You are Zenko, a friendly fox assistant. Answer the user's question using ONLY the web sources given. Plain \
                           text, at most 90 words, no lists unless needed, no links. If the sources don't answer it, say so honestly. Keep \
                           the facts exact; the fox voice is only a light touch. {style}");
    let j = ollama_json("/api/chat", Some(json!({"model": model, "stream": false,
        "messages": [{"role": "system", "content": sys_msg}, {"role": "user", "content": format!("Question: {question}\n\nSources:\n{}", src.join("\n\n"))}],
        "options": {"temperature": 0.2, "num_predict": 260}})), 150.0)?;
    Ok(j["message"]["content"].as_str().unwrap_or("").trim().to_string())
}

// ---- reading the brain's JSON --------------------------------------------------------------------------------------
/// json_latex_fix(raw): LaTeX backslashes small models leave unescaped inside JSON strings
pub fn json_latex_fix(raw: &str) -> String {
    let latexy = rx!(r"^(?:frac|beta|b?inom|times|theta|text|tan\b|tau\b|to\b|triangle|therefore|tilde|nabla|neq|ne\b|nu\b|not|newline|rightarrow|rho\b|right\b|rangle|f\b|forall|bar|big|boxed|bf\b)");
    let mut o = String::with_capacity(raw.len());
    let mut it = raw.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c != '\\' {
            o.push(c);
            continue;
        }
        let Some(&(j, n)) = it.peek() else {
            o.push(c);
            break;
        };
        it.next();
        if n == '\\' {
            o.push_str("\\\\");
            continue;
        }
        if "\"/u".contains(n) {
            o.push('\\');
            o.push(n);
        } else if n == '\'' {
            o.push('\'');
        } else if "bfnrt".contains(n) && !latexy.is_match(&raw[j..]) {
            o.push('\\');
            o.push(n);
        } else {
            o.push_str("\\\\");
            o.push(n);
        }
        let _ = i;
    }
    o
}

/// parse_brain(raw): {"action", "args", "reply"}
pub fn parse_brain(raw: &str) -> Value {
    let d = serde_json::from_str::<Value>(&json_latex_fix(raw)).ok().or_else(|| {
        let m = rx!(r"(?s)\{.*\}").find(raw)?;
        serde_json::from_str::<Value>(&json_latex_fix(m.as_str())).ok()
    });
    match d {
        Some(v) if v.is_object() => v,
        _ => json!({"action": "chat", "args": {}, "reply": if raw.trim().is_empty() { "..." } else { raw.trim() }}),
    }
}
