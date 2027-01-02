//! (Rust) The IB examiner's window: the question and its markscheme, the handwriting read from a photo (and corrected by
//! you), then the marks, point by point.
use crate::examiner::{self, Marked, Task};
use crate::pagekit::{Faces, btn_colors, tt_entry};
use crate::smart::ExamState;
use crate::theme::Theme;
use crate::toolwin::{Tool, ToolFonts, entry_text, lab_w, set_text};
use crate::ui::{Anchor, Fill, Font, Fonts, Kind, Pack, Side, Ui};

pub const SIZE: (i32, i32) = (1000, 760);
pub const TITLE: &str = "IB examiner";
/// (subject id, its name for the examiner, the chip)
pub const SUBJECTS: [(&str, &str, &str); 6] = [("bio", "Biology HL", "Bio"), ("chem", "Chemistry HL", "Chem"), ("psych", "Psychology SL", "Psych"), ("math", "Mathematics AA SL", "Maths"),
                                               ("english", "English A Language and Literature HL", "English"), ("french", "French ab initio SL", "French")];

#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Scheme,
    SchemePaste,
    Photos,
    PhotoPaste,
    Mark(Box<Task>),
    Cards(Box<Marked>, String),
}

pub struct ExamWin {
    pub t: Tool,
    chips: Vec<(usize, &'static str)>,
    pub subject: usize,
    pub question: usize,
    pub number: usize,
    pub marks: usize,
    pub answer: usize,
    pub out: usize,
    scheme_l: usize,
    status: usize,
    acts: usize,
    pub scheme: String,
    pub scheme_name: String,
    pub marked: Option<Marked>,
    rev: u64,
}

impl ExamWin {
    pub fn build(ui: &mut Ui, th: &Theme, f: &ToolFonts) -> ExamWin {
        let mut t = Tool::new(th, f);
        let bg = th.paper.clone();
        ui.ws[0].bg = bg.clone();
        t.header(ui, 0, "\u{6731}", TITLE, "Marks your handwritten answer against the markscheme you bring, and shows where each mark went.");
        let faces = Faces::of(&f.ui, th);
        let lab = |ui: &mut Ui, p: usize, s: &str, bold: bool| lab_w(ui, p, s, &th.paper, if bold { &th.ink } else { &th.grey }, Font::new(&f.ui, if bold { 10 } else { 9 }, bold), Anchor::W, true, 440);
        let row = ui.frame(0, &bg);
        ui.pack(row, Pack::default().fill(Fill::X).padx(16, 16).pady(10, 4));
        let mut chips = vec![];
        for (i, (k, _, l)) in SUBJECTS.iter().enumerate() {
            let b = t.btn(ui, row, l, &format!("ex_sub:{i}"), false, 9);
            ui.pack(b, Pack::default().side(Side::Left).padx(0, 5));
            chips.push((b, *k));
        }
        let status = lab_w(ui, 0, "", &bg, &th.accd, Font::new(&f.ui, 10, true), Anchor::W, true, 940);
        ui.pack(status, Pack::default().side(Side::Bottom).fill(Fill::X).padx(16, 16).pady(0, 10));
        let body = ui.frame(0, &bg);
        ui.pack(body, Pack::default().fill(Fill::Both).expand().padx(16, 16).pady(2, 8));
        let left = ui.frame(body, &bg);
        ui.pack(left, Pack::default().side(Side::Left).fill(Fill::Both).expand());
        let right = ui.frame(body, &bg);
        ui.pack(right, Pack::default().side(Side::Left).fill(Fill::Both).expand().padx(14, 0));
        // 1. the question
        let l = lab(ui, left, "1.  The question", true);
        ui.pack(l, Pack::default().fill(Fill::X).pady(0, 3));
        let edit = |ui: &mut Ui, id: usize, w: i32| if let Kind::Text { t, .. } = &mut ui.ws[id].kind {
            t.edit = Some(0);
            t.width_ch = w;
        };
        let question = t.text_box(ui, left, 4, 10);
        edit(ui, question, 50);
        ui.pack(question, Pack::default().fill(Fill::X));
        let r = ui.frame(left, &bg);
        ui.pack(r, Pack::default().fill(Fill::X).pady(5, 0));
        let small = |ui: &mut Ui, s: &str| {
            let l = lab(ui, r, s, false);
            ui.pack(l, Pack::default().side(Side::Left).padx(0, 5));
            let e = tt_entry(ui, r, "", 6, th, &faces);
            ui.pack(e, Pack::default().side(Side::Left).padx(0, 12));
            e
        };
        let number = small(ui, "Question number");
        let marks = small(ui, "Marks");
        // 2. the markscheme
        let l = lab(ui, left, "2.  The markscheme", true);
        ui.pack(l, Pack::default().fill(Fill::X).pady(10, 3));
        let r = ui.frame(left, &bg);
        ui.pack(r, Pack::default().fill(Fill::X));
        for (s, c) in [("Choose a PDF or photo", "ex_scheme"), ("Paste it", "ex_scheme_paste")] {
            let b = t.btn(ui, r, s, c, false, 9);
            ui.pack(b, Pack::default().side(Side::Left).padx(0, 6));
        }
        let scheme_l = lab(ui, left, "", false);
        ui.pack(scheme_l, Pack::default().fill(Fill::X).pady(4, 0));
        // 3. the answer
        let l = lab(ui, left, "3.  Your answer", true);
        ui.pack(l, Pack::default().fill(Fill::X).pady(10, 3));
        let r = ui.frame(left, &bg);
        ui.pack(r, Pack::default().fill(Fill::X).pady(0, 4));
        for (s, c) in [("Add photos", "ex_photos"), ("Paste a photo", "ex_photo_paste")] {
            let b = t.btn(ui, r, s, c, false, 9);
            ui.pack(b, Pack::default().side(Side::Left).padx(0, 6));
        }
        let b = t.btn(ui, r, "Mark it", "ex_mark", true, 10);
        btn_colors(ui, b, &th.acc, &th.onacc);
        ui.pack(b, Pack::default().side(Side::Right));
        let l = lab(ui, left, "Check the words here before you press Mark it: fix anything she misread, or just type your answer.", false);
        ui.pack(l, Pack::default().fill(Fill::X).pady(0, 4));
        let answer = t.text_box(ui, left, 10, 10);
        edit(ui, answer, 50);
        ui.pack(answer, Pack::default().fill(Fill::Both).expand());
        // the marks
        let l = lab(ui, right, "The marks", true);
        ui.pack(l, Pack::default().fill(Fill::X).pady(0, 3));
        let acts = ui.frame(right, &bg);
        ui.pack(acts, Pack::default().side(Side::Bottom).fill(Fill::X).pady(6, 0));
        let out = t.text_box(ui, right, 20, 10);
        edit(ui, out, 54);
        if let Kind::Text { t, .. } = &mut ui.ws[out].kind {
            t.edit = None;
        }
        ui.pack(out, Pack::default().fill(Fill::Both).expand());
        ui.focus = Some(question);
        let mut w = ExamWin { t, chips, subject: 0, question, number, marks, answer, out, scheme_l, status, acts, scheme: String::new(), scheme_name: String::new(), marked: None, rev: 0 };
        w.pick(ui, 0);
        w.scheme_line(ui);
        w.t.show_md(ui, out, "*Add the question, its markscheme and a photo of your answer. Then press Mark it.*\n\nUse papers you have from school. Without a markscheme she can still give an estimate.\n\nTake the photo from straight above, in good light, one page at a time.", 10);
        w
    }

    fn pick(&mut self, ui: &mut Ui, i: usize) {
        self.subject = i.min(SUBJECTS.len() - 1);
        let th = self.t.th.clone();
        for (n, &(b, _)) in self.chips.iter().enumerate() {
            let on = n == self.subject;
            btn_colors(ui, b, if on { &th.acc } else { &th.field }, if on { &th.onacc } else { &th.ink });
        }
    }

    fn scheme_line(&self, ui: &mut Ui) {
        let s = if self.scheme.is_empty() { "None yet, so the marks would be an estimate.".into() } else {
            format!("\u{2713} {} ({} words). She finds the part for your question by its number.", self.scheme_name, self.scheme.split_whitespace().count())
        };
        set_text(ui, self.scheme_l, &s);
    }

    pub fn set_scheme(&mut self, ui: &mut Ui, name: &str, text: &str) {
        (self.scheme, self.scheme_name) = (text.trim().into(), name.into());
        self.scheme_line(ui);
    }

    pub fn say(&self, ui: &mut Ui, s: &str) {
        set_text(ui, self.status, s);
    }

    pub fn task(&self, ui: &mut Ui) -> Task {
        let q = ui.text_mut(self.question).plain().trim().to_string();
        Task { subject: SUBJECTS[self.subject].1.into(), question: q, number: entry_text(ui, self.number).trim().into(),
               marks: entry_text(ui, self.marks).trim().parse().unwrap_or(0).clamp(0, 60), scheme: self.scheme.clone(),
               answer: ui.text_mut(self.answer).plain().trim().into(), model: String::new() }
    }

    /// what the brain sent since the last look
    pub fn update(&mut self, ui: &mut Ui, fonts: &dyn Fonts, e: &ExamState) -> bool {
        if e.rev == self.rev {
            return false;
        }
        self.rev = e.rev;
        self.say(ui, &e.busy);
        if !e.busy.is_empty() {
            return true;
        }
        if let Some((n, r)) = &e.scheme {
            match r {
                Ok(t) => self.set_scheme(ui, n, t),
                Err(x) => self.say(ui, &format!("{x}.")),
            }
        }
        match &e.read {
            Some(Ok(t)) => {
                let old = ui.text_mut(self.answer).plain().trim().to_string();
                let s = if old.is_empty() { t.clone() } else { format!("{old}\n\n{t}") };
                let a = ui.text_mut(self.answer);
                a.set_plain(fonts, &s);
                a.edit = Some(s.chars().count());
                self.say(ui, "This is what I read. Fix anything that's wrong, then press Mark it.");
            }
            Some(Err(x)) => self.say(ui, &format!("{x}.")),
            None => {}
        }
        match &e.marked {
            Some(Ok(m)) => {
                self.t.show_md(ui, self.out, &examiner::report(m), 10);
                for k in ui.ws[self.acts].kids.clone() {
                    ui.destroy(k);
                }
                if !m.lost.is_empty() {
                    let b = self.t.btn(ui, self.acts, &format!("Make {} flashcard{} from what I lost", m.lost.len(), if m.lost.len() == 1 { "" } else { "s" }), "ex_cards", true, 10);
                    ui.pack(b, Pack::default().side(Side::Left));
                }
                self.say(ui, if m.guess || m.lost.is_empty() { "" } else { "The topics you lost marks on are in her memory now, so she'll bring them up again." });
                self.marked = Some(m.clone());
            }
            Some(Err(x)) => self.say(ui, &format!("I couldn't mark it: {x}.")),
            None => {}
        }
        true
    }

    pub fn cmd(&mut self, ui: &mut Ui, c: &str, busy: bool) -> Vec<Want> {
        if let Some(i) = c.strip_prefix("ex_sub:") {
            self.pick(ui, i.parse().unwrap_or(0));
            return vec![];
        }
        if busy && c.starts_with("ex_") {
            self.say(ui, "One moment, I'm still working on the last thing...");
            return vec![];
        }
        match c {
            "ex_scheme" => vec![Want::Scheme],
            "ex_scheme_paste" => vec![Want::SchemePaste],
            "ex_photos" => vec![Want::Photos],
            "ex_photo_paste" => vec![Want::PhotoPaste],
            "ex_cards" => match self.marked.clone() {
                Some(m) => {
                    for k in ui.ws[self.acts].kids.clone() {
                        ui.destroy(k);
                    }
                    vec![Want::Cards(Box::new(m), SUBJECTS[self.subject].0.into())]
                }
                None => vec![],
            },
            "ex_mark" => {
                let t = self.task(ui);
                if t.question.chars().count() < 5 {
                    self.say(ui, "Type or paste the question first.");
                } else if t.answer.chars().count() < 3 {
                    self.say(ui, "Add a photo of your answer, or type it.");
                } else {
                    return vec![Want::Mark(Box::new(t))];
                }
                vec![]
            }
            _ => vec![],
        }
    }

    pub fn fit(&mut self, ui: &mut Ui, fonts: &dyn Fonts, w: i32, h: i32) {
        ui.layout_at(fonts, w, h);
        for t in [self.question, self.answer, self.out] {
            ui.text_mut(t).update(fonts);
        }
        self.t.paint_bars(ui, fonts);
    }
}
