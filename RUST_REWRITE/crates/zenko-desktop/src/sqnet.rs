//! The Town square's network side (zenko.py SquareLink.run / post, square_connect / square_disconnect): one
//! background thread holds the ntfy stream open and feeds every line to the shared link; posts go on their own
//! short-lived threads. The page reads the link (state, messages, reports) every paint.

use crate::net::{Req, request};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use zenko_desktop::squarelink::{SQUARE_SERVER, SQUARE_TOPIC, SquareLink};
use zenko_desktop::setpage::APP_VERSION;

struct Conn {
    link: Arc<Mutex<SquareLink>>,
    stop: Arc<AtomicBool>,
    alive: Arc<AtomicBool>,
}

static SQ: Mutex<Option<Conn>> = Mutex::new(None);
static BOOTED: AtomicBool = AtomicBool::new(false);

fn ua() -> String {
    format!("Zenko/{APP_VERSION}")
}

fn unix_now() -> f64 {
    zenko_desktop::unix_now()
}

/// the link, if there is one (self._sq)
pub fn link() -> Option<Arc<Mutex<SquareLink>>> {
    SQ.lock().unwrap().as_ref().map(|c| c.link.clone())
}

/// SquareLink.start: the stream thread, unless it already runs
fn start(c: &Conn) {
    if c.alive.load(Ordering::SeqCst) {
        return;
    }
    c.stop.store(false, Ordering::SeqCst);
    c.alive.store(true, Ordering::SeqCst);
    let (link, stop, alive) = (c.link.clone(), c.stop.clone(), c.alive.clone());
    std::thread::spawn(move || {
        run(&link, &stop);
        alive.store(false, Ordering::SeqCst);
    });
}

/// one GET of the square: streams lines into the link; Ok(true) when real JSON came (not a filter's web page)
fn fetch(link: &Arc<Mutex<SquareLink>>, stop: &Arc<AtomicBool>, url: &str, timeout_ms: i32) -> Result<bool, String> {
    let mut pending: Vec<u8> = vec![];
    let (mut json, mut html) = (false, false);
    let ua = ua();
    let r = request(&Req { url, ua: &ua, timeout_ms, ..Default::default() }, &mut |b| {
        if stop.load(Ordering::SeqCst) {
            return false;
        }
        pending.extend_from_slice(b);
        if !json && pending.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'<') {
            html = true;
            return false;
        }
        while let Some(i) = pending.iter().position(|&c| c == b'\n') {
            let raw: Vec<u8> = pending.drain(..=i).collect();
            if !json && raw.trim_ascii_start().starts_with(b"{") {
                json = true;
                link.lock().unwrap().state = "live".into();
            }
            link.lock().unwrap().line(&raw, unix_now());
        }
        true
    });
    if html {
        return Err("this network's filter blocks the square's server (try another server in Settings)".into());
    }
    match r {
        Ok(code) if code >= 400 => Err(format!("the server said {code}")),
        Ok(_) => Ok(json),
        // (a live stream that timed out between keepalives is a normal end)
        Err(_) if json => Ok(true),
        Err(e) => Err(e),
    }
}

fn nap(stop: &Arc<AtomicBool>, secs: f64) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs_f64(secs);
    while std::time::Instant::now() < until && !stop.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// SquareLink.run, plus (Rust) a school/office-network fallback: many filtering proxies hold a streamed answer back
/// until it ends, so a live stream never shows anything. When the stream can't get going, the square polls
/// (`?poll=1`, a short ordinary request every few seconds, which those proxies pass) and tries streaming again later.
fn run(link: &Arc<Mutex<SquareLink>>, stop: &Arc<AtomicBool>) {
    let mut backoff = 3.0f64;
    let mut polling_until: Option<std::time::Instant> = None;
    let mut first = true;
    while !stop.load(Ordering::SeqCst) {
        let url = {
            let mut l = link.lock().unwrap();
            if l.state != "live" {
                l.state = "connecting".into();
            }
            l.stream_url()
        };
        // a quick poll first (and all the time in polling mode): history shows at once on every network
        let poll_url = format!("{url}&poll=1");
        if first || polling_until.is_some() {
            first = false;
            match fetch(link, stop, &poll_url, 20000) {
                Ok(_) => {
                    let mut l = link.lock().unwrap();
                    l.state = "live".into();
                    l.err.clear();
                    backoff = 3.0;
                }
                Err(e) => {
                    let mut l = link.lock().unwrap();
                    l.state = "error".into();
                    l.err = e.chars().take(120).collect();
                    drop(l);
                    nap(stop, backoff);
                    backoff = (backoff * 2.0).min(60.0);
                    continue;
                }
            }
            if let Some(u) = polling_until {
                if std::time::Instant::now() < u {
                    nap(stop, 4.0);
                    continue;
                }
                polling_until = None;
            }
        }
        if stop.load(Ordering::SeqCst) {
            return;
        }
        // stream; ntfy answers with an "open" line at once, so 12 s of silence means a buffering proxy
        let t0 = std::time::Instant::now();
        let r = fetch(link, stop, &url, 75000);
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let silent = t0.elapsed().as_secs_f64() > 12.0;
        match r {
            Ok(true) => {
                backoff = 3.0;
                continue;
            }
            // the stream sat silent (or refused): poll for 10 minutes, then try streaming again
            Ok(false) => {}
            Err(_) if silent => {}
            Err(e) => {
                let mut l = link.lock().unwrap();
                l.state = "error".into();
                l.err = e.chars().take(120).collect();
            }
        }
        polling_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(600));
        if silent {
            continue;
        }
        nap(stop, backoff);
        backoff = (backoff * 2.0).min(60.0);
    }
}

/// SquareLink.stop
fn stop(c: &Conn) {
    c.stop.store(true, Ordering::SeqCst);
    c.link.lock().unwrap().state = "off".into();
}

/// Zenko23.square_connect (cfg square_on, square_server; the look from z23_my_look_wire)
pub fn connect(cfg: &zenko_desktop::Cfg) {
    if !cfg.b("square_on", false) {
        return;
    }
    let srv = cfg.raw.get("square_server").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or(SQUARE_SERVER).trim()
        .to_string();
    let look = look_wire(cfg);
    let mut g = SQ.lock().unwrap();
    if let Some(c) = g.as_ref()
        && c.link.lock().unwrap().server == srv.trim_end_matches('/')
    {
        c.link.lock().unwrap().look = Some(look);
        start(c);
        return;
    }
    if let Some(c) = g.as_ref() {
        stop(c);
    }
    let mut l = SquareLink::new(&srv, SQUARE_TOPIC);
    l.look = Some(look);
    let c = Conn { link: Arc::new(Mutex::new(l)), stop: Arc::new(AtomicBool::new(false)), alive: Arc::new(AtomicBool::new(false)) };
    start(&c);
    *g = Some(c);
}

/// square_disconnect
pub fn disconnect() {
    if let Some(c) = SQ.lock().unwrap().as_ref() {
        stop(c);
    }
}

/// z23_my_look_wire
pub fn look_wire(cfg: &zenko_desktop::Cfg) -> (i64, bool, i64) {
    let i = |k: &str, d: i64| cfg.raw.get(k).and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))).unwrap_or(d);
    (i("z23_yukata", 3), cfg.b("z23_mask", false), i("z23_hair", 0))
}

/// the look the link sends changed (z23_set_look)
pub fn set_look(cfg: &zenko_desktop::Cfg) {
    if let Some(l) = link() {
        l.lock().unwrap().look = Some(look_wire(cfg));
    }
}

/// SquareLink.post on a background thread (self.bg); `done` gets None when it went, or the error
pub fn post(uid: String, name: String, text: String, rep: Option<String>, done: impl FnOnce(Option<String>) + Send + 'static) {
    let Some(l) = link() else {
        done(Some("not connected".into()));
        return;
    };
    let (url, body) = l.lock().unwrap().post_req(&uid, &name, &text, rep.as_deref());
    std::thread::spawn(move || {
        let ua = ua();
        let r = request(&Req { no_proxy: false, url: &url, method: "POST", ua: &ua, headers: "Content-Type: text/plain", body: body.as_bytes(),
                               timeout_ms: 15000, len: None }, &mut |_| true);
        done(r.err());
    });
}

/// the app's start: square_connect 15 s in when the square is on
pub fn boot(t: f64, cfg: &zenko_desktop::Cfg) {
    if t >= 15.0 && !BOOTED.swap(true, Ordering::SeqCst) {
        connect(cfg);
    }
}
