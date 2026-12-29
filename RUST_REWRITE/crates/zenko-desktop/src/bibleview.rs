//! (Rust, with the website look) the Bible window's new shape: three views over the same reading page and word study.
//! Read is one wide page, Study puts the original words beside it (under it in a narrow window) and Guide shows the
//! Bible's picture pages (guide.rs, data/guides/bible.txt and one page for each book from bible_books.txt). Every
//! chapter gets a painted heading with its place in the book, and the letters can be made bigger or smaller.
//! zenko.py's look (the goldens) never comes here: BibleWin.sh is None there.

use crate::bible::book;
use crate::biblewin::{BibleWin, PARCH, PINK, Want};
use crate::guide::{self, Drawn, Hit, Look, State};
use crate::hubwin::canvas_of;
use crate::theme::Theme;
use crate::toolwin::{entry_text, set_wrap, text_at};
use crate::ui::{Fill, Font, Fonts, Grid, Kind, Pack, Place, Side, Ui};
use serde_json::{Map, Value, json};
use zenko_art::palette::mixhex;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Read,
    Study,
    Guide,
}

/// a canvas that scrolls what's drawn on `page`, with a slim scrollbar beside it
#[derive(Clone, Copy, Debug)]
pub struct Scroller {
    pub outer: usize,
    pub cv: usize,
    pub sb: usize,
    pub inner: usize,
    pub page: usize,
}

pub struct Shrine {
    pub mode: Mode,
    /// the letters' size against the usual (1.0), and how much a big window adds to it
    pub size: f64,
    grow: f64,
    pub bar: usize,
    pub head: usize,
    head_hits: Vec<([f64; 4], i64)>,
    pub gp: usize,
    pub list_box: usize,
    pub find: usize,
    pub list: Scroller,
    list_hits: Vec<([f64; 4], String)>,
    /// the list of pages: shown beside the page in a wide window, over it (when asked for) in a narrow one
    pub list_on: bool,
    pub body: Scroller,
    pub page: String,
    pub st: State,
    pub drawn: Drawn,
    /// what became of the page's flashcards, on their button until another page opens
    pub note: String,
    /// the notes given to the word cards last, to draw them again in another size
    pub notes: Map<String, Value>,
    drag: Option<Bar>,
    /// what the bar of buttons and the two canvases were last made for
    made: String,
    made_page: String,
    made_list: String,
    /// bring the open page into view in the list
    see: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Bar {
    Read,
    Study,
    List,
    Page,
}

/// what a click or a button asks of the window's host
#[derive(Debug, PartialEq)]
pub enum Ask {
    Chapter(Want),
    /// add this guide page's questions to the review deck
    Cards(String),
    /// the view changed: remember it
    Save,
    Nothing,
}

const NARROW: i32 = 860;

fn scroller(ui: &mut Ui, parent: usize, bg: &str) -> Scroller {
    let outer = ui.frame(parent, bg);
    ui.ws[outer].gw_rows = vec![1];
    ui.ws[outer].gw_cols = vec![1];
    let cv = ui.canvas(outer, bg, 100, 100);
    let sb = ui.canvas(outer, bg, 11, 40);
    ui.grid(cv, Grid { row: 0, col: 0, sticky: "nsew", ..Default::default() });
    ui.grid(sb, Grid { row: 0, col: 1, sticky: "ns", ..Default::default() });
    let inner = ui.frame(cv, bg);
    ui.ws[inner].cwin = true;
    let page = ui.canvas(inner, bg, 100, 100);
    canvas_of(ui, page);
    ui.pack(page, Pack::default().fill(Fill::X));
    Scroller { outer, cv, sb, inner, page }
}

impl Scroller {
    fn span(&self, ui: &Ui) -> i32 {
        (ui.ws[self.inner].rh - ui.ws[self.cv].h).max(0)
    }

    fn to(&self, ui: &mut Ui, y: i32) {
        ui.ws[self.cv].yoff = y.clamp(0, self.span(ui));
    }

    fn view(&self, ui: &Ui) -> (f64, f64) {
        let (all, h, y) = (ui.ws[self.inner].rh.max(1) as f64, ui.ws[self.cv].h as f64, ui.ws[self.cv].yoff as f64);
        ((y / all).max(0.0), ((y + h) / all).min(1.0))
    }
}

/// the kind of word a morphology code names, as one of the guides' colour letters, and its name
pub fn word_kind(m: &str, greek: bool) -> (char, &'static str) {
    let t = crate::bible::morph_text(m, if greek { "Greek" } else { "Hebrew" });
    match t.split([',', ' ']).next().unwrap_or("") {
        "verb" => ('v', "verb"),
        "noun" => ('m', "noun"),
        "adjective" => ('f', "adjective"),
        "article" | "particle" => ('g', "small word"),
        "personal" | "pronoun" | "relative" | "demonstrative" | "interrogative" | "suffix" => ('s', "pronoun"),
        "preposition" | "conjunction" => ('a', "joining word"),
        "adverb" => ('n', "adverb"),
        _ => ('g', "small word"),
    }
}

/// a part of the book the chapter is in, from the book's own guide page: (colour letter, first, last, title)
fn parts_of(bi: usize) -> Vec<(char, i64, i64, String)> {
    let p = guide::page("bible", &format!("b_{}", book(bi).0));
    p.blocks.iter().filter(|b| b.kind == "chapters").flat_map(|b| &b.rows).filter_map(|r| {
        let c: Vec<&str> = r.split('|').map(str::trim).collect();
        let (a, e) = c.get(1)?.split_once('-').unwrap_or((c[1], c[1]));
        Some((c[0].chars().next()?, a.parse().ok()?, e.parse().ok()?, c.get(2)?.to_string()))
    }).collect()
}

impl Shrine {
    pub fn build(ui: &mut Ui, th: &Theme, ui_font: &str, bar: usize, left: usize, read: usize) -> Shrine {
        let head = ui.canvas(left, PARCH, 100, 100);
        canvas_of(ui, head);
        ui.pack_before(head, read, Pack::default().fill(Fill::X));
        let panes = ui.ws[left].parent.unwrap_or(0);
        let gp = ui.frame(panes, &th.card);
        let list_box = ui.frame(gp, &th.paper);
        let faces = crate::pagekit::Faces { ui: ui_font.into(), title: String::new() };
        let row = ui.frame(list_box, &th.paper);
        ui.pack(row, Pack::default().fill(Fill::X).padx(12, 12).pady(10, 4));
        let b = crate::pagekit::tt_btn(ui, row, "Search", "bible_find", Some(&th.field), None, 9, 8, 1, th, &faces);
        ui.pack(b, Pack::default().side(Side::Right).padx(6, 0));
        let find = crate::pagekit::tt_entry(ui, row, "", 12, th, &faces);
        ui.pack(find, Pack::default().side(Side::Left).fill(Fill::X).expand());
        let list = scroller(ui, list_box, &th.paper);
        ui.pack(list.outer, Pack::default().fill(Fill::Both).expand());
        let body = scroller(ui, gp, &th.card);
        Shrine { mode: Mode::Study, size: 1.0, grow: 1.0, bar, head, head_hits: vec![], gp, list_box, find, list, list_hits: vec![], list_on: false, body,
                 page: "start".into(), st: State::default(), drawn: Drawn::default(), note: String::new(), notes: Map::new(), drag: None,
                 made: String::new(), made_page: String::new(), made_list: String::new(), see: true }
    }

    pub fn value(&self) -> Value {
        json!({"mode": match self.mode { Mode::Read => "read", Mode::Study => "study", Mode::Guide => "guide" }, "size": self.size, "page": self.page})
    }
}

impl BibleWin {
    /// a font size of zenko.py's window, in this one: bigger, and as big as the reader asked for
    pub(crate) fn fs(&self, n: i32) -> i32 {
        self.sh.as_ref().map_or(n, |s| (n as f64 * 1.3 * s.size * s.grow).round() as i32)
    }

    /// the view saved last time (life bible_view)
    pub fn set_view(&mut self, ui: &mut Ui, v: &Value) {
        if let Some(s) = self.sh.as_mut() {
            s.mode = match v["mode"].as_str() { Some("read") => Mode::Read, Some("guide") => Mode::Guide, _ => Mode::Study };
            s.size = v["size"].as_f64().unwrap_or(1.0).clamp(0.7, 1.9);
            s.page = guide::page("bible", v["page"].as_str().unwrap_or("start")).id.clone();
        }
        self.resize_text(ui);
    }

    /// the letters again, after their size changed
    fn resize_text(&mut self, ui: &mut Ui) {
        if self.sh.is_none() {
            return;
        }
        let f = self.t.f.clone();
        let (read, vn, note, msg) = (self.fs(13), self.fs(8), self.fs(8), self.fs(12));
        {
            let t = ui.text_mut(self.read);
            t.font = Font::new(&f.serif, read, false);
            t.tag("vn").font = Some(Font::new(&f.ui, vn, true));
            t.tag("note").font = Some(Font::new(&f.ui, note, false));
            t.tag("msg").font = Some(Font { family: f.serif.clone(), size: msg, bold: false, italic: true });
            (t.spacing1, t.spacing3) = (4, 9);
            // (laid out again at the next fit)
            t.w = 0;
        }
        for (l, n) in [(self.st_title, 15), (self.st_sub, 10), (self.status, 8), (self.foot, 7)] {
            let n = self.fs(n);
            if let Kind::Label { font, .. } = &mut ui.ws[l].kind {
                font.size = n;
            }
        }
        if !self.words.is_empty() {
            // (the entry that was open goes: its word can be clicked again)
            let n = self.sh.as_ref().unwrap().notes.clone();
            self.show_cards(ui, &n);
        }
    }

    /// the row of buttons, for the view and width it's needed in
    fn rebar(&mut self, ui: &mut Ui, w: i32) {
        let name = book(self.bi).1;
        let Some(s) = self.sh.as_mut() else { return };
        let small = w < NARROW;
        let key = format!("{:?}{small}{}{}{}{}", s.mode, s.st.test, s.list_on, name, s.note);
        if key == s.made {
            return;
        }
        s.made = key;
        let (bar, mode, test, list_on, note) = (s.bar, s.mode, s.st.test, s.list_on, s.note.clone());
        for k in ui.ws[bar].kids.clone() {
            ui.destroy(k);
        }
        let t = self.t.clone();
        let add = |ui: &mut Ui, text: &str, cmd: &str, on: bool, side: Side, gap: i32| {
            let b = t.btn(ui, bar, text, cmd, false, 9);
            if on {
                crate::pagekit::btn_colors(ui, b, &t.th.gold, &t.th.ink);
            }
            let p = Pack::default().side(side).pady(6, 6);
            ui.pack(b, if side == Side::Left { p.padx(gap, 0) } else { p.padx(0, gap) });
        };
        for (lab, m, cmd) in [("Read", Mode::Read, "bible_mode:read"), ("Study", Mode::Study, "bible_mode:study"), ("Guide", Mode::Guide, "bible_mode:guide")] {
            add(ui, lab, cmd, mode == m, Side::Left, if m == Mode::Read { 14 } else { 4 });
        }
        if mode == Mode::Guide {
            add(ui, if small { "\u{203a}" } else { "Next page  \u{203a}" }, "bible_step:1", false, Side::Right, 14);
            add(ui, if small { "\u{2039}" } else { "\u{2039}  Back" }, "bible_step:-1", false, Side::Right, 6);
        } else {
            add(ui, if small { "\u{203a}" } else { "Next chapter  \u{203a}" }, "bible_next", false, Side::Right, 14);
            add(ui, if small { "\u{2039}" } else { "\u{2039}  Chapter before" }, "bible_prev", false, Side::Right, 6);
        }
        add(ui, "A+", "bible_size:1", false, Side::Right, 12);
        add(ui, "A\u{2212}", "bible_size:-1", false, Side::Right, 4);
        if mode == Mode::Guide {
            add(ui, match (small, list_on) { (true, false) => "Pages", (true, true) => "Close list", (false, false) => "Hide list", _ => "Show list" }, "bible_list", false, Side::Left, 16);
            add(ui, match (small, test) { (true, _) => "Test", (_, true) => "Test me: on", _ => "Test me: off" }, "bible_test", test, Side::Left, 6);
            if !small {
                add(ui, if note.is_empty() { "Add to flashcards" } else { &note }, "bible_cards", false, Side::Left, 6);
                add(ui, &format!("About {name}"), "bible_about", false, Side::Left, 6);
            }
        } else {
            add(ui, &if small { "About".to_string() } else { format!("About {name}") }, "bible_about", false, Side::Left, 16);
        }
    }

    /// the painted heading of a chapter: its first letter in gold, its name, and where it is in the book
    fn paint_head(&mut self, ui: &mut Ui, fonts: &dyn Fonts, w: i32, pad: i32, h: i32) {
        let (bi, ch) = (self.bi, self.ch);
        let b = book(bi);
        let f = self.t.f.clone();
        let gold = "#a9761d";
        let parts = parts_of(bi);
        let part = parts.iter().find(|p| (p.1..=p.2).contains(&ch)).cloned();
        let Some(s) = self.sh.as_mut() else { return };
        let z = (h as f64 / 118.0).max(0.5);
        let head = s.head;
        ui.ws[head].opt_h = h;
        let inks = |c: char| mixhex(match c {
            'm' => "#2f5fae", 'f' => "#b8407c", 'v' => "#2c7a4b", 's' => "#b1861f", 'a' => "#b9601c", 'e' => "#ad2f3f", 'n' => "#7a3fae",
            'o' => "#1f7f8d", _ => "#6d6455",
        }, PARCH, 0.12);
        let col = part.as_ref().map_or(gold.to_string(), |p| inks(p.0));
        let c = canvas_of(ui, head);
        *c = Default::default();
        s.head_hits.clear();
        let (x0, x1) = (pad as f64, (w - pad) as f64);
        // the first letter, in a square of leaves
        let (sq, y0) = (64.0 * z, 18.0 * z);
        c.rect(x0, y0, x0 + sq, y0 + sq).fill(&mixhex(&col, PARCH, 0.82)).outline(&col).width(1.5);
        c.rect(x0 + 4.0 * z, y0 + 4.0 * z, x0 + sq - 4.0 * z, y0 + sq - 4.0 * z).fill("").outline(&mixhex(gold, PARCH, 0.35));
        for (cx, cy, dx, dy) in [(x0, y0, 1.0, 1.0), (x0 + sq, y0, -1.0, 1.0), (x0, y0 + sq, 1.0, -1.0), (x0 + sq, y0 + sq, -1.0, -1.0)] {
            for (i, r) in [(1.0, 5.0), (2.0, 3.5), (3.0, 2.2)] {
                for (px, py) in [(cx + dx * (4.0 + i * 7.0) * z, cy + dy * 8.0 * z), (cx + dx * 8.0 * z, cy + dy * (4.0 + i * 7.0) * z)] {
                    c.oval(px - r * z * 0.8, py - r * z * 0.8, px + r * z * 0.8, py + r * z * 0.8).fill(&mixhex(gold, PARCH, 0.45)).outline("");
                }
            }
        }
        let name = if bi == 18 { "Psalm" } else { b.1 };
        let letter = name.chars().find(|c| c.is_alphabetic()).unwrap_or('B').to_string();
        // (sizes in points; the canvas is in pixels)
        let fit = |want: f64, room: f64, text: &str, family: &str, bold: bool| {
            let mut n = want.round() as i32;
            while n > 8 && fonts.width(&Font::new(family, n, bold), text) as f64 > room {
                n -= 1;
            }
            Font::new(family, n, bold)
        };
        c.text(x0 + sq / 2.0, y0 + sq / 2.0, &letter).fill(&mixhex(&col, PINK, 0.25)).font(Font::new(&f.serif, (30.0 * z) as i32, true));
        let tx = x0 + sq + 18.0 * z;
        let title = format!("{name} {ch}");
        let tf = fit(26.0 * z, x1 - tx, &title, &f.serif, false);
        c.text(tx, y0 - 3.0 * z, &title).anchor("nw").fill(PINK).font(tf);
        let sub = match &part {
            Some(p) => format!("{}  \u{b7}  {}", b.4, p.3),
            None => b.4.to_string(),
        };
        let sf = fit(11.0 * z, x1 - tx, &sub, &f.serif, false);
        c.text(tx, y0 + 44.0 * z, &sub).anchor("nw").fill(&col).font(Font { italic: true, ..sf });
        // every chapter of the book as a small mark: a click opens it
        let n = b.2.max(1) as f64;
        let (by, bh) = (y0 + sq + 14.0 * z, 9.0 * z);
        let step = (x1 - x0) / n;
        for i in 0..b.2 {
            let k = parts.iter().find(|p| (p.1..=p.2).contains(&(i + 1))).map_or('k', |p| p.0);
            let ink = inks(k);
            let on = i + 1 == ch;
            let (a, e) = (x0 + i as f64 * step, x0 + (i + 1) as f64 * step - if step > 5.0 { 2.0 } else { 0.0 });
            c.rect(a, by - if on { 3.0 * z } else { 0.0 }, e.max(a + 1.0), by + bh + if on { 3.0 * z } else { 0.0 })
                .fill(&if on { ink } else { mixhex(&ink, PARCH, 0.62) }).outline("");
            s.head_hits.push(([a, by - 5.0 * z, a + step, by + bh + 5.0 * z], i + 1));
        }
    }

    fn paint_list(&mut self, ui: &mut Ui, fonts: &dyn Fonts, z: f64) {
        let (th, f) = (self.t.th.clone(), self.t.f.clone());
        let here = format!("b_{}", book(self.bi).0);
        let Some(s) = self.sh.as_mut() else { return };
        let w = ui.ws[s.list.cv].w.max(120);
        let key = format!("{w} {z} {} {here} {}", s.page, s.st.query);
        if key == s.made_list {
            return;
        }
        s.made_list = key;
        s.list_hits.clear();
        let gold = "#e9c274";
        let (gf, pf) = (Font::new(&f.ui, (8.0 * z).round() as i32, true), Font::new(&f.ui, (10.0 * z).round() as i32, false));
        let jf = Font::new(&f.jp, (10.0 * z).round() as i32, false);
        let (gh, ph) = (fonts.linespace(&gf) as f64 + 16.0 * z, fonts.linespace(&pf) as f64 + 7.0 * z);
        let c = canvas_of(ui, s.list.page);
        *c = Default::default();
        let (mut y, mut group, mut at) = (4.0, "", 0.0);
        for p in guide::of("bible") {
            if p.group != group {
                group = &p.group;
                c.text(14.0, y + gh - 5.0 * z, &group.to_uppercase()).anchor("sw").fill(gold).font(gf.clone());
                y += gh;
            }
            if p.id == s.page && s.st.query.is_empty() {
                c.rect(6.0, y, w as f64 - 6.0, y + ph).fill(&th.start).outline("");
                at = y;
            }
            c.text(14.0, y + ph / 2.0, &p.kanji).anchor("w").fill(&mixhex(gold, &th.paper, 0.35)).font(jf.clone());
            c.text(14.0 + 22.0 * z, y + ph / 2.0, &p.title).anchor("w").fill(if p.id == here { gold } else { &th.ink }).font(pf.clone());
            s.list_hits.push(([0.0, y, w as f64, y + ph], p.id.clone()));
            y += ph;
        }
        ui.ws[s.list.page].opt_h = y as i32 + 16;
        if std::mem::take(&mut s.see) {
            let h = ui.ws[s.list.cv].h;
            let top = ui.ws[s.list.cv].yoff;
            if (at as i32) < top + 20 || at as i32 + 40 > top + h {
                ui.ws[s.list.cv].yoff = (at as i32 - h / 3).max(0);
            }
        }
    }

    fn paint_page(&mut self, ui: &mut Ui, fonts: &dyn Fonts, zk_f: f64) {
        let (th, f) = (self.t.th.clone(), self.t.f.clone());
        let Some(s) = self.sh.as_mut() else { return };
        let w = (ui.ws[s.body.cv].w).max(240);
        let mut shown: Vec<&u32> = s.st.shown.iter().collect();
        shown.sort();
        let key = format!("{w} {zk_f} {} {} {} {} {shown:?}", s.size, s.page, s.st.query, s.st.test);
        if key == s.made_page {
            return;
        }
        s.made_page = key;
        s.st.size = 1.2 * s.size;
        let look = Look { th: &th, ui: &f.ui, serif: &f.serif, jp: &f.jp, zk_f };
        // the page keeps a margin on both sides
        let m = if w > 700 { 26 } else { 12 };
        let c = canvas_of(ui, s.body.page);
        s.drawn = guide::draw(c, fonts, &look, &th.card, "bible", &s.page, &s.st, w - 2 * m);
        for it in &mut c.items {
            for (i, v) in it.coords.iter_mut().enumerate() {
                *v += if i % 2 == 0 { m as f64 } else { 14.0 };
            }
        }
        for h in &mut s.drawn.hits {
            h.0 = [h.0[0] + m as f64, h.0[1] + 14.0, h.0[2] + m as f64, h.0[3] + 14.0];
        }
        ui.ws[s.body.page].opt_h = s.drawn.h + 28;
    }

    /// lay the new window out at w x h
    pub(crate) fn fit_shrine(&mut self, ui: &mut Ui, fonts: &dyn Fonts, w: i32, h: i32) {
        self.rebar(ui, w);
        let zk_f = crate::hubwin::zk_factor(w, h, 1.0, false).min(1.35);
        // (in steps, so that dragging the window's edge doesn't lay the words out again all the time)
        let grow = if zk_f > 1.28 { 1.3 } else if zk_f > 1.12 { 1.15 } else { 1.0 };
        if self.sh.as_ref().is_some_and(|s| s.grow != grow) {
            self.sh.as_mut().unwrap().grow = grow;
            self.resize_text(ui);
        }
        // a narrow window's header keeps room for the boxes
        let title = ui.ws[ui.ws[self.book_btn].parent.unwrap_or(0)].parent.and_then(|h| ui.ws[h].kids.get(1).copied()).and_then(|c| ui.ws[c].kids.first().copied());
        if let Some(l) = title {
            crate::toolwin::set_text(ui, l, if w < 660 { "" } else { "The Holy Bible" });
        }
        let small = w < NARROW;
        let Some(s) = self.sh.as_ref() else { return };
        let (mode, size, gp, body, list_box, on) = (s.mode, s.size, s.gp, s.body, s.list_box, s.list_on);
        let full = || Some(Place { x: 0, y: 0, relw: Some(1.0), relh: Some(1.0), ..Default::default() });
        // which panes there are, and where
        let sash = (w as f64 * 0.52) as i32;
        let (mut lw, mut rw) = (w, w);
        let (l, r, g) = match mode {
            Mode::Read => (full(), None, None),
            Mode::Guide => (None, None, full()),
            // one above the other
            Mode::Study if small => (Some(Place { x: 0, relw: Some(1.0), relh: Some(0.5), ..Default::default() }),
                                     Some(Place { x: 0, rely: 0.5, y: 3, relw: Some(1.0), relh: Some(0.5), h: Some(-3), ..Default::default() }), None),
            Mode::Study => {
                (lw, rw) = (sash, w - sash - 5);
                (Some(Place { x: 0, w: Some(sash), relh: Some(1.0), ..Default::default() }),
                 Some(Place { x: sash + 5, w: Some(w - sash - 5), relh: Some(1.0), ..Default::default() }), None)
            }
        };
        (ui.ws[self.left].place, ui.ws[self.right].place, ui.ws[gp].place) = (l, r, g);
        if mode == Mode::Guide {
            let z = zk_f * size;
            // (on == small: the reader changed what the width would choose)
            let side = !small && !on;
            let wide = ((250.0 * z) as i32).clamp(200, w * 2 / 5);
            let over = small && on;
            ui.ws[list_box].place = if over { full() } else if side { Some(Place { x: 0, w: Some(wide), relh: Some(1.0), ..Default::default() }) } else { None };
            ui.ws[body.outer].place = if over { None } else {
                let x = if side { wide } else { 0 };
                Some(Place { x, w: Some(w - x), relh: Some(1.0), ..Default::default() })
            };
            ui.layout_at(fonts, w, h);
            if side || over {
                self.paint_list(ui, fonts, z);
            }
            if !over {
                self.paint_page(ui, fonts, zk_f);
            }
            ui.layout_at(fonts, w, h);
            let list = self.sh.as_ref().unwrap().list;
            for sc in [list, body] {
                let y = ui.ws[sc.cv].yoff;
                sc.to(ui, y);
            }
            ui.layout_at(fonts, w, h);
            for sc in [list, body] {
                let (lo, hi) = sc.view(ui);
                crate::chatpage::scrollbar_draw(ui, sc.sb, lo, hi, false, &self.t.th);
            }
            return;
        }
        // the reading page: never wider than the eye likes
        let col = (880.0 * size * grow) as i32;
        let pad = (if small { 18 } else { 34 }).max((lw - col) / 2);
        let tx = ui.text_mut(self.read);
        if tx.padx != pad {
            (tx.padx, tx.w) = (pad, 0);
        }
        // (the scrollbar stands in the margin, not over the words)
        if let Some(p) = self.t.bars.iter().find(|b| b.0 == self.read).and_then(|b| ui.ws[b.1].place.as_mut()) {
            p.x = pad - 4;
        }
        if let Some(p) = ui.ws[self.foot].pack.as_mut() {
            p.padx = (pad, pad);
        }
        let short = mode == Mode::Study && small;
        let hh = if short || h < 560 { 84 } else { (118.0 * zk_f.max(1.0)) as i32 };
        self.paint_head(ui, fonts, lw, pad, hh);
        set_wrap(ui, self.foot, 200.max(lw - 2 * pad));
        set_wrap(ui, self.st_sub, 200.max(rw - 48));
        set_wrap(ui, self.status, 200.max(rw - 48));
        ui.layout_at(fonts, w, h);
        if self.flow_due || !self.cards.is_empty() {
            // the whole verse in its own letters goes over as many lines as it needs
            if let Some(&l) = ui.ws[self.inner].kids.first() {
                let v = 200.max(ui.ws[self.st_cv].w - 30);
                set_wrap(ui, l, v);
            }
            self.flow_now(ui);
            ui.layout_at(fonts, w, h);
        }
        let top = (ui.ws[self.inner].rh - ui.ws[self.st_cv].h).max(0);
        if ui.ws[self.st_cv].yoff > top {
            ui.ws[self.st_cv].yoff = top;
            ui.layout_at(fonts, w, h);
        }
        self.t.paint_bars(ui, fonts);
        let (lo, hi) = self.yview(ui);
        crate::chatpage::scrollbar_draw(ui, self.sb, lo, hi, false, &self.t.th);
    }

    /// open a page of the guide, from its top
    pub fn open_page(&mut self, ui: &mut Ui, id: &str) {
        let Some(s) = self.sh.as_mut() else { return };
        s.page = guide::page("bible", id).id.clone();
        s.mode = Mode::Guide;
        s.st.shown.clear();
        s.st.query.clear();
        s.note.clear();
        s.see = true;
        ui.ws[s.body.cv].yoff = 0;
        if s.list_on && ui.ws[0].w < NARROW {
            s.list_on = false;
        }
    }

    /// a verse or chapter asked for by the guide: the reading page opens there
    fn open_ref(&mut self, ui: &mut Ui, r: &str) -> Ask {
        let Some((bi, ch, vs)) = crate::routes17::bible_parse_ref(r) else { return Ask::Nothing };
        if let Some(s) = self.sh.as_mut() {
            s.mode = if vs.is_some() { Mode::Study } else { Mode::Read };
        }
        Ask::Chapter(self.go(ui, bi, ch, vs.unwrap_or(1)))
    }

    /// a button of the new bar; None when it isn't one
    pub fn view_cmd(&mut self, ui: &mut Ui, c: &str, arg: &str) -> Option<Ask> {
        let bi = self.bi;
        let s = self.sh.as_mut()?;
        match c {
            "bible_mode" => s.mode = match arg { "read" => Mode::Read, "guide" => Mode::Guide, _ => Mode::Study },
            "bible_size" => {
                s.size = (s.size + 0.12 * arg.parse::<f64>().unwrap_or(0.0)).clamp(0.7, 1.9);
                self.resize_text(ui);
            }
            "bible_about" => self.open_page(ui, &format!("b_{}", book(bi).0)),
            "bible_step" => {
                let id = guide::step("bible", &s.page, arg.parse().unwrap_or(1));
                self.open_page(ui, id);
            }
            "bible_test" => {
                s.st.test = !s.st.test;
                s.st.shown.clear();
            }
            "bible_list" => s.list_on = !s.list_on,
            "bible_find" => {
                s.st.query = entry_text(ui, s.find).trim().to_string();
                ui.ws[s.body.cv].yoff = 0;
                if ui.ws[0].w < NARROW {
                    s.list_on = false;
                }
            }
            "bible_cards" => return Some(Ask::Cards(s.page.clone())),
            _ => return None,
        }
        Some(Ask::Save)
    }

    /// what's under a point: a covered answer, a link, a chapter mark
    fn spot(&self, ui: &Ui, x: i32, y: i32) -> Option<Spot> {
        let s = self.sh.as_ref()?;
        let id = ui.hit(x, y)?;
        let (ax, ay) = ui.abs(id);
        let (px, py) = ((x - ax) as f64, (y - ay) as f64);
        let inside = |r: &[f64; 4]| px >= r[0] && px < r[2] && py >= r[1] && py < r[3];
        if id == s.body.page {
            return s.drawn.at(px, py).cloned().map(Spot::Page);
        }
        if id == s.list.page {
            return s.list_hits.iter().find(|h| inside(&h.0)).map(|h| Spot::List(h.1.clone()));
        }
        if id == s.head {
            return s.head_hits.iter().find(|h| inside(&h.0)).map(|h| Spot::Chapter(h.1));
        }
        None
    }

    /// the pointer is over something a click answers
    pub fn over_link(&self, ui: &Ui, x: i32, y: i32) -> bool {
        self.spot(ui, x, y).is_some()
    }

    pub fn view_click(&mut self, ui: &mut Ui, x: i32, y: i32) -> Option<Ask> {
        let what = self.spot(ui, x, y)?;
        let bi = self.bi;
        Some(match what {
            Spot::Chapter(n) => Ask::Chapter(self.go(ui, bi, n, 1)),
            Spot::List(id) => {
                self.open_page(ui, &id);
                Ask::Save
            }
            Spot::Page(Hit::Reveal(n)) => {
                self.sh.as_mut()?.st.shown.insert(n);
                Ask::Nothing
            }
            Spot::Page(Hit::Go(id)) => match id.strip_prefix("ref:") {
                Some(r) => self.open_ref(ui, r),
                None => {
                    self.open_page(ui, &id);
                    Ask::Save
                }
            },
            Spot::Page(_) => Ask::Nothing,
        })
    }

    /// the wheel over the guide's list or page; false when the point isn't on them
    pub fn view_wheel(&mut self, ui: &mut Ui, x: i32, y: i32, delta: i32) -> bool {
        let Some(s) = self.sh.as_ref().filter(|s| s.mode == Mode::Guide) else { return false };
        let mut id = ui.hit(x, y);
        let mut over = s.body;
        while let Some(i) = id {
            if i == s.list_box {
                over = s.list;
            }
            id = ui.ws[i].parent;
        }
        let y = ui.ws[over.cv].yoff - delta * 90 / 120;
        over.to(ui, y);
        true
    }

    /// PageUp, PageDown, Home, End
    pub fn view_key(&mut self, ui: &mut Ui, fonts: &dyn Fonts, vk: i32) -> bool {
        let Some(s) = self.sh.as_ref() else { return false };
        if !matches!(vk, 0x21..=0x24) || (matches!(vk, 0x23 | 0x24) && ui.focus.is_some_and(|f| matches!(ui.ws[f].kind, Kind::Entry { .. }))) {
            return false;
        }
        if s.mode == Mode::Guide {
            let (b, h, y) = (s.body, ui.ws[s.body.cv].h, ui.ws[s.body.cv].yoff);
            b.to(ui, match vk { 0x21 => y - h * 9 / 10, 0x22 => y + h * 9 / 10, 0x24 => 0, _ => i32::MAX });
        } else {
            let t = ui.text_mut(self.read);
            match vk {
                0x21 => t.scroll_pages(fonts, -1),
                0x22 => t.scroll_pages(fonts, 1),
                0x24 => t.moveto(fonts, 0.0),
                _ => t.moveto(fonts, 1.0),
            }
        }
        true
    }

    /// the mouse went down on a scrollbar: it follows until view_release()
    pub fn view_press(&mut self, ui: &mut Ui, fonts: &dyn Fonts, x: i32, y: i32) -> bool {
        let Some(s) = self.sh.as_mut() else { return false };
        let id = ui.hit(x, y);
        s.drag = if id == Some(s.list.sb) {
            Some(Bar::List)
        } else if id == Some(s.body.sb) {
            Some(Bar::Page)
        } else if id == Some(self.sb) {
            Some(Bar::Study)
        } else if s.mode != Mode::Guide && matches!(text_at(ui, x, y), Some((_, true))) {
            Some(Bar::Read)
        } else {
            None
        };
        self.view_drag(ui, fonts, y)
    }

    pub fn view_drag(&mut self, ui: &mut Ui, fonts: &dyn Fonts, y: i32) -> bool {
        let Some(s) = self.sh.as_ref() else { return false };
        let (cv, inner) = match s.drag {
            None => return false,
            Some(Bar::Read) => {
                crate::toolwin::bar_to(ui, fonts, self.read, y);
                return true;
            }
            Some(Bar::Study) => (self.st_cv, self.inner),
            Some(Bar::List) => (s.list.cv, s.list.inner),
            Some(Bar::Page) => (s.body.cv, s.body.inner),
        };
        let (_, top) = ui.abs(cv);
        let (all, h) = (ui.ws[inner].rh.max(1), ui.ws[cv].h.max(1));
        let at = (y - top) as f64 / h as f64 * all as f64 - h as f64 / 2.0;
        ui.ws[cv].yoff = (at as i32).clamp(0, (all - h).max(0));
        true
    }

    /// true when a scrollbar was being dragged (the click that ends it does nothing else)
    pub fn view_release(&mut self) -> bool {
        self.sh.as_mut().is_some_and(|s| s.drag.take().is_some())
    }
}

enum Spot {
    Page(Hit),
    List(String),
    Chapter(i64),
}
