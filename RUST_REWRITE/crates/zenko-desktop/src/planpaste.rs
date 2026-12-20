//! (Rust, new beyond zenko.py) "Paste a plan": a window with a big box. Claude (or anyone) writes a plan as short
//! lines, the user pastes it, Zenko checks every line and adds the exams, deadlines and study blocks in one go.
//! Pasting the same text twice adds nothing new (each item is matched by its date, time and name).
//!
//! The lines (one item each, fields split by "|", blank lines and "#" comments ignored):
//!   exam     | 2027-04-29 | 13:00 | Psych P1 + P2          an exam (a countdown ema; time optional)
//!   deadline | 2026-12-21 | TOK essay: MYA draft          a deadline (time optional)
//!   block    | 2026-12-19 | 12:30-14:30 | Bio questions   one study block on the timetable
//!   every    | 2026-12-19..2026-12-30 | 09:30-10:30 | Psych flashcards | skip sun, 2026-12-25
//!                                                         the same block on every day of a date range
//! Exams and deadlines are kept out of the auto-planner (the pasted plan already has its study blocks); add "| plan"
//! at the end of the line to let the auto-planner add sessions for it too.

use crate::plan::{iso, load_deadlines, parse_iso, save_deadlines};
use crate::theme::Theme;
use crate::toolwin::{Tool, ToolFonts, lab_w, set_text};
use crate::ui::{Anchor, Fill, Font, Fonts, Pack, Side, Ui};
use serde_json::{Value, json};

pub const SIZE: (i32, i32) = (820, 700);
pub const TITLE: &str = "Paste a plan";

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Deadline { title: String, date: String, time: String, kind: String, plan: bool },
    Block { date: String, start: String, mins: i64, task: String },
}

fn clock(s: &str) -> Option<(i64, i64)> {
    let s = s.trim().to_lowercase();
    let (body, pm, am) = if let Some(b) = s.strip_suffix("pm") { (b.trim().to_string(), true, false) }
                         else if let Some(b) = s.strip_suffix("am") { (b.trim().to_string(), false, true) }
                         else { (s.clone(), false, false) };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) => (h.trim().parse::<i64>().ok()?, m.trim().parse::<i64>().ok()?),
        None => (body.trim().parse::<i64>().ok()?, 0),
    };
    let h = if pm && h < 12 { h + 12 } else if am && h == 12 { 0 } else { h };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
}

fn hhmm(h: i64, m: i64) -> String {
    format!("{h:02}:{m:02}")
}

/// "12:30-14:30" -> ("12:30", 120)
pub fn span(s: &str) -> Option<(String, i64)> {
    let (a, b) = s.split_once(['-', '\u{2013}'])?;
    let (h1, m1) = clock(a)?;
    let (h2, m2) = clock(b)?;
    let mins = (h2 * 60 + m2) - (h1 * 60 + m1);
    (mins > 0 && mins <= 480).then(|| (hhmm(h1, m1), mins))
}

const WD: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// parse the pasted text: the items, and (line number, problem) for lines Zenko couldn't read
pub fn parse(text: &str) -> (Vec<Op>, Vec<(usize, String)>) {
    let mut ops = vec![];
    let mut bad = vec![];
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") || line.to_lowercase().starts_with("zenko plan") {
            continue;
        }
        let f: Vec<String> = line.split('|').map(|p| p.trim().to_string()).collect();
        let kind = f[0].to_lowercase();
        let n1 = n + 1;
        // a real calendar date only (2026-12-40 doesn't roll over into January)
        let date_ok = |s: &str| parse_iso(s.trim()).map(iso).filter(|r| r == s.trim());
        match kind.as_str() {
            "exam" | "deadline" | "due" | "test" | "mock" => {
                let Some(date) = f.get(1).and_then(|d| date_ok(d)) else {
                    bad.push((n1, "needs a date like 2027-04-29".into()));
                    continue;
                };
                let (time, title_at) = match f.get(2).and_then(|t| clock(t)) {
                    Some((h, m)) => (hhmm(h, m), 3),
                    None => (String::new(), 2),
                };
                let title = f.get(title_at).cloned().unwrap_or_default();
                if title.is_empty() {
                    bad.push((n1, "needs a name after the date".into()));
                    continue;
                }
                let plan = f.iter().skip(title_at + 1).any(|x| x.eq_ignore_ascii_case("plan"));
                let k = match kind.as_str() {
                    "exam" | "mock" => "Exam",
                    "test" => "Quiz",
                    _ => "Deadline",
                };
                ops.push(Op::Deadline { title, date, time, kind: k.into(), plan });
            }
            "block" | "study" => {
                let date = f.get(1).and_then(|d| date_ok(d));
                let sp = f.get(2).and_then(|s| span(s));
                let task = f.get(3).cloned().unwrap_or_default();
                match (date, sp) {
                    (Some(date), Some((start, mins))) if !task.is_empty() => ops.push(Op::Block { date, start, mins, task }),
                    (None, _) => bad.push((n1, "needs a date like 2026-12-19".into())),
                    (_, None) => bad.push((n1, "needs a time span like 12:30-14:30".into())),
                    _ => bad.push((n1, "needs what you'll study".into())),
                }
            }
            "every" | "daily" => {
                let range = f.get(1).cloned().unwrap_or_default();
                let real = |s: &str| parse_iso(s.trim()).filter(|&d| iso(d) == s.trim());
                let (a, b) = match range.split_once("..") {
                    Some((a, b)) => (real(a), real(b)),
                    None => (None, None),
                };
                let sp = f.get(2).and_then(|s| span(s));
                let task = f.get(3).cloned().unwrap_or_default();
                let (Some(a), Some(b), Some((start, mins))) = (a, b, sp) else {
                    bad.push((n1, "write it like: every | 2026-12-19..2026-12-30 | 09:30-10:30 | what".into()));
                    continue;
                };
                if task.is_empty() || b < a || b - a > 120 {
                    bad.push((n1, "needs what you'll study, and a range of at most 120 days".into()));
                    continue;
                }
                let mut skip_wd = [false; 7];
                let mut skip_days: Vec<i64> = vec![];
                for x in f.iter().skip(4) {
                    let low = x.to_lowercase();
                    let Some(rest) = low.strip_prefix("skip") else { continue };
                    for w in rest.split([',', ' ']).map(str::trim).filter(|w| !w.is_empty()) {
                        if let Some(i) = WD.iter().position(|d| w.starts_with(d)) {
                            skip_wd[i] = true;
                        } else if let Some(d) = parse_iso(w) {
                            skip_days.push(d);
                        }
                    }
                }
                for d in a..=b {
                    if skip_wd[crate::lifechat::weekday(d)] || skip_days.contains(&d) {
                        continue;
                    }
                    ops.push(Op::Block { date: iso(d), start: start.clone(), mins, task: task.clone() });
                }
            }
            _ => bad.push((n1, format!("doesn't start with exam, deadline, block or every (\u{201c}{}\u{201d})", crate::extra::clip(&f[0], 20)))),
        }
    }
    (ops, bad)
}

/// a short readable check of what will be added
pub fn preview(ops: &[Op], bad: &[(usize, String)]) -> String {
    let ex = ops.iter().filter(|o| matches!(o, Op::Deadline { kind, .. } if kind != "Deadline")).count();
    let dl = ops.iter().filter(|o| matches!(o, Op::Deadline { kind, .. } if kind == "Deadline")).count();
    let bl = ops.iter().filter(|o| matches!(o, Op::Block { .. })).count();
    let mut md = format!("## Ready to add\n- **{ex}** exam{}\n- **{dl}** deadline{}\n- **{bl}** study block{} on your timetable\n",
                         if ex == 1 { "" } else { "s" }, if dl == 1 { "" } else { "s" }, if bl == 1 { "" } else { "s" });
    let mut days: Vec<&str> = ops.iter().filter_map(|o| match o { Op::Block { date, .. } => Some(date.as_str()), _ => None }).collect();
    days.sort();
    days.dedup();
    if let (Some(a), Some(b)) = (days.first(), days.last()) {
        md.push_str(&format!("\nStudy blocks run from **{a}** to **{b}** ({} days).\n", days.len()));
    }
    if !bad.is_empty() {
        md.push_str("\n## Lines Zenko couldn't read\n");
        for (n, why) in bad {
            md.push_str(&format!("- line {n}: {why}\n"));
        }
    }
    md
}

fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:010x}", h & 0xff_ffff_ffff)
}

/// add the items: deadlines.json and the timetable. Returns (added, already there).
pub fn apply(ops: &[Op], tt: &mut Vec<Value>) -> (usize, usize) {
    let mut items = load_deadlines();
    let (mut added, mut dupes) = (0, 0);
    let mut dl_changed = false;
    let mut tt_changed = false;
    for o in ops {
        match o {
            Op::Deadline { title, date, time, kind, plan } => {
                let same = items.iter().any(|d| d["date"].as_str() == Some(date)
                    && d["title"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(title)));
                if same {
                    dupes += 1;
                    continue;
                }
                let mut d = json!({"id": fnv(&format!("{date}|{title}")), "title": title.chars().take(90).collect::<String>(),
                                   "date": date, "time": time, "kind": kind, "source": "paste", "done": false});
                if !plan {
                    d["noplan"] = json!(true);
                }
                items.push(d);
                added += 1;
                dl_changed = true;
            }
            Op::Block { date, start, mins, task } => {
                let same = tt.iter().any(|i| i["date"].as_str() == Some(date) && i["start"].as_str() == Some(start)
                    && i["task"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(task)));
                if same {
                    dupes += 1;
                    continue;
                }
                tt.push(json!({"start": start, "mins": mins, "task": task, "daily": false, "date": date, "done": [], "source": "paste"}));
                added += 1;
                tt_changed = true;
            }
        }
    }
    if dl_changed {
        save_deadlines(&mut items);
    }
    if tt_changed {
        crate::tt::save_tt(tt);
    }
    (added, dupes)
}

const HELP: &str = "Paste the plan text here (Ctrl+V or the Paste button), press Check, then Add to Zenko. \
Lines look like:  exam | 2027-04-29 | 13:00 | Psych P1   \u{b7}   block | 2026-12-19 | 12:30-14:30 | Bio questions";

pub struct PlanWin {
    pub t: Tool,
    pub input: usize,
    pub out: usize,
    pub status: usize,
}

impl PlanWin {
    pub fn build(ui: &mut Ui, th: &Theme, f: &ToolFonts) -> PlanWin {
        let mut t = Tool::new(th, f);
        let win = 0;
        ui.ws[win].bg = th.paper.clone();
        t.header(ui, win, "\u{8a08}\u{753b}", TITLE, "Claude writes your plan as text, you paste it here, Zenko adds it all.");
        let bg = th.paper.clone();
        let help = lab_w(ui, win, HELP, &bg, &th.grey, Font::new(&f.ui, 9, false), Anchor::W, true, 760);
        ui.pack(help, Pack::default().fill(Fill::X).padx(16, 16).pady(10, 4));
        let row = ui.frame(win, &bg);
        ui.pack(row, Pack::default().fill(Fill::X).padx(16, 16).pady(4, 4));
        for (lab, cmd, acc) in [("Paste", "pp_paste", false), ("Check", "pp_check", false), ("Add to Zenko", "pp_add", true), ("Clear", "pp_clear", false)] {
            let b = t.btn(ui, row, lab, cmd, acc, 9);
            ui.pack(b, Pack::default().side(Side::Left).padx(0, 6));
        }
        let input = t.text_box(ui, win, 12, 9);
        if let crate::ui::Kind::Text { t: tx, .. } = &mut ui.ws[input].kind {
            tx.edit = Some(0);
            tx.wrap = crate::tktext::Wrap::None;
        }
        ui.pack(input, Pack::default().fill(Fill::Both).expand().padx(16, 16).pady(4, 4));
        ui.focus = Some(input);
        let status = lab_w(ui, win, "", &bg, &th.accd, Font::new(&f.ui, 9, true), Anchor::W, true, 760);
        ui.pack(status, Pack::default().fill(Fill::X).padx(16, 16).pady(2, 2));
        let out = t.text_box(ui, win, 9, 10);
        ui.pack(out, Pack::default().fill(Fill::X).padx(16, 16).pady(4, 12));
        let pw = PlanWin { t, input, out, status };
        pw.t.show_md(ui, out, "*Nothing checked yet.*", 10);
        pw
    }

    pub fn text(&self, ui: &mut Ui) -> String {
        ui.text_mut(self.input).plain()
    }

    pub fn set_input(&self, ui: &mut Ui, fonts: &dyn Fonts, s: &str) {
        let s = s.replace("\r\n", "\n").replace('\r', "\n");
        let t = ui.text_mut(self.input);
        t.set_plain(fonts, &s);
        t.edit = Some(s.chars().count());
    }

    pub fn check(&self, ui: &mut Ui) -> Vec<Op> {
        let txt = self.text(ui);
        let (ops, bad) = parse(&txt);
        let out = self.out;
        if ops.is_empty() && bad.is_empty() {
            self.t.show_md(ui, out, "*The box is empty: paste the plan text first.*", 10);
            set_text(ui, self.status, "");
            return ops;
        }
        self.t.show_md(ui, out, &preview(&ops, &bad), 10);
        set_text(ui, self.status, &if bad.is_empty() { format!("{} items look good. Press Add to Zenko.", ops.len()) }
                                     else { format!("{} items OK, {} line{} to fix (listed below).", ops.len(), bad.len(), if bad.len() == 1 { "" } else { "s" }) });
        ops
    }

    pub fn done(&self, ui: &mut Ui, added: usize, dupes: usize) {
        let mut s = format!("Added {added} item{} to Zenko.", if added == 1 { "" } else { "s" });
        if dupes > 0 {
            s.push_str(&format!(" {dupes} were already there, so they were skipped."));
        }
        s.push_str(" Open Upcoming or Timetable to see them.");
        set_text(ui, self.status, &s);
    }

    pub fn fit(&mut self, ui: &mut Ui, fonts: &dyn Fonts, w: i32, h: i32) {
        ui.layout_at(fonts, w, h);
        // new content at the same size: lay the text out again
        ui.text_mut(self.out).update(fonts);
        ui.text_mut(self.input).update(fonts);
        self.t.paint_bars(ui, fonts);
    }
}
