//! Two small zenko.py windows: open_brain (the smart brain setup: Ollama's status, the steps, Test it) and
//! edit_distractions (one distracting site or app word per line).
use serde_json::json;
use zenko_desktop::Companion;
use zenko_desktop::theme::Theme;
use zenko_desktop::toolwin::{Tool, ToolFonts, lab_w, set_text};
use zenko_desktop::ui::{Anchor, Fill, Font, Kind, Pack, Side, Ui};

const BRAIN: &str = "brain";
const DIST: &str = "distractions";
const DELAY: &str = "delay";
const BREATHE: &str = "breathing";

/// BREATH: (key, label, [(phase, seconds)])
const BREATH: [(&str, &str, &[(&str, f64)]); 3] = [
    ("calm", "Calm 4-4-6", &[("Breathe in", 4.0), ("Hold", 4.0), ("Breathe out", 6.0)]),
    ("sleep", "Sleepy 4-7-8", &[("Breathe in", 4.0), ("Hold", 7.0), ("Breathe out", 8.0)]),
    ("box", "Box 4-4-4-4", &[("Breathe in", 4.0), ("Hold", 4.0), ("Breathe out", 4.0), ("Rest", 4.0)]),
];

/// the breathing window: canvas, radios, pattern, start time (monotonic), done, colours, fonts, next frame
struct Breath {
    cv: usize,
    radios: Vec<(usize, &'static str)>,
    pat: String,
    t0: Option<f64>,
    done: bool,
    cols: [String; 3],
    night: String,
    ink: String,
    grey: String,
    font: String,
    next: f64,
}

/// the delay picker: its tt rows (checkbox, tt index), the All / None labels, the minute chips and the pause box
#[derive(Default)]
struct Picker {
    rows: Vec<(usize, usize)>,
    all: usize,
    none: usize,
    chips: Vec<(usize, i64)>,
    pause: Option<usize>,
    mins: i64,
}

thread_local! {
    static S: std::cell::RefCell<(usize, usize, usize)> = const { std::cell::RefCell::new((0, 0, 0)) };
    static PK: std::cell::RefCell<Picker> = std::cell::RefCell::new(Picker::default());
    static BR: std::cell::RefCell<Option<Breath>> = const { std::cell::RefCell::new(None) };
}

fn screen() -> (i32, i32) {
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    }
}

fn fonts(font_ui: &str) -> ToolFonts {
    let (mincho, serif, _jpg) = crate::hubw::tool_fonts(font_ui);
    ToolFonts { ui: font_ui.to_string(), serif, jp: mincho }
}

/// check(): what Ollama says
fn brain_status() -> String {
    match zenko_desktop::brain::models_now(false) {
        None if crate::net::start_ollama() => "Status: Ollama was closed, so I've opened it. Give it a few seconds, then press Check again.".into(),
        None => "Status: Ollama isn't installed yet (step 1). Without it I still understand typos and all the normal commands.".into(),
        Some(n) if n.is_empty() => "Status: Ollama is running, but no model is installed yet (step 2).".into(),
        Some(n) => format!("Status: ready!  Installed: {}", n.iter().take(4).cloned().collect::<Vec<_>>().join(", ")),
    }
}

/// the open_brain / edit_distractions commands: true when it was one of them
pub fn open(c: &str, fox: &mut Companion, th: &Theme, font_ui: &str, dpi: f64) -> bool {
    match c {
        "open_brain" => open_brain(fox, th, font_ui, dpi),
        "edit_distractions" => open_dist(fox, th, font_ui, dpi),
        "delay_picker" => open_delay(fox, th, font_ui, dpi),
        "open_breathing" => open_breath(fox, th, font_ui, dpi),
        _ => return false,
    }
    true
}

fn open_brain(fox: &mut Companion, th: &Theme, font_ui: &str, dpi: f64) {
    if crate::uiwin::is_open(BRAIN) {
        crate::uiwin::raise(BRAIN);
        return;
    }
    let f = fonts(font_ui);
    let mut ui = Ui::new(&th.paper);
    let b = lab_w(&mut ui, 0, "\u{2726}  Smart brain   \u{b7}   free, offline, optional", &th.banner, &th.gold,
                  Font::new(&f.ui, 13, true), Anchor::W, false, 0);
    (ui.ws[b].padx, ui.ws[b].pady) = (14, 9);
    ui.pack(b, Pack::default().fill(Fill::X));
    let st = lab_w(&mut ui, 0, &brain_status(), &th.paper, &th.ink, Font::new(&f.ui, 10, true), Anchor::W, true, 500);
    (ui.ws[st].padx, ui.ws[st].pady) = (14, 8);
    ui.pack(st, Pack::default().fill(Fill::X));
    let steps = "Switch it on (one time):\n\
                 1.  Install Ollama - a free, open-source app that runs AI models on your own PC.\n     \
                 Download it ONLY from ollama.com (copies on other sites can be unsafe).\n\
                 2.  Press Get the brain below and I'll download it (llama3.2:3b, about 2 GB, once;\n     \
                 it needs about 3 GB of free memory). Slow PC? Press Smaller brain instead.\n\
                 3.  That's it. If Ollama is closed I open it myself. Then chat with me:\n     \
                 I'll understand typos and everyday wording, e.g. \"remind me to study renal at 5 for an hour\",\n     \
                 and I'll write much better summaries when I search the web for you.\n\n\
                 It all runs on this PC. I only talk to Ollama at 127.0.0.1 (this computer) -\n\
                 the brain itself never goes online and nothing costs money.";
    let sl = lab_w(&mut ui, 0, steps, &th.paper, &th.ink, Font::new(&f.ui, 10, false), Anchor::W, true, 0);
    (ui.ws[sl].padx, ui.ws[sl].pady) = (14, 2);
    ui.pack(sl, Pack::default().fill(Fill::X));
    let bar = ui.frame(0, &th.paper);
    ui.pack(bar, Pack::default().fill(Fill::X).padx(14, 14).pady(10, 12));
    let faces = zenko_desktop::pagekit::Faces { ui: f.ui.clone(), title: String::new() };
    for (i, (t, cmd)) in [("Open ollama.com", "brain_site"), ("Get the brain", "brain_get"), ("Smaller brain", "brain_get1"),
                               ("Check again", "brain_check"), ("Test it", "brain_test")].iter().enumerate() {
        let x = zenko_desktop::pagekit::tt_btn(&mut ui, bar, t, cmd, None, None, 9, 10, 3, th, &faces);
        ui.pack(x, Pack::default().side(Side::Left).padx(if i == 0 { 0 } else { 6 }, 6));
    }
    let on = fox.cfg.b("llm_enabled", true);
    let cb = ui.check(bar, "Use smart brain", &th.paper, &th.ink, Font::new(&f.ui, 10, false), on, &th.field, "brain_use", 1, 2);
    ui.pack(cb, Pack::default().side(Side::Left).padx(10, 10));
    let (sw, sh) = screen();
    crate::uiwin::open_window_fit(BRAIN, "Zenko - smart brain", ui, th.clone(), dpi, |w, _| ((sw - w) / 2, sh / 5));
    S.with(|s| s.borrow_mut().0 = st);
}

fn open_dist(fox: &mut Companion, th: &Theme, font_ui: &str, dpi: f64) {
    if crate::uiwin::is_open(DIST) {
        crate::uiwin::raise(DIST);
        return;
    }
    let f = fonts(font_ui);
    let mut ui = Ui::new(&th.paper);
    let l = lab_w(&mut ui, 0, "One site or app word per line. A window title containing it counts as a distraction.", &th.paper,
                  &th.ink, Font::new(&f.ui, 10, false), Anchor::W, true, 380);
    ui.pack(l, Pack::default().padx(14, 14).pady(12, 4));
    let mut tx = zenko_desktop::tktext::Text::new(Font::new("Consolas", 10, false), &th.ink, &th.field);
    (tx.width_ch, tx.height_ln, tx.hl, tx.bd) = (44, 16, 1, 0);
    let items: Vec<String> = fox.cfg.raw["distractions"].as_array().into_iter().flatten()
        .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).collect();
    let txt = items.join("\n");
    tx.insert_end(&txt, &[]);
    tx.edit = Some(0);
    let t = ui.text(0, tx, "");
    ui.pack(t, Pack::default().padx(14, 14).pady(4, 4));
    ui.focus = Some(t);
    let tool = Tool::new(th, &f);
    let faces = zenko_desktop::pagekit::Faces { ui: f.ui.clone(), title: String::new() };
    let s = zenko_desktop::pagekit::tt_btn(&mut ui, 0, "Save", "dist_save", Some(&th.acc), Some(&th.onacc), 11, 18, 4, th, &faces);
    ui.pack(s, Pack::default().pady(4, 12));
    let _ = tool;
    // a new Toplevel: the window manager places it
    crate::uiwin::open_window_fit(DIST, "Zenko - distracting sites", ui, th.clone(), dpi, |_, _| (120, 120));
    S.with(|x| x.borrow_mut().1 = t);
}

fn mono() -> f64 {
    static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

const S_: f64 = 360.0;

/// flame(s, now) and text(main, sub) onto the canvas
fn breath_draw(ui: &mut Ui, b: &Breath, s: f64, now: f64, main: &str, sub: &str) {
    use zenko_art::palette::mixhex;
    let cv = crate::hubw::canvas(ui, b.cv);
    cv.delete("fl");
    let (cx, cy) = (S_ / 2.0, S_ / 2.0 + 40.0);
    let layers = [(1.0, mixhex(&b.night, &b.cols[0], 0.35)), (0.9, b.cols[0].clone()), (0.66, b.cols[1].clone()), (0.40, b.cols[2].clone())];
    for (li, (k, col)) in layers.iter().enumerate() {
        let sz = s * k;
        let wob = (now * 6.0 + li as f64).sin() * 0.06;
        let mut pts = vec![];
        for i in 0..48 {
            let t = 2.0 * std::f64::consts::PI * i as f64 / 48.0;
            let x = t.sin() * (t / 2.0).sin().abs().powf(1.4);
            let y = t.cos();
            pts.push(cx + sz * 0.62 * x + wob * sz * (1.0 + y) * 0.5);
            pts.push(cy - sz * 1.2 * y + li as f64 * sz * 0.12);
        }
        cv.poly(pts).fill(col).outline("").smooth().tags(&["fl"]);
    }
    let ey = cy + s * 0.05;
    for dx in [-0.16, 0.16] {
        cv.arc(cx + dx * s - 5.0, ey - 4.0, cx + dx * s + 5.0, ey + 4.0, 200.0, 140.0, "arc")
            .outline(&mixhex(&b.cols[0], "#000000", 0.55)).width(2.0).tags(&["fl"]);
    }
    cv.delete("tx");
    cv.text(S_ / 2.0, 22.0, main).fill(&b.ink).font(Font::new(&b.font, 16, true)).tags(&["tx"]);
    cv.text(S_ / 2.0, S_ + 26.0, sub).fill(&b.grey).font(Font::new(&b.font, 10, false)).tags(&["tx"]);
}

/// open_breathing(): breathe with her foxfire
fn open_breath(fox: &mut Companion, th: &Theme, font_ui: &str, dpi: f64) {
    if crate::uiwin::is_open(BREATHE) {
        crate::uiwin::raise(BREATHE);
        return;
    }
    let mut ui = Ui::new(&th.night);
    let cv = ui.canvas(0, &th.night, S_ as i32, S_ as i32 + 40);
    ui.pack(cv, Pack::default().padx(10, 10).pady(10, 0));
    let ctl = ui.frame(0, &th.night);
    ui.pack(ctl, Pack::default().pady(6, 12));
    let pat = fox.cfg.s("breath_pattern", "calm");
    let mut radios = vec![];
    for (k, lab, _) in BREATH {
        let r = ui.check(ctl, lab, &th.night, &th.ink, Font::new(font_ui, 9, false), pat == k, &th.field, &format!("br_pat:{k}"), 0, 2);
        if let Kind::Check { radio, .. } = &mut ui.ws[r].kind {
            *radio = true;
        }
        ui.pack(r, Pack::default().side(Side::Left).padx(4, 4));
        radios.push((r, k));
    }
    let faces = zenko_desktop::pagekit::Faces { ui: font_ui.to_string(), title: String::new() };
    let x = zenko_desktop::pagekit::tt_btn(&mut ui, ctl, "Start", "br_start", Some(&th.acc), Some(&th.onacc), 10, 14, 2, th, &faces);
    ui.pack(x, Pack::default().side(Side::Left).padx(10, 10));
    let pal = &fox.pal;
    let c = |k: u8, d: &str| pal.map[k as usize].map(zenko_art::palette::rgb_hex).unwrap_or_else(|| d.to_string());
    let b = Breath { cv, radios, pat, t0: None, done: false, cols: [c(b'U', "#3d8bff"), c(b'I', "#8fd8ff"), c(b'A', "#e8f7ff")],
                     night: th.night.clone(), ink: th.ink.clone(), grey: th.grey.clone(), font: font_ui.to_string(), next: 0.0 };
    breath_draw(&mut ui, &b, 70.0, mono(), "Breathe with my foxfire", "In as it grows, out as it shrinks. Press Start~");
    let (sw, sh) = screen();
    let name = fox.fox_name();
    crate::uiwin::open_window_fit(BREATHE, &format!("Breathe with {name}"), ui, th.clone(), dpi, |w, h| ((sw - w) / 2, ((sh - h) / 3).max(0)));
    BR.with(|x| *x.borrow_mut() = Some(b));
}

fn breath_out(o: &crate::uiwin::UiOut, fox: &mut Companion, t: f64) {
    let c = o.cmd.as_str();
    if c == "closed" {
        BR.with(|x| *x.borrow_mut() = None);
    } else if let Some(k) = c.strip_prefix("br_pat:") {
        let radios = BR.with(|x| x.borrow_mut().as_mut().map(|b| {
            b.pat = k.to_string();
            b.radios.clone()
        })).unwrap_or_default();
        crate::uiwin::with_ui(BREATHE, |ui, _| for (r, kk) in radios {
            if let Kind::Check { on, .. } = &mut ui.ws[r].kind {
                *on = kk == k;
            }
        });
    } else if c == "br_start" {
        let pat = BR.with(|x| x.borrow_mut().as_mut().map(|b| {
            b.t0 = Some(mono());
            b.done = false;
            b.next = 0.0;
            b.pat.clone()
        })).unwrap_or_default();
        fox.cfg_set("breath_pattern", json!(pat));
        fox.events.push(zenko_desktop::Ev::Beep { kind: "pet".into(), variety: false });
    }
    let _ = t;
}

/// run(token): the next frame every 33 ms while a round is on
pub fn tick(fox: &mut Companion, t: f64) {
    let now = mono();
    let frame = BR.with(|x| {
        let mut g = x.borrow_mut();
        let b = g.as_mut()?;
        let t0 = b.t0?;
        if now < b.next {
            return None;
        }
        b.next = now + 0.033;
        let phases = BREATH.iter().find(|p| p.0 == b.pat).unwrap_or(&BREATH[0]).2;
        let cyc: f64 = phases.iter().map(|p| p.1).sum();
        let e = now - t0;
        let rnd = (e / cyc).floor() as i64;
        let rounds = 5;
        if rnd >= rounds {
            let first = !b.done;
            b.done = true;
            b.t0 = None;
            return Some((60.0, "Well done~".to_string(), format!("You did {rounds} calm breaths. How do you feel?"), first));
        }
        let mut x = e - rnd as f64 * cyc;
        let mut cur = phases[phases.len() - 1];
        for p in phases {
            cur = *p;
            if x < p.1 {
                break;
            }
            x -= p.1;
        }
        let (name, d) = cur;
        let f = x / d;
        let ease = (1.0 - (std::f64::consts::PI * f).cos()) / 2.0;
        let (lo, hi) = (55.0, 125.0);
        let s = match name {
            "Breathe in" => lo + (hi - lo) * ease,
            "Breathe out" => hi - (hi - lo) * ease,
            "Hold" => hi + 2.0 * (now * 3.0).sin(),
            _ => lo + 1.5 * (now * 3.0).sin(),
        };
        Some((s, format!("{name}..."), format!("{}   \u{b7}   round {} of {rounds}", (d - x) as i64 + 1, rnd + 1), false))
    });
    let Some((s, main, sub, finished)) = frame else { return };
    BR.with(|x| {
        if let Some(b) = x.borrow().as_ref() {
            crate::uiwin::with_ui(BREATHE, |ui, _| breath_draw(ui, b, s, now, &main, &sub));
        }
    });
    if finished {
        fox.award(t, "breathe");
        fox.stat_add("breaths", 1);
        fox.events.push(zenko_desktop::Ev::Beep { kind: "done".into(), variety: false });
        fox.say("Otsukare~ that was lovely. Your shoulders look lighter already, ne~", 8.0);
    }
}

fn hm(sod: i64) -> String {
    format!("{:02}:{:02}", sod.rem_euclid(86400) / 3600, sod.rem_euclid(3600) / 60)
}

/// delay_picker(): tick what to push back, pick the minutes
fn open_delay(fox: &mut Companion, th: &Theme, font_ui: &str, dpi: f64) {
    crate::uiwin::close(DELAY);
    let nl = zenko_desktop::plan::naive(zenko_desktop::unix_now());
    let today = nl.div_euclid(86400.0) as i64;
    let d = zenko_desktop::plan::iso(today);
    let mut items = vec![];
    for i in zenko_desktop::tt::tt_today(&fox.tt, &d) {
        let it = &fox.tt[i];
        if zenko_desktop::tt::tt_done(it, &d) {
            continue;
        }
        let Some((h, m)) = it["start"].as_str().and_then(|s| s.split_once(':')) else { continue };
        let (Ok(h), Ok(m)) = (h.trim().parse::<i64>(), m.trim().parse::<i64>()) else { continue };
        let st = (today * 86400 + h * 3600 + m * 60) as f64;
        let en = st + it["mins"].as_f64().unwrap_or(0.0) * 60.0;
        if en < nl {
            continue;
        }
        items.push((i, st, en));
    }
    let f = fonts(font_ui);
    let bg = th.card.clone();
    let mut ui = Ui::new(&bg);
    (ui.ws[0].padx, ui.ws[0].pady) = (4, 4);
    let hd = ui.frame(0, &bg);
    ui.pack(hd, Pack::default().fill(Fill::X).padx(18, 18).pady(14, 4));
    let jp = if f.jp.is_empty() { f.ui.clone() } else { f.jp.clone() };
    let k = ui.label(hd, "\u{6025}", &bg, &zenko_art::palette::mixhex(zenko_desktop::hubwin::SHU, &th.ink, 0.2), Font::new(&jp, 20, true));
    ui.pack(k, Pack::default().side(Side::Left).padx(0, 10));
    let t = ui.label(hd, "What needs to move?", &bg, &th.ink, Font::new(&f.serif, 15, false));
    ui.pack(t, Pack::default().side(Side::Left));
    let l = lab_w(&mut ui, 0, "Tick only the things you want pushed back. Everything else stays where it is.", &bg, &th.grey,
                  Font::new(&f.ui, 9, false), Anchor::W, true, 380);
    ui.pack(l, Pack::default().fill(Fill::X).padx(18, 18).pady(0, 8));
    let bx = ui.frame(0, &bg);
    ui.pack(bx, Pack::default().fill(Fill::X).padx(18, 18));
    let mut pk = Picker { mins: 20, ..Default::default() };
    for (k, (i, st, en)) in items.iter().take(12).enumerate() {
        let it = &fox.tt[*i];
        let task = it["task"].as_str().map(String::from).unwrap_or_else(|| it["task"].to_string());
        let now_on = *st <= nl && nl < *en;
        let txt = format!("{}\u{2013}{}   {}{}", it["start"].as_str().unwrap_or(""), hm(*en as i64), zenko_desktop::session::clip(&task, 34),
                          if now_on { "   (now)" } else { "" });
        let cb = ui.check(bx, &txt, &bg, &th.ink, Font::new(&f.ui, 10, false), k == 0, &th.field, &format!("dl_row:{k}"), 0, 2);
        ui.pack(cb, Pack::default().fill(Fill::X));
        pk.rows.push((cb, *i));
    }
    if items.is_empty() {
        let l = ui.label(bx, "Nothing else on today's timetable. I can still pause your timer.", &bg, &th.grey,
                         Font { family: f.serif.clone(), size: 10, bold: false, italic: true });
        ui.pack(l, Pack::default().anchor(Anchor::W));
    } else {
        let sel = ui.frame(bx, &bg);
        ui.pack(sel, Pack::default().fill(Fill::X).pady(2, 0));
        for (lab, pad) in [("All", 24), ("None", 10)] {
            let l = ui.label(sel, lab, &bg, &th.gold, Font::new(&f.ui, 9, false));
            if let Kind::Label { under, .. } = &mut ui.ws[l].kind {
                *under = true;
            }
            ui.pack(l, Pack::default().side(Side::Left).padx(pad, 0));
            if lab == "All" { pk.all = l } else { pk.none = l }
        }
    }
    let l = lab_w(&mut ui, 0, "Move them by", &bg, &th.grey, Font::new(&f.ui, 9, false), Anchor::W, false, 0);
    ui.pack(l, Pack::default().fill(Fill::X).padx(18, 18).pady(10, 2));
    let chips = ui.frame(0, &bg);
    ui.pack(chips, Pack::default().fill(Fill::X).padx(18, 18));
    let faces = zenko_desktop::pagekit::Faces { ui: f.ui.clone(), title: String::new() };
    for n in [10i64, 15, 20, 30, 45, 60, 90] {
        let lab = if n < 60 { format!("{n} min") } else if n == 60 { "1 h".into() } else { "1.5 h".into() };
        let (b, fg) = if n == 20 { (th.acc.clone(), th.onacc.clone()) } else { (th.field.clone(), th.ink.clone()) };
        let x = zenko_desktop::pagekit::tt_btn(&mut ui, chips, &lab, &format!("dl_min:{n}"), Some(&b), Some(&fg), 9, 6, 1, th, &faces);
        ui.pack(x, Pack::default().side(Side::Left).padx(0, 4));
        pk.chips.push((x, n));
    }
    if fox.session.as_ref().is_some_and(|s| !s.paused) {
        let cb = ui.check(0, "Pause my focus timer too", &bg, &th.ink, Font::new(&f.ui, 10, false), true, &th.field, "dl_pause", 0, 2);
        ui.pack(cb, Pack::default().fill(Fill::X).padx(16, 16).pady(8, 0));
        pk.pause = Some(cb);
    }
    let foot = ui.frame(0, &bg);
    ui.pack(foot, Pack::default().fill(Fill::X).padx(18, 18).pady(12, 16));
    let x = zenko_desktop::pagekit::tt_btn(&mut ui, foot, "\u{6025}  Delay these", "dl_go", Some(&th.acc), Some(&th.onacc), 10, 14, 3, th, &faces);
    ui.pack(x, Pack::default().side(Side::Left));
    let x = zenko_desktop::pagekit::tt_btn(&mut ui, foot, "Cancel", "dl_cancel", Some(&th.field), None, 10, 12, 3, th, &faces);
    ui.pack(x, Pack::default().side(Side::Left).padx(8, 8));
    let (sw, sh) = screen();
    crate::uiwin::open_window_fit(DELAY, "\u{6025} Delay", ui, th.clone(), dpi, |w, h| {
        // over the Zenko window when it's open, else the middle of the screen
        let (px, py, pw) = crate::hubw::rect().map(|r| (r.0, r.1, r.2)).unwrap_or((0, 0, sw));
        let x = (px + pw / 2 - w / 2).clamp(0, (sw - w - 10).max(0));
        let y = (py + 120).clamp(0, (sh - h - 50).max(0));
        (x, y)
    });
    PK.with(|p| *p.borrow_mut() = pk);
}

fn checked(ui: &Ui, id: usize) -> bool {
    matches!(&ui.ws[id].kind, Kind::Check { on: true, .. })
}

fn delay_out(o: &crate::uiwin::UiOut, fox: &mut Companion, t: f64) {
    let c = o.cmd.as_str();
    if let Some(n) = c.strip_prefix("dl_min:") {
        let n: i64 = n.parse().unwrap_or(20);
        let chips = PK.with(|p| {
            p.borrow_mut().mins = n;
            p.borrow().chips.clone()
        });
        let th = zenko_desktop::theme::theme(&fox.cfg);
        crate::uiwin::with_ui(DELAY, |ui, _| for (id, k) in chips {
            let (b, f) = if k == n { (th.acc.clone(), th.onacc.clone()) } else { (th.field.clone(), th.ink.clone()) };
            zenko_desktop::pagekit::btn_colors(ui, id, &b, &f);
        });
    } else if let Some(r) = c.strip_prefix("click:") {
        let mut p = r.split(':').map(|v| v.parse::<i32>().unwrap_or(-1));
        let (mx, my) = (p.next().unwrap_or(-1), p.next().unwrap_or(-1));
        let (all, none, rows) = PK.with(|p| { let p = p.borrow(); (p.all, p.none, p.rows.clone()) });
        crate::uiwin::with_ui(DELAY, |ui, _| {
            let inside = |id: usize| {
                let (ax, ay) = ui.abs(id);
                let w = &ui.ws[id];
                id != 0 && w.mapped && mx >= ax && my >= ay && mx < ax + w.w && my < ay + w.h
            };
            let set = if inside(all) { Some(true) } else if inside(none) { Some(false) } else { None };
            if let Some(v) = set {
                for (cb, _) in rows {
                    if let Kind::Check { on, .. } = &mut ui.ws[cb].kind {
                        *on = v;
                    }
                }
            }
        });
    } else if c == "dl_go" {
        let (rows, pause, mins) = PK.with(|p| { let p = p.borrow(); (p.rows.clone(), p.pause, p.mins) });
        let (only, pv) = crate::uiwin::with_ui(DELAY, |ui, _| {
            let only: Vec<usize> = rows.iter().filter(|(cb, _)| checked(ui, *cb)).map(|(_, i)| *i).collect();
            (only, pause.map(|p| checked(ui, p)).unwrap_or(true))
        }).unwrap_or_default();
        if !rows.is_empty() && only.is_empty() && !(fox.session.is_some() && pv) {
            fox.say("Tick at least one thing to move~", 4.0);
            return;
        }
        crate::uiwin::close(DELAY);
        let m = fox.delay_schedule_ex(t, mins as f64, "", Some(&only), pv);
        fox.say(&m, 10.0);
    } else if c == "dl_cancel" || c == "key:27" {
        crate::uiwin::close(DELAY);
    }
}

/// their clicks; true when the event was for one of them
pub fn out(o: &crate::uiwin::UiOut, fox: &mut Companion, t: f64) -> bool {
    if o.win != BRAIN && o.win != DIST && o.win != DELAY && o.win != BREATHE {
        return false;
    }
    if o.win == BREATHE {
        breath_out(o, fox, t);
        return true;
    }
    if let Some(r) = o.cmd.strip_prefix("resize:") {
        let mut p = r.split(':').map(|v| v.parse::<i32>().unwrap_or(0));
        let (w, h) = (p.next().unwrap_or(0), p.next().unwrap_or(0));
        crate::uiwin::with_ui(&o.win, |ui, fo| ui.layout_at(fo, w, h));
        return true;
    }
    match o.win.as_str() {
        DELAY => {
            delay_out(o, fox, t);
            true
        }
        BRAIN => {
            match o.cmd.as_str() {
                "brain_site" => crate::toolwins::open_url("https://ollama.com/download"),
                "brain_check" => {
                    let st = S.with(|s| s.borrow().0);
                    let m = brain_status();
                    crate::uiwin::with_ui(BRAIN, |ui, _| set_text(ui, st, &m));
                }
                "brain_get" | "brain_get1" => {
                    let m = if o.cmd == "brain_get" { "llama3.2:3b" } else { "llama3.2:1b" };
                    fox.cfg_set("llm_model", json!(m));
                    fox.brain_pull(t, m);
                    fox.events.push(zenko_desktop::Ev::Command("open_hub:chat".into()));
                }
                "brain_test" => {
                    fox.events.push(zenko_desktop::Ev::Command("open_hub:chat".into()));
                    fox.ask_llm(t, "hello, are you working?");
                }
                "brain_use" => {
                    let on = crate::uiwin::with_ui(BRAIN, |ui, _| ui.ws.iter().find_map(|w| match &w.kind {
                        Kind::Check { cmd, on, .. } if cmd == "brain_use" => Some(*on),
                        _ => None,
                    })).flatten().unwrap_or(true);
                    fox.cfg_set("llm_enabled", json!(on));
                }
                _ => {}
            }
            true
        }
        DIST => {
            if o.cmd == "dist_save" {
                let tid = S.with(|s| s.borrow().1);
                let v = crate::uiwin::with_ui(DIST, |ui, _| match &ui.ws[tid].kind {
                    Kind::Text { t, .. } => t.plain(),
                    _ => String::new(),
                }).unwrap_or_default();
                let items: Vec<String> = v.lines().map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
                let n = items.len();
                fox.cfg_set("distractions", json!(items));
                crate::uiwin::close(DIST);
                fox.say(&format!("Saved {n} distracting sites."), 5.0);
            }
            true
        }
        _ => false,
    }
}
