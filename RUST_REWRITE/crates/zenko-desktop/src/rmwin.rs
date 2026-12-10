//! zenko.py's rm_window + notes_render: the reMarkable window. Before the helper is set up it shows the three steps
//! (download rmapi / download it manually / I downloaded it, get a one-time code, paste it); after, the cloud browser
//! (folders, Up, Refresh, Read this notebook) beside My notes (read) with Summarise / Quiz me / Open folder, and the
//! "Reading handwriting" tips card. The slow parts run on threads (voicehost::bg).
use std::cell::RefCell;
use std::sync::Mutex;
use zenko_desktop::Companion;
use zenko_desktop::pagekit::{Faces, hub_card, tt_btn, tt_entry};
use zenko_desktop::remarkable as rm;
use zenko_desktop::theme::Theme;
use zenko_desktop::toolwin::{lab_w, set_text};
use zenko_desktop::ui::{Anchor, Fill, Font, Kind, Pack, Side, Ui};

const WIN: &str = "remarkable";

#[derive(Default)]
struct St {
    th: Option<Theme>,
    font: String,
    body: usize,
    /// the status line, the code box, the path label, the two lists and the note's text
    st: usize,
    code: usize,
    path_lab: usize,
    lb: usize,
    lb2: usize,
    txt: usize,
    path: String,
    items: Vec<(String, String)>,
    notes: Vec<String>,
}

thread_local! {
    static S: RefCell<St> = RefCell::new(St::default());
}

/// prog(msg) from the reading thread, shown by tick()
static PROG: Mutex<Option<String>> = Mutex::new(None);

fn faces() -> Faces {
    Faces { ui: S.with(|s| s.borrow().font.clone()), title: String::new() }
}

fn theme() -> Theme {
    S.with(|s| s.borrow().th.clone()).unwrap()
}

fn status(m: &str) {
    let st = S.with(|s| s.borrow().st);
    let m = m.to_string();
    crate::uiwin::with_ui(WIN, |ui, _| if ui.ws.get(st).is_some() { set_text(ui, st, &m) });
}

/// rm_window()
pub fn open(fox: &mut Companion, th: &Theme, font_ui: &str, dpi: f64) {
    if crate::uiwin::is_open(WIN) {
        crate::uiwin::raise(WIN);
        return;
    }
    let (sw, sh) = unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    let (w, h) = (1000.min(sw - 80), 720.min(sh - 100));
    S.with(|s| {
        let mut s = s.borrow_mut();
        *s = St { th: Some(th.clone()), font: font_ui.to_string(), path: "/".into(), ..Default::default() };
    });
    let mut ui = Ui::new(&th.paper);
    let t = lab_w(&mut ui, 0, "reMarkable", &th.paper, &th.ink, Font::new(font_ui, 18, true), Anchor::W, false, 0);
    ui.pack(t, Pack::default().fill(Fill::X).padx(24, 24).pady(16, 0));
    let d = lab_w(&mut ui, 0, "Read your handwritten notebooks from the reMarkable cloud, then summarise, search or quiz \
yourself. (To bring a whole exported folder into your notebooks, use Import a folder on the Notes page.)",
                  &th.paper, &th.grey, Font::new(font_ui, 10, false), Anchor::W, true, w - 80);
    ui.pack(d, Pack::default().fill(Fill::X).padx(24, 24));
    let body = ui.frame(0, &th.paper);
    ui.pack(body, Pack::default().fill(Fill::X).padx(24, 24).pady(14, 14));
    S.with(|s| s.borrow_mut().body = body);
    render(&mut ui, fox);
    crate::uiwin::open_window(WIN, "reMarkable \u{b7} Zenko", ui, th.clone(), dpi, (sw - w) / 2, ((sh - h) / 4).max(0), w, h);
    crate::uiwin::set_min(WIN, 760.min(sw - 40), 520.min(sh - 60));
    if rm::rm_tool().is_some() && rm::rm_paired() {
        load("/");
    }
}

fn lab(ui: &mut Ui, p: usize, t: &str, fg: &str, size: i32, bold: bool) -> usize {
    let th = theme();
    let f = faces();
    lab_w(ui, p, t, &th.card, fg, Font::new(&f.ui, size, bold), Anchor::W, true, 640)
}

/// notes_render()
fn render(ui: &mut Ui, fox: &Companion) {
    let th = theme();
    let f = faces();
    let body = S.with(|s| s.borrow().body);
    for k in ui.ws[body].kids.clone() {
        ui.destroy(k);
    }
    let bg = th.card.clone();
    if rm::rm_tool().is_none() || !rm::rm_paired() {
        let c = hub_card(ui, body, Some("Connect your reMarkable (one time)"), "round", &th, &f);
        ui.pack(c, Pack::default().fill(Fill::X));
        let l = lab(ui, c, "Uses your Connect subscription through rmapi, a free open-source helper. Your notes are \
downloaded to this PC only and read here.", &th.grey, 10, false);
        ui.pack(l, Pack::default().fill(Fill::X).padx(14, 14));
        let st = lab(ui, c, "", &th.accd, 10, false);
        let r1 = ui.frame(c, &bg);
        ui.pack(r1, Pack::default().fill(Fill::X).padx(14, 14).pady(10, 4));
        let done1 = rm::rm_tool().is_some();
        let l = lab(ui, r1, if done1 { "1.  Helper installed" } else { "1.  Download the helper (about 10 MB)" }, &th.ink, 11, true);
        ui.pack(l, Pack::default().side(Side::Left));
        if !done1 {
            let b = tt_btn(ui, r1, "Download", "rm_inst", Some(&th.start), None, 9, 10, 1, &th, &f);
            ui.pack(b, Pack::default().side(Side::Left).padx(10, 10));
            let b = tt_btn(ui, r1, "Download manually", "rm_manual", Some(&th.field), None, 9, 10, 1, &th, &f);
            ui.pack(b, Pack::default().side(Side::Left));
            let b = tt_btn(ui, r1, "I downloaded it", "rm_pick", Some(&th.field), None, 9, 10, 1, &th, &f);
            ui.pack(b, Pack::default().side(Side::Left).padx(6, 6));
        }
        let r2 = ui.frame(c, &bg);
        ui.pack(r2, Pack::default().fill(Fill::X).padx(14, 14).pady(4, 4));
        let l = lab(ui, r2, "2.  Get a one-time code", &th.ink, 11, true);
        ui.pack(l, Pack::default().side(Side::Left));
        let b = tt_btn(ui, r2, "Open my.remarkable.com", "rm_site", Some(&th.field), None, 9, 10, 1, &th, &f);
        ui.pack(b, Pack::default().side(Side::Left).padx(10, 10));
        let r3 = ui.frame(c, &bg);
        ui.pack(r3, Pack::default().fill(Fill::X).padx(14, 14).pady(4, 6));
        let l = lab(ui, r3, "3.  Paste the code", &th.ink, 11, true);
        ui.pack(l, Pack::default().side(Side::Left));
        let e = tt_entry(ui, r3, "", 14, &th, &f);
        ui.pack(e, Pack::default().side(Side::Left).padx(10, 10));
        let b = tt_btn(ui, r3, "Connect", "rm_pair", Some(&th.acc), Some(&th.onacc), 10, 14, 2, &th, &f);
        ui.pack(b, Pack::default().side(Side::Left));
        ui.pack(st, Pack::default().fill(Fill::X).padx(14, 14).pady(0, 12));
        S.with(|s| {
            let mut s = s.borrow_mut();
            (s.st, s.code) = (st, e);
        });
        tips(ui, fox);
        return;
    }
    let top = ui.frame(body, &th.paper);
    ui.pack(top, Pack::default().fill(Fill::X));
    // left: the cloud browser
    let c = hub_card(ui, top, Some("On your reMarkable"), "round", &th, &f);
    ui.pack(c, Pack::default().side(Side::Left).fill(Fill::Both).expand());
    let path_lab = lab(ui, c, "/", &th.grey, 10, false);
    ui.pack(path_lab, Pack::default().fill(Fill::X).padx(14, 14));
    let lb = ui.listbox(c, 20, Font::new(&f.ui, 11, false), &th.field, &th.ink, &th.line, &th.acc, &th.onacc, "rm_row");
    if let Kind::List { lines, .. } = &mut ui.ws[lb].kind {
        *lines = 13;
    }
    ui.pack(lb, Pack::default().fill(Fill::Both).expand().padx(14, 14).pady(6, 6));
    let st = lab(ui, c, "", &th.accd, 10, false);
    let row = ui.frame(c, &bg);
    ui.pack(row, Pack::default().fill(Fill::X).padx(14, 14).pady(0, 4));
    for (t, cmd, acc) in [("Up", "rm_up", false), ("Refresh", "rm_refresh", false), ("Read this notebook", "rm_read", true)] {
        let b = if acc { tt_btn(ui, row, t, cmd, Some(&th.acc), Some(&th.onacc), 10, 14, 2, &th, &f) }
                else { tt_btn(ui, row, t, cmd, Some(&th.field), None, 9, 10, 1, &th, &f) };
        ui.pack(b, Pack::default().side(Side::Left).padx(0, if acc { 0 } else { 6 }));
    }
    ui.pack(st, Pack::default().fill(Fill::X).padx(14, 14).pady(2, 12));
    // right: notes already read
    let c2 = hub_card(ui, top, Some("My notes (read)"), "round", &th, &f);
    ui.pack(c2, Pack::default().side(Side::Left).fill(Fill::Both).expand().padx(12, 0));
    let lb2 = ui.listbox(c2, 20, Font::new(&f.ui, 11, false), &th.field, &th.ink, &th.line, &th.acc, &th.onacc, "rm_note");
    if let Kind::List { lines, .. } = &mut ui.ws[lb2].kind {
        *lines = 6;
    }
    ui.pack(lb2, Pack::default().fill(Fill::X).padx(14, 14).pady(6, 6));
    let mut t = zenko_desktop::tktext::Text::new(Font::new(&f.ui, 10, false), &th.ink, &th.field);
    (t.width_ch, t.height_ln, t.wrap) = (20, 11, zenko_desktop::tktext::Wrap::Word);
    (t.padx, t.pady, t.hl, t.bd) = (8, 6, 1, 0);
    let txt = ui.text(c2, t, &th.line);
    ui.pack(txt, Pack::default().fill(Fill::Both).expand().padx(14, 14));
    let r2 = ui.frame(c2, &bg);
    ui.pack(r2, Pack::default().fill(Fill::X).padx(14, 14).pady(6, 12));
    for (t, cmd, start) in [("Summarise", "rm_sum", true), ("Quiz me", "rm_quiz", true), ("Open folder", "rm_folder", false)] {
        let b = tt_btn(ui, r2, t, cmd, Some(if start { &th.start } else { &th.field }), None, 9, 10, 1, &th, &f);
        ui.pack(b, Pack::default().side(Side::Left).padx(0, if cmd == "rm_folder" { 0 } else { 6 }));
    }
    S.with(|s| {
        let mut s = s.borrow_mut();
        (s.st, s.path_lab, s.lb, s.lb2, s.txt) = (st, path_lab, lb, lb2, txt);
    });
    notes_list_refresh(ui);
    tips(ui, fox);
}

/// notes_tips(body)
fn tips(ui: &mut Ui, fox: &Companion) {
    let th = theme();
    let f = faces();
    let body = S.with(|s| s.borrow().body);
    let c = hub_card(ui, body, Some("Reading handwriting"), "round", &th, &f);
    ui.pack(c, Pack::default().fill(Fill::X).pady(12, 0));
    let l = lab(ui, c, "Typed text is read instantly. Handwriting is read on this PC by a free vision model in Ollama. \
Install it once (about 3 GB) by running this in Command Prompt:", &th.grey, 10, false);
    ui.pack(l, Pack::default().fill(Fill::X).padx(14, 14));
    let r = ui.frame(c, &th.card);
    ui.pack(r, Pack::default().fill(Fill::X).padx(14, 14).pady(6, 12));
    let cmd = format!("ollama pull {}", fox.cfg.s("vision_model", "qwen2.5vl:3b"));
    let k = ui.label(r, &cmd, &th.field, &th.ink, Font::new("Consolas", 11, false));
    (ui.ws[k].padx, ui.ws[k].pady, ui.ws[k].hl, ui.ws[k].hlc) = (8, 3, 1, th.line.clone());
    ui.pack(k, Pack::default().side(Side::Left));
    let b = tt_btn(ui, r, "Copy", "rm_copy", Some(&th.field), None, 9, 10, 1, &th, &f);
    ui.pack(b, Pack::default().side(Side::Left).padx(8, 8));
    let l = lab_w(ui, c, "Tip: chat with  'summarise my notes on renal'  \u{b7}  'quiz me on GI'  \u{b7}  'ask notes: what causes RPGN?'",
                  &th.card, &th.grey, Font::new(&f.ui, 9, false), Anchor::W, false, 0);
    ui.pack(l, Pack::default().fill(Fill::X).padx(14, 14).pady(0, 12));
}

fn relayout() {
    crate::uiwin::with_ui(WIN, |ui, fo| {
        let (w, h) = (ui.ws[0].w, ui.ws[0].h);
        ui.layout_at(fo, w, h);
    });
}

fn rerender() {
    crate::win::with_fox(|fox, _| {
        crate::uiwin::with_ui(WIN, |ui, _| render(ui, fox));
    });
    relayout();
    if rm::rm_tool().is_some() && rm::rm_paired() {
        let p = S.with(|s| s.borrow().path.clone());
        load(&p);
    }
}

/// notes_list_refresh()
fn notes_list_refresh(ui: &mut Ui) {
    let lb2 = S.with(|s| s.borrow().lb2);
    let mut names: Vec<String> = zenko_desktop::extra::notes_index().into_iter().map(|(n, _)| n).collect();
    names.sort();
    if let Some(Kind::List { items, sel, top, .. }) = ui.ws.get_mut(lb2).map(|w| &mut w.kind) {
        *items = names.iter().map(|n| (n.clone(), None)).collect();
        (*sel, *top) = (None, 0);
    }
    S.with(|s| s.borrow_mut().notes = names);
}

/// notes_show(name, select)
fn notes_show(name: &str, select: bool) {
    let name = name.to_string();
    crate::uiwin::with_ui(WIN, |ui, fo| {
        if select {
            notes_list_refresh(ui);
        }
        let (lb2, txt, notes) = S.with(|s| { let s = s.borrow(); (s.lb2, s.txt, s.notes.clone()) });
        let Some((_, path)) = zenko_desktop::extra::notes_index().into_iter().find(|(n, _)| *n == name) else { return };
        let Ok(body) = std::fs::read_to_string(&path) else { return };
        if ui.ws.get(txt).is_some() {
            ui.text_mut(txt).set_plain(fo, &body);
        }
        if select && let Some(Kind::List { sel, .. }) = ui.ws.get_mut(lb2).map(|w| &mut w.kind) {
            *sel = notes.iter().position(|n| *n == name);
        }
    });
    relayout();
}

/// load(path): the folder's listing on a thread
fn load(path: &str) {
    status("Loading...");
    let p = path.to_string();
    crate::voicehost::bg(move || (p.clone(), rm::rm_ls(&p)), |_, _, (p, r)| match r {
        Err(e) => status(&e),
        Ok(items) => {
            let n = items.len();
            let (lab, lb) = S.with(|s| { let mut s = s.borrow_mut(); s.path = p.clone(); s.items = items.clone(); (s.path_lab, s.lb) });
            crate::uiwin::with_ui(WIN, |ui, _| {
                if ui.ws.get(lab).is_some() {
                    set_text(ui, lab, &p);
                }
                if let Some(Kind::List { items: it, sel, top, .. }) = ui.ws.get_mut(lb).map(|w| &mut w.kind) {
                    *it = items.iter().map(|(k, n)| (if k == "d" { format!("{n}  /") } else { n.clone() }, None)).collect();
                    (*sel, *top) = (None, 0);
                }
            });
            relayout();
            status(&format!("{n} items. Double-click a folder to open it."));
        }
    });
}

fn sel() -> Option<(String, String)> {
    let lb = S.with(|s| s.borrow().lb);
    let k = crate::uiwin::with_ui(WIN, |ui, _| match ui.ws.get(lb).map(|w| &w.kind) {
        Some(Kind::List { sel, .. }) => *sel,
        _ => None,
    }).flatten()?;
    S.with(|s| s.borrow().items.get(k).cloned())
}

fn join(path: &str, name: &str) -> String {
    if path != "/" { format!("{}/{name}", path.trim_end_matches('/')) } else { format!("/{name}") }
}

/// the window's commands; true when it was this window
pub fn out(o: &crate::uiwin::UiOut, fox: &mut Companion, t: f64) -> bool {
    if o.win != WIN {
        return false;
    }
    if let Some(r) = o.cmd.strip_prefix("resize:") {
        let mut p = r.split(':').map(|v| v.parse::<i32>().unwrap_or(0));
        let (w, h) = (p.next().unwrap_or(0), p.next().unwrap_or(0));
        crate::uiwin::with_ui(WIN, |ui, fo| ui.layout_at(fo, w, h));
        return true;
    }
    let c = o.cmd.as_str();
    match c {
        "rm_inst" => {
            status("Downloading rmapi...");
            crate::voicehost::bg(rm::rm_install_tool, |_, _, r| match r {
                Err(e) => status(&e),
                Ok(_) => {
                    status("Installed.");
                    rerender();
                }
            });
        }
        "rm_manual" => {
            crate::toolwins::open_url("https://github.com/ddvk/rmapi/releases/latest");
            status("In your browser, download the Windows file (its name contains 'windows'), then press 'I downloaded it' and pick that file.");
        }
        "rm_pick" => crate::eyeshost::defer(Box::new(|| {
            let dl = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default().join("Downloads");
            let owner = crate::uiwin::hwnd_of(WIN);
            if let Some(f) = crate::voicehost::open_file(owner, "Pick the rmapi download (.zip or rmapi.exe)", &dl,
                                                         &[("rmapi", "*.zip;*.exe"), ("All files", "*.*")]) {
                match rm::rm_install_from_file(&f) {
                    Ok(()) => rerender(),
                    Err(e) => status(&e),
                }
            }
        })),
        "rm_site" => crate::toolwins::open_url("https://my.remarkable.com/device/desktop/connect"),
        "rm_pair" => {
            if rm::rm_tool().is_none() {
                rerender();
                return true;
            }
            let e = S.with(|s| s.borrow().code);
            let code = crate::uiwin::with_ui(WIN, |ui, _| ui.text_of(e)).unwrap_or_default();
            status("Connecting...");
            crate::voicehost::bg(move || rm::rm_pair(&code), |_, _, r| match r {
                Err(e) => status(&e),
                Ok(()) => rerender(),
            });
        }
        "rm_up" => {
            let p = S.with(|s| s.borrow().path.clone());
            let p = p.trim_end_matches('/');
            let up = p.rsplit_once('/').map(|x| x.0).unwrap_or("");
            load(if up.is_empty() { "/" } else { up });
        }
        "rm_refresh" => {
            let p = S.with(|s| s.borrow().path.clone());
            load(&p);
        }
        "rm_read" => {
            let Some(it) = sel().filter(|i| i.0 == "f") else {
                status("Pick a notebook first.");
                return true;
            };
            let full = join(&S.with(|s| s.borrow().path.clone()), &it.1);
            let vm = fox.cfg.s("vision_model", "qwen2.5vl:3b");
            crate::voicehost::bg(move || rm::rm_read_notebook(&full, &it.1, &vm, &mut |m| *PROG.lock().unwrap() = Some(m)),
                                 |_, _, r| {
                                     PROG.lock().unwrap().take();
                                     match r {
                                         Err(e) => status(&e),
                                         Ok(name) => {
                                             status(&format!("Done! \u{201c}{name}\u{201d} is in My notes."));
                                             notes_show(&name, true);
                                         }
                                     }
                                 });
        }
        "rm_sum" | "rm_quiz" => {
            let lb2 = S.with(|s| s.borrow().lb2);
            let k = crate::uiwin::with_ui(WIN, |ui, _| match ui.ws.get(lb2).map(|w| &w.kind) {
                Some(Kind::List { sel, .. }) => *sel,
                _ => None,
            }).flatten();
            let Some(n) = k.and_then(|k| S.with(|s| s.borrow().notes.get(k).cloned())) else { return true };
            let task = if c == "rm_sum" { "summary" } else { "quiz" };
            fox.events.push(zenko_desktop::Ev::Command("open_hub:chat".into()));
            fox.chat_line(t, "You", &format!("{}{n}", if task == "summary" { "summarise my notes on " } else { "quiz me on " }));
            let r = fox.notes_llm(t, task, &n, "");
            fox.chat_line(t, "Fox", &r);
        }
        "rm_folder" => {
            let d = rm::rm_notes();
            let _ = std::fs::create_dir_all(&d);
            crate::toolwins::open_url(&d.to_string_lossy());
        }
        "rm_copy" => {
            crate::dialog::clipboard_set(&format!("ollama pull {}", fox.cfg.s("vision_model", "qwen2.5vl:3b")).encode_utf16().collect::<Vec<u16>>());
            fox.say("Copied!", 3.0);
        }
        "closed" => S.with(|s| *s.borrow_mut() = St::default()),
        _ => {
            if let Some(k) = c.strip_prefix("rm_row_open:").and_then(|k| k.parse::<usize>().ok()) {
                if let Some(it) = S.with(|s| s.borrow().items.get(k).cloned()).filter(|i| i.0 == "d") {
                    let p = join(&S.with(|s| s.borrow().path.clone()), &it.1);
                    load(&p);
                }
            } else if let Some(k) = c.strip_prefix("rm_note:").or_else(|| c.strip_prefix("rm_note_open:")).and_then(|k| k.parse::<usize>().ok())
                && let Some(n) = S.with(|s| s.borrow().notes.get(k).cloned()) {
                notes_show(&n, false);
            }
        }
    }
    true
}

/// the reading thread's progress lines
pub fn tick() {
    if let Some(m) = PROG.lock().ok().and_then(|mut g| g.take()) {
        status(&m);
    }
}
