//! (Rust) the windows "Zenko's mind" and "IB examiner" on the desktop: what they show is gathered here once a second,
//! their clicks are answered here.
use crate::uiwin::{self, UiOut};
use crate::voicehost::{bg, post};
use serde_json::json;
use std::cell::RefCell;
use zenko_desktop::examwin::{self, ExamWin, Want as XWant};
use zenko_desktop::mindwin::{self, MindWin, View, Want};
use zenko_desktop::pcfit::{self, Pc};
use zenko_desktop::theme::Theme;
use zenko_desktop::toolwin::{ToolFonts, bar_to, geometry, text_at, wheel_text, win_title};
use zenko_desktop::ui::{Kind, Ui};
use zenko_desktop::{Companion, Ev, ollama, recall};

pub const MIND: &str = "zenko_mind";
pub const EXAM: &str = "ib_examiner";

#[derive(Default)]
struct S {
    mind: Option<MindWin>,
    exam: Option<ExamWin>,
    pc: Option<Pc>,
    models: Option<Vec<(String, f64)>>,
    why: String,
    asking: bool,
    pulling: bool,
    counts: Option<(usize, usize, usize, usize)>,
    read: bool,
    next: f64,
    next_counts: f64,
    mouse: (i32, i32),
    drag: Option<(&'static str, usize)>,
}

thread_local! {
    static X: RefCell<S> = RefCell::new(S::default());
}

fn with<R>(f: impl FnOnce(&mut S) -> R) -> R {
    X.with(|x| f(&mut x.borrow_mut()))
}

/// what Ollama has (asked on a thread; it may have to be opened first)
fn ask_models() {
    if with(|s| std::mem::replace(&mut s.asking, true)) {
        return;
    }
    bg(|| (ollama::tags(true).map(|t| pcfit::installed(&t)), ollama::why()), |_, _, (r, why)| with(|s| {
        s.asking = false;
        s.why = if why.is_empty() { "I can't find Ollama on this PC. It's the free program that runs the brain.".into() } else { why };
        s.models = r.ok();
        s.next = 0.0;
    }));
}

fn view(fox: &Companion, tab: &str) -> View {
    let c = &fox.cfg;
    let pull = zenko_desktop::pull::get().filter(|p| p.end.is_none()).map(|p| {
        let f = if p.total > 0.0 { (p.done / p.total).clamp(0.0, 1.0) } else { 0.0 };
        (if p.total > 0.0 { format!("Downloading {}: {:.1} of {:.1} GB", p.name, p.done / 1e9, p.total / 1e9) } else { format!("Starting the download of {}", p.name) }, f)
    });
    let memory = if tab == "memory" { mindwin::groups(zenko_desktop::memory::everything(&c.raw)) } else { vec![] };
    with(|s| View {
        pc: s.pc.clone(), models: s.models.clone(), why: s.why.clone(), asking: s.asking, cur: fox.brain_model(), pull,
        note: fox.smart.setup.note.clone(), offer: fox.smart.setup.offer.clone(), testing: fox.smart.setup.testing,
        llm: c.b("llm_enabled", true), agent: c.b("agent_on", false),
        online: if zenko_desktop::brain::online_ready() { zenko_desktop::brain::online_name() } else { String::new() },
        memory_on: fox.memory_on(), memory, recall_on: c.b("recall_on", false), folders: fox.recall_folders(), counts: s.counts,
        progress: recall::progress(), index_note: fox.smart.index_note.clone(), found: fox.smart.found.clone(),
        wake_on: c.b("wake_on", false), ears: crate::ears::wake_ready(fox), wake_note: crate::ears::wake_status(fox),
    })
}

fn fit(name: &str, w: i32, h: i32) {
    with(|s| {
        uiwin::with_ui(name, |ui, fo| if name == MIND {
            if let Some(m) = s.mind.as_mut() { m.fit(ui, fo, w, h) }
        } else if let Some(x) = s.exam.as_mut() { x.fit(ui, fo, w, h) });
    });
}

fn refit(name: &str) {
    if let Some((w, h)) = uiwin::with_ui(name, |ui, _| (ui.ws[0].w, ui.ws[0].h)) {
        fit(name, w, h);
    }
}

/// open_mind[:tab], open_examiner, and the old brain setup's command: true when it was one of them
pub fn open(c: &str, fox: &mut Companion, th: &Theme, font_ui: &str, dpi: f64) -> bool {
    let (kind, tab) = match c {
        "open_brain" | "open_mind" => (MIND, "brain"),
        "open_examiner" => (EXAM, ""),
        _ => match c.strip_prefix("open_mind:") {
            Some(t) => (MIND, t),
            None => return false,
        },
    };
    if kind == MIND {
        ask_models();
        bg(crate::pc::read, |_, _, p| with(|s| {
            s.pc = Some(p);
            s.next = 0.0;
        }));
        with(|s| s.next_counts = 0.0);
    } else {
        fox.smart_warm();
    }
    if uiwin::is_open(kind) {
        uiwin::raise(kind);
        if kind == MIND {
            let v = view(fox, tab);
            with(|s| if let Some(m) = s.mind.as_mut() {
                uiwin::with_ui(MIND, |ui, _| {
                    m.update(ui, v);
                    m.go(ui, tab);
                });
            });
            refit(MIND);
        }
        return true;
    }
    let (mincho, serif, _) = crate::hubw::tool_fonts(font_ui);
    let f = ToolFonts { ui: font_ui.to_string(), serif, jp: mincho };
    let (sw, sh) = unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    let (sz, title) = if kind == MIND { (mindwin::SIZE, mindwin::TITLE) } else { (examwin::SIZE, examwin::TITLE) };
    let z = (dpi / 96.0).clamp(1.0, 2.0);
    let (w, h, x, y) = geometry(((sz.0 as f64 * z) as i32, (sz.1 as f64 * z) as i32), sw, sh);
    let mut ui = Ui::new(&th.paper);
    if kind == MIND {
        let v = view(fox, tab);
        let m = MindWin::build(&mut ui, th, &f, tab, v);
        with(|s| s.mind = Some(m));
    } else {
        let m = ExamWin::build(&mut ui, th, &f);
        with(|s| s.exam = Some(m));
    }
    uiwin::open_window(kind, &win_title(title), ui, th.clone(), dpi, x, y, w, h);
    uiwin::set_min(kind, 620.min(w), 460.min(h));
    fit(kind, w, h);
    true
}

fn close(name: &str) {
    uiwin::close(name);
    with(|s| if name == MIND { s.mind = None } else { s.exam = None });
}

/// the wheel, PageUp / PageDown and the slim scrollbars, as in the other tool windows
fn scrolled(name: &'static str, a: &[&str]) -> bool {
    let num = |i: usize| a.get(i).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    let (mx, my) = with(|s| s.mouse);
    match a[0] {
        "wheel" => uiwin::with_ui(name, |ui, fo| {
            // a list under the mouse takes it first
            let n = if num(1) > 0 { -3 } else { 3 };
            let list = (0..ui.ws.len()).find(|&i| ui.ws[i].mapped && matches!(ui.ws[i].kind, Kind::List { .. }) && {
                let (x, y) = ui.abs(i);
                mx >= x && my >= y && mx < x + ui.ws[i].w && my < y + ui.ws[i].h
            });
            match list {
                Some(l) => {
                    ui.list_scroll(fo, l, n);
                    true
                }
                None => wheel_text(ui, fo, mx, my, num(1)),
            }
        }).unwrap_or(false),
        "down" => {
            let (x, y) = (num(1), num(2));
            let hit = uiwin::with_ui(name, |ui, fo| match text_at(ui, x, y) {
                Some((t, true)) => {
                    bar_to(ui, fo, t, y);
                    Some(t)
                }
                _ => None,
            }).flatten();
            with(|s| s.drag = hit.map(|h| (name, h)));
            hit.is_some()
        }
        "motion" => match with(|s| s.drag) {
            Some((w, t)) if w == name => {
                uiwin::with_ui(name, |ui, fo| bar_to(ui, fo, t, num(2)));
                true
            }
            _ => false,
        },
        "click" | "leave" => with(|s| s.drag.take()).is_some() && a[0] == "click",
        _ => false,
    }
}

pub fn out(o: &UiOut, fox: &mut Companion, t: f64) -> bool {
    let name = match o.win.as_str() {
        MIND => MIND,
        EXAM => EXAM,
        _ => return false,
    };
    let a: Vec<&str> = o.cmd.splitn(3, ':').collect();
    let num = |i: usize| a.get(i).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    match a[0] {
        "resize" => {
            fit(name, num(1), num(2));
            return true;
        }
        "closed" => {
            with(|s| if name == MIND { s.mind = None } else { s.exam = None });
            return true;
        }
        "motion" => with(|s| s.mouse = (num(1), num(2))),
        "key" if num(1) == 0x1b => {
            // (the examiner's text boxes may hold a typed answer: Esc leaves them alone)
            if name == MIND {
                close(name);
            }
            return true;
        }
        _ => {}
    }
    if scrolled(name, &a) {
        refit(name);
        return true;
    }
    if matches!(a[0], "motion" | "leave" | "down") {
        return true;
    }
    if name == MIND {
        let w = with(|s| s.mind.as_mut().and_then(|m| uiwin::with_ui(MIND, |ui, _| if a[0] == "key" { m.key(ui, num(1)) } else { m.cmd(ui, &o.cmd) }))).unwrap_or_default();
        for w in w {
            mind_do(w, fox, t);
        }
        show(fox);
        refit(MIND);
    } else {
        let busy = !fox.smart.exam.busy.is_empty();
        let w = with(|s| s.exam.as_mut().and_then(|m| uiwin::with_ui(EXAM, |ui, _| m.cmd(ui, &o.cmd, busy)))).unwrap_or_default();
        for w in w {
            exam_do(w, fox, t);
        }
        refit(EXAM);
    }
    true
}

/// the mind window brought up to date
fn show(fox: &Companion) -> bool {
    let Some(tab) = with(|s| s.mind.as_ref().map(|m| m.tab.clone())) else { return false };
    let v = view(fox, &tab);
    with(|s| s.mind.as_mut().and_then(|m| uiwin::with_ui(MIND, |ui, _| m.update(ui, v)))).unwrap_or(false)
}

fn mind_do(w: Want, fox: &mut Companion, t: f64) {
    match w {
        Want::Setup(m) => {
            let have: Vec<String> = with(|s| s.models.iter().flatten().map(|m| m.0.clone()).collect());
            fox.brain_setup(t, &m, &have);
        }
        Want::Use(m) => {
            fox.brain_use(&m);
            fox.brain_speed(&m);
        }
        Want::Speed => {
            let m = fox.brain_model();
            fox.brain_speed(&m);
        }
        Want::Ollama => crate::toolwins::open_url("https://ollama.com/download"),
        Want::Again => ask_models(),
        Want::Cfg(k, on) => {
            fox.cfg_set(&k, json!(on));
            if k == "wake_on" {
                crate::ears::wake_switch(fox, on);
            }
        }
        Want::Erase(id) => fox.memory_erase(&id),
        Want::EraseAll => fox.memory_erase_all(),
        Want::Find(q) => {
            fox.find_mine(t, &q, false);
        }
        Want::Open(h) if !h.path.is_empty() => crate::pc::open_page(&h.path, h.page),
        Want::Open(h) if !h.cmd.is_empty() => fox.events.push(Ev::Command(h.cmd)),
        Want::Open(_) => {}
        Want::Answer => fox.recall_answer(),
        Want::AddFolder => {
            let owner = uiwin::hwnd_of(MIND) as isize;
            crate::eyeshost::defer(Box::new(move || {
                let d = unsafe { crate::hubw::hubnotes::pick_folder_titled(owner as _, "Pick a folder with your notes, books or past papers") };
                if let Some(d) = d {
                    post(move |fox, _| {
                        fox.recall_add(&d.to_string_lossy());
                        show(fox);
                        refit(MIND);
                    });
                }
            }));
        }
        Want::DropFolder(d) => fox.recall_drop(&d),
        Want::Index => fox.recall_refresh(true),
        Want::StopIndex => recall::CANCEL.store(true, std::sync::atomic::Ordering::Relaxed),
        Want::Ears => crate::ears::stt_setup(fox, false),
    }
}

fn exam_say(m: &str) {
    with(|s| if let Some(x) = s.exam.as_ref() {
        uiwin::with_ui(EXAM, |ui, _| x.say(ui, m));
    });
}

fn exam_do(w: XWant, fox: &mut Companion, t: f64) {
    let owner = uiwin::hwnd_of(EXAM) as isize;
    match w {
        XWant::Scheme => crate::eyeshost::defer(Box::new(move || {
            let f = crate::eyeshost::pick_files_with(owner as _, "Pick the markscheme", &[("Markscheme", "*.pdf;*.docx;*.txt;*.md;*.png;*.jpg;*.jpeg"), ("All files", "*.*")]);
            if let Some(p) = f.into_iter().next() {
                post(move |fox, _| fox.exam_scheme(p));
            }
        })),
        XWant::SchemePaste => match crate::dialog::clipboard_get().map(|s| String::from_utf16_lossy(&s)).filter(|s| !s.trim().is_empty()) {
            Some(s) => with(|x| if let Some(e) = x.exam.as_mut() {
                uiwin::with_ui(EXAM, |ui, _| {
                    e.set_scheme(ui, "Pasted markscheme", &s);
                    e.say(ui, "");
                });
            }),
            None => exam_say("Copy the markscheme's text first, then press Paste it."),
        },
        XWant::Photos => crate::eyeshost::defer(Box::new(move || {
            let f = crate::eyeshost::pick_files_with(owner as _, "Pick photos of your answer", &[("Photos", "*.jpg;*.jpeg;*.png;*.bmp"), ("All files", "*.*")]);
            if !f.is_empty() {
                let b: Vec<Vec<u8>> = f.iter().take(6).filter_map(|p| std::fs::read(p).ok()).collect();
                post(move |fox, _| fox.exam_read(b));
            }
        })),
        XWant::PhotoPaste => match crate::eyeshost::clipboard_image() {
            Ok(Some((b, _))) => fox.exam_read(vec![b]),
            _ => exam_say("There's no picture copied. Copy a photo or a screenshot first (Win+Shift+S)."),
        },
        XWant::Mark(k) => fox.exam_mark(*k),
        XWant::Cards(m, sid) => {
            let n = fox.exam_cards(t, &m, &sid);
            exam_say(&if n == 0 { "You have these cards already.".to_string() } else { format!("{n} new card{} in your review deck~", if n == 1 { "" } else { "s" }) });
        }
    }
}

pub fn tick(fox: &mut Companion, t: f64) {
    if !with(|s| {
        let go = t >= s.next && (s.mind.is_some() || s.exam.is_some());
        if go {
            s.next = t + 0.5;
        }
        go
    }) {
        return;
    }
    // a finished download: what's installed changed
    let pulling = zenko_desktop::pull::get().is_some_and(|p| p.end.is_none());
    if with(|s| std::mem::replace(&mut s.pulling, pulling)) && !pulling {
        ask_models();
    }
    if with(|s| {
        let go = t >= s.next_counts && s.mind.as_ref().is_some_and(|m| m.tab == "search");
        if go {
            s.next_counts = t + 6.0;
        }
        go
    }) {
        bg(recall::counts, |fox, _, c| {
            // the search model is here but hasn't read the notes yet: it starts now
            let go = with(|s| {
                s.counts = Some(c);
                let has = s.models.iter().flatten().any(|m| m.0.starts_with(pcfit::EMBED));
                has && c.2 < c.1.max(1) && !std::mem::replace(&mut s.read, true)
            });
            if go && !fox.smart.setup.testing {
                fox.recall_refresh(true);
            }
        });
    }
    if show(fox) {
        refit(MIND);
    }
    if with(|s| s.exam.is_some()) {
        let st = fox.smart.exam.clone();
        let new = with(|s| s.exam.as_mut().and_then(|m| uiwin::with_ui(EXAM, |ui, fo| m.update(ui, fo, &st)))).unwrap_or(false);
        if new {
            if st.busy.is_empty() {
                let e = &mut fox.smart.exam;
                (e.read, e.scheme, e.marked) = (None, None, None);
            }
            refit(EXAM);
        }
    }
}
