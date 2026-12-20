//! (Rust, new beyond zenko.py) The syllabus window: every topic of the user's six IB subjects with a 1-5 confidence
//! scale, Zenko's own short notes, ready-made flashcards and "read more" links to free study sites. Opened from each
//! subject book, the Ctrl+K palette or chat ("bio syllabus"). Ratings live in life["syllabus"][subject][code]; a card
//! you miss is copied into the review deck (life["cards"]) so spaced repetition brings it back.
//!
//! The content is plain text in data/syllabus/<subject>.txt:
//!   @subject bio | Biology HL | 生物 | subtitle        @more Label | https://...{q}...
//!   # A | Unity and diversity                         ## A1.1 | Water | SL
//!   - a note line (markdown)                          Q: question   then   A: answer

use crate::pagekit::btn_colors;
use crate::theme::Theme;
use crate::toolwin::{Tool, ToolFonts, lab_w, set_text};
use crate::ui::{Anchor, Fill, Font, Fonts, Kind, Pack, Side, Ui};
use serde_json::{Value, json};

pub const SIZE: (i32, i32) = (1040, 740);
pub const TITLE: &str = "Syllabus & flashcards";

/// the subjects in shelf order
pub const KEYS: [&str; 6] = ["bio", "chem", "math", "psych", "english", "french"];

const SRC: [(&str, &str); 6] = [
    ("bio", include_str!("../data/syllabus/bio.txt")),
    ("chem", include_str!("../data/syllabus/chem.txt")),
    ("math", include_str!("../data/syllabus/math.txt")),
    ("psych", include_str!("../data/syllabus/psych.txt")),
    ("english", include_str!("../data/syllabus/english.txt")),
    ("french", include_str!("../data/syllabus/french.txt")),
];

/// the scale: (word, colour) for 1..=5
pub const LEVELS: [(&str, &str); 5] = [
    ("Lost", "#c4473a"),
    ("Shaky", "#dd8a3c"),
    ("Okay", "#cfa93a"),
    ("Good", "#7cab55"),
    ("Nailed", "#3f8f5f"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Topic {
    pub code: String,
    pub title: String,
    pub level: String,
    pub notes: Vec<String>,
    pub cards: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub code: String,
    pub title: String,
    pub topics: Vec<Topic>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subject {
    pub key: String,
    pub title: String,
    pub kanji: String,
    pub sub: String,
    pub more: Vec<(String, String)>,
    pub sections: Vec<Section>,
}

fn bar_parts(s: &str) -> Vec<String> {
    s.split('|').map(|p| p.trim().to_string()).collect()
}

/// parse one subject file
pub fn parse(key: &str, src: &str) -> Subject {
    let mut s = Subject { key: key.into(), ..Default::default() };
    let mut pending_q: Option<String> = None;
    for raw in src.lines() {
        let line = raw.trim_end();
        let t = line.trim_start();
        if let Some(r) = t.strip_prefix("@subject ") {
            let p = bar_parts(r);
            s.title = p.get(1).cloned().unwrap_or_default();
            s.kanji = p.get(2).cloned().unwrap_or_default();
            s.sub = p.get(3).cloned().unwrap_or_default();
        } else if let Some(r) = t.strip_prefix("@more ") {
            let p = bar_parts(r);
            if p.len() >= 2 {
                s.more.push((p[0].clone(), p[1].clone()));
            }
        } else if let Some(r) = t.strip_prefix("## ") {
            let p = bar_parts(r);
            let topic = Topic { code: p[0].clone(), title: p.get(1).cloned().unwrap_or_default(),
                                level: p.get(2).cloned().unwrap_or_default(), ..Default::default() };
            if s.sections.is_empty() {
                s.sections.push(Section::default());
            }
            s.sections.last_mut().unwrap().topics.push(topic);
            pending_q = None;
        } else if let Some(r) = t.strip_prefix("# ") {
            let p = bar_parts(r);
            s.sections.push(Section { code: p[0].clone(), title: p.get(1).cloned().unwrap_or_default(), topics: vec![] });
        } else if let Some(q) = t.strip_prefix("Q:") {
            pending_q = Some(q.trim().to_string());
        } else if let Some(a) = t.strip_prefix("A:") {
            if let (Some(q), Some(tp)) = (pending_q.take(), s.sections.last_mut().and_then(|x| x.topics.last_mut())) {
                tp.cards.push((q, a.trim().to_string()));
            }
        } else if t.starts_with("//") {
            // a comment
        } else if let Some(tp) = s.sections.last_mut().and_then(|x| x.topics.last_mut()) {
            if !(t.is_empty() && tp.notes.last().is_none_or(|l| l.is_empty())) {
                tp.notes.push(line.to_string());
            }
        }
    }
    for sec in s.sections.iter_mut() {
        for tp in sec.topics.iter_mut() {
            while tp.notes.last().is_some_and(|l| l.trim().is_empty()) {
                tp.notes.pop();
            }
        }
    }
    s
}

/// every subject, parsed once
pub fn all() -> &'static Vec<Subject> {
    static ALL: std::sync::OnceLock<Vec<Subject>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| SRC.iter().map(|(k, src)| parse(k, src)).collect())
}

pub fn subject(key: &str) -> Option<&'static Subject> {
    all().iter().find(|s| s.key == key)
}

/// a chat or palette word to a subject key
pub fn key_of(word: &str) -> Option<&'static str> {
    let w = word.trim().to_lowercase();
    Some(match w.as_str() {
        "bio" | "biology" => "bio",
        "chem" | "chemistry" => "chem",
        "math" | "maths" | "math aa" | "maths aa" | "mathematics" => "math",
        "psych" | "psychology" | "psy" => "psych",
        "english" | "eng" | "lang lit" | "english lang lit" | "lang and lit" => "english",
        "french" | "francais" | "français" | "fr" => "french",
        _ => return None,
    })
}

impl Subject {
    /// (section index, topic index) of every topic in order
    pub fn flat(&self) -> Vec<(usize, usize)> {
        self.sections.iter().enumerate().flat_map(|(i, s)| (0..s.topics.len()).map(move |j| (i, j))).collect()
    }
    pub fn topic(&self, at: (usize, usize)) -> &Topic {
        &self.sections[at.0].topics[at.1]
    }
    pub fn n_topics(&self) -> usize {
        self.sections.iter().map(|s| s.topics.len()).sum()
    }
    pub fn n_cards(&self) -> usize {
        self.sections.iter().flat_map(|s| &s.topics).map(|t| t.cards.len()).sum()
    }
}

/// a rating stored in life: 0 = not rated
pub fn rating(life: &Value, key: &str, code: &str) -> u8 {
    life["syllabus"][key][code].as_u64().map(|v| v.min(5) as u8).unwrap_or(0)
}

pub fn set_rating(life: &mut Value, key: &str, code: &str, v: u8) {
    if !life["syllabus"].is_object() {
        life["syllabus"] = json!({});
    }
    if !life["syllabus"][key].is_object() {
        life["syllabus"][key] = json!({});
    }
    if v == 0 {
        if let Some(o) = life["syllabus"][key].as_object_mut() {
            o.remove(code);
        }
    } else {
        life["syllabus"][key][code] = json!(v);
    }
}

/// counts of topics at each rating 0..=5
pub fn tally(life: &Value, s: &Subject) -> [usize; 6] {
    let mut n = [0usize; 6];
    for at in s.flat() {
        n[rating(life, &s.key, &s.topic(at).code) as usize] += 1;
    }
    n
}

/// the summary line under the header
pub fn summary(life: &Value, s: &Subject) -> String {
    let n = tally(life, s);
    let total = s.n_topics();
    let rated = total - n[0];
    if rated == 0 {
        return format!("{total} topics \u{b7} {} flashcards \u{b7} rate each topic 1\u{2013}5 so Zenko knows what to drill first", s.n_cards());
    }
    let mut parts = vec![];
    for (i, (w, _)) in LEVELS.iter().enumerate().rev() {
        if n[i + 1] > 0 {
            parts.push(format!("{} {w}", n[i + 1]));
        }
    }
    format!("Rated {rated} of {total} \u{b7} {}", parts.join(" \u{b7} "))
}

/// a topic's row in the list: five pips, the code and the title
pub fn row_text(t: &Topic, r: u8) -> String {
    let pips: String = (1..=5).map(|i| if i <= r { '\u{25cf}' } else { '\u{25cb}' }).collect();
    let lvl = if t.level == "HL" { "  \u{b7} HL" } else { "" };
    format!("  {pips}   {}  {}{lvl}", t.code, t.title)
}

pub fn row_colour(r: u8, th: &Theme) -> String {
    if r == 0 { th.ink.clone() } else { LEVELS[r as usize - 1].1.to_string() }
}

/// the topic shown as markdown: notes, then how many cards there are
pub fn topic_md(s: &Subject, t: &Topic) -> String {
    let lvl = if t.level == "HL" { " \u{b7} HL".to_string() } else { String::new() };
    let mut md = format!("## {} {}{lvl}\n", t.code, t.title);
    if t.notes.is_empty() {
        md.push_str("*No notes for this topic yet.*\n");
    } else {
        md.push_str(&t.notes.join("\n"));
        md.push('\n');
    }
    md.push_str(&format!("\n*{} flashcard{} for this topic. Read more opens {} in your browser.*",
                         t.cards.len(), if t.cards.len() == 1 { "" } else { "s" },
                         s.more.iter().map(|m| m.0.as_str()).collect::<Vec<_>>().join(" or ")));
    md
}

/// a search link for one topic: {q} filled with the topic's words
pub fn more_url(tpl: &str, t: &Topic) -> String {
    let q: String = format!("{} {}", t.code, t.title);
    let enc: String = q.bytes().map(|b| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => (b as char).to_string(),
        b' ' => "+".into(),
        _ => format!("%{b:02X}"),
    }).collect();
    let title_enc: String = t.title.bytes().map(|b| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => (b as char).to_string(),
        b' ' => "+".into(),
        _ => format!("%{b:02X}"),
    }).collect();
    tpl.replace("{q}", &enc).replace("{t}", &title_enc)
}

/// the next topic to work on: the lowest rated (unrated counts as lowest), after `from`
pub fn weakest(life: &Value, s: &Subject, from: Option<usize>) -> Option<usize> {
    let flat = s.flat();
    if flat.is_empty() {
        return None;
    }
    let start = from.map(|f| f + 1).unwrap_or(0);
    let key = |i: usize| rating(life, &s.key, &s.topic(flat[i]).code);
    let low = (0..flat.len()).map(key).min()?;
    (0..flat.len()).map(|k| (start + k) % flat.len()).find(|&i| key(i) == low)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    Notes,
    Cards { order: Vec<usize>, i: usize, shown: bool, got: usize, missed: Vec<usize> },
}

/// what a click asks the host to do with the life file / deck
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Rate(String, String, u8),
    Deck(String, String),
    Url(String),
}

pub struct SylWin {
    pub t: Tool,
    pub key: String,
    /// list row -> index into the flat topic list (None = a section heading)
    pub rows: Vec<Option<usize>>,
    pub sel: usize,
    pub mode: Mode,
    pub list: usize,
    pub out: usize,
    pub head: usize,
    pub summary: usize,
    pub bar: Vec<usize>,
    pub bar_w: i32,
    pub chips: Vec<(usize, &'static str)>,
    pub scale: Vec<usize>,
    pub acts: usize,
    pub status: usize,
    pub seed: u64,
}

impl SylWin {
    pub fn build(ui: &mut Ui, th: &Theme, f: &ToolFonts, key: &str, life: &Value) -> SylWin {
        let key = if subject(key).is_some() { key } else { "bio" };
        let s = subject(key).unwrap();
        let t = Tool::new(th, f);
        let win = 0;
        ui.ws[win].bg = th.paper.clone();
        let hdr = t.header(ui, win, "\u{7db1}", TITLE, "Your six IB subjects: rate every topic, read Zenko's notes, drill the cards.");
        let _ = hdr;
        let bg = th.paper.clone();
        // the subject chips
        let chiprow = ui.frame(win, &bg);
        ui.pack(chiprow, Pack::default().fill(Fill::X).padx(16, 16).pady(10, 2));
        let mut chips = vec![];
        for k in KEYS {
            let sj = subject(k).unwrap();
            let l = ui.label(chiprow, &format!("{}  {}", sj.kanji, sj.title), &th.field, &th.ink, Font::new(&f.ui, 9, true));
            ui.ws[l].padx = 10;
            ui.ws[l].pady = 3;
            ui.ws[l].hand = true;
            ui.pack(l, Pack::default().side(Side::Left).padx(0, 6));
            chips.push((l, k));
        }
        // the subject's title, summary and a coloured bar of the ratings
        let info = ui.frame(win, &bg);
        ui.pack(info, Pack::default().fill(Fill::X).padx(16, 16).pady(8, 0));
        let head = lab_w(ui, info, &s.title, &bg, &th.ink, Font::new(&f.serif, 14, true), Anchor::W, true, 0);
        ui.pack(head, Pack::default().side(Side::Left));
        let barf = ui.frame(info, &th.line);
        ui.pack(barf, Pack::default().side(Side::Right).pady(6, 0));
        let mut bar = vec![];
        for c in ["#d9cfbf", LEVELS[0].1, LEVELS[1].1, LEVELS[2].1, LEVELS[3].1, LEVELS[4].1] {
            let seg = ui.frame(barf, c);
            ui.ws[seg].opt_h = 10;
            ui.ws[seg].opt_w = 1;
            ui.pack(seg, Pack::default().side(Side::Left));
            bar.push(seg);
        }
        let summary = lab_w(ui, win, "", &bg, &th.grey, Font::new(&f.ui, 9, false), Anchor::W, true, 0);
        ui.pack(summary, Pack::default().fill(Fill::X).padx(16, 16).pady(0, 6));
        let sub = lab_w(ui, win, &s.sub, &bg, &th.grey, t.fi(&f.serif.clone(), 9, false, true), Anchor::W, true, 900);
        ui.pack(sub, Pack::default().fill(Fill::X).padx(16, 16).pady(0, 6));
        // body: the topic list | the topic
        let body = ui.frame(win, &bg);
        ui.pack(body, Pack::default().fill(Fill::Both).expand().padx(16, 16).pady(0, 12));
        let list = ui.listbox(body, 47, Font::new(&f.ui, 10, false), &th.field, &th.ink, &th.line, &th.acc, &th.onacc, "syl_row");
        if let Kind::List { lines, .. } = &mut ui.ws[list].kind {
            *lines = 24;
        }
        ui.pack(list, Pack::default().side(Side::Left).fill(Fill::Y));
        let right = ui.frame(body, &bg);
        ui.pack(right, Pack::default().side(Side::Left).fill(Fill::Both).expand().padx(14, 0));
        let scalerow = ui.frame(right, &bg);
        ui.pack(scalerow, Pack::default().fill(Fill::X).pady(0, 6));
        let l = lab_w(ui, scalerow, "How well do you know it?", &bg, &th.grey, Font::new(&f.ui, 9, false), Anchor::W, true, 0);
        ui.pack(l, Pack::default().side(Side::Left).padx(0, 8));
        let mut scale = vec![];
        for (i, (w, _)) in LEVELS.iter().enumerate() {
            let b = t.btn(ui, scalerow, &format!("{}  {w}", i + 1), &format!("syl_conf:{}", i + 1), false, 9);
            ui.pack(b, Pack::default().side(Side::Left).padx(0, 5));
            scale.push(b);
        }
        let acts = ui.frame(right, &bg);
        ui.pack(acts, Pack::default().fill(Fill::X).pady(0, 6));
        let mut sw = SylWin { t, key: key.into(), rows: vec![], sel: 0, mode: Mode::Notes, list, out: 0, head, summary, bar,
                              bar_w: 260, chips, scale, acts, status: 0, seed: 0x9e37_79b9 };
        sw.out = sw.t.text_box(ui, right, 18, 10);
        ui.pack(sw.out, Pack::default().fill(Fill::Both).expand());
        sw.status = lab_w(ui, right, "", &bg, &th.grey, Font::new(&f.ui, 8, false), Anchor::W, true, 0);
        ui.pack(sw.status, Pack::default().fill(Fill::X).pady(4, 0));
        sw.load(ui, life);
        sw
    }

    pub fn subj(&self) -> &'static Subject {
        subject(&self.key).unwrap()
    }

    /// fill the list, the chips, the summary and the bar for this subject; select the weakest topic
    pub fn load(&mut self, ui: &mut Ui, life: &Value) {
        let s = self.subj();
        let th = self.t.th.clone();
        for &(l, k) in &self.chips {
            let on = k == self.key;
            ui.ws[l].bg = if on { th.start.clone() } else { th.field.clone() };
        }
        set_text(ui, self.head, &format!("{}  {}", s.kanji, s.title));
        self.sel = weakest(life, s, None).unwrap_or(0);
        self.mode = Mode::Notes;
        self.refresh(ui, life);
        self.show(ui);
    }

    /// the list rows, the summary, the bar and the scale's highlight
    pub fn refresh(&mut self, ui: &mut Ui, life: &Value) {
        let s = self.subj();
        let th = self.t.th.clone();
        let flat = s.flat();
        let mut items = vec![];
        let mut rows = vec![];
        let mut k = 0;
        let mut sel_row = 0;
        for sec in &s.sections {
            if !sec.title.is_empty() {
                items.push((format!("{}  \u{b7}  {}", sec.code, sec.title.to_uppercase()), Some(th.accd.clone())));
                rows.push(None);
            }
            for tp in &sec.topics {
                let r = rating(life, &s.key, &tp.code);
                if k == self.sel {
                    sel_row = rows.len();
                }
                items.push((row_text(tp, r), Some(row_colour(r, &th))));
                rows.push(Some(k));
                k += 1;
            }
        }
        let _ = flat;
        if let Kind::List { items: it, sel, .. } = &mut ui.ws[self.list].kind {
            *it = items;
            *sel = Some(sel_row);
        }
        self.rows = rows;
        set_text(ui, self.summary, &summary(life, s));
        let n = tally(life, s);
        let total = s.n_topics().max(1);
        let order = [0usize, 1, 2, 3, 4, 5];
        let mut used = 0;
        for (j, &lv) in order.iter().enumerate() {
            let w = if j == order.len() - 1 { self.bar_w - used } else { (self.bar_w as usize * n[lv] / total) as i32 };
            ui.ws[self.bar[j]].opt_w = w.max(0);
            if n[lv] == 0 && j != order.len() - 1 {
                ui.ws[self.bar[j]].opt_w = 0;
            }
            used += ui.ws[self.bar[j]].opt_w;
        }
        // the scale shows the selected topic's rating
        let r = rating(life, &s.key, &self.topic().code);
        for (i, &b) in self.scale.iter().enumerate() {
            if i + 1 == r as usize {
                btn_colors(ui, b, LEVELS[i].1, "#ffffff");
            } else {
                btn_colors(ui, b, &th.field, &th.ink);
            }
        }
    }

    pub fn topic(&self) -> &'static Topic {
        let s = self.subj();
        let flat = s.flat();
        s.topic(flat[self.sel.min(flat.len().saturating_sub(1))])
    }

    fn clear_acts(&mut self, ui: &mut Ui) {
        let kids = ui.ws[self.acts].kids.clone();
        for k in kids {
            ui.destroy(k);
        }
    }

    fn act(&self, ui: &mut Ui, text: &str, cmd: &str, accent: bool) {
        let b = self.t.btn(ui, self.acts, text, cmd, accent, 9);
        ui.pack(b, Pack::default().side(Side::Left).padx(0, 6));
    }

    /// draw the right side for the mode
    pub fn show(&mut self, ui: &mut Ui) {
        let s = self.subj();
        let tp = self.topic();
        self.clear_acts(ui);
        let out = self.out;
        match self.mode.clone() {
            Mode::Notes => {
                let n = tp.cards.len();
                if n > 0 {
                    self.act(ui, &format!("\u{672d}  Flashcards ({n})"), "syl_cards", true);
                }
                self.act(ui, "Weakest next", "syl_weak", false);
                for (i, (lab, _)) in s.more.iter().enumerate() {
                    self.act(ui, &format!("{lab} \u{2197}"), &format!("syl_more:{i}"), false);
                }
                self.t.show_md(ui, out, &topic_md(s, tp), 10);
                set_text(ui, self.status, "Rate it after you've tried some past-paper questions on it. Wheel or PageUp/PageDown to scroll.");
            }
            Mode::Cards { order, i, shown, got, missed } => {
                if i >= order.len() {
                    let total = order.len();
                    self.act(ui, "Again", "syl_cards", true);
                    if !missed.is_empty() {
                        self.act(ui, &format!("Only the {} I missed", missed.len()), "syl_redo", false);
                    }
                    self.act(ui, "Back to notes", "syl_notes", false);
                    let mut md = format!("## {} {}: done\n**{got} of {total}** right.\n", tp.code, tp.title);
                    if missed.is_empty() {
                        md.push_str("\nAll of them. Rate this topic higher if it felt easy~\n");
                    } else {
                        md.push_str("\nThe ones you missed are now in your review deck, so they come back on the right days:\n");
                        for &m in &missed {
                            let (q, a) = &tp.cards[m];
                            md.push_str(&format!("- {q} \u{2192} **{a}**\n"));
                        }
                    }
                    self.t.show_md(ui, out, &md, 10);
                    set_text(ui, self.status, "Say \u{201c}review flashcards\u{201d} to Zenko any day to go through your deck.");
                    return;
                }
                let (q, a) = &tp.cards[order[i]];
                let mut md = format!("*{} {} \u{b7} card {} of {}*\n\n### {q}\n", tp.code, tp.title, i + 1, order.len());
                if shown {
                    md.push_str(&format!("\n---\n{a}\n"));
                    self.act(ui, "\u{2713}  Got it", "syl_got", true);
                    self.act(ui, "\u{2717}  Missed it", "syl_miss", false);
                } else {
                    md.push_str("\n*Say the answer in your head (or out loud), then show it.*\n");
                    self.act(ui, "Show answer", "syl_show", true);
                }
                self.act(ui, "Back to notes", "syl_notes", false);
                self.t.show_md(ui, out, &md, 11);
                set_text(ui, self.status, &format!("{got} right so far \u{b7} missed cards go to your review deck."));
            }
        }
        if let Kind::Text { t, .. } = &mut ui.ws[out].kind {
            t.top = (1, 0);
            t.top_offset = 0;
        }
    }

    fn shuffled(&mut self, n: usize) -> Vec<usize> {
        let mut v: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 7;
            self.seed ^= self.seed << 17;
            let j = (self.seed % (i as u64 + 1)) as usize;
            v.swap(i, j);
        }
        v
    }

    /// a command from a button / the list; returns what the host must do with life or the browser
    pub fn cmd(&mut self, ui: &mut Ui, c: &str, life: &Value) -> Vec<Want> {
        let mut want = vec![];
        let s = self.subj();
        if let Some(r) = c.strip_prefix("syl_row:").and_then(|v| v.parse::<usize>().ok()) {
            match self.rows.get(r).copied().flatten() {
                Some(k) => {
                    self.sel = k;
                    self.mode = Mode::Notes;
                }
                None => {
                    // a heading: its first topic
                    if let Some(k) = self.rows.iter().skip(r).flatten().next() {
                        self.sel = *k;
                        self.mode = Mode::Notes;
                    }
                }
            }
            self.refresh(ui, life);
            self.show(ui);
            return want;
        }
        if let Some(v) = c.strip_prefix("syl_conf:").and_then(|v| v.parse::<u8>().ok()) {
            let code = self.topic().code.clone();
            let now = rating(life, &s.key, &code);
            let v = if now == v { 0 } else { v.min(5) };
            want.push(Want::Rate(s.key.clone(), code.clone(), v));
            let mut l2 = life.clone();
            set_rating(&mut l2, &s.key, &code, v);
            self.refresh(ui, &l2);
            if v > 0 {
                set_text(ui, self.status, &format!("{code} rated {v} \u{b7} {}.", LEVELS[v as usize - 1].0));
            }
            return want;
        }
        if let Some(i) = c.strip_prefix("syl_more:").and_then(|v| v.parse::<usize>().ok()) {
            if let Some((_, tpl)) = s.more.get(i) {
                want.push(Want::Url(more_url(tpl, self.topic())));
            }
            return want;
        }
        let tp = self.topic();
        match c {
            "syl_cards" => {
                let order = self.shuffled(tp.cards.len());
                if !order.is_empty() {
                    self.mode = Mode::Cards { order, i: 0, shown: false, got: 0, missed: vec![] };
                }
            }
            "syl_redo" => {
                if let Mode::Cards { missed, .. } = &self.mode {
                    let order = missed.clone();
                    self.mode = Mode::Cards { order, i: 0, shown: false, got: 0, missed: vec![] };
                }
            }
            "syl_show" => {
                if let Mode::Cards { shown, .. } = &mut self.mode {
                    *shown = true;
                }
            }
            "syl_got" | "syl_miss" => {
                if let Mode::Cards { order, i, shown, got, missed } = &mut self.mode {
                    if *i < order.len() {
                        let k = order[*i];
                        if c == "syl_got" {
                            *got += 1;
                        } else {
                            missed.push(k);
                            let (q, a) = &tp.cards[k];
                            want.push(Want::Deck(format!("{} ({}): {q}", s.title.split_whitespace().next().unwrap_or(""), tp.code), a.clone()));
                        }
                        *i += 1;
                        *shown = false;
                    }
                }
            }
            "syl_notes" => self.mode = Mode::Notes,
            "syl_weak" => {
                if let Some(k) = weakest(life, s, Some(self.sel)) {
                    self.sel = k;
                    self.mode = Mode::Notes;
                    self.refresh(ui, life);
                }
            }
            _ => return want,
        }
        self.show(ui);
        want
    }

    /// a click on a chip: switch subject
    pub fn click(&mut self, ui: &mut Ui, id: usize, life: &Value) -> bool {
        let Some(&(_, k)) = self.chips.iter().find(|(l, _)| *l == id) else { return false };
        if k != self.key {
            self.key = k.into();
            self.load(ui, life);
        }
        true
    }

    /// keys: Space shows / Right = got it, Left = missed (in card mode)
    pub fn key(&mut self, ui: &mut Ui, vk: i32, life: &Value) -> Vec<Want> {
        let c = match (&self.mode, vk) {
            (Mode::Cards { shown: false, .. }, 0x20 | 0x0d) => "syl_show",
            (Mode::Cards { shown: true, .. }, 0x27 | 0x0d) => "syl_got",
            (Mode::Cards { shown: true, .. }, 0x25) => "syl_miss",
            (Mode::Notes, 0x28) => return self.step(ui, 1, life),
            (Mode::Notes, 0x26) => return self.step(ui, -1, life),
            _ => return vec![],
        };
        self.cmd(ui, c, life)
    }

    fn step(&mut self, ui: &mut Ui, d: i32, life: &Value) -> Vec<Want> {
        let n = self.subj().n_topics() as i32;
        self.sel = (self.sel as i32 + d).clamp(0, n - 1) as usize;
        self.refresh(ui, life);
        self.show(ui);
        vec![]
    }

    pub fn fit(&mut self, ui: &mut Ui, fonts: &dyn Fonts, w: i32, h: i32) {
        ui.layout_at(fonts, w, h);
        // new content at the same size: lay the text out again
        ui.text_mut(self.out).update(fonts);
        self.t.paint_bars(ui, fonts);
    }
}
