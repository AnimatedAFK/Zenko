//! (times are time.time(), like zenko.py's)
//! brain_pull / pull_text / pull_watch: downloading a model through Ollama with its progress
//! (in an open book's Tutor brain card, on the chat's status line and in a bubble every 2 minutes).

use crate::{Companion, Ev};
use std::sync::Mutex;

#[derive(Clone, Debug, Default)]
pub struct Pull {
    pub name: String,
    pub done: f64,
    pub total: f64,
    pub status: String,
    pub t0: f64,
    pub end: Option<f64>,
    pub err: Option<String>,
    pub said: f64,
}

/// self._pull (the job's thread fills in the progress)
static PULL: Mutex<Option<Pull>> = Mutex::new(None);

pub fn get() -> Option<Pull> {
    PULL.lock().ok()?.clone()
}

fn upd(f: impl FnOnce(&mut Pull)) {
    if let Ok(mut g) = PULL.lock() {
        if let Some(p) = g.as_mut() {
            f(p)
        }
    }
}

/// tests set the download's state (None: nothing downloading)
pub fn set(p: Option<Pull>) {
    if let Ok(mut g) = PULL.lock() {
        *g = p;
    }
}

/// pull_text()
pub fn pull_text(now: f64) -> String {
    let Some(p) = get() else { return String::new() };
    if p.end.is_some() {
        return match &p.err {
            None => "finished".into(),
            Some(e) => format!("failed: {}", crate::session::clip(e, 60)),
        };
    }
    if p.total > 0.0 {
        let pct = 100.0 * p.done / p.total;
        let el = (now - p.t0).max(1.0);
        let rate = p.done / el;
        let left = if rate > 1000.0 { Some((p.total - p.done) / rate) } else { None };
        return format!("{}% \u{b7} {:.1} of {:.1} GB{}", pct as i64, p.done / 1e9, p.total / 1e9,
                       match left {
                           Some(l) if l != 0.0 => format!(" \u{b7} about {} left", crate::ema::fmt_hm(1.max((l / 60.0).floor() as i64))),
                           _ => String::new(),
                       });
    }
    match p.status.as_str() {
        "pulling manifest" => "starting...".into(),
        "verifying sha256 digest" => "checking the file...".into(),
        "writing manifest" => "almost done...".into(),
        s => format!("{s}..."),
    }
}

/// the book card's progress: (label text, bar fraction), while a download is on or ended under 10 minutes ago
pub fn card(now: f64) -> Option<(String, f64)> {
    let p = get()?;
    if p.end.is_some_and(|e| now - e >= 600.0) {
        return None;
    }
    let mut f = if p.total > 0.0 { p.done / p.total } else { 0.0 };
    if p.end.is_some() && p.err.is_none() {
        f = 1.0;
    }
    Some((format!("Downloading {}: {}", p.name, pull_text(now)), f))
}

/// pull_watch's chat status line: Some(text) to show (empty clears it), None to leave the line alone
pub fn chat_status(now: f64) -> Option<String> {
    let p = get()?;
    match p.end {
        None => Some(format!("Downloading {}: {}", p.name, pull_text(now))),
        Some(e) if now - e < 3.0 => Some(String::new()),
        _ => None,
    }
}

/// brain_pull's job: POST /api/pull with stream on, each JSON line moving the progress; the last status
pub fn pull_run(name: &str) -> Result<String, String> {
    let body = serde_json::to_vec(&serde_json::json!({"model": name, "stream": true})).unwrap();
    let r = crate::web::Req { url: format!("{}/api/pull", crate::brain::ollama_base()), method: "POST".into(),
                              ua: "Python-urllib/3.12".into(), headers: "content-type: application/json".into(), body,
                              timeout_ms: 120_000, no_proxy: true };
    if crate::ollama::is_modern() {
        crate::ollama::tags(true)?;
    }
    let mut buf: Vec<u8> = vec![];
    let mut err: Option<String> = None;
    let line = |l: &[u8], err: &mut Option<String>| {
        let Ok(j) = serde_json::from_slice::<serde_json::Value>(l) else { return };
        if let Some(e) = j.get("error").filter(|e| !e.is_null() && e.as_str() != Some("")) {
            *err = Some(e.as_str().map(String::from).unwrap_or_else(|| e.to_string()));
            return;
        }
        upd(|p| {
            if let Some(s) = j.get("status").and_then(|s| s.as_str()) {
                p.status = s.into();
            }
            if let Some(t) = j.get("total").and_then(|t| t.as_f64()).filter(|t| *t != 0.0) {
                p.total = t;
                p.done = j.get("completed").and_then(|c| c.as_f64()).unwrap_or(0.0);
            }
        });
    };
    let res = crate::web::fetch(&r, &mut |b, _| {
        buf.extend_from_slice(b);
        while let Some(i) = buf.iter().position(|c| *c == b'\n') {
            let l: Vec<u8> = buf.drain(..=i).collect();
            line(&l, &mut err);
            if err.is_some() {
                return false;
            }
        }
        true
    });
    if err.is_none() && !buf.is_empty() {
        let l = std::mem::take(&mut buf);
        line(&l, &mut err);
    }
    if let Some(e) = err {
        return Err(e);
    }
    res?;
    Ok(get().map(|p| p.status).unwrap_or_default())
}

impl Companion {
    /// brain_pull(name)
    pub fn brain_pull(&mut self, _now: f64, name: &str) {
        let now = crate::unix_now();
        if let Some(p) = get().filter(|p| p.end.is_none()) {
            let s = format!("I'm already downloading {} ({})~", p.name, pull_text(now));
            self.say(&s, 6.0);
            return;
        }
        if let Ok(mut g) = PULL.lock() {
            *g = Some(Pull { name: name.into(), status: "starting".into(), t0: now, ..Default::default() });
        }
        self.say(&format!("Downloading {name}~ I'll show the progress in the book and tell you when it's done."), 8.0);
        self.jobs.push(crate::brainflow::Job::Pull(name.into()));
    }

    /// brain_pull's fin(res, err)
    pub fn pull_fin(&mut self, _now: f64, name: &str, r: Result<String, String>) {
        let now = crate::unix_now();
        let e = match &r {
            Ok(s) if s == "success" => None,
            Ok(s) => Some(s.clone()),
            Err(e) => Some(e.clone()),
        };
        upd(|p| {
            p.end = Some(now);
            p.err = e.clone();
        });
        let name_done = self.setup_pulled(_now, name, e.as_deref());
        let msg = match &e {
            None if name_done => format!("Got {name}!"),
            None => format!("Got {name}! The tutor in this book uses it now~"),
            Some(e) if crate::ollama::is_modern() => format!("Couldn't download {name}: {e}."),
            Some(e) => format!("Couldn't download {name} ({e}). Is Ollama running?"),
        };
        if !name_done || e.is_some() {
            self.say(&msg, 10.0);
        }
        self.events.push(Ev::Beep { kind: if e.is_none() { "happy" } else { "sad" }.into(), variety: false });
        self.events.push(Ev::Command("hub_refresh_page:notebook".into()));
    }

    /// pull_watch's every-2-minutes bubble (the bars and the status line are drawn by the windows)
    pub fn pull_watch(&mut self) {
        let now = crate::unix_now();
        let Some(p) = get() else { return };
        if p.end.is_none() && p.total > 0.0 && now - p.said > 120.0 && now - p.t0 > 30.0 {
            upd(|q| q.said = now);
            let s = format!("Download: {}", pull_text(now));
            self.say(&s, 5.0);
        }
    }

    /// the "download status" chat answer
    pub fn pull_status_reply(&self, now: f64) -> Option<String> {
        get().map(|p| format!("{}: {}", p.name, pull_text(now)))
    }
}
