//! The Day Scroll (Dec 2026, beside the Japanese clock on the Upcoming page): the clock's day as a clean vertical
//! timeline in the website's style. Hour lines, the free hours marked on the clock as a gold thread, the timetable's
//! blocks as cards, and a crimson line for now. Blocks you planned for that day alone can be dragged to another time
//! or stretched from their lower edge (15-minute steps); repeating items (classes, daily routines) and blocks you
//! lock with a double click stay put. Dragging across an empty stretch makes a new study block there.
//! The clock keeps all its own work (marking free half hours, AM/PM, copy, clear): the scroll only reads it.

use crate::pagekit::Faces;
use crate::theme::Theme;
use crate::tkcanvas::Canvas;
use crate::ui::{Font, Kind, Ui};
use serde_json::Value;
use zenko_art::palette::mixhex;

/// minutes in a snap step
pub const SNAP: f64 = 15.0;
const GUTTER: f64 = 54.0;
const TOP: f64 = 14.0;
const BOTTOM: f64 = 14.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// index into the timetable
    pub idx: usize,
    /// start and end, minutes from midnight
    pub s: f64,
    pub e: f64,
    pub task: String,
    /// can't be moved: it repeats (a class, a daily item) or you locked it
    pub locked: bool,
    /// you locked it (a double click), as opposed to repeating
    pub pinned: bool,
    /// a study block the planner made
    pub plan: bool,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    /// a block being moved: which, where the pointer grabbed it (minutes below its start)
    Move { b: usize, grab: f64 },
    /// a block's lower edge being pulled
    Stretch { b: usize },
    /// a new block being drawn from `from` to `to` (minutes)
    New { from: f64, to: f64 },
}

/// what a finished gesture asks the timetable for
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// item `idx` now starts at "HH:MM" and lasts `mins`
    Set { idx: usize, start: String, mins: i64 },
    /// a new one-off block on `date`
    New { date: String, start: String, mins: i64 },
    /// lock / unlock item `idx`
    Lock { idx: usize, on: bool },
}

#[derive(Clone, Debug, Default)]
pub struct DayScroll {
    /// the canvas
    pub cv: usize,
    pub w: i32,
    pub h: i32,
    /// the hours shown (h0 to h1)
    pub h0: f64,
    pub h1: f64,
    pub blocks: Vec<Block>,
    pub drag: Option<Drag>,
    /// the day shown (days since 1970) and whether it is today
    pub day: i64,
    pub today: bool,
    /// the clock's free half hours for that day
    pub free: Vec<f64>,
    /// minutes since midnight now (local)
    pub now_m: f64,
    pub hover: Option<usize>,
    /// the interface font (for redraws from the clock's tick)
    pub font: String,
}

pub fn hm(m: f64) -> String {
    let m = m.round().clamp(0.0, 24.0 * 60.0 - 1.0) as i64;
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn snap(m: f64) -> f64 {
    (m / SNAP).round() * SNAP
}

fn truthy(v: &Value) -> bool {
    crate::plan::truthy(v)
}

impl DayScroll {
    pub fn new(cv: usize, w: i32, h: i32) -> DayScroll {
        DayScroll { cv, w, h, h0: 7.0, h1: 23.0, ..Default::default() }
    }

    /// the day's blocks from the timetable, and the hours to show (7 to 23, widened to fit what's there)
    pub fn load(&mut self, tt: &[Value], day: i64, today: i64, now_l: f64, free: &[f64]) {
        let ds = crate::plan::iso(day);
        self.day = day;
        self.today = day == today;
        self.free = free.to_vec();
        self.now_m = now_l.rem_euclid(86400.0) / 60.0;
        self.blocks.clear();
        for i in crate::tt::tt_today(tt, &ds) {
            let it = &tt[i];
            let Some((h, m)) = it["start"].as_str().and_then(|s| s.split_once(':')) else { continue };
            let s = h.trim().parse::<f64>().unwrap_or(0.0) * 60.0 + m.trim().parse::<f64>().unwrap_or(0.0);
            let mins = it["mins"].as_f64().or_else(|| it["mins"].as_str().and_then(|v| v.parse().ok())).unwrap_or(30.0).max(5.0);
            let repeats = truthy(&it["daily"]) || truthy(&it["repeat"]) || it["date"].as_str() != Some(ds.as_str());
            let pinned = truthy(&it["lock"]);
            self.blocks.push(Block {
                idx: i, s, e: (s + mins).min(24.0 * 60.0), task: it["task"].as_str().unwrap_or("").to_string(),
                locked: repeats || pinned, pinned, plan: truthy(&it["plan"]), done: crate::tt::tt_done(it, &ds),
            });
        }
        let mut lo: f64 = 7.0;
        let mut hi: f64 = 23.0;
        for b in &self.blocks {
            lo = lo.min((b.s / 60.0).floor());
            hi = hi.max((b.e / 60.0).ceil());
        }
        for f in free {
            lo = lo.min(f.floor());
            hi = hi.max((f + 0.5).ceil());
        }
        if self.today {
            lo = lo.min((self.now_m / 60.0).floor());
            hi = hi.max((self.now_m / 60.0).ceil());
        }
        (self.h0, self.h1) = (lo.max(0.0), hi.min(24.0).max(lo + 4.0));
    }

    fn pph(&self) -> f64 {
        ((self.h as f64 - TOP - BOTTOM) / (self.h1 - self.h0).max(1.0)).max(8.0)
    }

    /// minutes -> canvas y
    pub fn y_of(&self, m: f64) -> f64 {
        TOP + (m / 60.0 - self.h0) * self.pph()
    }

    /// canvas y -> minutes (clamped to the hours shown)
    pub fn min_of(&self, y: f64) -> f64 {
        ((y - TOP) / self.pph() + self.h0).clamp(self.h0, self.h1) * 60.0
    }

    /// where a block is drawn while a drag moves it
    fn span(&self, i: usize) -> (f64, f64) {
        let b = &self.blocks[i];
        match &self.drag {
            Some(Drag::Move { b: k, .. }) | Some(Drag::Stretch { b: k }) if *k == i => (b.s, b.e),
            _ => (b.s, b.e),
        }
    }

    /// the block under (x, y), and whether it's on its lower edge (the stretch handle)
    pub fn hit(&self, x: f64, y: f64) -> Option<(usize, bool)> {
        if x < GUTTER + 8.0 || x > self.w as f64 - 6.0 {
            return None;
        }
        for i in (0..self.blocks.len()).rev() {
            let (s, e) = self.span(i);
            let (y0, y1) = (self.y_of(s), self.y_of(e));
            if y >= y0 && y <= y1.max(y0 + 14.0) {
                return Some((i, y >= y1 - 6.0 && !self.blocks[i].locked));
            }
        }
        None
    }

    pub fn press(&mut self, x: f64, y: f64) -> bool {
        if x < 0.0 || y < 0.0 || x >= self.w as f64 || y >= self.h as f64 {
            return false;
        }
        match self.hit(x, y) {
            Some((i, true)) => self.drag = Some(Drag::Stretch { b: i }),
            Some((i, false)) if !self.blocks[i].locked => {
                let grab = self.min_of(y) - self.blocks[i].s;
                self.drag = Some(Drag::Move { b: i, grab });
            }
            Some(_) => {}
            None if x >= GUTTER + 8.0 => {
                let m = snap(self.min_of(y));
                self.drag = Some(Drag::New { from: m, to: m });
            }
            None => {}
        }
        true
    }

    /// the pointer moved while pressed: the block follows in 15-minute steps (true when something changed)
    pub fn motion(&mut self, y: f64) -> bool {
        let m = self.min_of(y);
        let (lo, hi) = (self.h0 * 60.0, self.h1 * 60.0);
        match self.drag.clone() {
            Some(Drag::Move { b, grab }) => {
                let len = self.blocks[b].e - self.blocks[b].s;
                let s = snap(m - grab).clamp(lo, (hi - len).max(lo));
                if s != self.blocks[b].s {
                    self.blocks[b].s = s;
                    self.blocks[b].e = s + len;
                    return true;
                }
            }
            Some(Drag::Stretch { b }) => {
                let e = snap(m).clamp(self.blocks[b].s + SNAP, hi);
                if e != self.blocks[b].e {
                    self.blocks[b].e = e;
                    return true;
                }
            }
            Some(Drag::New { from, to }) => {
                let t = snap(m).clamp(lo, hi);
                if t != to {
                    self.drag = Some(Drag::New { from, to: t });
                    return true;
                }
            }
            None => {}
        }
        false
    }

    /// the gesture ends: what to write into the timetable
    pub fn release(&mut self) -> Option<Edit> {
        let d = self.drag.take()?;
        match d {
            Drag::Move { b, .. } | Drag::Stretch { b } => {
                let bl = &self.blocks[b];
                Some(Edit::Set { idx: bl.idx, start: hm(bl.s), mins: (bl.e - bl.s).round() as i64 })
            }
            Drag::New { from, to } => {
                let (a, z) = (from.min(to), from.max(to));
                // a click (no drag) makes a 30-minute block
                let z = if z - a < SNAP { a + 30.0 } else { z };
                Some(Edit::New { date: crate::plan::iso(self.day), start: hm(a), mins: (z - a).round() as i64 })
            }
        }
    }

    /// a double click on a block: lock it in place, or free it again (repeating items stay locked)
    pub fn double(&mut self, x: f64, y: f64) -> Option<Edit> {
        let (i, _) = self.hit(x, y)?;
        let b = &self.blocks[i];
        if b.locked && !b.pinned {
            return None;
        }
        Some(Edit::Lock { idx: b.idx, on: !b.pinned })
    }

    /// the text under the clock for the block under the pointer
    pub fn info(&self, i: usize) -> String {
        let b = &self.blocks[i];
        let why = if b.pinned { " \u{b7} locked (double-click to free)" } else if b.locked { " \u{b7} repeats, stays put" }
                  else { " \u{b7} drag to move, pull the edge to stretch" };
        format!("{}  {}\u{2013}{}{}", b.task, hm(b.s), hm(b.e), why)
    }

    /// the whole scroll drawn onto its canvas
    pub fn draw(&self, ui: &mut Ui, th: &Theme, f: &Faces) {
        let Kind::Canvas { .. } = ui.ws[self.cv].kind else { return };
        let (w, h) = (self.w as f64, self.h as f64);
        let bg = th.card.clone();
        let mut cv = Canvas::default();
        let fs = |n: i32, b: bool| Font::new(&f.ui, n, b);
        // the paper: a slightly lighter sheet with a gold hairline, like a hanging scroll's mount
        let sheet = mixhex(&bg, &th.ink, 0.025);
        cv.poly(crate::hubside::round_pts_flat(GUTTER - 2.0, 2.0, w - 2.0, h - 2.0, 10, 2, "round"))
            .fill(&sheet).outline(&mixhex(&bg, &th.gold, 0.22)).join("miter");
        // the hours
        let hair = mixhex(&sheet, &th.ink, 0.07);
        let half = mixhex(&sheet, &th.ink, 0.035);
        let mut hh = self.h0 as i64;
        while hh as f64 <= self.h1 {
            let y = self.y_of(hh as f64 * 60.0).round();
            cv.line(vec![GUTTER + 6.0, y, w - 8.0, y]).fill(&hair);
            cv.text(GUTTER - 10.0, y, &format!("{hh:02}:00")).anchor("e").fill(&th.grey).font(fs(8, false));
            if (hh as f64) < self.h1 {
                let y2 = self.y_of(hh as f64 * 60.0 + 30.0).round();
                cv.line(vec![GUTTER + 26.0, y2, w - 8.0, y2]).fill(&half);
            }
            hh += 1;
        }
        // the clock's free hours: a gold thread down the left edge of the sheet
        for fr in &self.free {
            let (y0, y1) = (self.y_of(fr * 60.0), self.y_of(fr * 60.0 + 30.0));
            if y1 <= TOP || y0 >= h - BOTTOM {
                continue;
            }
            cv.rect(GUTTER + 8.0, y0 + 1.0, GUTTER + 12.0, y1 - 1.0).fill(&mixhex(&sheet, &th.gold, 0.7)).outline("");
            cv.rect(GUTTER + 12.0, y0 + 1.0, w - 8.0, y1 - 1.0).fill(&mixhex(&sheet, &th.gold, 0.08)).outline("");
        }
        // the blocks
        for (i, b) in self.blocks.iter().enumerate() {
            let (s, e) = self.span(i);
            let (y0, y1) = (self.y_of(s) + 1.0, (self.y_of(e) - 1.0).max(self.y_of(s) + 13.0));
            let (x0, x1) = (GUTTER + 18.0, w - 12.0);
            let dragging = matches!(&self.drag, Some(Drag::Move { b: k, .. }) | Some(Drag::Stretch { b: k }) if *k == i);
            let hover = self.hover == Some(i);
            let (fill, edge, bar) = if b.locked {
                (mixhex(&sheet, &th.ink, 0.07), mixhex(&sheet, &th.ink, if hover { 0.28 } else { 0.16 }), mixhex(&sheet, &th.ink, 0.35))
            } else if b.plan {
                (mixhex(&sheet, &th.gold, 0.16), mixhex(&sheet, &th.gold, if hover || dragging { 0.85 } else { 0.45 }), th.gold.clone())
            } else {
                (mixhex(&sheet, &th.acc, 0.12), mixhex(&sheet, &th.acc, if hover || dragging { 0.8 } else { 0.4 }), th.acc.clone())
            };
            let fill = if b.done { mixhex(&fill, &sheet, 0.5) } else { fill };
            if dragging {
                // a soft shadow under the lifted block
                cv.poly(crate::hubside::round_pts_flat(x0 + 3.0, y0 + 4.0, x1 + 3.0, y1 + 4.0, 7, 2, "round"))
                    .fill(&mixhex(&sheet, "#000000", 0.35)).outline("");
            }
            cv.poly(crate::hubside::round_pts_flat(x0, y0, x1, y1, 7, 2, "round")).fill(&fill).outline(&edge).join("miter");
            cv.rect(x0 + 1.0, y0 + 4.0, x0 + 4.0, (y1 - 3.0).max(y0 + 5.0)).fill(&bar).outline("");
            let tall = y1 - y0 >= 30.0;
            let ink = if b.done { th.grey.clone() } else { th.ink.clone() };
            let mut title = b.task.clone();
            if title.chars().count() > 34 {
                title = title.chars().take(33).collect::<String>() + "\u{2026}";
            }
            if b.done {
                title = format!("\u{2713} {title}");
            }
            let when = format!("{}\u{2013}{}", hm(s), hm(e));
            if tall {
                cv.text(x0 + 12.0, y0 + 5.0, &title).anchor("nw").fill(&ink).font(fs(9, true));
                cv.text(x0 + 12.0, y0 + 20.0, &when).anchor("nw").fill(&th.grey).font(fs(8, false));
            } else {
                cv.text(x0 + 12.0, (y0 + y1) / 2.0, &format!("{title}   {when}")).anchor("w").fill(&ink).font(fs(8, true));
            }
            if b.locked {
                // a small padlock at the top right
                let (lx, ly) = (x1 - 16.0, y0 + 5.0);
                let lc = mixhex(&sheet, &th.ink, if b.pinned { 0.7 } else { 0.4 });
                cv.arc(lx + 1.5, ly, lx + 7.5, ly + 7.0, 0.0, 180.0, "arc").outline(&lc).width(1.3);
                cv.rect(lx, ly + 4.0, lx + 9.0, ly + 10.0).fill(&lc).outline("");
            } else if hover || dragging {
                // the stretch handle: two short lines at the bottom
                let cx = (x0 + x1) / 2.0;
                for k in [0.0, 3.0] {
                    cv.line(vec![cx - 8.0, y1 - 5.0 + k - 1.5, cx + 8.0, y1 - 5.0 + k - 1.5]).fill(&edge);
                }
            }
        }
        // a new block being drawn
        if let Some(Drag::New { from, to }) = &self.drag {
            let (a, z) = (from.min(*to), from.max(*to).max(from.min(*to) + SNAP));
            let (y0, y1) = (self.y_of(a), self.y_of(z));
            cv.poly(crate::hubside::round_pts_flat(GUTTER + 18.0, y0, w - 12.0, y1, 7, 2, "round"))
                .fill(&mixhex(&sheet, &th.gold, 0.08)).outline(&th.gold).join("miter");
            cv.text(GUTTER + 30.0, (y0 + y1) / 2.0, &format!("New block  {}\u{2013}{}", hm(a), hm(z))).anchor("w")
                .fill(&th.gold).font(fs(8, true));
        }
        // now
        if self.today && self.now_m >= self.h0 * 60.0 && self.now_m <= self.h1 * 60.0 {
            let y = self.y_of(self.now_m).round();
            let red = "#c4555a";
            cv.line(vec![GUTTER + 6.0, y, w - 8.0, y]).fill(red).width(1.5);
            cv.oval(GUTTER + 1.0, y - 4.0, GUTTER + 9.0, y + 4.0).fill(red).outline("");
            cv.text(GUTTER - 10.0, y, &hm(self.now_m)).anchor("e").fill(red).font(fs(8, true));
        }
        if self.blocks.is_empty() && self.drag.is_none() {
            cv.text((GUTTER + w) / 2.0, h / 2.0, "Nothing on this day yet.\nDrag down an empty stretch to plan a block.")
                .fill(&th.grey).font(fs(9, false)).justify("center");
        }
        *crate::hubwin::canvas_of(ui, self.cv) = cv;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn day0() -> i64 {
        crate::rewards::days_from_civil(2026, 12, 14)
    }

    #[test]
    fn blocks_move_stretch_new_and_lock() {
        let d = day0();
        let ds = crate::plan::iso(d);
        let tt = vec![
            json!({"task": "Chemistry class", "start": "09:00", "mins": 60, "daily": true, "done": []}),
            json!({"task": "Study: Biology HL", "start": "16:00", "mins": 45, "date": ds, "plan": "bio", "done": []}),
        ];
        let mut s = DayScroll::new(0, 360, 16 * 40 + 28);
        s.load(&tt, d, d, 15.0 * 3600.0, &[16.0, 16.5]);
        assert_eq!((s.h0, s.h1), (7.0, 23.0));
        assert_eq!(s.blocks.len(), 2);
        assert!(s.blocks[0].locked && !s.blocks[1].locked);
        assert_eq!(s.pph(), 40.0);
        // the class can't be dragged
        let y = s.y_of(9.0 * 60.0 + 20.0);
        s.press(200.0, y);
        assert!(s.drag.is_none());
        // move the study block by an hour (snapped)
        let y = s.y_of(16.0 * 60.0 + 10.0);
        s.press(200.0, y);
        assert!(matches!(s.drag, Some(Drag::Move { .. })));
        assert!(s.motion(y + 40.0));
        assert_eq!(s.release(), Some(Edit::Set { idx: 1, start: "17:00".into(), mins: 45 }));
        // stretch it from its lower edge to 18:00
        let y1 = s.y_of(s.blocks[1].e) - 2.0;
        s.press(200.0, y1);
        assert!(matches!(s.drag, Some(Drag::Stretch { .. })));
        s.motion(s.y_of(18.0 * 60.0));
        assert_eq!(s.release(), Some(Edit::Set { idx: 1, start: "17:00".into(), mins: 60 }));
        // a new block on an empty stretch
        s.press(200.0, s.y_of(20.0 * 60.0));
        s.motion(s.y_of(21.0 * 60.0 + 5.0));
        assert_eq!(s.release(), Some(Edit::New { date: ds.clone(), start: "20:00".into(), mins: 60 }));
        // lock the study block, not the class
        assert_eq!(s.double(200.0, s.y_of(17.0 * 60.0 + 20.0)), Some(Edit::Lock { idx: 1, on: true }));
        assert_eq!(s.double(200.0, s.y_of(9.0 * 60.0 + 20.0)), None);
    }

    #[test]
    fn hours_widen_to_fit() {
        let d = day0();
        let tt = vec![json!({"task": "Run", "start": "05:30", "mins": 30, "date": crate::plan::iso(d), "done": []})];
        let mut s = DayScroll::new(0, 300, 600);
        s.load(&tt, d, d + 1, 0.0, &[23.5]);
        assert_eq!((s.h0, s.h1), (5.0, 24.0));
        assert!(!s.today);
    }
}
