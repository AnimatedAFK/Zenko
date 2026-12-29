//! (Rust, new beyond zenko.py) The French oral practice window. Three ways in, all from the first screen:
//!   Mock oral: pick one of two pictures, 15 minutes to prepare, then the exam's three parts, feedback at the end.
//!   Quick questions: one theme (or all), the least practised questions first, feedback after each answer.
//!   Picture talk: the presentation (part 1) alone, then its questions.
//! The host (toolwins.rs) plays the recordings, records the microphone and writes the speech down; it is told what to
//! do through `Want`, and answers with `heard`, `mic_failed`, `level` and `tick`. Material and feedback: oral.rs.

use crate::oral::{self, Feedback, bank};
use crate::theme::Theme;
use crate::toolwin::{Tool, ToolFonts, lab_w, set_fg, set_text};
use crate::ui::{Anchor, Fill, Font, Fonts, Pack, Side, Ui};
use serde_json::Value;

pub const SIZE: (i32, i32) = (1080, 760);
pub const TITLE: &str = "French oral practice";
/// the exam's preparation time
pub const PREP: f64 = 15.0 * 60.0;

/// what the host must do
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// play these recordings one after the other
    Say(Vec<String>),
    Hush,
    /// start the microphone for this answer
    Rec(usize),
    /// stop it; the speech is written down if `keep`
    Stop(usize, bool),
    /// play what was recorded for this answer
    Hear(usize),
    /// the smart brain: (answer, question, what was said)
    Brain(usize, String, String),
    /// a flashcard
    Deck(String, String),
    /// remember an answer (question id, points)
    Note(String, (usize, usize)),
    /// remember a mock (scene, seconds, words, points)
    Mock(String, f64, usize, (usize, usize)),
    /// download the French ears: "small" (190 MB) or "base" (60 MB)
    Ears(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RunKind {
    Mock,
    Quick,
    Picture,
}

/// one thing to say: the presentation of a scene, or a question
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    Present(String),
    Ask(String, u8),
}

#[derive(Clone, Debug, Default)]
pub struct Answer {
    /// its number, never used twice, so a late transcript always finds the right answer (or none)
    pub num: usize,
    pub secs: f64,
    pub said: String,
    pub recorded: bool,
    /// the speech is still being written down
    pub waiting: bool,
    pub error: String,
    pub brain: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Home,
    Pick,
    Prep,
    Speak,
    Check,
    Report,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// the examiner is speaking until then
    Asking(f64),
    /// the student is speaking since then
    Talking(f64),
}

/// which widgets the current screen has
#[derive(Default)]
struct Parts {
    clock: usize,
    goal: usize,
    bar: [usize; 2],
    question: usize,
    english: usize,
    hint: usize,
    input: usize,
    out: usize,
    mic: usize,
    ears: usize,
}

pub struct OralWin {
    pub t: Tool,
    body: usize,
    foot: usize,
    status: usize,
    pub stage: Stage,
    pub kind: RunKind,
    pub theme: String,
    /// the two pictures offered
    pub pair: [String; 2],
    pub scene: String,
    pub turns: Vec<Turn>,
    pub at: usize,
    pub answers: Vec<Answer>,
    phase: Phase,
    prep_end: f64,
    part_since: f64,
    notes: String,
    show_text: bool,
    show_en: bool,
    show_hint: bool,
    pub ears: bool,
    pub ears_msg: String,
    /// "French mock oral in 48 days"
    pub coming: String,
    seed: u64,
    scale: f64,
    w: Parts,
    next_num: usize,
    mock_noted: bool,
}

/// seconds to aim for: (at least, at most)
pub fn aim(t: &Turn) -> (f64, f64) {
    match t {
        Turn::Present(_) => (60.0, 120.0),
        Turn::Ask(..) => (15.0, 45.0),
    }
}

/// the microphone is stopped here
fn limit(t: &Turn) -> f64 {
    match t {
        Turn::Present(_) => 150.0,
        Turn::Ask(..) => 75.0,
    }
}

pub fn mmss(s: f64) -> String {
    let s = s.max(0.0) as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Turn {
    fn id(&self) -> &str {
        match self {
            Turn::Present(s) => s,
            Turn::Ask(q, _) => q,
        }
    }
    /// (French, English) of what the examiner asks
    fn ask(&self) -> (String, String) {
        match self {
            Turn::Present(_) => {
                let (a, b) = bank().say("present");
                (a.into(), b.into())
            }
            Turn::Ask(q, _) => bank().q(q).map(|q| (q.fr.clone(), q.en.clone())).unwrap_or_default(),
        }
    }
    fn model(&self) -> (String, &'static str) {
        match self {
            Turn::Present(s) => (format!("p:{s}"), bank().scene(s).map(|s| s.model.as_str()).unwrap_or("")),
            Turn::Ask(q, _) => (format!("m:{q}"), bank().q(q).map(|q| q.model.as_str()).unwrap_or("")),
        }
    }
    fn hint(&self) -> String {
        match self {
            Turn::Present(s) => {
                let w: Vec<String> = bank().scene(s).map(|s| s.words.iter().map(|(a, b)| format!("{a} ({b})")).collect()).unwrap_or_default();
                format!("Cette photo montre... Elle représente le thème de...\nWords: {}", w.join(", "))
            }
            Turn::Ask(q, _) => bank().q(q).map(|q| q.start.clone()).unwrap_or_default(),
        }
    }
    fn part(&self) -> u8 {
        match self {
            Turn::Present(_) => 1,
            Turn::Ask(_, p) => *p,
        }
    }
    pub fn check(&self, said: &str, secs: f64) -> Feedback {
        match self {
            Turn::Present(_) => oral::check(said, secs, "present", true),
            Turn::Ask(q, _) => oral::check(said, secs, bank().q(q).map(|q| q.tense.as_str()).unwrap_or("present"), false),
        }
    }
}

impl OralWin {
    /// `scale` = the screen's scaling (1.0 at 100%), for the pictures
    pub fn build(ui: &mut Ui, th: &Theme, f: &ToolFonts, scale: f64, ears: bool, coming: &str, seed: u64, life: &Value) -> OralWin {
        let t = Tool::new(th, f);
        ui.ws[0].bg = th.paper.clone();
        t.header(ui, 0, "\u{8a71}", TITLE, "Zenko is the examiner: she asks out loud, times you, and suggests better phrases.");
        let foot = ui.frame(0, &th.paper);
        ui.pack(foot, Pack::default().side(Side::Bottom).fill(Fill::X).padx(20, 20).pady(0, 10));
        let status = lab_w(ui, foot, "", &th.paper, &th.grey, Font::new(&f.ui, 9, false), Anchor::W, true, 960);
        ui.pack(status, Pack::default().side(Side::Left));
        let body = ui.frame(0, &th.paper);
        ui.pack(body, Pack::default().fill(Fill::Both).expand().padx(20, 20).pady(14, 8));
        let mut o = OralWin {
            t, body, foot, status, stage: Stage::Home, kind: RunKind::Quick, theme: String::new(), pair: Default::default(),
            scene: String::new(), turns: vec![], at: 0, answers: vec![], phase: Phase::Asking(0.0), prep_end: 0.0, part_since: 0.0,
            notes: String::new(), show_text: true, show_en: false, show_hint: false, ears, ears_msg: String::new(),
            coming: coming.into(), seed: seed | 1, scale: scale.clamp(1.0, 1.75), w: Parts::default(), next_num: 0, mock_noted: false,
        };
        o.show(ui, 0.0, life);
        o
    }

    // ---- small pieces ----

    fn frame(&self, ui: &mut Ui, parent: usize, p: Pack) -> usize {
        let bg = self.t.th.paper.clone();
        let f = ui.frame(parent, &bg);
        ui.pack(f, p)
    }

    fn text(&self, ui: &mut Ui, parent: usize, s: &str, fg: &str, font: Font, wrap: i32, p: Pack) -> usize {
        let bg = ui.ws[parent].bg.clone();
        let l = lab_w(ui, parent, s, &bg, fg, font, Anchor::W, true, (wrap as f64 * self.scale) as i32);
        ui.pack(l, p)
    }

    fn btn(&self, ui: &mut Ui, parent: usize, s: &str, cmd: &str, accent: bool, size: i32) -> usize {
        let b = self.t.btn(ui, parent, s, cmd, accent, size);
        ui.pack(b, Pack::default().side(Side::Left).padx(0, 7))
    }

    fn serif(&self, size: i32) -> Font {
        Font::new(&self.t.f.serif, size, true)
    }

    fn picture(&self, ui: &mut Ui, parent: usize, id: &str, w: f64, p: Pack) -> usize {
        let line = self.t.th.line.clone();
        let edge = ui.frame(parent, &line);
        ui.pack(edge, p);
        if let Some(ph) = oral::photo(id, (w * self.scale) as usize) {
            let l = ui.image_label(edge, ph, &line, 0);
            ui.pack(l, Pack::default().padx(1, 1).pady(1, 1));
        }
        edge
    }

    pub fn say_status(&self, ui: &mut Ui, s: &str) {
        set_text(ui, self.status, s);
    }

    fn turn(&self) -> Option<&Turn> {
        self.turns.get(self.at)
    }

    // ---- the screens ----

    /// build the current screen again
    pub fn show(&mut self, ui: &mut Ui, now: f64, life: &Value) {
        for k in ui.ws[self.body].kids.clone() {
            ui.destroy(k);
        }
        self.t.bars.clear();
        self.w = Parts::default();
        self.say_status(ui, "");
        match self.stage {
            Stage::Home => self.home(ui, life),
            Stage::Pick => self.pick(ui),
            Stage::Prep => self.prep(ui),
            Stage::Speak => self.speak(ui),
            Stage::Check => self.check(ui),
            Stage::Report => self.report(ui),
        }
        self.paint_clock(ui, now);
    }

    fn home(&mut self, ui: &mut Ui, life: &Value) {
        let (th, fu) = (self.t.th.clone(), self.t.f.ui.clone());
        if !self.coming.is_empty() {
            let s = self.coming.clone();
            self.text(ui, self.body, &s, &th.accd, Font::new(&fu, 10, true), 900, Pack::default().anchor(Anchor::W).pady(0, 8));
        }
        let mocks = life["oral"]["mocks"].as_array().cloned().unwrap_or_default();
        let last = mocks.last().map(|m| format!("Done {} so far, last on {}: {} speaking.", mocks.len(), m["day"].as_str().unwrap_or(""),
                                                mmss(m["secs"].as_f64().unwrap_or(0.0)))).unwrap_or_else(|| "Not tried yet.".into());
        let row = self.frame(ui, self.body, Pack::default().fill(Fill::X));
        for (kanji, title, what, extra, lab, cmd, acc) in [
            ("\u{8a66}", "Mock oral", "The whole exam: choose a picture, 15 minutes to prepare, present it, then questions on it and on other themes.",
             last.as_str(), "Start a mock", "or_mock", true),
            ("\u{7d75}", "Picture talk", "Only part 1 and its questions. Describe a picture for one to two minutes, with help when you want it.",
             "10 pictures, 2 for each theme.", "Pick a picture", "or_picture", false),
        ] {
            let edge = ui.frame(row, &th.line);
            ui.pack(edge, Pack::default().side(Side::Left).fill(Fill::Both).expand().padx(0, 12));
            let c = ui.frame(edge, &th.card);
            ui.pack(c, Pack::default().fill(Fill::Both).expand().padx(1, 1).pady(1, 1));
            let h = ui.frame(c, &th.card);
            ui.pack(h, Pack::default().fill(Fill::X).padx(16, 16).pady(12, 2));
            let jp = Font::new(&self.t.f.jp, 20, false);
            self.text(ui, h, kanji, &th.gold, jp, 0, Pack::default().side(Side::Left).padx(0, 10));
            self.text(ui, h, title, &th.ink, self.serif(15), 0, Pack::default().side(Side::Left));
            self.text(ui, c, what, &th.ink, Font::new(&fu, 10, false), 440, Pack::default().anchor(Anchor::W).padx(16, 16).pady(2, 4));
            self.text(ui, c, extra, &th.grey, Font::new(&fu, 9, false), 440, Pack::default().anchor(Anchor::W).padx(16, 16).pady(0, 8));
            let b = self.t.btn(ui, c, lab, cmd, acc, 10);
            ui.pack(b, Pack::default().anchor(Anchor::W).padx(16, 16).pady(0, 14));
        }
        self.text(ui, self.body, "Quick questions", &th.ink, self.serif(15), 0, Pack::default().anchor(Anchor::W).pady(18, 2));
        self.text(ui, self.body, "Zenko asks, you answer for 15 to 45 seconds, and she shows what to improve. The ones you've practised least come first.",
                  &th.grey, Font::new(&fu, 10, false), 900, Pack::default().anchor(Anchor::W).pady(0, 8));
        let done = |id: &str| oral::practised(life, id);
        let all = bank().themes.iter().map(|t| done(&t.id)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let mut rows: Vec<(String, String, String, String, (usize, usize))> =
            bank().themes.iter().map(|t| (t.id.clone(), t.kanji.clone(), t.fr.clone(), t.en.clone(), done(&t.id))).collect();
        rows.push((String::new(), "\u{5168}".into(), "Tous les thèmes".into(), "Every theme, mixed".into(), all));
        for (id, kanji, fr, en, (n, of)) in rows {
            let r = self.frame(ui, self.body, Pack::default().fill(Fill::X).pady(0, 5));
            let b = self.t.btn(ui, r, "Ask me", &format!("or_quick:{id}"), false, 9);
            ui.pack(b, Pack::default().side(Side::Left).padx(0, 12));
            let jp = Font::new(&self.t.f.jp, 14, false);
            self.text(ui, r, &kanji, &th.gold, jp, 0, Pack::default().side(Side::Left).padx(0, 10));
            self.text(ui, r, &fr, &th.ink, Font::new(&fu, 11, true), 0, Pack::default().side(Side::Left).padx(0, 10));
            self.text(ui, r, &en, &th.grey, Font::new(&fu, 9, false), 0, Pack::default().side(Side::Left));
            self.text(ui, r, &format!("{n} of {of} practised"), &th.grey, Font::new(&fu, 9, false), 0, Pack::default().side(Side::Right).padx(12, 0));
            let track = ui.frame(r, &th.line);
            let tw = (180.0 * self.scale) as i32;
            (ui.ws[track].opt_w, ui.ws[track].opt_h, ui.ws[track].propagate) = (tw, 6, false);
            ui.pack(track, Pack::default().side(Side::Right));
            if n > 0 {
                let seg = ui.frame(track, &th.acc);
                (ui.ws[seg].opt_w, ui.ws[seg].opt_h) = ((tw * n as i32 / of.max(1) as i32).max(3), 6);
                ui.pack(seg, Pack::default().side(Side::Left));
            }
        }
        let e = self.frame(ui, self.body, Pack::default().fill(Fill::X).pady(14, 0));
        let msg = self.ears_text();
        self.w.ears = self.text(ui, e, &msg, &th.ink, Font::new(&fu, 9, false), 960, Pack::default().anchor(Anchor::W).pady(0, 6));
        if !self.ears {
            let r = self.frame(ui, e, Pack::default().fill(Fill::X));
            self.btn(ui, r, "Set up French ears (190 MB, best)", "or_ears:small", true, 9);
            self.btn(ui, r, "Smaller ears (60 MB, less exact)", "or_ears:base", false, 9);
        }
    }

    fn ears_text(&self) -> String {
        if !self.ears_msg.is_empty() {
            self.ears_msg.clone()
        } else if self.ears {
            "French ears are ready: what you say is written down on this PC, and nothing is sent anywhere.".into()
        } else {
            "Zenko can write down what you say if you set up her French ears once (free, then offline). Without them she still asks, times and \
             records you, and you can type your answer to have it checked.".into()
        }
    }

    pub fn set_ears(&mut self, ui: &mut Ui, ready: Option<bool>, msg: &str, now: f64, life: &Value) {
        self.ears_msg = msg.into();
        let flip = ready.is_some_and(|r| r != self.ears);
        if let Some(r) = ready {
            self.ears = r;
        }
        if self.stage == Stage::Home {
            if flip {
                self.show(ui, now, life);
            } else if self.w.ears > 0 {
                let s = self.ears_text();
                set_text(ui, self.w.ears, &s);
            }
        }
    }

    fn pick(&mut self, ui: &mut Ui) {
        let (th, fu) = (self.t.th.clone(), self.t.f.ui.clone());
        let b = bank();
        let head = if self.kind == RunKind::Mock { "Choose one picture, as in the exam" } else { "Choose a picture" };
        self.text(ui, self.body, head, &th.ink, self.serif(17), 0, Pack::default().anchor(Anchor::W).pady(0, 2));
        let sub = if self.kind == RunKind::Mock { "Pick the one that gives you more to say. Your 15 minutes start when you choose." }
                  else { "You can start talking straight away." };
        self.text(ui, self.body, sub, &th.grey, Font::new(&fu, 10, false), 900, Pack::default().anchor(Anchor::W).pady(0, 12));
        let row = self.frame(ui, self.body, Pack::default().fill(Fill::X));
        for (i, id) in self.pair.clone().iter().enumerate() {
            let col = self.frame(ui, row, Pack::default().side(Side::Left).padx(0, 24));
            self.picture(ui, col, id, 480.0, Pack::default());
            let s = b.scene(id).cloned().unwrap_or_default();
            let th_ = b.theme(&s.theme).cloned().unwrap_or_default();
            // (the exam doesn't name the picture; its theme is printed beside it)
            self.text(ui, col, &format!("Thème : {}", th_.fr), &th.ink, Font::new(&fu, 11, true), 460, Pack::default().anchor(Anchor::W).pady(8, 6));
            let bt = self.t.btn(ui, col, "Choose this one", &format!("or_choose:{i}"), true, 10);
            ui.pack(bt, Pack::default().anchor(Anchor::W));
        }
        let r = self.frame(ui, self.body, Pack::default().fill(Fill::X).pady(22, 0));
        self.btn(ui, r, "Two others", "or_other", false, 9);
        self.btn(ui, r, "Back", "or_home", false, 9);
    }

    /// the left column with the picture (or the theme) and the clock; returns the right column
    fn columns(&mut self, ui: &mut Ui, pic: Option<String>, clock: bool) -> usize {
        let (th, fu) = (self.t.th.clone(), self.t.f.ui.clone());
        let left = self.frame(ui, self.body, Pack::default().side(Side::Left).fill(Fill::Y).padx(0, 24));
        match pic {
            Some(id) => {
                self.picture(ui, left, &id, 456.0, Pack::default().anchor(Anchor::W));
            }
            None => {
                let t = self.turn().and_then(|t| bank().q(t.id())).and_then(|q| bank().theme(&q.theme)).cloned().unwrap_or_default();
                let edge = ui.frame(left, &th.line);
                ui.pack(edge, Pack::default().anchor(Anchor::W));
                let c = ui.frame(edge, &th.night);
                (ui.ws[c].opt_w, ui.ws[c].opt_h, ui.ws[c].propagate) = ((456.0 * self.scale) as i32, (190.0 * self.scale) as i32, false);
                ui.pack(c, Pack::default().padx(1, 1).pady(1, 1));
                let jp = Font::new(&self.t.f.jp, 52, false);
                self.text(ui, c, &t.kanji, &th.gold, jp, 0, Pack::default().pady(18, 0));
                self.text(ui, c, &t.fr, "#f3ead6", self.serif(15), 0, Pack::default());
            }
        }
        if clock {
            self.w.clock = self.text(ui, left, "0:00", &th.ink, self.serif(40), 0, Pack::default().anchor(Anchor::W).pady(10, 0));
            let track = ui.frame(left, &th.line);
            (ui.ws[track].opt_w, ui.ws[track].opt_h, ui.ws[track].propagate) = ((458.0 * self.scale) as i32, 8, false);
            ui.pack(track, Pack::default().anchor(Anchor::W).pady(2, 6));
            for i in 0..2 {
                let s = ui.frame(track, &th.line);
                (ui.ws[s].opt_w, ui.ws[s].opt_h) = (1, 8);
                ui.pack(s, Pack::default().side(Side::Left));
                self.w.bar[i] = s;
            }
            self.w.goal = self.text(ui, left, "", &th.grey, Font::new(&fu, 10, false), 440, Pack::default().anchor(Anchor::W));
        }
        self.frame(ui, self.body, Pack::default().side(Side::Left).fill(Fill::Both).expand())
    }

    /// a text box whose scrollbar sits in its right padding (a placed child starts inside the padding, over the text)
    fn text_box(&mut self, ui: &mut Ui, parent: usize, lines: i32, size: i32) -> usize {
        let id = self.t.text_box(ui, parent, lines, size);
        let pad = ui.text_mut(id).padx;
        if let Some(&(_, bar)) = self.t.bars.last()
            && let Some(p) = &mut ui.ws[bar].place {
            p.x += pad;
        }
        id
    }

    fn input(&mut self, ui: &mut Ui, parent: usize, lines: i32, s: &str) {
        let id = self.text_box(ui, parent, lines, 11);
        {
            let t = ui.text_mut(id);
            t.width_ch = 40;
            t.delete_all();
            t.insert_end(s, &[]);
            t.edit = Some(s.chars().count());
        }
        self.w.input = id;
    }

    fn out_box(&mut self, ui: &mut Ui, parent: usize, md: &str) {
        let id = self.text_box(ui, parent, 8, 10);
        ui.text_mut(id).width_ch = 40;
        ui.pack(id, Pack::default().fill(Fill::Both).expand().pady(8, 0));
        self.t.show_md(ui, id, md, 10);
        self.w.out = id;
    }

    fn prep(&mut self, ui: &mut Ui) {
        let (th, fu) = (self.t.th.clone(), self.t.f.ui.clone());
        let r = self.columns(ui, Some(self.scene.clone()), true);
        self.text(ui, r, "Prepare your picture", &th.ink, self.serif(17), 0, Pack::default().anchor(Anchor::W));
        self.text(ui, r, "Short notes only, ten bullet points at most. In the exam you can look at them, but not read them out.",
                  &th.grey, Font::new(&fu, 10, false), 520, Pack::default().anchor(Anchor::W).pady(2, 8));
        let n = self.notes.clone();
        self.input(ui, r, 9, &n);
        ui.pack(self.w.input, Pack::default().fill(Fill::Both).expand());
        ui.focus = Some(self.w.input);
        let row = self.frame(ui, r, Pack::default().fill(Fill::X).pady(10, 6));
        self.btn(ui, row, "I'm ready, start", "or_start", true, 10);
        self.btn(ui, row, if self.show_hint { "Hide the help" } else { "Show useful words" }, "or_hint", false, 9);
        self.btn(ui, row, "Stop", "or_home", false, 9);
        if self.show_hint {
            let s = Turn::Present(self.scene.clone()).hint();
            self.text(ui, r, &s, &th.ink, Font::new(&fu, 10, false), 520, Pack::default().anchor(Anchor::W));
        }
        self.text(ui, r, "2 min choose ideas, 5 min who, where and what, 3 min the French-speaking world, 3 min opinion, past and future, 2 min your first sentence.",
                  &th.grey, Font::new(&fu, 9, false), 520, Pack::default().anchor(Anchor::W).pady(4, 0));
    }

    fn speak(&mut self, ui: &mut Ui) {
        let (th, fu) = (self.t.th.clone(), self.t.f.ui.clone());
        let Some(turn) = self.turn().cloned() else { return };
        let pic = (turn.part() < 3 && !self.scene.is_empty() && self.kind != RunKind::Quick).then(|| self.scene.clone());
        let r = self.columns(ui, pic, true);
        let n = self.turns.iter().filter(|t| t.part() == turn.part()).count();
        let i = self.turns[..self.at].iter().filter(|t| t.part() == turn.part()).count() + 1;
        let head = match (self.kind, turn.part()) {
            (RunKind::Quick, _) => format!("Question {i} of {n}"),
            (_, 1) => "Part 1: present your picture".into(),
            (_, 2) => format!("Part 2: your picture, question {i} of {n}"),
            _ => format!("Part 3: other themes, question {i} of {n}"),
        };
        self.text(ui, r, &head, &th.accd, Font::new(&fu, 10, true), 0, Pack::default().anchor(Anchor::W));
        let (fr, en) = turn.ask();
        self.w.question = self.text(ui, r, if self.show_text { &fr } else { "Écoute la question..." }, &th.ink, self.serif(18), 520,
                                    Pack::default().anchor(Anchor::W).pady(6, 4));
        self.w.english = self.text(ui, r, if self.show_en { &en } else { "" }, &th.grey, Font::new(&fu, 11, false), 520, Pack::default().anchor(Anchor::W));
        let hint = if self.show_hint { turn.hint() } else { String::new() };
        self.w.hint = self.text(ui, r, &hint, &th.ink, Font::new(&fu, 11, false), 520, Pack::default().anchor(Anchor::W).pady(2, 10));
        let row = self.frame(ui, r, Pack::default().fill(Fill::X));
        self.btn(ui, row, if self.kind == RunKind::Mock { "Done, next" } else { "I've finished" }, "or_done", true, 11);
        self.btn(ui, row, "Say it again", "or_again", false, 9);
        let row = self.frame(ui, r, Pack::default().fill(Fill::X).pady(8, 0));
        if !self.show_text {
            self.btn(ui, row, "Show the words", "or_words", false, 9);
        }
        if !self.show_en {
            self.btn(ui, row, "In English", "or_en", false, 9);
        }
        if !self.show_hint {
            self.btn(ui, row, "Help me start", "or_hint", false, 9);
        }
        self.btn(ui, row, "Skip", "or_skip", false, 9);
        self.btn(ui, row, "Stop", "or_stop", false, 9);
        self.w.mic = self.text(ui, r, "", &th.grey, Font::new(&fu, 10, false), 520, Pack::default().anchor(Anchor::W).pady(14, 0));
        if turn.part() == 1 && !self.notes.trim().is_empty() {
            self.text(ui, r, "Your notes", &th.accd, Font::new(&fu, 9, true), 0, Pack::default().anchor(Anchor::W).pady(16, 2));
            let s = self.notes.trim().to_string();
            self.text(ui, r, &s, &th.ink, Font::new(&fu, 10, false), 520, Pack::default().anchor(Anchor::W));
        }
        self.say_status(ui, "Space ends your answer. You can hear yourself again afterwards.");
    }

    fn check(&mut self, ui: &mut Ui) {
        let (th, fu) = (self.t.th.clone(), self.t.f.ui.clone());
        let (Some(turn), Some(a)) = (self.turn().cloned(), self.answers.get(self.at).cloned()) else { return };
        let (fr, en) = turn.ask();
        let head = if turn.part() == 1 { bank().scene(&self.scene).map(|s| s.fr.clone()).unwrap_or_default() } else { fr };
        self.text(ui, self.body, &head, &th.ink, self.serif(16), 980, Pack::default().anchor(Anchor::W));
        let (lo, hi) = aim(&turn);
        let time = if a.secs < lo { format!("You spoke for {}. Try to reach {}.", mmss(a.secs), mmss(lo)) }
                   else if a.secs > hi + 5.0 { format!("You spoke for {}, more than you need: {} is plenty.", mmss(a.secs), mmss(hi)) }
                   else { format!("You spoke for {}. Good length.", mmss(a.secs)) };
        let sub = if turn.part() == 1 { time } else { format!("{en}   {time}") };
        self.text(ui, self.body, &sub, &th.grey, Font::new(&fu, 10, false), 980, Pack::default().anchor(Anchor::W).pady(2, 8));
        let row = self.frame(ui, self.body, Pack::default().fill(Fill::X).pady(0, 10));
        let last = self.at + 1 >= self.turns.len();
        self.btn(ui, row, if last { "Finish" } else { "Next question" }, "or_next", true, 10);
        if self.kind != RunKind::Mock {
            self.btn(ui, row, "Try again", "or_retry", false, 9);
        }
        if a.recorded {
            self.btn(ui, row, "Hear myself", "or_hear", false, 9);
        }
        self.btn(ui, row, "Hear a model answer", "or_model", false, 9);
        self.btn(ui, row, "Add to flashcards", "or_card", false, 9);
        self.btn(ui, row, "Stop", "or_home", false, 9);
        let cols = self.frame(ui, self.body, Pack::default().fill(Fill::Both).expand());
        let l = self.frame(ui, cols, Pack::default().side(Side::Left).fill(Fill::Both).expand().padx(0, 18));
        self.text(ui, l, "What you said", &th.accd, Font::new(&fu, 10, true), 0, Pack::default().anchor(Anchor::W).pady(0, 4));
        self.input(ui, l, 6, &a.said);
        ui.pack(self.w.input, Pack::default().fill(Fill::X));
        let r2 = self.frame(ui, l, Pack::default().fill(Fill::X).pady(7, 4));
        self.btn(ui, r2, "Check it", "or_check", a.said.is_empty(), 9);
        self.btn(ui, r2, "Ask the smart brain", "or_brain", false, 9);
        let note = if a.waiting { "Writing down what you said..." }
                   else if !a.error.is_empty() { a.error.as_str() }
                   else if a.said.is_empty() { "Type what you said, then press Check it." }
                   else { "Zenko can mishear you, and may tidy small mistakes. Correct the text and check it again." };
        self.w.mic = self.text(ui, l, note, &th.grey, Font::new(&fu, 9, false), 470, Pack::default().anchor(Anchor::W).pady(0, 8));
        self.text(ui, l, "A model answer", &th.accd, Font::new(&fu, 10, true), 0, Pack::default().anchor(Anchor::W).pady(6, 4));
        self.text(ui, l, turn.model().1, &th.ink, Font::new(&fu, 11, false), 470, Pack::default().anchor(Anchor::W));
        let r = self.frame(ui, cols, Pack::default().side(Side::Left).fill(Fill::Both).expand());
        self.text(ui, r, "How to make it better", &th.accd, Font::new(&fu, 10, true), 0, Pack::default().anchor(Anchor::W));
        let md = if a.waiting { "*One moment...*".to_string() } else { Self::feedback_md(&turn, &a) };
        self.out_box(ui, r, &md);
    }

    fn feedback_md(turn: &Turn, a: &Answer) -> String {
        let mut md = turn.check(&a.said, a.secs).md(!a.said.trim().is_empty());
        if !a.brain.is_empty() {
            md = format!("{}\n\n---\n{md}", a.brain);
        }
        md
    }

    fn report(&mut self, ui: &mut Ui) {
        let (th, fu) = (self.t.th.clone(), self.t.f.ui.clone());
        let said: Vec<&Answer> = self.answers.iter().filter(|a| a.secs > 0.0 || !a.said.is_empty()).collect();
        let secs: f64 = said.iter().map(|a| a.secs).sum();
        self.text(ui, self.body, if self.kind == RunKind::Mock { "Your mock oral" } else { "Well done" }, &th.ink, self.serif(18), 0, Pack::default().anchor(Anchor::W));
        let waiting = self.answers.iter().filter(|a| a.waiting).count();
        let mut line = format!("{} answer{}, {} of speaking.", said.len(), if said.len() == 1 { "" } else { "s" }, mmss(secs));
        if waiting > 0 {
            line.push_str(&format!(" Still writing down {waiting} of them..."));
        }
        self.text(ui, self.body, &line, &th.grey, Font::new(&fu, 10, false), 900, Pack::default().anchor(Anchor::W).pady(2, 8));
        let row = self.frame(ui, self.body, Pack::default().fill(Fill::X));
        self.btn(ui, row, "Back to the start", "or_home", true, 10);
        if !self.answers.is_empty() {
            self.btn(ui, row, "Go through each answer", "or_review", false, 9);
        }
        let md = self.report_md();
        self.out_box(ui, self.body, &md);
    }

    pub fn report_md(&self) -> String {
        let mut o = String::new();
        let mut missing: Vec<(String, String, usize)> = vec![];
        let mut each = String::new();
        let mut part = 0;
        for (t, a) in self.turns.iter().zip(&self.answers) {
            if t.part() != part && self.kind != RunKind::Quick {
                part = t.part();
                let s: f64 = self.turns.iter().zip(&self.answers).filter(|(x, _)| x.part() == part).map(|(_, a)| a.secs).sum();
                let (name, goal) = match part { 1 => ("Part 1: your picture", "1 to 2 min"), 2 => ("Part 2: questions on it", "3 to 4 min with the questions"),
                                                _ => ("Part 3: other themes", "3 to 4 min with the questions") };
                each.push_str(&format!("\n### {name}\n*You spoke for {} (the exam: {goal}).*\n", mmss(s)));
            }
            let (fr, _) = t.ask();
            let label = if t.part() == 1 { bank().scene(t.id()).map(|s| s.fr.clone()).unwrap_or_default() } else { fr };
            if a.said.trim().is_empty() {
                each.push_str(&format!("- **{label}** {}\n", if a.waiting { "(being written down)".to_string() }
                                       else if a.secs > 0.0 { format!("({}, not written down)", mmss(a.secs)) } else { "(skipped)".into() }));
                continue;
            }
            let f = t.check(&a.said, a.secs);
            each.push_str(&format!("- **{label}** ({})\n", mmss(a.secs)));
            each.push_str(&format!("  \u{201c}{}\u{201d}\n", a.said.trim()));
            for (x, y, why) in f.fixes.iter().take(2) {
                each.push_str(&format!("  Fix: {x} \u{2192} **{y}** ({why})\n"));
            }
            if let Some((x, y, _)) = f.richer.first() {
                each.push_str(&format!("  Better: {x} \u{2192} **{y}**\n"));
            }
            for p in f.points.iter().filter(|p| !p.ok) {
                let name = p.what.split(':').next().unwrap_or("").to_string();
                match missing.iter_mut().find(|m| m.0 == name) {
                    Some(m) => m.2 += 1,
                    None => missing.push((name, p.add.clone(), 1)),
                }
            }
        }
        missing.sort_by_key(|m| std::cmp::Reverse(m.2));
        if !missing.is_empty() {
            o.push_str("### Work on these first\n");
            for (name, add, n) in missing.iter().take(3) {
                o.push_str(&format!("- {name}, missing in {n} answer{}. Use: **{add}**\n", if *n == 1 { "" } else { "s" }));
            }
        } else if self.answers.iter().any(|a| !a.said.trim().is_empty()) {
            o.push_str("### Nothing big is missing\nEvery answer had a reason, an opinion and linking words. Try again with a harder theme.\n");
        }
        o.push_str(&each);
        o.push_str("\n*This checks what's in your answers. It isn't an IB mark: your teacher also listens to your pronunciation and how naturally you react.*\n");
        o
    }

    // ---- the clock ----

    fn paint_clock(&mut self, ui: &mut Ui, now: f64) {
        if self.w.clock == 0 {
            return;
        }
        let th = self.t.th.clone();
        let full = (458.0 * self.scale) as i32;
        let (txt, frac, col, goal) = match self.stage {
            Stage::Prep => {
                let left = (self.prep_end - now).max(0.0);
                (mmss(left.ceil()), 1.0 - left / PREP, if left < 120.0 { th.accd.clone() } else { "#7cab55".into() },
                 "left to prepare. The exam starts by itself at 0:00.".to_string())
            }
            _ => {
                let (lo, hi) = self.turn().map(aim).unwrap_or((15.0, 45.0));
                let s = match self.phase { Phase::Talking(t0) => (now - t0).max(0.0), Phase::Asking(_) => 0.0 };
                let col = if s < lo { th.gold.clone() } else if s <= hi { "#7cab55".into() } else { th.accd.clone() };
                let goal = match self.phase {
                    Phase::Asking(_) => "Zenko is asking. Your time starts after the question.".to_string(),
                    _ if s > hi => "That's enough: finish your sentence.".into(),
                    _ => format!("Aim for {} to {}.", mmss(lo), mmss(hi)),
                };
                (mmss(s), s / hi, col, goal)
            }
        };
        set_text(ui, self.w.clock, &txt);
        set_text(ui, self.w.goal, &goal);
        let w = (full as f64 * frac.clamp(0.0, 1.0)) as i32;
        ui.ws[self.w.bar[0]].bg = col;
        ui.ws[self.w.bar[0]].opt_w = w.max(1);
        set_fg(ui, self.w.clock, if matches!(self.phase, Phase::Asking(_)) && self.stage == Stage::Speak { &th.grey } else { &th.ink });
    }

    /// the microphone's loudness (0 to 32767) while the student speaks
    pub fn level(&mut self, ui: &mut Ui, peak: i32) {
        if self.stage != Stage::Speak || self.w.mic == 0 || !matches!(self.phase, Phase::Talking(_)) {
            return;
        }
        let n = match peak { 0..=300 => 0, 301..=1200 => 1, 1201..=3000 => 2, 3001..=7000 => 3, 7001..=14000 => 4, _ => 5 };
        let dots: String = (0..5).map(|i| if i < n { '\u{25cf}' } else { '\u{25cb}' }).collect();
        set_text(ui, self.w.mic, &format!("Recording  {dots}"));
    }

    pub fn talking(&self) -> bool {
        self.stage == Stage::Speak && matches!(self.phase, Phase::Talking(_))
    }

    /// a few times a second: (what the host must do, whether anything changed on screen)
    pub fn tick(&mut self, ui: &mut Ui, now: f64, life: &Value) -> (Vec<Want>, bool) {
        let mut want = vec![];
        match self.stage {
            Stage::Prep if now >= self.prep_end => {
                want = self.cmd(ui, "or_start", now, life);
                return (want, true);
            }
            Stage::Speak => {
                if let Phase::Asking(until) = self.phase {
                    if now >= until {
                        self.phase = Phase::Talking(now);
                        want.push(Want::Rec(self.num()));
                    }
                } else if let (Phase::Talking(t0), Some(t)) = (self.phase, self.turn()) {
                    if now - t0 >= limit(t) {
                        want = self.cmd(ui, "or_done", now, life);
                        return (want, true);
                    }
                }
            }
            Stage::Prep => {}
            _ => return (want, false),
        }
        self.paint_clock(ui, now);
        (want, true)
    }

    // ---- what comes back from the host ----

    fn slot(&self, n: usize) -> Option<usize> {
        self.answers.iter().position(|a| a.num == n)
    }

    /// the speech of answer `n`, written down (or why it couldn't be)
    pub fn heard(&mut self, ui: &mut Ui, n: usize, r: Result<String, String>, now: f64, life: &Value) -> Vec<Want> {
        let Some(i) = self.slot(n) else { return vec![] };
        self.answers[i].waiting = false;
        match r {
            Ok(s) if s.trim().is_empty() => self.answers[i].error = "I didn't hear any words. Type what you said, or try again closer to the microphone.".into(),
            Ok(s) => self.answers[i].said = s.trim().to_string(),
            Err(e) => (self.answers[i].error, self.answers[i].recorded) = (e, false),
        }
        let mut want = vec![];
        if let Some(t) = self.turns.get(i) {
            if !self.answers[i].said.is_empty() {
                want.push(Want::Note(t.id().into(), t.check(&self.answers[i].said, self.answers[i].secs).score()));
            }
        }
        if (self.stage == Stage::Check && self.at == i) || self.stage == Stage::Report {
            self.show(ui, now, life);
        }
        if self.stage == Stage::Report {
            want.extend(self.mock_done());
        }
        want
    }

    /// the microphone can't be opened: the clock goes on, the answer can be typed
    pub fn mic_failed(&mut self, ui: &mut Ui, e: &str) {
        if let Some(a) = self.answers.get_mut(self.at) {
            a.error = e.into();
            if self.stage == Stage::Speak && self.w.mic > 0 {
                set_text(ui, self.w.mic, e);
            }
        }
    }

    pub fn brain_said(&mut self, ui: &mut Ui, n: usize, r: Result<String, String>, now: f64, life: &Value) {
        let Some(i) = self.slot(n) else { return };
        match r {
            Ok(s) => {
                self.answers[i].brain = s;
                if self.stage == Stage::Check && self.at == i {
                    self.show(ui, now, life);
                }
            }
            Err(e) => self.say_status(ui, &e),
        }
    }

    /// once every answer of a finished mock is written down, it's remembered
    fn mock_done(&mut self) -> Vec<Want> {
        if self.kind != RunKind::Mock || self.mock_noted || self.answers.iter().any(|a| a.waiting)
            || !self.answers.iter().any(|a| a.secs >= 3.0) {
            return vec![];
        }
        self.mock_noted = true;
        let (mut words, mut ok, mut of) = (0, 0, 0);
        for (t, a) in self.turns.iter().zip(&self.answers) {
            if !a.said.is_empty() {
                let f = t.check(&a.said, a.secs);
                words += f.words;
                let s = f.score();
                (ok, of) = (ok + s.0, of + s.1);
            }
        }
        vec![Want::Mock(self.scene.clone(), self.answers.iter().map(|a| a.secs).sum(), words, (ok, of))]
    }

    // ---- the buttons ----

    fn new_run(&mut self, kind: RunKind) {
        self.kind = kind;
        (self.turns, self.answers, self.at) = (vec![], vec![], 0);
        (self.notes, self.scene, self.mock_noted) = (String::new(), String::new(), false);
        self.help_off();
    }

    fn help_off(&mut self) {
        (self.show_text, self.show_en, self.show_hint) = (self.kind != RunKind::Mock, false, false);
    }

    /// two pictures from two different themes, the least practised first
    fn offer(&mut self, life: &Value) {
        let ids: Vec<String> = bank().scenes.iter().map(|s| s.id.clone()).filter(|s| !self.pair.contains(s)).collect();
        let ids = oral::order(life, ids, &mut self.seed);
        let th = |id: &str| bank().scene(id).map(|s| s.theme.clone()).unwrap_or_default();
        let a = ids[0].clone();
        let b = ids.iter().find(|i| th(i) != th(&a)).cloned().unwrap_or_else(|| ids[1].clone());
        self.pair = [a, b];
    }

    fn set_turns(&mut self, t: Vec<Turn>) {
        self.answers = t.iter().map(|_| self.fresh()).collect();
        self.turns = t;
        self.at = 0;
    }

    /// the exam's turns for a picture: the presentation, its four questions, then five on two other themes
    fn scene_turns(&mut self, life: &Value) -> Vec<Turn> {
        let b = bank();
        let mut v = vec![Turn::Present(self.scene.clone())];
        v.extend(b.qs.iter().filter(|q| q.scene == self.scene).map(|q| Turn::Ask(q.id.clone(), 2)));
        if self.kind == RunKind::Mock {
            let mine = b.scene(&self.scene).map(|s| s.theme.clone()).unwrap_or_default();
            let others = oral::order(&Value::Null, b.themes.iter().map(|t| t.id.clone()).filter(|t| *t != mine).collect(), &mut self.seed);
            for (t, n) in others.iter().zip([3usize, 2]) {
                let ids = b.qs.iter().filter(|q| q.theme == *t && q.scene.is_empty()).map(|q| q.id.clone()).collect();
                v.extend(oral::order(life, ids, &mut self.seed).into_iter().take(n).map(|q| Turn::Ask(q, 3)));
            }
        }
        v
    }

    /// the examiner asks turn `at`
    fn begin(&mut self, ui: &mut Ui, now: f64, life: &Value) -> Vec<Want> {
        let Some(t) = self.turn().cloned() else { return vec![] };
        let mut say = vec![];
        let first = self.at == 0 || self.turns[self.at - 1].part() != t.part();
        if first {
            self.part_since = now;
        }
        match &t {
            Turn::Present(_) => say.push("say:present".to_string()),
            Turn::Ask(q, p) => {
                if first && self.kind != RunKind::Quick {
                    say.push(format!("say:part{p}"));
                }
                say.push(format!("q:{q}"));
            }
        }
        self.stage = Stage::Speak;
        self.help_off();
        let len: f64 = say.iter().map(|c| oral::clip_secs(c) + 0.15).sum();
        self.phase = Phase::Asking(now + len + 0.2);
        self.show(ui, now, life);
        vec![Want::Say(say)]
    }

    /// the answer ends: its seconds, and the microphone stopped
    fn end_answer(&mut self, now: f64, keep: bool) -> Vec<Want> {
        let mut want = vec![Want::Hush];
        let n = self.num();
        let ears = self.ears;
        if let (Phase::Talking(t0), Some(a)) = (self.phase, self.answers.get_mut(self.at)) {
            if keep {
                a.secs = now - t0;
                a.recorded = a.error.is_empty();
                a.waiting = ears && a.recorded;
            }
            want.push(Want::Stop(n, keep));
        }
        self.phase = Phase::Asking(f64::MAX);
        want
    }

    fn after(&mut self, ui: &mut Ui, now: f64, life: &Value) -> Vec<Want> {
        // the exam moves on from a part after four minutes
        let mut next = self.at + 1;
        if self.kind == RunKind::Mock && self.turn().is_some_and(|t| t.part() > 1) && now - self.part_since > 240.0 {
            let p = self.turns[self.at].part();
            while self.turns.get(next).is_some_and(|t| t.part() == p) {
                next += 1;
            }
        }
        self.at = next;
        if self.at < self.turns.len() {
            return self.begin(ui, now, life);
        }
        self.stage = Stage::Report;
        self.show(ui, now, life);
        let mut w = self.mock_done();
        if self.kind == RunKind::Mock {
            w.push(Want::Say(vec!["say:end".into()]));
        }
        w
    }

    pub fn cmd(&mut self, ui: &mut Ui, c: &str, now: f64, life: &Value) -> Vec<Want> {
        // (clicks that were on their way when the screen changed do nothing)
        let ok = match c.split(':').next().unwrap_or("") {
            "or_done" | "or_skip" | "or_again" | "or_words" | "or_en" | "or_stop" => self.stage == Stage::Speak,
            "or_start" => self.stage == Stage::Prep,
            "or_hint" => matches!(self.stage, Stage::Prep | Stage::Speak),
            "or_next" | "or_retry" | "or_hear" | "or_model" | "or_card" | "or_check" | "or_brain" => self.stage == Stage::Check,
            "or_choose" | "or_other" => self.stage == Stage::Pick,
            "or_review" => self.stage == Stage::Report,
            "or_mock" | "or_picture" | "or_quick" | "or_ears" => self.stage == Stage::Home,
            _ => true,
        };
        if !ok {
            return vec![];
        }
        if let Some(id) = c.strip_prefix("or_quick:") {
            self.new_run(RunKind::Quick);
            self.theme = id.into();
            let ids = bank().qs.iter().filter(|q| id.is_empty() && q.scene.is_empty() || !id.is_empty() && q.theme == id && q.scene.is_empty()).map(|q| q.id.clone()).collect();
            let ids = oral::order(life, ids, &mut self.seed);
            self.set_turns(ids.into_iter().take(8).map(|q| Turn::Ask(q, 3)).collect());
            return self.begin(ui, now, life);
        }
        if let Some(i) = c.strip_prefix("or_choose:").and_then(|i| i.parse::<usize>().ok()) {
            self.scene = self.pair[i.min(1)].clone();
            let t = self.scene_turns(life);
            self.set_turns(t);
            if self.kind == RunKind::Picture {
                return self.begin(ui, now, life);
            }
            self.stage = Stage::Prep;
            self.prep_end = now + PREP;
            self.show(ui, now, life);
            return vec![Want::Hush];
        }
        if let Some(k) = c.strip_prefix("or_ears:") {
            return vec![Want::Ears(if k == "base" { "base" } else { "small" })];
        }
        match c {
            "or_mock" | "or_picture" => {
                self.new_run(if c == "or_mock" { RunKind::Mock } else { RunKind::Picture });
                self.offer(life);
                self.stage = Stage::Pick;
                self.show(ui, now, life);
                if c == "or_mock" {
                    return vec![Want::Say(vec!["say:hello".into()])];
                }
            }
            "or_other" => {
                self.offer(life);
                self.show(ui, now, life);
            }
            "or_start" => {
                self.notes = ui.text_mut(self.w.input).plain();
                return self.begin(ui, now, life);
            }
            "or_done" => {
                if matches!(self.phase, Phase::Asking(_)) {
                    // the question is still being asked: start answering now
                    self.phase = Phase::Asking(now);
                    return vec![Want::Hush];
                }
                let mut w = self.end_answer(now, true);
                if self.kind == RunKind::Mock {
                    w.extend(self.after(ui, now, life));
                } else {
                    self.stage = Stage::Check;
                    self.show(ui, now, life);
                }
                return w;
            }
            "or_skip" => {
                let mut w = self.end_answer(now, false);
                w.extend(self.after(ui, now, life));
                return w;
            }
            "or_stop" => {
                let w = self.end_answer(now, false);
                self.stage = if self.answers.iter().any(|a| a.secs > 0.0) { Stage::Report } else { Stage::Home };
                self.show(ui, now, life);
                return w;
            }
            "or_again" => {
                // (asked again, the time starts again: the examiner repeats before you answer)
                let mut w = self.end_answer(now, false);
                let id = match self.turn() { Some(Turn::Ask(q, _)) => format!("q:{q}"), _ => "say:present".into() };
                self.phase = Phase::Asking(now + oral::clip_secs(&id) + 0.35);
                self.paint_clock(ui, now);
                if self.w.mic > 0 {
                    set_text(ui, self.w.mic, "");
                }
                w.push(Want::Say(vec![id]));
                return w;
            }
            "or_words" | "or_en" | "or_hint" => {
                if self.stage == Stage::Prep {
                    self.notes = ui.text_mut(self.w.input).plain();
                    self.show_hint = !self.show_hint;
                } else {
                    match c { "or_words" => self.show_text = true, "or_en" => self.show_en = true, _ => self.show_hint = true }
                }
                self.show(ui, now, life);
            }
            "or_next" => {
                self.keep_typed(ui);
                let mut w = vec![Want::Hush];
                if self.kind == RunKind::Mock {
                    // going through a finished mock
                    if self.at + 1 < self.turns.len() { self.at += 1 } else { self.stage = Stage::Report }
                    self.show(ui, now, life);
                } else {
                    w.extend(self.after(ui, now, life));
                }
                return w;
            }
            "or_retry" => {
                self.answers[self.at] = self.fresh();
                return self.begin(ui, now, life);
            }
            "or_hear" => return vec![Want::Hear(self.num())],
            "or_model" => return self.turn().map(|t| vec![Want::Say(vec![t.model().0])]).unwrap_or_default(),
            "or_card" => {
                let Some(t) = self.turn().cloned() else { return vec![] };
                let (q, a) = match &t {
                    Turn::Present(s) => {
                        let s = bank().scene(s).cloned().unwrap_or_default();
                        (format!("French oral: five words to describe \u{201c}{}\u{201d}", s.en), s.words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(", "))
                    }
                    Turn::Ask(..) => (format!("French oral: {}", t.ask().0), first_sentences(t.model().1, 190)),
                };
                self.say_status(ui, "Added to your review deck.");
                return vec![Want::Deck(q, a)];
            }
            "or_check" => {
                self.keep_typed(ui);
                let (Some(t), a) = (self.turn().cloned(), self.answers[self.at].clone()) else { return vec![] };
                self.show(ui, now, life);
                if !a.said.is_empty() {
                    return vec![Want::Note(t.id().into(), t.check(&a.said, a.secs).score())];
                }
            }
            "or_brain" => {
                self.keep_typed(ui);
                let (Some(t), said) = (self.turn(), self.answers[self.at].said.clone()) else { return vec![] };
                if said.is_empty() {
                    self.say_status(ui, "There's no text to check yet.");
                    return vec![];
                }
                let q = t.ask().0;
                self.say_status(ui, "Asking the smart brain...");
                return vec![Want::Brain(self.num(), q, said)];
            }
            "or_review" => {
                self.at = 0;
                self.stage = Stage::Check;
                self.show(ui, now, life);
            }
            "or_home" => {
                let mut w = self.end_answer(now, false);
                w.retain(|x| !matches!(x, Want::Stop(..)));
                self.stage = Stage::Home;
                self.show(ui, now, life);
                return w;
            }
            _ => {}
        }
        vec![]
    }

    fn fresh(&mut self) -> Answer {
        self.next_num += 1;
        Answer { num: self.next_num, ..Default::default() }
    }

    fn num(&self) -> usize {
        self.answers.get(self.at).map(|a| a.num).unwrap_or(0)
    }

    /// the text box's words belong to the answer
    fn keep_typed(&mut self, ui: &mut Ui) {
        if self.stage == Stage::Check && self.w.input > 0 {
            let s = ui.text_mut(self.w.input).plain().trim().to_string();
            if let Some(a) = self.answers.get_mut(self.at) {
                if !(a.waiting && s.is_empty()) {
                    a.said = s;
                }
            }
        }
    }

    /// Space ends an answer (it types a space in a text box)
    pub fn key(&mut self, ui: &mut Ui, vk: i32, now: f64, life: &Value) -> Vec<Want> {
        if vk == 0x20 && self.stage == Stage::Speak {
            return self.cmd(ui, "or_done", now, life);
        }
        vec![]
    }

    pub fn fit(&mut self, ui: &mut Ui, fonts: &dyn Fonts, w: i32, h: i32) {
        ui.layout_at(fonts, w, h);
        for id in [self.w.out, self.w.input] {
            if id > 0 {
                ui.text_mut(id).update(fonts);
            }
        }
        self.t.paint_bars(ui, fonts);
        let _ = self.foot;
    }
}

/// whole sentences up to `n` characters
fn first_sentences(s: &str, n: usize) -> String {
    let mut o = String::new();
    for p in s.split_inclusive(['.', '!', '?']) {
        if o.chars().count() + p.chars().count() > n {
            break;
        }
        o.push_str(p);
    }
    if o.is_empty() { s.chars().take(n).collect() } else { o.trim().to_string() }
}
