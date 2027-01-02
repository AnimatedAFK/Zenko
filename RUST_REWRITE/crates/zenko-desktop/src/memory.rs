//! (Rust) What Zenko remembers about you: goals, weak topics, mistakes and facts (zenko_memory.json), plus the list of
//! everything else she has stored about you, so that all of it can be seen and erased in one place. What goes into a
//! question is wrapped in PRIV marks: the online brain never gets that part.
use crate::{Companion, read_json, unix_now, update_json};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::OnceLock;

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).unwrap())
    }};
}

pub const FILE: &str = "zenko_memory.json";
/// around what must stay on this PC
pub const PRIV: (char, char) = ('\u{E000}', '\u{E001}');
const CAP: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Goal,
    Weak,
    Mistake,
    Fact,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Goal => "goal",
            Kind::Weak => "weak",
            Kind::Mistake => "mistake",
            Kind::Fact => "fact",
        }
    }
    pub fn of(s: &str) -> Kind {
        match s {
            "goal" => Kind::Goal,
            "weak" => Kind::Weak,
            "mistake" => Kind::Mistake,
            _ => Kind::Fact,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mem {
    pub id: String,
    pub kind: Kind,
    pub text: String,
    pub subject: String,
    /// when it last came up
    pub t: f64,
    /// how many times
    pub n: i64,
    /// how she knows
    pub from: String,
}

pub fn load() -> Vec<Mem> {
    read_json(FILE)["items"].as_array().into_iter().flatten().filter_map(|v| {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let text = s("text");
        (!text.is_empty()).then(|| Mem { id: s("id"), kind: Kind::of(&s("kind")), text, subject: s("subject"),
                                         t: v["t"].as_f64().unwrap_or(0.0), n: v["n"].as_i64().unwrap_or(1), from: s("from") })
    }).collect()
}

pub fn save(items: &[Mem]) {
    let a: Vec<Value> = items.iter().map(|m| json!({"id": m.id, "kind": m.kind.key(), "text": m.text, "subject": m.subject,
                                                    "t": m.t, "n": m.n, "from": m.from})).collect();
    update_json(FILE, |v| v["items"] = Value::Array(a));
}

/// the words that carry the meaning, cut to their stems ("equations" = "equation")
pub fn words(s: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for w in s.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
        if w.chars().count() < 2 || crate::chat_data::STOP.contains(&w)
            || matches!(w, "the" | "my" | "to" | "in" | "of" | "at" | "on" | "is" | "am" | "im" | "me" | "really" | "always" | "keep" | "very" | "and") {
            continue;
        }
        let w = w.strip_suffix("ies").filter(|s| s.len() > 2).map(|s| format!("{s}y"))
            .unwrap_or_else(|| w.strip_suffix('s').filter(|s| s.len() > 3 && !s.ends_with('s') && !s.ends_with("si")).unwrap_or(w).to_string());
        if !v.contains(&w) {
            v.push(w);
        }
    }
    v
}

/// 0..1: how much two short texts say the same
pub fn alike(a: &str, b: &str) -> f64 {
    let (a, b) = (words(a), words(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let both = a.iter().filter(|w| b.contains(w)).count() as f64;
    let small = a.len().min(b.len());
    let j = both / (a.len() + b.len()) as f64 * 2.0;
    if small >= 2 && both as usize == small { j.max(0.8) } else { j }
}

fn tidy(s: &str) -> String {
    let s = s.trim().trim_matches(|c: char| matches!(c, '.' | ',' | '!' | '~' | ' ' | '"' | ';')).trim();
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(180).collect();
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// adds it, or counts the one that already says it. True when it is new
pub fn add(kind: Kind, text: &str, subject: &str, from: &str, now: f64) -> bool {
    let text = tidy(text);
    if words(&text).is_empty() {
        return false;
    }
    let mut v = load();
    let lim = if kind == Kind::Mistake { 0.85 } else { 0.7 };
    if let Some(m) = v.iter_mut().find(|m| m.kind == kind && (m.text.eq_ignore_ascii_case(&text) || alike(&m.text, &text) >= lim)) {
        // the same goal with a new number replaces the old one
        let digits = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>();
        if kind == Kind::Goal && digits(&m.text) != digits(&text) {
            m.text = text;
        }
        m.n += 1;
        m.t = now;
        if m.subject.is_empty() {
            m.subject = subject.into();
        }
        save(&v);
        return false;
    }
    let id = (0..).map(|k| format!("{:x}{}", (now * 1000.0) as i64, if k == 0 { String::new() } else { format!("-{k}") }))
        .find(|i| !v.iter().any(|m| &m.id == i)).unwrap();
    v.push(Mem { id, kind, text, subject: subject.into(), t: now, n: 1, from: from.into() });
    if v.len() > CAP {
        // the oldest mistake goes first
        let k = v.iter().enumerate().min_by(|a, b| {
            let r = |m: &Mem| (m.kind != Kind::Mistake, m.t);
            r(a.1).partial_cmp(&r(b.1)).unwrap()
        }).map(|x| x.0).unwrap();
        v.remove(k);
    }
    save(&v);
    true
}

/// a card that was missed before was answered right: it fades, then it's gone
pub fn better(q: &str) {
    let mut v = load();
    let n0 = v.len();
    let mut hit = false;
    for m in v.iter_mut().filter(|m| m.kind == Kind::Mistake && m.text.contains(q.trim())) {
        m.n -= 1;
        hit = true;
    }
    v.retain(|m| m.kind != Kind::Mistake || m.n > 0);
    if hit || v.len() != n0 {
        save(&v);
    }
}

pub fn remove(id: &str) {
    let mut v = load();
    v.retain(|m| m.id != id);
    save(&v);
}

/// what a message says about the student: (kind, text)
pub fn notice(msg: &str) -> Vec<(Kind, String)> {
    let mut out = vec![];
    if msg.trim_end().ends_with('?') && !msg.contains(',') && !msg.contains('.') {
        return out;
    }
    let end = r"([^.,;!?\n]{3,90}?)\s*(?:[.,;!?\n]|$| and (?:i'?m|im|i|my|can|could|please)\b| so (?:can|could|please|make|i)\b| but )";
    static G: OnceLock<[(Kind, Regex); 4]> = OnceLock::new();
    let pats = G.get_or_init(|| [
        (Kind::Goal, Regex::new(&format!(r"(?i)\bmy (?:main |big |new )?(?:goal|target|aim)(?: for [a-z ]{{2,20}})? is (?:to (?:get )?|getting )?{end}")).unwrap()),
        (Kind::Goal, Regex::new(&format!(r"(?i)\bi(?:'m| am|m)? (?:aiming|going|hoping) for (?:an? )?{end}")).unwrap()),
        (Kind::Weak, Regex::new(&format!(r"(?i)\bi(?:'m| am|m)? (?:so |really |very |pretty |super |quite )?(?:weak|bad|terrible|awful|trash|not good|no good|hopeless) (?:at|in|with|on) {end}")).unwrap()),
        (Kind::Weak, Regex::new(&format!(r"(?i)\bi (?:always |keep |keep on |still |really |constantly )*(?:mess(?:ing)? up|struggl(?:e|ing) with|get(?:ting)? stuck on|forget(?:ting)?|confus(?:e|ing)|fail(?:ing)?(?: at)?|(?:don'?t|dont) (?:understand|get)|(?:can'?t|cant) do) (?:on |with |about |how to (?:do )?)?{end}")).unwrap()),
    ]);
    for (k, r) in pats {
        for m in r.captures_iter(msg) {
            let t = m[1].trim().to_string();
            let low = t.to_lowercase();
            if matches!(low.split_whitespace().next(), Some("it" | "this" | "that" | "you" | "why" | "what" | "anything" | "my")) || words(&t).is_empty() {
                continue;
            }
            if !out.iter().any(|(k2, t2)| k2 == k && alike(t2, &t) > 0.7) {
                out.push((*k, t));
            }
        }
    }
    out
}

/// the parts of `s` between the PRIV marks go (`drop`), or only the marks do
pub fn strip_private(s: &str, drop: bool) -> String {
    if !s.contains(PRIV.0) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for c in s.chars() {
        if c == PRIV.0 {
            inside = true;
        } else if c == PRIV.1 {
            inside = false;
        } else if !(inside && drop) {
            out.push(c);
        }
    }
    out
}

/// the messages without (or with) what is private
pub fn strip_msgs(ms: &mut Value, drop: bool) {
    for m in ms.as_array_mut().into_iter().flatten() {
        if let Some(c) = m["content"].as_str().filter(|c| c.contains(PRIV.0)) {
            m["content"] = strip_private(c, drop).into();
        }
    }
}

/// topics rated "hard" on the syllabus pages: (subject key, topic)
pub fn hard_topics(life: &Value) -> Vec<(String, String)> {
    crate::syllabus::all().iter().flat_map(|s| {
        s.flat().into_iter().map(|at| s.topic(at)).filter(|t| matches!(crate::syllabus::rating(life, &s.key, &t.code), 1 | 2))
            .map(|t| (s.key.clone(), t.title.clone())).collect::<Vec<_>>()
    }).collect()
}

/// the few lines a question gets: goals, then the weak spots and mistakes that matter for `about`
pub fn brief(items: &[Mem], hard: &[(String, String)], about: &str, subject: &str, now: f64, most: usize) -> String {
    let q = words(about);
    let score = |text: &str, subj: &str, t: f64, n: i64| {
        let w = words(text);
        let hit = w.iter().filter(|x| q.contains(x)).count() as f64;
        hit * 3.0 + (!subject.is_empty() && subj == subject) as i64 as f64 * 1.5 + (n.min(5) as f64) * 0.2 - ((now - t) / 86400.0 / 30.0).clamp(0.0, 2.0) * 0.3
    };
    let pick = |k: Kind, n: usize, min: f64| {
        let mut v: Vec<(f64, &Mem)> = items.iter().filter(|m| m.kind == k).map(|m| (score(&m.text, &m.subject, m.t, m.n), m)).filter(|x| x.0 >= min).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.into_iter().take(n).map(|x| x.1.text.clone()).collect::<Vec<_>>()
    };
    let mut out = vec![];
    let g = pick(Kind::Goal, 3, -9.0);
    if !g.is_empty() {
        out.push(format!("Goals: {}.", g.join("; ")));
    }
    let mut w = pick(Kind::Weak, 4, -9.0);
    let mut h: Vec<(f64, &String)> = hard.iter().map(|(s, t)| (score(t, s, now, 1), t)).filter(|x| x.0 > 1.0).collect();
    h.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, t) in h.into_iter().take(3) {
        if !w.iter().any(|x| alike(x, t) > 0.7) {
            w.push(t.clone());
        }
    }
    if !w.is_empty() {
        out.push(format!("Weak at: {}.", w.join("; ")));
    }
    let m = pick(Kind::Mistake, 3, 1.0);
    if !m.is_empty() {
        out.push(format!("Past mistakes: {}.", m.join("; ")));
    }
    let f = pick(Kind::Fact, 4, -0.5);
    if !f.is_empty() {
        out.push(format!("Facts: {}.", f.join("; ")));
    }
    out.join(" ").chars().take(most).collect()
}

/// a line of the "what she knows about you" window
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// what `erase` gets
    pub id: String,
    pub text: String,
    /// how she knows it
    pub note: String,
}

pub struct Group {
    pub title: &'static str,
    pub rows: Vec<Row>,
}

fn day_of(t: f64) -> String {
    if t <= 0.0 { String::new() } else { crate::lifechat::a_d_b(((t + crate::local_offset_pub() as f64) / 86400.0).floor() as i64) }
}

fn vs(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        o => o.to_string(),
    }
}

/// everything stored about the student
pub fn everything(cfg: &Value) -> Vec<Group> {
    let mem = load();
    let of = |k: Kind| {
        let mut v: Vec<&Mem> = mem.iter().filter(|m| m.kind == k).collect();
        v.sort_by(|a, b| b.t.total_cmp(&a.t));
        v.into_iter().map(|m| Row { id: format!("mem:{}", m.id), text: m.text.clone(),
            note: format!("{}{}{}", m.from, if m.n > 1 { format!(", {} times", m.n) } else { String::new() },
                          match day_of(m.t) { d if d.is_empty() => d, d => format!(", {d}") }) }).collect::<Vec<_>>()
    };
    let life = read_json("zenko_life.json");
    let l = crate::watch::load_learned();
    let mut facts = of(Kind::Fact);
    for k in ["user_name", "user_role", "user_studying", "user_goals", "user_notes"] {
        if let Some(s) = cfg[k].as_str().filter(|s| !s.trim().is_empty()) {
            let label = match k { "user_name" => "Name", "user_role" => "You are", "user_studying" => "Studying", "user_goals" => "Goals", _ => "Notes" };
            facts.push(Row { id: format!("cfg:{k}"), text: format!("{label}: {s}"), note: "from Settings".into() });
        }
    }
    for (k, v) in life["facts"].as_object().into_iter().flatten() {
        // (the chat's older memory keeps a goal too: shown once, erased together)
        if k == "goal" && mem.iter().any(|m| m.kind == Kind::Goal && alike(&m.text, &vs(v)) > 0.8) {
            continue;
        }
        facts.push(Row { id: format!("fact:{k}"), text: format!("Your {k}: {}", vs(v)), note: "you told me".into() });
    }
    for n in life["notes"].as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
        facts.push(Row { id: format!("note:{n}"), text: n.into(), note: "you told me".into() });
    }
    let mut weak = of(Kind::Weak);
    for (s, t) in hard_topics(&life) {
        weak.push(Row { id: String::new(), text: t, note: format!("your rating on the {} syllabus page", s) });
    }
    let mut talk = vec![];
    for (k, v) in l["style"]["aliases"].as_object().into_iter().flatten() {
        talk.push(Row { id: format!("alias:{k}"), text: format!("\u{201c}{k}\u{201d} means \u{201c}{}\u{201d}", vs(v)), note: "how you type".into() });
    }
    for (k, v) in l["replies"].as_object().into_iter().flatten() {
        talk.push(Row { id: format!("reply:{k}"), text: format!("\u{201c}{k}\u{201d}: I answer \u{201c}{}\u{201d}", vs(v)), note: "you taught me".into() });
    }
    let mut other = vec![];
    let n = l["sessions"].as_array().map_or(0, |a| a.len());
    if n > 0 {
        other.push(Row { id: "habits:".into(), text: format!("How your last {n} focus session{} went", if n == 1 { "" } else { "s" }), note: "for your best time of day".into() });
    }
    let n = l["distractions"].as_object().map_or(0, |a| a.len());
    if n > 0 {
        other.push(Row { id: "sites:".into(), text: format!("{n} site{} that distract you", if n == 1 { "" } else { "s" }), note: "seen in focus sessions".into() });
    }
    let n = l["facts"].as_object().map_or(0, |a| a.len());
    if n > 0 {
        other.push(Row { id: "looked:".into(), text: format!("{n} answer{} I looked up for you", if n == 1 { "" } else { "s" }), note: "so I needn't look twice".into() });
    }
    let n: usize = life["nb_hist"].as_object().map_or(0, |o| o.values().map(|v| v.as_array().map_or(0, |a| a.len())).sum());
    if n > 0 {
        other.push(Row { id: "tutor:".into(), text: format!("{n} question{} you asked the tutor", if n == 1 { "" } else { "s" }), note: "the Notebook page's earlier pages".into() });
    }
    vec![Group { title: "Goals", rows: of(Kind::Goal) }, Group { title: "Weak topics", rows: weak }, Group { title: "Mistakes to fix", rows: of(Kind::Mistake) },
         Group { title: "About you", rows: facts }, Group { title: "How you talk to me", rows: talk }, Group { title: "Also kept", rows: other }]
}

impl Companion {
    pub fn memory_on(&self) -> bool {
        self.cfg.b("memory_on", false)
    }

    /// saves it with the subject it sounds like. True when it's new
    pub fn remember(&mut self, kind: Kind, text: &str, from: &str) -> bool {
        if !self.memory_on() {
            return false;
        }
        let sid = crate::watch::classify_subject(text, &self.life_now()["subj_words"]).0.unwrap_or_default();
        add(kind, text, &sid, from, unix_now())
    }

    /// what she knows that helps with `about`, wrapped so that it never goes online ("" when there's nothing)
    pub fn memory_brief(&self, about: &str, most: usize) -> String {
        if !self.memory_on() {
            return String::new();
        }
        let life = self.life_now();
        let sid = crate::watch::classify_subject(about, &life["subj_words"]).0.unwrap_or_default();
        let b = brief(&load(), &hard_topics(&life), about, &sid, unix_now(), most);
        if b.is_empty() { b } else { format!("{}What you remember about the student: {b}{}", PRIV.0, PRIV.1) }
    }

    /// a flashcard or quiz answer was right or wrong
    pub(crate) fn memory_card(&mut self, q: &str, a: &str, ok: bool, topic: &str) {
        if !self.memory_on() || q.trim().is_empty() {
            return;
        }
        if ok {
            better(q);
            return;
        }
        let clip = |s: &str, n| crate::session::clip(s, n);
        let t = if topic.is_empty() || topic == "your review deck" { String::new() } else { format!(" ({topic})") };
        self.remember(Kind::Mistake, &format!("{}: it's {}{t}", clip(q, 90), clip(a, 60)), "missed on a card");
    }

    /// erases one line of `everything`
    pub fn memory_erase(&mut self, id: &str) {
        let (k, v) = id.split_once(':').unwrap_or((id, ""));
        let v = v.to_string();
        let learned = |f: &dyn Fn(&mut Value)| {
            let mut d = crate::watch::load_learned();
            f(&mut d);
            crate::watch::save_learned(&d);
        };
        let drop = |o: &mut Value, k: &str| {
            if let Some(o) = o.as_object_mut() {
                o.shift_remove(k);
            }
        };
        match k {
            "mem" => {
                if let Some(m) = load().into_iter().find(|m| m.id == v && m.kind == Kind::Goal)
                    && alike(&m.text, &vs(&self.life_now()["facts"]["goal"])) > 0.8 {
                    self.life_do(|l| drop(&mut l["facts"], "goal"));
                }
                remove(&v)
            }
            "fact" => self.life_do(|l| drop(&mut l["facts"], &v)),
            "note" => self.life_do(|l| {
                if let Some(a) = l["notes"].as_array_mut()
                    && let Some(i) = a.iter().position(|n| n.as_str() == Some(v.as_str())) {
                    a.remove(i);
                }
            }),
            "cfg" => crate::update_config(&mut self.cfg, |c| c[v.as_str()] = json!("")),
            "alias" => learned(&|d| drop(&mut d["style"]["aliases"], &v)),
            "reply" => learned(&|d| drop(&mut d["replies"], &v)),
            "habits" => learned(&|d| d["sessions"] = json!([])),
            "sites" => learned(&|d| d["distractions"] = json!({})),
            "looked" => learned(&|d| d["facts"] = json!({})),
            "tutor" => self.life_do(|l| l["nb_hist"] = json!({})),
            _ => {}
        }
        self.bstate.hist.clear();
        self.smart.talk.clear();
    }

    /// "Forget everything": all of the above
    pub fn memory_erase_all(&mut self) {
        for g in everything(&self.cfg.raw) {
            for r in g.rows.iter().filter(|r| !r.id.is_empty()) {
                self.memory_erase(&r.id);
            }
        }
        save(&[]);
        crate::watch::save_learned(&json!({}));
        self.brain.miss = None;
    }

    /// "what do you remember about me" in the chat
    pub fn memory_text(&self) -> String {
        let g = everything(&self.cfg.raw);
        let mut out = vec![];
        for g in g.iter().filter(|g| !g.rows.is_empty()) {
            let more = g.rows.len().saturating_sub(5);
            out.push(format!("**{}**\n{}{}", g.title, g.rows.iter().take(5).map(|r| format!("\u{2022} {}", r.text)).collect::<Vec<_>>().join("\n"),
                             if more > 0 { format!("\n\u{2022} and {more} more") } else { String::new() }));
        }
        if out.is_empty() {
            return "Nothing yet~ Tell me your goals or what you keep getting wrong, like 'my goal is a 7 in bio' or 'I'm weak at genetics'.".into();
        }
        format!("Here's what I remember. You can erase any of it in the window I'm opening~\n\n{}", out.join("\n\n"))
    }

    /// "forget that I'm weak at genetics": the memories that say it; what was forgotten
    pub(crate) fn memory_forget(&mut self, what: &str) -> Option<String> {
        let w = rx!(r"(?i)^(?:about |that |the |my |i'?m |im |i am |(?:my )?(?:goal|weak(?:ness)?) (?:of|at|in|to) |weak (?:at|in) )+").replace(what.trim(), "").to_string();
        let hit: Vec<Mem> = load().into_iter().filter(|m| alike(&m.text, &w) >= 0.6 || (words(&w).len() == 1 && words(&m.text).contains(&words(&w)[0]))).collect();
        if hit.is_empty() {
            return None;
        }
        for m in &hit {
            remove(&m.id);
        }
        self.smart.talk.clear();
        Some(format!("Poof~ I forgot: {}.", hit.iter().map(|m| m.text.clone()).collect::<Vec<_>>().join("; ")))
    }

    /// for the study plan: the weak spots of the subjects that are examined next
    pub(crate) fn weak_tip(&self, exams: &[String]) -> String {
        if !self.memory_on() {
            return String::new();
        }
        let life = self.life_now();
        let sub = |s: &str| crate::watch::classify_subject(s, &life["subj_words"]).0;
        let ids: Vec<String> = exams.iter().filter_map(|e| sub(e)).collect();
        let mut v: Vec<Mem> = load().into_iter().filter(|m| m.kind == Kind::Weak && ids.contains(&m.subject)).collect();
        v.sort_by(|a, b| b.n.cmp(&a.n).then(b.t.total_cmp(&a.t)));
        let mut w: Vec<String> = v.into_iter().take(3).map(|m| m.text).collect();
        for (k, t) in hard_topics(&life) {
            if w.len() < 3 && sub(&k).is_some_and(|k| ids.contains(&k)) {
                w.push(t);
            }
        }
        if w.is_empty() { String::new() } else { format!("\nStart with your weak spots: {}.", w.join(", ")) }
    }
}
