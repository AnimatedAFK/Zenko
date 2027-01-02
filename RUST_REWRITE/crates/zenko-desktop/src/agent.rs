//! (Rust) Doing things from one message: the brain turns "move bio to 5, make 10 cards on enzymes and start a lock-in"
//! into a list of actions (a JSON schema only lets it use what exists), and this file checks every one of them before it
//! happens. Deleting is held back until you say yes, and "undo" puts your plan back as it was.
use crate::memory::{Kind, words};
use crate::plan::{iso, load_deadlines, parse_iso, save_deadlines, truthy};
use crate::rewards::Later;
use crate::tt::{parse_clock, save_tt, tt_done, tt_today};
use crate::{Companion, Ev, unix_now};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::OnceLock;

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).unwrap())
    }};
}

pub const SYSTEM: &str = r#"You are Zenko, a cheerful fox-girl study companion living on the student's Windows PC. Read the student's message (typos and slang are normal) and answer with ONE JSON object:
{"do": [ ...actions, in order... ], "reply": "what you say to them"}
One message can need several actions: list every one. Use [] when they only want to talk.

Actions (the "a" field) and their fields:
- start_session: task, minutes. Starts a focus timer now.
- lock_in: task, minutes. Strict focus that blocks distractions, only when they say lock in.
- pause, resume, stop: the running session. break: minutes.
- plan: task, date, time, minutes, daily. A new study block on the timetable.
- move: id, date, time, minutes. Change an existing T, R or D item. Only the fields that change.
- delete: id. Remove an existing T, R or D item.
- done: id. Tick off an item.
- remind: text, when (plain words, like "tomorrow 7am").
- exam: task, date, time. A new exam or deadline.
- cards: topic, count. Makes flashcards on a topic.
- quiz: topic. Starts a quiz now.
- teach: question. Any school subject question, explanation or homework help.
- find: query. Looks in the student's own notes, books and PDFs.
- search: query. Looks on the web: news, facts, prices, anything recent.
- weather: city. music: query, or "pause", "next". open: name of an app, site or Zenko page. screen: question about what is on their screen.
- remember: text, kind (goal, weak, fact). Save something lasting they told you about themselves, one action per thing.

Rules:
- Times are 24-hour HH:MM and dates are YYYY-MM-DD, taken from the Dates list. "5" for studying means 17:00.
- Use ids exactly as listed. If they mean something that is not listed, don't guess: ask in "reply".
- Never say something is done unless it is in "do".
- When they ask what to do, study or focus on: name the nearest exam or deadline and their weak topics from the lists below, and say what to start with and for how long. Never empty praise.
- "reply" is one or two short, warm sentences in a cute fox voice ("Kon!", "ehehe~", at most one per reply). If they just want to talk, reply properly to what they said.
Terminology rule: use IB Diploma terms for anything academic."#;

/// what an id in the question stands for
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Tt(Value),
    Ema(String),
    Due(Value),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub what: What,
    /// "Bio: enzymes"
    pub label: String,
    /// "today 14:00 45 min"
    pub when: String,
}

#[derive(Clone, Debug)]
pub struct AgentJob {
    pub q: String,
    pub ctx: String,
    pub items: Vec<Item>,
    pub model: String,
    /// the message had several jobs in it and skipped the quick answers
    pub many: bool,
    pub private: bool,
}

#[derive(Clone, Debug)]
pub enum AgentRes {
    Ok(Value),
    /// no brain on this PC
    NoBrain,
    Err(String),
}

/// waiting for a yes
#[derive(Clone, Debug)]
pub enum Ask {
    Actions(Vec<Value>, Vec<Item>, String),
    /// a chat command that deletes something
    Again(String),
    ForgetAll,
}

/// the plan as it was before a change
#[derive(Clone, Debug)]
pub struct Snap {
    pub tt: Vec<Value>,
    pub due: Vec<Value>,
    pub ema: Value,
    pub cards: Value,
    pub what: String,
}

fn obj(name: &str, req: &[(&str, Value)], opt: &[(&str, Value)]) -> Value {
    let mut p = json!({"a": {"const": name}});
    let mut r = vec![json!("a")];
    for (k, v) in req {
        p[*k] = v.clone();
        r.push(json!(k));
    }
    for (k, v) in opt {
        p[*k] = v.clone();
    }
    json!({"type": "object", "properties": p, "required": r, "additionalProperties": false})
}

/// what the answer may look like; ids are only the ones that exist
pub fn schema(items: &[Item]) -> Value {
    let (s, i, b) = (json!({"type": "string"}), json!({"type": "integer"}), json!({"type": "boolean"}));
    let mut a = vec![
        obj("start_session", &[("task", s.clone()), ("minutes", i.clone())], &[]),
        obj("lock_in", &[("task", s.clone()), ("minutes", i.clone())], &[]),
        obj("pause", &[], &[]), obj("resume", &[], &[]), obj("stop", &[], &[]),
        obj("break", &[("minutes", i.clone())], &[]),
        obj("plan", &[("task", s.clone()), ("date", s.clone()), ("time", s.clone()), ("minutes", i.clone())], &[("daily", b)]),
        obj("remind", &[("text", s.clone()), ("when", s.clone())], &[]),
        obj("exam", &[("task", s.clone()), ("date", s.clone())], &[("time", s.clone())]),
        obj("cards", &[("topic", s.clone()), ("count", i.clone())], &[]),
        obj("quiz", &[("topic", s.clone())], &[]),
        obj("teach", &[("question", s.clone())], &[]),
        obj("find", &[("query", s.clone())], &[]),
        obj("search", &[("query", s.clone())], &[]),
        obj("weather", &[("city", s.clone())], &[]),
        obj("music", &[("query", s.clone())], &[]),
        obj("open", &[("name", s.clone())], &[]),
        obj("screen", &[("question", s.clone())], &[]),
        obj("remember", &[("text", s.clone()), ("kind", json!({"enum": ["goal", "weak", "fact"]}))], &[]),
    ];
    if !items.is_empty() {
        let id = json!({"enum": items.iter().map(|x| x.id.clone()).collect::<Vec<_>>()});
        a.push(obj("move", &[("id", id.clone())], &[("date", s.clone()), ("time", s.clone()), ("minutes", i)]));
        a.push(obj("delete", &[("id", id.clone())], &[]));
        a.push(obj("done", &[("id", id)], &[]));
    }
    json!({"type": "object", "properties": {"do": {"type": "array", "maxItems": 10, "items": {"anyOf": a}}, "reply": s}, "required": ["do", "reply"]})
}

/// the question for the brain
pub fn payload(j: &AgentJob) -> Value {
    json!({"model": j.model, "stream": false, "keep_alive": "15m", "online": !j.private, "format": schema(&j.items),
           "messages": [{"role": "system", "content": SYSTEM}, {"role": "user", "content": format!("{}\n\nStudent: {}", j.ctx, j.q)}],
           "options": {"temperature": 0.1, "num_predict": 600, "num_ctx": 8192}})
}

/// the model that will answer: the wanted one, or what is there
pub fn real_model(want: &str) -> Result<String, AgentRes> {
    let Some(names) = crate::brain::brain_names() else { return Err(AgentRes::NoBrain) };
    crate::brain::pick_model(&names, want).ok_or(AgentRes::NoBrain)
}

pub fn run(j: &AgentJob) -> AgentRes {
    let mut j = j.clone();
    j.model = match real_model(&j.model) {
        Ok(m) => m,
        Err(e) => return e,
    };
    match crate::brain::ollama_json("/api/chat", Some(payload(&j)), 300.0) {
        Ok(r) => read(r["message"]["content"].as_str().unwrap_or("")),
        Err(e) => AgentRes::Err(e),
    }
}

/// the brain's answer, even when a small model wraps it in words or stops half way
pub fn read(raw: &str) -> AgentRes {
    let s = crate::brain::json_latex_fix(raw);
    let (a, b) = (s.find('{'), s.rfind('}'));
    let v = a.zip(b).filter(|(a, b)| a < b).and_then(|(a, b)| serde_json::from_str::<Value>(&s[a..=b]).ok());
    if let Some(v) = v {
        return AgentRes::Ok(json!({"do": v["do"].as_array().cloned().unwrap_or_default(), "reply": v["reply"].as_str().unwrap_or("").trim()}));
    }
    // cut off: the actions that were finished
    let acts: Vec<Value> = rx!(r#"\{[^{}]*"a"\s*:[^{}]*\}"#).find_iter(&s).filter_map(|m| serde_json::from_str(m.as_str()).ok()).collect();
    if acts.is_empty() {
        AgentRes::Err("the answer came out garbled. Ask me once more".into())
    } else {
        AgentRes::Ok(json!({"do": acts, "reply": ""}))
    }
}

/// a message with more than one job in it ("... and ..., then ...")
pub fn many(q: &str) -> bool {
    if q.chars().count() > 500 || q.contains("=>") || q.contains(" = ") {
        return false;
    }
    let low = q.to_lowercase();
    let parts = rx!(r"[,;.!\n]+\s+|\s+(?:and|then|also|plus|\+|&)\s+").split(&low);
    let verb = rx!(r"^(?:(?:and|then|also|plus|please|pls|plz|can you|can u|could you|could u|will you|i want you to|i need you to|hey|ok|okay|zenko|just|now|after that|pls can you)\s+)*(move|push|shift|reschedule|postpone|delay|change|make|create|add|put|plan|schedule|block|start|begin|lock|delete|remove|cancel|clear|remind|quiz|test me|play|pause|stop|resume|open|launch|set|tick|mark|search|look up|google|find|show|explain|teach|give me|do a|take a|remember|save)\b");
    parts.filter(|p| verb.is_match(p.trim())).count() >= 2
}

// ---- checks -------------------------------------------------------------------------------------------------------
fn same_word(a: &str, b: &str) -> bool {
    let n = a.chars().count().min(b.chars().count());
    a == b || (n >= 3 && (a.starts_with(b) || b.starts_with(a)))
}

/// does the message really mean this item? ("history reminder" isn't "print EE draft")
pub fn means(msg: &str, label: &str) -> bool {
    let low = msg.to_lowercase();
    if rx!(r"\b(it|that|this|them|those|these|everything|all|both|first|last|next|other|one|rest|\d+)\b").is_match(&low) && !rx!(r"\b(?:delete|remove|cancel|clear|move|push|shift)\s+(?:my|the)\s+\w+").is_match(&low) {
        return true;
    }
    let (m, l) = (words(msg), words(label));
    if l.iter().any(|a| m.iter().any(|b| same_word(a, b))) {
        return true;
    }
    let sub = |s: &str| crate::watch::classify_subject(s, &Value::Null).0;
    sub(label).is_some_and(|a| sub(msg) == Some(a))
}

/// "03:00" for "at 3" is the afternoon
pub fn fix_time(t: &str, msg: &str) -> Option<String> {
    let t = parse_clock(t)?;
    let h: i64 = t[..2].parse().ok()?;
    let low = msg.to_lowercase();
    if (1..=6).contains(&h) && !rx!(r"\b(?:am|a\.m|morning|midnight|dawn|early)\b|\d\s?am\b").is_match(&low) && !low.contains(&format!("0{h}:")) {
        return Some(format!("{:02}{}", h + 12, &t[2..]));
    }
    Some(t)
}

/// the message says which day
pub fn names_day(msg: &str) -> bool {
    rx!(r"(?i)\b(?:yesterday|tomorrow|tmrw?|tmrow|tonight|today|mon|tues?|wed(?:nes)?|thu(?:rs)?|fri|sat(?:ur)?|sun|(?:mon|tues|wednes|thurs|fri|satur|sun)days?|next|week(?:end|days?)?|month|days?|daily|every|\d{1,2}(?:st|nd|rd|th)|\d{1,2}[/.-]\d{1,2}|\d{4}-\d\d-\d\d|jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)\b").is_match(msg)
}

/// small models like to set reminders and plans nobody asked for
pub fn wanted(act: &str, msg: &str) -> bool {
    let advice = rx!(r"(?i)\b(?:what|which|how|where|when)\b.{0,30}\b(?:should|do|can|could|would|shall) i\b|\bshould i\b|\bwhat (?:now|next)\b|\badvice\b").is_match(msg);
    let orders = rx!(r"(?i)\b(?:add|plan|put|schedule|move|shift|push|start|begin|set|delete|remove|cancel|clear|remind|book|block|lock|make|reschedule|change|finish(?:ed)?|done|tick)\b").is_match(msg);
    match act {
        "remind" => rx!(r"(?i)\b(?:re-?mind(?:er|ers|s)?|remember to|forget|nudge|ping|alert|alarm|wake me|tell me (?:to|at|when)|let me know|note|to-?do|emas?|list)\b").is_match(msg),
        "plan" | "exam" | "start_session" | "lock_in" | "move" | "delete" | "done" | "stop" | "pause" | "break" => orders || !advice,
        _ => true,
    }
}

pub fn has_clock(msg: &str) -> bool {
    rx!(r"(?i)\b\d{1,2}(?:[:.]\d\d)?\s?(?:am|pm)?\b|\b(?:noon|midday|midnight|morning|afternoon|evening|tonight|night|half past|quarter|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|o'?clock|hour|later|earlier)\b").is_match(msg)
}

/// the minutes when the message says how long, else None (the model likes to make one up)
pub fn said_minutes(m: i64, msg: &str) -> Option<i64> {
    if !(1..=600).contains(&m) {
        return None;
    }
    let low = msg.to_lowercase();
    let nums: Vec<i64> = rx!(r"\d+").find_iter(&low).filter_map(|x| x.as_str().parse().ok()).collect();
    (nums.contains(&m) || rx!(r"\b(?:an? hour|half an? hour|half hour|hour and a half|hours?|hrs?|\d+h|quarter of an hour|(?:ten|fifteen|twenty|thirty|forty|fifty|sixty|ninety)(?:[ -]five)? ?min)").is_match(&low)).then_some(m)
}

fn cap(s: &str) -> String {
    let s = s.trim();
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default().chars().take(90).collect()
}

fn st<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}

/// "Sun 03 Jan", "today", "tomorrow"
fn day_words(day: i64, today: i64) -> String {
    match day - today {
        0 => "today".into(),
        1 => "tomorrow".into(),
        _ => crate::lifechat::a_d_b(day),
    }
}

fn tt_same(a: &Value, b: &Value) -> bool {
    ["task", "start", "date", "daily", "plan", "mins"].iter().all(|k| a[*k] == b[*k])
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// one action's outcome
enum Did {
    /// done; the line to show
    Ok(String),
    /// it is under way, its own answer comes later
    Soon(String),
    No(String),
}

impl Companion {
    pub fn agent_on(&self) -> bool {
        self.cfg.b("agent_on", false) && self.cfg.b("llm_enabled", true)
    }

    fn today_day(&self) -> i64 {
        parse_iso(&crate::today_iso()).unwrap_or(0)
    }

    /// what can be moved, ticked off or deleted
    pub fn agent_items(&self) -> Vec<Item> {
        let today = self.today_day();
        let mut out = vec![];
        let mut seen: Vec<usize> = vec![];
        for d in 0..14 {
            let ds = iso(today + d);
            for i in tt_today(&self.tt, &ds) {
                let it = &self.tt[i];
                if seen.contains(&i) || tt_done(it, &ds) || seen.len() >= 16 {
                    continue;
                }
                seen.push(i);
                let rep = if truthy(&it["daily"]) { ", every day" } else if truthy(&it["repeat"]) { ", repeats" } else { "" };
                let day = match d { 0 => "today".to_string(), _ => format!("{} {ds}", &crate::lifechat::a_d_b(today + d)[..3]) };
                out.push(Item { id: format!("T{}", seen.len()), what: What::Tt(it.clone()), label: st(it, "task").into(),
                                when: format!("{day} {} {} min{rep}", st(it, "start"), it["mins"].as_i64().unwrap_or(30)) });
            }
        }
        let now = unix_now();
        for (n, e) in self.ema_active().iter().take(12).enumerate() {
            let daily = if e["repeat"] == "daily" { ", every day" } else { "" };
            out.push(Item { id: format!("R{}", n + 1), what: What::Ema(st(e, "id").into()), label: st(e, "text").into(),
                            when: format!("{}{daily}", crate::ema::ema_when(e["at"].as_f64(), now, false)) });
        }
        for (n, d) in self.upcoming_deadlines(14).into_iter().enumerate() {
            out.push(Item { id: format!("D{}", n + 1), label: st(&d, "title").into(), when: format!("{} {}", st(&d, "date"), st(&d, "time")).trim().into(), what: What::Due(d) });
        }
        out
    }

    /// what the brain is told: the days, the plan, what was said before, what she remembers
    pub fn agent_context(&self, items: &[Item], about: &str) -> String {
        let today = self.today_day();
        let day = |d: i64| format!("{} {}", &crate::lifechat::a_d_b(d)[..3], iso(d));
        let (_, _, _, h, m, _) = crate::local_now();
        let list = |c: char| {
            let v: Vec<String> = items.iter().filter(|i| i.id.starts_with(c)).map(|i| format!("[{}] {}, {}", i.id, i.label, i.when)).collect();
            if v.is_empty() { "none".into() } else { v.join("; ") }
        };
        let now = match (&self.session, &self.brk) {
            (_, Some(b)) => format!("on a break, {} min left", crate::session::mins((b.planned - b.elapsed).max(0.0))),
            (Some(s), _) => format!("session \u{201c}{}\u{201d} {}, {} min left", s.task, if s.paused { "paused" } else { "running" },
                                    crate::session::mins((s.planned - s.elapsed).max(0.0))),
            _ => "no session running".into(),
        };
        let mut c = format!("Dates: today is {} {h:02}:{m:02}. {}.\nNow: {now}.\nTimetable: {}\n{}Reminders: {}{}\nExams and deadlines: {}",
                            day(today), (1..8).map(|d| day(today + d)).collect::<Vec<_>>().join(", "), list('T'),
                            crate::memory::PRIV.0, list('R'), crate::memory::PRIV.1, list('D'));
        let prof = self.user_profile_text();
        if !prof.is_empty() {
            c += &format!("\n{}", crate::session::clip(&prof, 500));
        }
        let m = self.memory_brief(about, 500);
        if !m.is_empty() {
            c += &format!("\n{m}");
        }
        for (a, b) in self.smart.talk.iter().rev().take(2).rev() {
            c += &format!("\nEarlier the student said: {a}\nYou answered: {b}");
        }
        c
    }

    pub fn agent_ask(&mut self, now: f64, q: &str, many: bool) {
        if self.bstate.llm_busy {
            self.chat_line(now, "Fox", "One thing at a time, please - still thinking!");
            return;
        }
        self.bstate.llm_busy = true;
        self.chat_line(now, "Fox", "(thinking...)");
        self.set_mood(now, "happy", 1.5);
        let items = self.agent_items();
        let job = AgentJob { ctx: self.agent_context(&items, q), items, q: q.into(), model: self.brain_model(), many,
                             private: rx!(r"(?i)\bremind|\bema\b").is_match(q) };
        self.jobs.push(crate::brainflow::Job::Smart(Box::new(crate::smart::SmartJob::Agent(job))));
    }

    /// what comes before every other answer in the chat: a yes or no she waits for, "undo", her memory, and messages with
    /// several jobs. Some(answer), or None and `smart.pending` holds the message when the brain should have it
    pub(crate) fn smart_first(&mut self, now: f64, q: &str) -> Option<String> {
        let low = q.to_lowercase();
        let low = low.trim().trim_matches(|c: char| matches!(c, '.' | '!' | '?' | '~' | ' '));
        let plain = rx!(r"^(?:(?:hey|hi|ok|okay|zenko|please|pls|can you|could you)[, ]+)*").replace(low, "").to_string();
        if let Some((_, t)) = &self.smart.ask {
            let fresh = now - t < 300.0;
            if fresh && rx!(r"^(?:yes|y|yep|yeah|yea|ya|sure|ok|okay|do it|go ahead|confirm|delete (?:it|them)|yes please|yup)\b").is_match(low) && low.chars().count() < 30 {
                return Some(self.agent_answer(now, true));
            }
            if fresh && rx!(r"^(?:no|n|nope|nah|don'?t|cancel|stop|never ?mind|keep (?:it|them)|leave (?:it|them))\b").is_match(low) && low.chars().count() < 30 {
                return Some(self.agent_answer(now, false));
            }
            self.smart.ask = None;
        }
        if self.quiz.is_some() {
            return None;
        }
        if self.agent_on() && rx!(r"^(?:undo|undo (?:that|it|this|the last (?:one|thing|change))|put (?:it|that|everything) back)$").is_match(&plain) {
            return Some(self.agent_undo(now));
        }
        if self.memory_on() {
            if rx!(r"^(?:what|tell me what|show me what|show) (?:do |did )?(?:you |u )?(?:remember|know|learn(?:ed)?)(?: about me)?(?: so far)?$|^(?:open |show )?(?:my |your )?memory$|^what have (?:i told you|you learn(?:ed|t))(?: about me)?$").is_match(&plain) {
                self.later(now + 0.3, Later::Command("open_mind:memory".into()));
                return Some(self.memory_text());
            }
            if rx!(r"^(?:forget|erase|delete|wipe|clear) (?:everything|all)(?: (?:you|u) (?:know|remember|learned))?(?: (?:about|of) me)?$|^(?:erase|wipe|clear|delete) (?:your|my|ur) memory$").is_match(&plain)
                && !rx!(r"^(?:delete|clear) (?:everything|all)$").is_match(&plain) {
                return Some(self.hold(now, Ask::ForgetAll, "Forget everything I know about you? Goals, weak topics, mistakes, facts and how you type. This can't be undone."));
            }
            if let Some(m) = rx!(r"^forget (?:that |about )?(.+)$").captures(&plain)
                && let Some(r) = self.memory_forget(&m[1]) {
                return Some(r);
            }
            let mut new = vec![];
            for (k, t) in crate::memory::notice(q) {
                if self.remember(k, &t, "you told me") {
                    new.push(match k { Kind::Goal => format!("your goal: {t}"), _ => format!("{t} is a weak spot") });
                }
            }
            self.smart.noted = new;
        }
        if self.cfg.b("recall_on", false)
            && let Some(x) = crate::recall::asked(q) {
            return Some(self.find_mine(now, &x, true));
        }
        if self.agent_on() && many(q) {
            self.smart.pending = Some((q.to_string(), true));
        }
        None
    }

    /// shows a question with Yes and No in her bubble; the chat takes "yes" and "no" too
    pub(crate) fn hold(&mut self, now: f64, a: Ask, question: &str) -> String {
        let all = matches!(a, Ask::ForgetAll);
        self.smart.ask = Some((a, now));
        self.events.push(Ev::Say { text: question.into(), secs: 60.0,
                                   choices: vec![(if all { "Yes, forget it all" } else { "Yes, delete" }.into(), "agent_yes".into()), ("No, keep it".into(), "agent_no".into())] });
        format!("{question} (yes / no)")
    }

    /// the answer to `hold`
    pub fn agent_answer(&mut self, now: f64, yes: bool) -> String {
        let Some((a, _)) = self.smart.ask.take() else { return "There's nothing to decide right now~".into() };
        if !yes {
            return "Okay~ I kept it all.".into();
        }
        match a {
            Ask::ForgetAll => {
                self.memory_erase_all();
                "Poof~ all forgotten. We start fresh!".into()
            }
            Ask::Again(q) => {
                self.smart.undo = Some(self.snap(&q));
                self.smart.sure = true;
                let r = self.answer_local(now, &q, (0, 0)).unwrap_or_else(|| "Hmm, that one isn't there any more.".into());
                self.smart.sure = false;
                r + "\n(Say \u{201c}undo\u{201d} to get it back.)"
            }
            Ask::Actions(acts, items, q) => {
                let s = self.snap(&q);
                let mut lines = vec![];
                for a in &acts {
                    if let Some(it) = items.iter().find(|i| i.id == st(a, "id")) {
                        lines.push(match self.erase_item(now, it) {
                            true => format!("\u{2713} Deleted \u{201c}{}\u{201d}", it.label),
                            false => format!("\u{2717} \u{201c}{}\u{201d} isn't there any more", it.label),
                        });
                    }
                }
                self.smart.undo = Some(s);
                lines.join("\n") + "\n(Say \u{201c}undo\u{201d} to get it back.)"
            }
        }
    }

    pub(crate) fn snap(&self, what: &str) -> Snap {
        let l = self.life_now();
        Snap { tt: self.tt.clone(), due: load_deadlines(), ema: l["ema"].clone(), cards: l["cards"].clone(), what: what.into() }
    }

    pub(crate) fn put_back(&mut self, s: Snap) {
        self.tt = s.tt;
        save_tt(&self.tt);
        let mut d = s.due;
        save_deadlines(&mut d);
        let (e, c) = (s.ema, s.cards);
        self.life_do(|l| {
            for (k, v) in [("ema", e), ("cards", c)] {
                if !v.is_null() {
                    l[k] = v;
                }
            }
        });
    }

    pub fn agent_undo(&mut self, now: f64) -> String {
        match self.smart.undo.take() {
            Some(s) => {
                let w = crate::session::clip(&s.what, 60);
                self.put_back(s);
                self.later(now + 0.2, Later::PlanMaybe);
                format!("Kon! Your plan, reminders and cards are back to how they were before \u{201c}{w}\u{201d}.")
            }
            None => "There's nothing to undo~ I can undo the last change I made to your plan, reminders or deadlines.".into(),
        }
    }

    /// a quick chat command that deletes something waits for a yes: it is tried, and when things are gone it is put back
    /// and asked about
    pub(crate) fn sure_first(&mut self, now: f64, q: &str, run: impl FnOnce(&mut Self) -> Option<String>) -> Option<String> {
        let low = q.to_lowercase();
        if !self.agent_on() || self.smart.sure || !rx!(r"\b(?:delete|remove|cancel|clear|wipe|erase|drop|take down|get rid of|scrap)\b").is_match(&low) {
            return run(self);
        }
        let s = self.snap(q);
        let ev = self.events.len();
        let r = run(self);
        let t = self.snap(q);
        let n = |v: &Value| v.as_array().map_or(0, |a| a.len());
        let gone_in = |a: &[Value], b: &[Value], k: &str| -> Vec<String> {
            let mut left: Vec<&str> = b.iter().map(|x| st(x, k)).collect();
            a.iter().filter_map(|x| match left.iter().position(|y| *y == st(x, k)) {
                Some(i) => { left.remove(i); None }
                None => Some(st(x, k).to_string()),
            }).collect()
        };
        let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();
        let mut gone = vec![];
        if t.tt.len() < s.tt.len() {
            gone.extend(gone_in(&s.tt, &t.tt, "task"));
        }
        if t.due.len() < s.due.len() {
            gone.extend(gone_in(&s.due, &t.due, "title"));
        }
        if n(&t.ema) < n(&s.ema) {
            gone.extend(gone_in(&arr(&s.ema), &arr(&t.ema), "text"));
        }
        if n(&t.cards) < n(&s.cards) {
            gone.push(format!("{} flashcards", n(&s.cards) - n(&t.cards)));
        }
        if gone.is_empty() {
            return r;
        }
        self.events.truncate(ev);
        self.put_back(s);
        let list = gone.iter().take(4).map(|g| format!("\u{201c}{}\u{201d}", crate::session::clip(g, 50))).collect::<Vec<_>>().join(", ");
        let more = if gone.len() > 4 { format!(" and {} more", gone.len() - 4) } else { String::new() };
        Some(self.hold(now, Ask::Again(q.into()), &format!("Delete {list}{more}?")))
    }

    /// the one day a message names
    fn day_said(&self, msg: &str) -> Option<String> {
        let low = msg.to_lowercase();
        let w: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).collect();
        let today = self.today_day();
        let mut d: Vec<i64> = vec![];
        for x in &w {
            d.extend(match *x {
                "today" | "tonight" => Some(0),
                "tomorrow" | "tmrw" | "tmr" | "tmrow" => Some(1),
                _ => (x.len() >= 3).then(|| (0..7).find(|n| {
                    let n = crate::lifechat::a_d_b(today + n)[..3].to_lowercase();
                    *x == n || (x.ends_with("day") && x.starts_with(&n))
                })).flatten(),
            });
        }
        d.dedup();
        if d.len() == 1 { Some(iso(today + d[0])) } else { None }
    }

    fn on_day(&self, i: &Item, day: &str) -> bool {
        match &i.what {
            What::Tt(v) => !tt_today(std::slice::from_ref(v), day).is_empty(),
            What::Ema(id) => self.ema_active().iter().find(|e| e["id"] == id.as_str()).and_then(|e| e["at"].as_f64())
                .is_some_and(|t| { let (y, m, d) = crate::civil_from_days_pub((t as i64 + crate::local_offset_pub()).div_euclid(86400)); format!("{y:04}-{m:02}-{d:02}") == day }),
            What::Due(v) => st(v, "date") == day,
        }
    }

    fn erase_item(&mut self, now: f64, it: &Item) -> bool {
        match &it.what {
            What::Tt(v) => {
                let n = self.tt.len();
                if let Some(i) = self.tt.iter().position(|x| tt_same(x, v)) {
                    self.tt.remove(i);
                    save_tt(&self.tt);
                }
                self.tt.len() < n
            }
            What::Ema(id) => {
                let had = self.ema_active().iter().any(|e| e["id"] == id.as_str());
                self.ema_remove(id);
                had
            }
            What::Due(v) => {
                let mut d = load_deadlines();
                let n = d.len();
                d.retain(|x| !(x["title"] == v["title"] && x["date"] == v["date"] && x["id"] == v["id"]));
                let hit = d.len() < n;
                if hit {
                    save_deadlines(&mut d);
                    self.later(now + 0.2, Later::PlanMaybe);
                }
                hit
            }
        }
    }

    /// the brain has answered
    pub(crate) fn agent_done(&mut self, now: f64, j: AgentJob, r: AgentRes) {
        self.bstate.llm_busy = false;
        let noted = std::mem::take(&mut self.smart.noted);
        let msg = match r {
            AgentRes::NoBrain | AgentRes::Err(_) => {
                let local = if j.many { self.sure_first(now, &j.q, |s| s.answer_local(now, &j.q, (0, 0))) } else { None };
                match (local, r) {
                    (Some(m), _) => m,
                    _ if !noted.is_empty() => format!("Kon! I'll remember {}.", noted.join(" and ")),
                    (None, AgentRes::Err(e)) => format!("My smart brain couldn't answer: {e}."),
                    _ => self.lookup_or_fallback(now, &j.q, true),
                }
            }
            AgentRes::Ok(v) => self.agent_do(now, &j, v["do"].as_array().cloned().unwrap_or_default(), st(&v, "reply")),
        };
        self.smart.talk.push((crate::session::clip(&j.q, 200), crate::session::clip(&msg.replace('\n', " "), 260)));
        let n = self.smart.talk.len();
        self.smart.talk.drain(..n.saturating_sub(4));
        let asking = self.smart.ask.as_ref().is_some_and(|a| a.1 == now);
        self.chat_line(now, "Fox", &msg);
        if !asking {
            let first = crate::mdtext::md_plain(&msg).split('\n').next().unwrap_or("").to_string();
            self.say(&first, 12.0);
        }
        self.set_mood(now, "happy", 2.0);
        self.events.push(Ev::Beep { kind: "hello".into(), variety: false });
    }

    /// does the actions that are safe, holds the deletes, and tells what really happened
    pub fn agent_do(&mut self, now: f64, j: &AgentJob, acts: Vec<Value>, reply: &str) -> String {
        let before = self.snap(&j.q);
        let acts: Vec<Value> = acts.into_iter().filter(|a| wanted(st(a, "a"), &j.q)).collect();
        let (mut ok, mut soon, mut no, mut del) = (vec![], vec![], vec![], vec![]);
        let mut seen: Vec<Value> = vec![];
        for a in acts.iter().take(10) {
            if seen.contains(a) {
                continue;
            }
            seen.push(a.clone());
            if st(a, "a") == "delete" {
                match j.items.iter().find(|i| i.id == st(a, "id")) {
                    Some(it) if means(&j.q, &it.label) => del.push((a.clone(), it.clone())),
                    _ => no.push("I couldn't find that one in your plan, so I deleted nothing".to_string()),
                }
                continue;
            }
            match self.agent_one(now, j, a, &acts) {
                Did::Ok(s) => ok.push(s),
                Did::Soon(s) => soon.push(s),
                Did::No(s) => no.push(s),
            }
        }
        // "clear everything tomorrow": only that day's, whatever the brain picked
        if del.len() > 1
            && let Some(day) = self.day_said(&j.q) {
            let (on, off): (Vec<_>, Vec<_>) = del.drain(..).partition(|(_, i)| self.on_day(i, &day));
            del = if on.is_empty() { off } else { on };
        }
        let after = self.snap("");
        if after.tt != before.tt || after.due != before.due || after.ema != before.ema {
            self.smart.undo = Some(before);
        }
        // her own words only when they can't claim something that didn't happen
        let fits = !reply.is_empty() && (acts.is_empty() || (no.is_empty() && soon.is_empty() && !reply.chars().any(|c| c.is_ascii_digit())));
        let mut out = vec![];
        if fits && del.is_empty() {
            out.push(reply.to_string());
        } else if !ok.is_empty() && no.is_empty() {
            out.push(if ok.len() > 1 { "Kon! All done~" } else { "Kon! Done~" }.into());
        } else if !ok.is_empty() {
            out.push("I did part of it~".into());
        }
        out.extend(ok.iter().map(|s| format!("\u{2713} {s}")));
        out.extend(soon.iter().cloned());
        out.extend(no.iter().map(|s| format!("\u{2717} {s}.")));
        if !del.is_empty() {
            let list = del.iter().map(|(_, i)| format!("\u{201c}{}\u{201d} ({})", crate::session::clip(&i.label, 50), i.when)).collect::<Vec<_>>();
            let q = if list.len() == 1 { format!("Delete {}?", list[0]) } else { format!("Delete these {}? {}", list.len(), list.join(", ")) };
            let (a, i): (Vec<Value>, Vec<Item>) = del.into_iter().unzip();
            out.push(self.hold(now, Ask::Actions(a, i, j.q.clone()), &q));
        }
        if out.is_empty() {
            out.push(if reply.is_empty() { "Ne~? I'm not sure what you'd like. Say it another way?".into() } else { reply.into() });
        }
        out.join("\n")
    }

    /// another block at that time: " (that overlaps “Chem”)"
    fn clash(&self, day: &str, start: &str, mins: i64, me: Option<usize>) -> String {
        let m = |s: &str| s.get(..2).and_then(|h| h.parse::<i64>().ok()).unwrap_or(0) * 60 + s.get(3..5).and_then(|h| h.parse::<i64>().ok()).unwrap_or(0);
        let (a, b) = (m(start), m(start) + mins);
        tt_today(&self.tt, day).into_iter().filter(|i| Some(*i) != me).map(|i| &self.tt[i])
            .find(|it| { let s = m(st(it, "start")); s < b && a < s + it["mins"].as_i64().unwrap_or(30) })
            .map(|it| format!(" (it overlaps \u{201c}{}\u{201d})", crate::session::clip(st(it, "task"), 40))).unwrap_or_default()
    }

    fn agent_one(&mut self, now: f64, j: &AgentJob, a: &Value, all: &[Value]) -> Did {
        let q = j.q.as_str();
        let today = self.today_day();
        let (_, _, _, h, mi, _) = crate::local_now();
        let now_hm = format!("{h:02}:{mi:02}");
        let mins = a["minutes"].as_i64().and_then(|m| said_minutes(m, q));
        let s = |k: &str| st(a, k).to_string();
        let day_of = |t: &str| parse_iso(t.get(..10).unwrap_or(t));
        match st(a, "a") {
            "start_session" => {
                if let Some(x) = &self.session {
                    return Did::No(format!("A session is already running (\u{201c}{}\u{201d}). Say \u{201c}stop\u{201d} first", crate::session::clip(&x.task, 40)));
                }
                let t = cap(&s("task"));
                let t = if t.is_empty() { "Focus session".into() } else { t };
                let m = mins.unwrap_or(self.cfg.f("last_minutes", 25.0) as i64).clamp(1, 240);
                self.start_session(now, &t, m as f64);
                Did::Ok(format!("Started {m} min on \u{201c}{t}\u{201d}"))
            }
            "lock_in" => {
                let m = mins.unwrap_or_else(|| (self.cfg.f("lockin_minutes", 50.0) as i64).max(1)).clamp(1, 240);
                let t = cap(&s("task"));
                let named = !t.is_empty() && !rx!(r"(?i)^(?:lock[ -]?in|focus|study|session)\b").is_match(&t);
                if self.session.is_none() && named && self.cfg.b("lockin_session", true) {
                    self.start_session(now, &t, m as f64);
                }
                match self.lockin_start(now, Some(m), false) {
                    Some(_) => Did::Ok(format!("Lock-in is on for {m} min{}", if named { format!(": {t}") } else { String::new() })),
                    None => Did::No("The lock-in didn't start".into()),
                }
            }
            "pause" | "resume" => {
                let p = st(a, "a") == "pause";
                match &self.session {
                    None => Did::No(format!("There's no session to {}", st(a, "a"))),
                    Some(x) if x.paused == p => Did::Ok(if p { "It's paused already" } else { "It's running already" }.into()),
                    Some(_) => {
                        self.toggle_pause();
                        Did::Ok(if p { "Paused your session" } else { "Your session runs again" }.into())
                    }
                }
            }
            "stop" => {
                if self.lockin.is_some() {
                    self.lockin_stop(now, false, true);
                }
                if self.session.is_none() {
                    return Did::No("There's no session to stop".into());
                }
                self.end_session(now, false);
                Did::Ok("Stopped your session".into())
            }
            "break" => {
                let m = mins.or(a["minutes"].as_i64().filter(|m| (1..=60).contains(m))).unwrap_or(self.cfg.f("break_minutes", 5.0) as i64).clamp(1, 120);
                // "a session, then a break": after it, not now
                let first = all.iter().position(|x| x == a).unwrap_or(0);
                if all[..first].iter().any(|x| matches!(st(x, "a"), "start_session" | "lock_in")) && self.session.is_some() {
                    self.smart.break_after = Some(m);
                    return Did::Ok(format!("A {m} min break comes right after it"));
                }
                self.start_break(now, Some(m));
                Did::Ok(format!("Break started: {m} min"))
            }
            "plan" => {
                let t = cap(&s("task"));
                let Some(start) = fix_time(st(a, "time"), q) else {
                    return Did::No(format!("What time should I put \u{201c}{t}\u{201d}?"));
                };
                let mut d = day_of(st(a, "date")).filter(|_| names_day(q)).unwrap_or(today);
                if t.is_empty() {
                    return Did::No("What should I plan?".into());
                }
                let daily = truthy(&a["daily"]) && rx!(r"(?i)\b(every|daily|each)\b").is_match(q);
                if d < today {
                    return Did::No(format!("{} is in the past, so I didn't plan \u{201c}{t}\u{201d}", crate::lifechat::a_d_b(d)));
                }
                if d == today && start < now_hm && !daily {
                    if rx!(r"(?i)\b(?:today|tonight|now)\b").is_match(q) {
                        return Did::No(format!("{start} has passed already today, so I didn't plan \u{201c}{t}\u{201d}"));
                    }
                    d += 1;
                }
                let m = mins.unwrap_or(45);
                let hit = self.clash(&iso(d), &start, m, None);
                self.tt.push(json!({"start": start, "mins": m, "task": t, "daily": daily, "date": iso(d), "done": []}));
                save_tt(&self.tt);
                Did::Ok(format!("Planned \u{201c}{t}\u{201d} {} at {start}, {m} min{hit}", if daily { "every day".into() } else { day_words(d, today) }))
            }
            "move" => self.agent_move(now, j, a, all, mins),
            "done" => {
                let Some(it) = j.items.iter().find(|i| i.id == st(a, "id")).filter(|i| means(q, &i.label)).cloned() else {
                    return Did::No("I couldn't find that one to tick off".into());
                };
                match &it.what {
                    What::Tt(v) => {
                        let Some(i) = self.tt.iter().position(|x| tt_same(x, v)) else { return Did::No("That one isn't there any more".into()) };
                        let ds = if truthy(&v["daily"]) || truthy(&v["repeat"]) { iso(today) } else { st(v, "date").to_string() };
                        self.tt_mark_day(now, i, true, &ds);
                    }
                    What::Ema(id) => self.ema_mark(id, true),
                    What::Due(v) => {
                        let mut d = load_deadlines();
                        for x in d.iter_mut().filter(|x| x["title"] == v["title"] && x["date"] == v["date"]) {
                            x["done"] = json!(true);
                        }
                        save_deadlines(&mut d);
                        self.later(now + 0.2, Later::PlanMaybe);
                    }
                }
                Did::Ok(format!("Ticked off \u{201c}{}\u{201d}", it.label))
            }
            "remind" => {
                let t = s("text");
                if t.is_empty() {
                    return Did::No("What should I remind you about?".into());
                }
                let w = s("when");
                let w = if rx!(r"^\d{1,2}:\d\d$").is_match(&w) { fix_time(&w, q).unwrap_or(w) } else { w };
                // "2027-01-03 08:00": a real date, which the chat's own reader doesn't take
                let when = match rx!(r"^(\d{4}-\d\d-\d\d)(?:[ T]+(\d{1,2}:\d\d))?").captures(&w) {
                    Some(c) => parse_iso(&c[1]).map(|d| {
                        let hm = c.get(2).and_then(|x| fix_time(x.as_str(), q)).unwrap_or_else(|| "09:00".into());
                        (d * 86400 + hm[..2].parse::<i64>().unwrap_or(9) * 3600 + hm[3..].parse::<i64>().unwrap_or(0) * 60 - crate::local_offset_pub()) as f64
                    }),
                    None => None,
                };
                let (txt, at, rep) = match when {
                    Some(at) => (t.clone(), Some(at), None),
                    None => {
                        let (_, at, rep) = crate::ema::ema_parse(&format!("x {w}"), unix_now());
                        (t.clone(), at, rep)
                    }
                };
                // "remind me at 7pm" is the next 7 pm, whatever day the brain made of it
                let at = at.map(|a| {
                    let day = |x: f64| (x as i64 + crate::local_offset_pub()).div_euclid(86400);
                    let near = a - (day(a) - day(unix_now())) as f64 * 86400.0;
                    if day(a) > day(unix_now()) && !names_day(q) && has_clock(q) && near > unix_now() { near } else { a }
                });
                if at.is_some_and(|a| a < unix_now() - 60.0) {
                    return Did::No(format!("That time has passed already, so I didn't set \u{201c}{t}\u{201d}"));
                }
                let e = self.ema_add(&txt, at, rep);
                Did::Ok(format!("Reminder: \u{201c}{}\u{201d}, {}", st(&e, "text"), crate::ema::ema_when(at, unix_now(), false)))
            }
            "exam" => {
                let t = cap(&s("task"));
                let Some(d) = day_of(st(a, "date")) else { return Did::No(format!("When is \u{201c}{t}\u{201d}?")) };
                if d < today {
                    return Did::No(format!("{} is in the past, so I didn't add \u{201c}{t}\u{201d}", crate::lifechat::a_d_b(d)));
                }
                if load_deadlines().iter().any(|x| st(x, "title").eq_ignore_ascii_case(&t) && st(x, "date") == iso(d)) {
                    return Did::Ok(format!("\u{201c}{t}\u{201d} is already on {}", crate::lifechat::a_d_b(d)));
                }
                let tm = if has_clock(q) { parse_clock(st(a, "time")).unwrap_or_default() } else { String::new() };
                self.add_deadline(now, &t, &iso(d), &tm, None, "typed");
                Did::Ok(format!("Added \u{201c}{t}\u{201d} on {}{}", crate::lifechat::a_d_b(d), if tm.is_empty() { tm } else { format!(" at {tm}") }))
            }
            k @ ("cards" | "quiz") => {
                let t = s("topic");
                if t.is_empty() {
                    return Did::No("Which topic?".into());
                }
                let n = if k == "quiz" { 6 } else { a["count"].as_i64().filter(|n| *n > 0).unwrap_or(8).clamp(1, 20) };
                self.make_cards(&t, n as usize, k == "quiz");
                Did::Soon(if k == "quiz" { format!("Making you a quiz on {t}. It starts in a moment~") } else { format!("Making {n} flashcard{} on {t}. I'll tell you when they're in your deck~", plural(n as usize)) })
            }
            "teach" => {
                let qn = s("question");
                let qn = if qn.chars().count() < 4 { q.to_string() } else { qn };
                let sid = self.subject_in(&qn.to_lowercase()).or_else(|| crate::watch::classify_subject(&format!("{qn} {q}"), &self.life_now()["subj_words"]).0);
                Did::Soon(self.nb_ask_chat(now, sid, &qn, "answer"))
            }
            "find" => {
                let x = s("query");
                Did::Soon(self.find_mine(now, &x, true))
            }
            "search" | "weather" => {
                let (kind, arg) = if st(a, "a") == "search" {
                    let x = s("query");
                    ("search", crate::lookup::WebArg::Search(if x.is_empty() { q.into() } else { x }, q.into(), false))
                } else { ("weather", crate::lookup::WebArg::Text(s("city"))) };
                Did::Soon(self.start_web(now, kind, arg))
            }
            "music" => {
                let x = s("query");
                let l = x.to_lowercase();
                let (d, arg) = match l.as_str() {
                    "pause" | "stop" | "off" => ("pause", None),
                    "next" | "skip" => ("next", None),
                    "previous" | "back" => ("previous", None),
                    _ => ("play", Some(x.as_str())),
                };
                Did::Soon(self.music(now, d, arg).unwrap_or_else(|| "On it...".into()))
            }
            "open" => {
                let x = s("name");
                Did::Soon(self.app_route(now, &format!("open {x}")).unwrap_or_else(|| "Open what?".into()))
            }
            "screen" => {
                let x = s("question");
                Did::Soon(self.ask_screen(if x.is_empty() { q } else { &x }))
            }
            "remember" => {
                let t = s("text");
                if t.is_empty() || !self.memory_on() {
                    return Did::No("My memory is switched off (right-click me > Zenko's mind > Memory)".into());
                }
                let k = Kind::of(st(a, "kind"));
                self.remember(k, &t, "you told me");
                Did::Ok(format!("I'll remember: {}", t.trim_end_matches('.')))
            }
            other => Did::No(format!("I don't know how to do \u{201c}{}\u{201d} yet", crate::session::clip(other, 20))),
        }
    }

    fn agent_move(&mut self, now: f64, j: &AgentJob, a: &Value, all: &[Value], mins: Option<i64>) -> Did {
        let q = j.q.as_str();
        let today = self.today_day();
        let Some(it) = j.items.iter().find(|i| i.id == st(a, "id")).filter(|i| means(q, &i.label)).cloned() else {
            return Did::No("I couldn't find that one in your plan, so I moved nothing".into());
        };
        let day = a["date"].as_str().and_then(|d| parse_iso(d.get(..10).unwrap_or(d)));
        // a time the message doesn't have, or that belongs to another action, was made up
        let shared = matches!(it.what, What::Due(_)) && all.iter().any(|x| x != a && st(x, "time") == st(a, "time") && !st(a, "time").is_empty());
        let time = if has_clock(q) && !shared { a["time"].as_str().and_then(|t| fix_time(t, q)) } else { None };
        if day.is_some_and(|d| d < today) {
            return Did::No(format!("{} is in the past, so \u{201c}{}\u{201d} stays where it is", crate::lifechat::a_d_b(day.unwrap()), it.label));
        }
        if day.is_none() && time.is_none() && mins.is_none() {
            return Did::No(format!("When should \u{201c}{}\u{201d} be?", it.label));
        }
        match &it.what {
            What::Tt(v) => {
                let Some(i) = self.tt.iter().position(|x| tt_same(x, v)) else { return Did::No("That one isn't there any more".into()) };
                let rep = truthy(&v["daily"]) || truthy(&v["repeat"]);
                let x = &mut self.tt[i];
                if let Some(t) = &time {
                    x["start"] = json!(t);
                }
                if let Some(m) = mins {
                    x["mins"] = json!(m);
                }
                if let Some(d) = day.filter(|_| !rep) {
                    x["date"] = json!(iso(d));
                }
                // a block the planner made would be planned again: from now on it is yours
                if let Some(o) = x.as_object_mut().filter(|o| o.get("plan").is_some_and(truthy)) {
                    o.shift_remove("plan");
                }
                let (ds, start, m) = (st(x, "date").to_string(), st(x, "start").to_string(), x["mins"].as_i64().unwrap_or(30));
                save_tt(&self.tt);
                let hit = self.clash(&if rep { crate::today_iso() } else { ds.clone() }, &start, m, Some(i));
                let d = if rep { "every time".into() } else { parse_iso(&ds).map(|d| day_words(d, today)).unwrap_or_default() };
                Did::Ok(format!("\u{201c}{}\u{201d} is now {d} at {start}, {m} min{hit}", it.label))
            }
            What::Ema(id) => {
                let Some(e) = self.ema_active().into_iter().find(|e| e["id"] == id.as_str()) else { return Did::No("That reminder isn't there any more".into()) };
                let off = crate::local_offset_pub();
                let was = e["at"].as_f64().map(|t| t as i64 + off);
                let d = day.or(was.map(|w| w.div_euclid(86400))).unwrap_or(today);
                let secs = match &time {
                    Some(t) => t[..2].parse::<i64>().unwrap_or(9) * 3600 + t[3..].parse::<i64>().unwrap_or(0) * 60,
                    None => was.map(|w| w.rem_euclid(86400)).unwrap_or(9 * 3600),
                };
                let mut at = (d * 86400 + secs - off) as f64;
                if at < unix_now() && day.is_none() {
                    at += 86400.0;
                }
                if at < unix_now() {
                    return Did::No(format!("That time has passed, so \u{201c}{}\u{201d} stays where it is", it.label));
                }
                self.ema_rewrite(id, &it.label, Some(at), e["repeat"] == "daily");
                self.z23_after_change();
                Did::Ok(format!("Reminder \u{201c}{}\u{201d} is now {}", it.label, crate::ema::ema_when(Some(at), unix_now(), false)))
            }
            What::Due(v) => {
                let mut items = load_deadlines();
                let Some(x) = items.iter_mut().find(|x| x["title"] == v["title"] && x["date"] == v["date"]) else { return Did::No("That deadline isn't there any more".into()) };
                if day.is_none() && time.is_none() {
                    return Did::No(format!("When should \u{201c}{}\u{201d} be?", it.label));
                }
                if let Some(d) = day {
                    x["date"] = json!(iso(d));
                }
                if let Some(t) = &time {
                    x["time"] = json!(t);
                }
                let (ds, tm) = (st(x, "date").to_string(), st(x, "time").to_string());
                save_deadlines(&mut items);
                self.later(now + 0.2, Later::PlanMaybe);
                let d = parse_iso(&ds).map(crate::lifechat::a_d_b).unwrap_or(ds);
                Did::Ok(format!("\u{201c}{}\u{201d} is now due {d}{}", it.label, if tm.is_empty() { tm } else { format!(" at {tm}") }))
            }
        }
    }
}
