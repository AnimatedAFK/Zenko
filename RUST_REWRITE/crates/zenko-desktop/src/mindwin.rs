//! (Rust) "Zenko's mind": one window for her brain (the model that fits this PC), her memory of you (seen and erased
//! here), searching everything you have by meaning, and "Hey Zenko". The window side fills in a `View` once a second.
use crate::memory::Group;
use crate::pagekit::{btn_colors, tt_entry, Faces};
use crate::pcfit::{self, Pc};
use crate::recall::{self, Found, Progress};
use crate::theme::Theme;
use crate::toolwin::{Tool, ToolFonts, entry_text, lab_w, set_text};
use crate::ui::{Anchor, Fill, Font, Fonts, Kind, Pack, Side, Ui};

pub const SIZE: (i32, i32) = (900, 680);
pub const TITLE: &str = "Zenko's mind";
pub const TABS: [(&str, &str); 4] = [("brain", "Brain"), ("memory", "Memory"), ("search", "My stuff"), ("wake", "Hey Zenko")];

/// what the window shows, gathered by the window side
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub pc: Option<Pc>,
    /// installed models (name, GB); None: Ollama doesn't answer
    pub models: Option<Vec<(String, f64)>>,
    pub why: String,
    /// still asking Ollama
    pub asking: bool,
    pub cur: String,
    /// (words, 0..1) of a running download
    pub pull: Option<(String, f64)>,
    pub note: String,
    pub offer: Option<String>,
    pub testing: bool,
    pub llm: bool,
    pub agent: bool,
    pub online: String,
    pub memory_on: bool,
    /// (title, [(id, text, note)])
    pub memory: Vec<(String, Vec<(String, String, String)>)>,
    pub recall_on: bool,
    pub folders: Vec<String>,
    pub counts: Option<(usize, usize, usize, usize)>,
    pub progress: Option<Progress>,
    pub index_note: String,
    pub found: Found,
    pub wake_on: bool,
    /// the offline ears are set up
    pub ears: bool,
    pub wake_note: String,
}

pub fn groups(g: Vec<Group>) -> Vec<(String, Vec<(String, String, String)>)> {
    g.into_iter().filter(|g| !g.rows.is_empty()).map(|g| (g.title.to_string(), g.rows.into_iter().map(|r| (r.id, r.text, r.note)).collect())).collect()
}

/// what a click asks the window side for
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Setup(String),
    Use(String),
    Speed,
    Ollama,
    Again,
    Cfg(String, bool),
    Erase(String),
    EraseAll,
    Find(String),
    Open(recall::Hit),
    Answer,
    AddFolder,
    DropFolder(String),
    Index,
    StopIndex,
    Ears,
}

pub struct MindWin {
    pub t: Tool,
    pub tab: String,
    chips: Vec<(usize, &'static str)>,
    body: usize,
    /// the widgets that change while the tab stays
    status: usize,
    bar: Option<(usize, usize)>,
    pub entry: usize,
    pub list: usize,
    pub out: usize,
    /// list row -> memory id, or hit number
    rows: Vec<Option<String>>,
    pub sel: Option<usize>,
    /// "Forget everything" was pressed once
    sure: bool,
    q: String,
    pub v: View,
}

impl MindWin {
    pub fn build(ui: &mut Ui, th: &Theme, f: &ToolFonts, tab: &str, v: View) -> MindWin {
        let t = Tool::new(th, f);
        ui.ws[0].bg = th.paper.clone();
        t.header(ui, 0, "\u{5fc3}", TITLE, "Her brain, what she remembers, and everything she can find for you. It all stays on this PC.");
        let bg = th.paper.clone();
        let row = ui.frame(0, &bg);
        ui.pack(row, Pack::default().fill(Fill::X).padx(16, 16).pady(10, 6));
        let mut chips = vec![];
        for (k, l) in TABS {
            let b = t.btn(ui, row, l, &format!("mi_tab:{k}"), false, 10);
            ui.pack(b, Pack::default().side(Side::Left).padx(0, 6));
            chips.push((b, k));
        }
        let body = ui.frame(0, &bg);
        ui.pack(body, Pack::default().fill(Fill::Both).expand().padx(16, 16).pady(2, 12));
        let tab = if TABS.iter().any(|t| t.0 == tab) { tab } else { "brain" };
        let mut w = MindWin { t, tab: tab.into(), chips, body, status: 0, bar: None, entry: 0, list: 0, out: 0, rows: vec![], sel: None, sure: false, q: String::new(), v };
        w.draw(ui);
        w
    }

    fn label(&self, ui: &mut Ui, parent: usize, s: &str, grey: bool, size: i32, bold: bool, pady: (i32, i32)) -> usize {
        let th = &self.t.th;
        let bg = ui.ws[parent].bg.clone();
        let l = lab_w(ui, parent, s, &bg, if grey { &th.grey } else { &th.ink }, Font::new(&self.t.f.ui, size, bold), Anchor::W, true, 830);
        ui.pack(l, Pack::default().fill(Fill::X).pady(pady.0, pady.1));
        l
    }

    fn row(&self, ui: &mut Ui, parent: usize, pady: (i32, i32)) -> usize {
        let bg = ui.ws[parent].bg.clone();
        let r = ui.frame(parent, &bg);
        ui.pack(r, Pack::default().fill(Fill::X).pady(pady.0, pady.1));
        r
    }

    fn button(&self, ui: &mut Ui, parent: usize, s: &str, cmd: &str, accent: bool) -> usize {
        let b = self.t.btn(ui, parent, s, cmd, accent, 10);
        if accent {
            btn_colors(ui, b, &self.t.th.acc, &self.t.th.onacc);
        }
        ui.pack(b, Pack::default().side(Side::Left).padx(0, 6));
        b
    }

    fn tick_box(&self, ui: &mut Ui, parent: usize, s: &str, key: &str, on: bool) {
        let th = &self.t.th;
        let bg = ui.ws[parent].bg.clone();
        let c = ui.check(parent, s, &bg, &th.ink, Font::new(&self.t.f.ui, 10, false), on, &th.field, &format!("mi_chk:{key}"), 1, 2);
        ui.pack(c, Pack::default().anchor(Anchor::W).pady(2, 2));
    }

    fn box_(&self, ui: &mut Ui, title: &str) -> usize {
        let th = &self.t.th;
        let line = ui.frame(self.body, &th.line);
        ui.pack(line, Pack::default().fill(Fill::X).pady(0, 10));
        let c = ui.frame(line, &th.card);
        ui.pack(c, Pack::default().fill(Fill::X).padx(1, 1).pady(1, 1));
        let inner = ui.frame(c, &th.card);
        ui.pack(inner, Pack::default().fill(Fill::X).padx(14, 14).pady(8, 10));
        if !title.is_empty() {
            let l = lab_w(ui, inner, title, &th.card, &th.accd, Font::new(&self.t.f.serif, 13, true), Anchor::W, true, 0);
            ui.pack(l, Pack::default().fill(Fill::X).pady(0, 4));
        }
        inner
    }

    /// the tab made again
    pub fn draw(&mut self, ui: &mut Ui) {
        if self.entry != 0 {
            self.q = entry_text(ui, self.entry);
        }
        let had = ui.focus.is_some() && ui.focus == Some(self.entry) && self.entry != 0;
        for k in ui.ws[self.body].kids.clone() {
            ui.destroy(k);
        }
        self.t.bars.clear();
        (self.entry, self.list, self.out, self.status, self.bar) = (0, 0, 0, 0, None);
        self.rows.clear();
        let th = self.t.th.clone();
        for &(b, k) in &self.chips {
            let on = k == self.tab;
            btn_colors(ui, b, if on { &th.acc } else { &th.field }, if on { &th.onacc } else { &th.ink });
        }
        match self.tab.as_str() {
            "memory" => self.memory(ui),
            "search" => self.search(ui),
            "wake" => self.wake(ui),
            _ => self.brain(ui),
        }
        ui.focus = if self.entry != 0 && (had || self.tab == "search") { Some(self.entry) } else { None };
    }

    fn brain(&mut self, ui: &mut Ui) {
        let v = self.v.clone();
        let pick = v.pc.as_ref().and_then(pcfit::choose);
        let c = self.box_(ui, "The brain that fits this PC");
        if let Some(pc) = &v.pc {
            self.label(ui, c, &pcfit::pc_text(pc), true, 9, false, (0, 4));
        }
        let none = vec![];
        let have = v.models.as_ref().unwrap_or(&none);
        let names: Vec<String> = have.iter().map(|m| m.0.clone()).collect();
        let busy = v.pull.is_some() || v.testing;
        match &pick {
            None if v.pc.is_some() => {
                self.label(ui, c, "There isn't enough room on your disk for a brain. Free about 5 GB and open this again.", false, 10, true, (0, 4));
            }
            None => {
                self.label(ui, c, "Looking at your PC...", false, 10, false, (0, 4));
            }
            Some(p) => {
                let m = pcfit::model(p.model).unwrap();
                let (here, search) = (pcfit::has(&names, p.model), pcfit::has(&names, pcfit::EMBED));
                self.label(ui, c, &format!("{}: {}.", m.name, m.about), false, 11, true, (0, 2));
                self.label(ui, c, &format!("I picked it because {}. It reads text and photos, and it's free.", p.why), false, 10, false, (0, 4));
                if !p.warn.is_empty() {
                    self.label(ui, c, &p.warn, true, 9, false, (0, 4));
                }
                let r = self.row(ui, c, (4, 0));
                if v.models.is_none() && !v.asking {
                    self.label(ui, c, &v.why, false, 10, false, (4, 0));
                    self.button(ui, r, "Get Ollama (free, runs the brain)", "mi_ollama", true);
                    self.button(ui, r, "Check again", "mi_again", false);
                } else if !busy {
                    let gb = if here { 0.0 } else { m.gb } + if search { 0.0 } else { pcfit::EMBED_GB };
                    if !here || !search {
                        self.button(ui, r, &if here { format!("Get the note finder ({gb:.1} GB)") } else { format!("Get this brain ({gb:.1} GB, once)") }, &format!("mi_setup:{}", p.model), true);
                    } else if v.cur != p.model {
                        self.button(ui, r, "Use this brain", &format!("mi_use:{}", p.model), true);
                    }
                    if !have.is_empty() {
                        self.button(ui, r, "Test its speed", "mi_speed", false);
                    }
                }
            }
        }
        self.status = self.label(ui, c, &self.brain_line(), false, 10, false, (6, 0));
        if let Some((_, f)) = &v.pull {
            let tr = ui.frame(c, &th_line(&self.t.th));
            ui.ws[tr].opt_h = 8;
            ui.pack(tr, Pack::default().fill(Fill::X).pady(6, 2));
            let b = ui.frame(tr, &self.t.th.acc.clone());
            (ui.ws[b].opt_h, ui.ws[b].opt_w) = (8, (830.0 * f) as i32);
            ui.pack(b, Pack::default().side(Side::Left));
            self.bar = Some((tr, b));
        }
        if let Some(o) = v.offer.as_ref().filter(|_| !busy) {
            let r = self.row(ui, c, (4, 0));
            let here = pcfit::has(&names, o);
            self.button(ui, r, &if here { format!("Use {o}") } else { format!("Get {o} ({:.1} GB)", pcfit::model(o).map_or(0.0, |m| m.gb)) },
                        &format!("{}:{o}", if here { "mi_use" } else { "mi_setup" }), false);
        }
        let c = self.box_(ui, "On this PC");
        let chat: Vec<&(String, f64)> = have.iter().filter(|m| !m.0.contains("embed")).collect();
        if chat.is_empty() {
            self.label(ui, c, if v.asking { "Asking Ollama..." } else { "No brain yet." }, true, 10, false, (0, 2));
        }
        for (n, g) in chat.iter().take(6).map(|m| (&m.0, m.1)) {
            let r = self.row(ui, c, (1, 1));
            let on = *n == v.cur;
            let l = lab_w(ui, r, &format!("{n}  \u{b7}  {g:.1} GB{}", if on { "  \u{b7}  in use" } else { "" }), &self.t.th.card,
                          &self.t.th.ink, Font::new(&self.t.f.ui, 10, on), Anchor::W, true, 0);
            ui.pack(l, Pack::default().side(Side::Left));
            if !on {
                let b = self.t.btn(ui, r, "Use", &format!("mi_use:{n}"), false, 9);
                ui.pack(b, Pack::default().side(Side::Right));
            }
        }
        self.tick_box(ui, c, "Use the smart brain", "llm_enabled", v.llm);
        self.tick_box(ui, c, "Let her do several things from one message (she always asks before deleting)", "agent_on", v.agent);
        if !v.online.is_empty() {
            self.label(ui, c, &format!("Your online brain ({}) answers first when you have internet. What she remembers about you is never sent to it.", v.online), true, 9, false, (4, 0));
        }
    }

    fn brain_line(&self) -> String {
        match (&self.v.pull, self.v.testing) {
            (Some((s, _)), _) => format!("{s}. You can keep using Zenko."),
            (_, true) => "Testing how fast it is on this PC...".into(),
            _ => self.v.note.clone(),
        }
    }

    fn memory(&mut self, ui: &mut Ui) {
        let th = self.t.th.clone();
        self.label(ui, self.body, "She uses this when she teaches you and plans your week. It's a file on this PC and it's never sent anywhere. Pick a line to erase it.", false, 10, false, (0, 6));
        let r = self.row(ui, self.body, (0, 6));
        self.button(ui, r, "Erase this line", "mi_erase", false);
        self.button(ui, r, if self.sure { "Sure? Press again to forget it all" } else { "Forget everything" }, "mi_erase_all", self.sure);
        self.tick_box(ui, self.body, "Remember my goals, weak topics and mistakes", "memory_on", self.v.memory_on);
        let list = ui.listbox(self.body, 100, Font::new(&self.t.f.ui, 10, false), &th.field, &th.ink, &th.line, &th.acc, &th.onacc, "mi_row");
        ui.pack(list, Pack::default().fill(Fill::Both).expand().pady(6, 0));
        self.list = list;
        let mut items = vec![];
        for (title, rows) in &self.v.memory {
            items.push((title.to_uppercase(), Some(th.accd.clone())));
            self.rows.push(None);
            for (id, text, note) in rows {
                items.push((format!("   {}   \u{b7} {note}", crate::session::clip(&text.replace('\n', " "), 90)), None));
                self.rows.push(Some(id.clone()));
            }
        }
        if items.is_empty() {
            items.push(("Nothing yet. Tell her things like \u{201c}my goal is a 7 in bio\u{201d} or \u{201c}I'm weak at genetics\u{201d}.".into(), Some(th.grey.clone())));
            self.rows.push(None);
        }
        self.sel = self.sel.filter(|s| *s < items.len());
        if let Kind::List { items: it, sel, .. } = &mut ui.ws[list].kind {
            *it = items;
            *sel = self.sel;
        }
    }

    fn search(&mut self, ui: &mut Ui) {
        let th = self.t.th.clone();
        let f = self.v.found.clone();
        let faces = Faces::of(&self.t.f.ui, &th);
        let r = self.row(ui, self.body, (0, 6));
        let e = tt_entry(ui, r, "", 54, &th, &faces);
        crate::toolwin::set_entry(ui, e, if self.q.is_empty() { &f.q } else { &self.q });
        ui.pack(e, Pack::default().side(Side::Left).padx(0, 8));
        self.entry = e;
        self.button(ui, r, "Find", "mi_find", true);
        let (docs, parts, vecs, _) = self.v.counts.unwrap_or_default();
        let st = if f.busy { if f.hits.is_empty() { "Looking..." } else { "Writing an answer from these pages..." }.to_string() }
            else if !f.note.is_empty() { f.note.clone() }
            else if !f.q.is_empty() { format!("{} place{} for \u{201c}{}\u{201d}{}", f.hits.len(), if f.hits.len() == 1 { "" } else { "s" }, f.q, if f.meaning { ", by meaning" } else { ", by words" }) }
            else { format!("Ask in your own words, like \u{201c}why does yield go up under pressure\u{201d}. {docs} documents, {parts} passages{}", if vecs < parts && parts > 0 { format!(", {}% understood by meaning.", vecs * 100 / parts) } else { ".".into() }) };
        self.status = self.label(ui, self.body, &st, true, 9, false, (0, 4));
        let list = ui.listbox(self.body, 100, Font::new(&self.t.f.ui, 10, false), &th.field, &th.ink, &th.line, &th.acc, &th.onacc, "mi_row");
        ui.pack(list, Pack::default().fill(Fill::X));
        self.list = list;
        let items: Vec<(String, Option<String>)> = f.hits.iter().map(|h| (format!(" {}   \u{b7} {}", recall::place(h), h.kind), None)).collect();
        self.rows = (0..items.len()).map(|i| Some(i.to_string())).collect();
        self.sel = if items.is_empty() { None } else { Some(self.sel.unwrap_or(0).min(items.len() - 1)) };
        if let Kind::List { items: it, sel, lines, .. } = &mut ui.ws[list].kind {
            *it = items;
            *sel = self.sel;
            *lines = 6;
        }
        let r = self.row(ui, self.body, (6, 6));
        if !f.hits.is_empty() {
            self.button(ui, r, "Open it", "mi_open", false);
            if !f.busy {
                self.button(ui, r, "Answer from my notes", "mi_answer", false);
            }
        }
        // the folders at the bottom, the passage takes the rest
        let foot = self.v.folders.clone();
        let c = ui.frame(self.body, &th.paper);
        ui.pack(c, Pack::default().side(Side::Bottom).fill(Fill::X).pady(6, 0));
        let r = self.row(ui, c, (0, 2));
        self.button(ui, r, "Add a folder of notes or PDFs", "mi_folder", foot.is_empty());
        if self.v.progress.is_some() {
            self.button(ui, r, "Stop reading", "mi_stop", false);
        } else {
            self.button(ui, r, "Read my notes again now", "mi_index", false);
        }
        for d in foot.iter().take(4) {
            let r = self.row(ui, c, (1, 1));
            let l = lab_w(ui, r, &crate::session::clip(d, 90), &th.paper, &th.ink, Font::new(&self.t.f.ui, 9, false), Anchor::W, true, 0);
            ui.pack(l, Pack::default().side(Side::Left));
            let b = self.t.btn(ui, r, "Remove from search", &format!("mi_drop:{d}"), false, 8);
            ui.pack(b, Pack::default().side(Side::Right));
        }
        let p = self.index_line();
        let l = self.label(ui, c, &p, true, 9, false, (2, 0));
        self.bar = Some((l, l));
        let out = self.t.text_box(ui, self.body, 6, 10);
        ui.pack(out, Pack::default().fill(Fill::Both).expand());
        self.out = out;
        self.show_hit(ui);
    }

    fn index_line(&self) -> String {
        match &self.v.progress {
            Some(p) if p.all > 0 => format!("{}: {} of {}", p.what, p.done, p.all),
            Some(p) => format!("{}...", p.what),
            None if self.v.index_note.is_empty() => "Notebooks, study-book sources, reMarkable notes and Zenko's own notes are searched too.".into(),
            None => self.v.index_note.clone(),
        }
    }

    fn show_hit(&mut self, ui: &mut Ui) {
        let f = &self.v.found;
        let mut md = String::new();
        if !f.answer.is_empty() {
            md += &format!("## From your notes\n{}\n\n", f.answer);
        }
        match self.sel.and_then(|i| f.hits.get(i).map(|h| (i, h))) {
            Some((i, h)) => {
                let line = recall::best_line(&h.text, &f.q);
                // only the best line is bold; a file's own * and $ aren't formatting
                let own = matches!(h.kind.as_str(), "syllabus" | "booklet" | "notebook" | "source");
                let clean = |s: &str| if own { s.replace("**", "") } else { s.replace("**", "").replace('*', " ").replace('$', if h.text.matches('$').count() > 1 { "\u{ff04}" } else { "$" }).replace('_', " ").replace('#', "") };
                let (t, l) = (clean(&h.text), clean(&line));
                let l = l.trim().trim_start_matches(['-', '#', ' ']).trim();
                let t = if !l.is_empty() && !l.contains('\n') { t.replacen(l, &format!("**{l}**"), 1) } else { t };
                md += &format!("## [{}] {}\n{}\n", i + 1, recall::place(h), t.replace('\n', "\n\n"));
            }
            None if f.q.is_empty() => md += "*What you find shows up here, with the page it's on.*",
            None if !f.busy => md += "*Nothing close to that. Try other words, or add the folder it's in.*",
            _ => {}
        }
        self.t.show_md(ui, self.out, &md, 10);
    }

    fn wake(&mut self, ui: &mut Ui) {
        let v = self.v.clone();
        let c = self.box_(ui, "Talk to her without touching anything");
        self.label(ui, c, "Say \u{201c}Hey Zenko\u{201d} and then what you want, all in one go: \u{201c}Hey Zenko, start a 25 minute bio session\u{201d}. Or say only \u{201c}Hey Zenko\u{201d} and wait for her to listen.", false, 10, false, (0, 6));
        if v.ears {
            self.tick_box(ui, c, "Listen for \u{201c}Hey Zenko\u{201d}", "wake_on", v.wake_on);
        } else {
            self.label(ui, c, "She needs her offline ears for this: one download of about 60 MB.", false, 10, true, (0, 4));
            let r = self.row(ui, c, (0, 2));
            self.button(ui, r, "Set up her ears", "mi_ears", true);
        }
        self.status = self.label(ui, c, &v.wake_note, false, 10, true, (4, 0));
        let c = self.box_(ui, "Your microphone");
        self.label(ui, c, "While this is on, your microphone stays open and every sentence is turned into words on this PC to check for her name. Nothing is sent anywhere, and the sound is deleted straight away. Everything that isn't for her is forgotten.", false, 10, false, (0, 4));
        self.label(ui, c, "Turn it off here, in the right-click menu, or by saying \u{201c}Hey Zenko, stop listening\u{201d}. It uses a little battery, so she pauses it when your laptop runs on battery below 20%.", true, 9, false, (0, 0));
    }

    /// new facts: words and bars change in place, anything else draws the tab again. True when it was drawn
    pub fn update(&mut self, ui: &mut Ui, v: View) -> bool {
        if v == self.v {
            return false;
        }
        let strip = |v: &View| {
            let mut v = v.clone();
            if let Some(p) = v.pull.as_mut() {
                *p = (String::new(), 0.0);
            }
            if let Some(p) = v.pc.as_mut() {
                p.free = 0.0;
                p.disk = (p.disk / 5e8).floor();
            }
            if let Some(p) = v.progress.as_mut() {
                *p = Progress::default();
            }
            v.counts = None;
            v.wake_note.clear();
            v
        };
        let same = strip(&v) == strip(&self.v);
        // a tab only needs drawing for what it shows
        let mine = |v: &View| match self.tab.as_str() {
            "memory" => format!("{:?}{}", v.memory, v.memory_on),
            "search" => format!("{:?}{:?}{}{}", v.found, v.folders, v.index_note, v.progress.is_some()),
            "wake" => format!("{}{}", v.wake_on, v.ears),
            _ => format!("{:?}", { let mut s = strip(v); s.found = Found::default(); s.memory.clear(); s }),
        };
        let draw = !same && mine(&v) != mine(&self.v);
        if self.tab == "search" && v.found.q != self.v.found.q {
            self.sel = None;
            self.q = v.found.q.clone();
            if self.entry != 0 {
                crate::toolwin::set_entry(ui, self.entry, &v.found.q);
            }
        }
        self.v = v;
        if draw {
            self.draw(ui);
            return true;
        }
        match self.tab.as_str() {
            "brain" => {
                set_text(ui, self.status, &self.brain_line());
                if let (Some((_, b)), Some((_, f))) = (self.bar, &self.v.pull) {
                    ui.ws[b].opt_w = (830.0 * f) as i32;
                }
            }
            "search" => {
                if let Some((l, _)) = self.bar {
                    set_text(ui, l, &self.index_line());
                }
            }
            "wake" => set_text(ui, self.status, &self.v.wake_note.clone()),
            _ => {}
        }
        true
    }

    pub fn go(&mut self, ui: &mut Ui, tab: &str) {
        if TABS.iter().any(|t| t.0 == tab) && self.tab != tab {
            self.tab = tab.into();
            (self.sel, self.sure) = (None, false);
            self.draw(ui);
        }
    }

    pub fn cmd(&mut self, ui: &mut Ui, c: &str) -> Vec<Want> {
        let (k, a) = c.split_once(':').unwrap_or((c, ""));
        if k != "mi_erase_all" && self.sure {
            self.sure = false;
            if self.tab == "memory" {
                self.draw(ui);
            }
        }
        match k {
            "mi_tab" => self.go(ui, a),
            "mi_setup" => return vec![Want::Setup(a.into())],
            "mi_use" => return vec![Want::Use(a.into())],
            "mi_speed" => return vec![Want::Speed],
            "mi_ollama" => return vec![Want::Ollama],
            "mi_again" => return vec![Want::Again],
            "mi_ears" => return vec![Want::Ears],
            "mi_chk" => {
                let on = ui.ws.iter().find_map(|w| match &w.kind { Kind::Check { cmd, on, .. } if cmd == c && w.mapped => Some(*on), _ => None });
                return on.map(|on| Want::Cfg(a.into(), on)).into_iter().collect();
            }
            "mi_row" => {
                self.sel = a.parse::<usize>().ok().filter(|i| self.rows.get(*i).is_some_and(|r| r.is_some()));
                if let Kind::List { sel, .. } = &mut ui.ws[self.list].kind {
                    *sel = self.sel;
                }
                if self.tab == "search" {
                    self.show_hit(ui);
                }
            }
            "mi_erase" => {
                let id = self.sel.and_then(|i| self.rows.get(i).cloned().flatten());
                // (nothing stays picked, so a second press can't take the next line too)
                if id.as_ref().is_some_and(|i| !i.is_empty()) {
                    self.sel = None;
                }
                return id.filter(|i| !i.is_empty()).map(Want::Erase).into_iter().collect();
            }
            "mi_erase_all" => {
                if self.sure {
                    self.sure = false;
                    return vec![Want::EraseAll];
                }
                self.sure = true;
                self.draw(ui);
            }
            "mi_find" => {
                let q = entry_text(ui, self.entry).trim().to_string();
                if !q.is_empty() && !self.v.found.busy {
                    return vec![Want::Find(q)];
                }
            }
            "mi_open" => return self.sel.and_then(|i| self.v.found.hits.get(i).cloned()).map(Want::Open).into_iter().collect(),
            "mi_answer" => return vec![Want::Answer],
            "mi_folder" => return vec![Want::AddFolder],
            "mi_drop" => return vec![Want::DropFolder(a.into())],
            "mi_index" => return vec![Want::Index],
            "mi_stop" => return vec![Want::StopIndex],
            _ => {}
        }
        vec![]
    }

    pub fn key(&mut self, ui: &mut Ui, vk: i32) -> Vec<Want> {
        if vk == 0x0d && self.tab == "search" { self.cmd(ui, "mi_find") } else { vec![] }
    }

    pub fn fit(&mut self, ui: &mut Ui, fonts: &dyn Fonts, w: i32, h: i32) {
        ui.layout_at(fonts, w, h);
        if self.out != 0 {
            ui.text_mut(self.out).update(fonts);
        }
        self.t.paint_bars(ui, fonts);
    }
}

fn th_line(th: &Theme) -> String {
    th.line.clone()
}
