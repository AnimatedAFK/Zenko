//! What happens when the offline chat doesn't know (zenko.py FoxBuddy ask_llm / llm_worker / poll_llm / run_action,
//! lookup_or_fallback, start_web / do_research / web_worker / poll_web, ZenkoExtras web_job / quiz_start, Zenko's
//! add_reminder action). The slow parts are `Job`s: the window side runs each on a thread (`Job::run`) and hands the
//! result back with `Companion::job_done`, like zenko.py's worker threads and its 250 ms queue polls.

use crate::brain::{self, json_latex_fix, ollama_json, parse_brain, pick_model};
use crate::lookup::{self, WebArg};
use crate::{Companion, Ev};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::OnceLock;

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).unwrap())
    }};
}

/// a slow job for a thread
#[derive(Clone, Debug)]
pub enum Job {
    /// web_worker(kind, arg, unit) with do_research's settings
    Web { kind: String, arg: WebArg, unit: String, learn: bool, model: Option<String>, intro: String },
    /// llm_worker(text, ctx, model, hist)
    Llm { text: String, ctx: String, model: String, hist: Vec<Value> },
    /// web_job / quiz_start lambdas: "define:<word>", "translate:<code>:<src>:<Title>:<text>", "quiz_start:<topic>"
    Cmd { cmd: String, model: Option<String> },
    /// nb_ask's job (nb_answer)
    Nb(Box<crate::nbbrain::NbJob>),
    /// chat_image's job
    Shot(Box<crate::eyes::ShotJob>),
    /// ask_screen's job
    Screen(Box<crate::eyes::ScreenJob>),
    /// src_add / src_run's job
    Src(Box<crate::sources::SrcJob>),
    /// brain_pull's job (the model's name)
    Pull(String),
    /// import_files' job
    Files(Box<crate::files::FilesJob>),
    /// gym_food_add's online lookup
    Food(Box<crate::food::FoodJob>),
    /// "summarise that file"
    Sum(Box<crate::filetalk::SumJob>),
    /// flashcards from a notes file
    Cards(Box<crate::filetalk::CardsJob>),
    /// (Rust) the smart fox's jobs (smart.rs)
    Smart(Box<crate::smart::SmartJob>),
}

#[derive(Clone, Debug)]
pub enum JobOut {
    Web(Result<String, String>),
    /// ("none", text) | ("err", message) | ("ok", (text, raw))
    Llm(String, String, String),
    Reply(Result<String, String>),
    Quiz(Result<(String, Vec<(String, String)>), String>),
    Nb(Box<crate::nbbrain::NbJob>, crate::nbbrain::NbRes),
    Shot(crate::eyes::ShotRes),
    Screen(String, crate::eyes::ScreenRes),
    Files(crate::files::FilesRes),
    Pull(String, Result<String, String>),
    Src(crate::sources::SrcRes),
    Food(Box<crate::food::FoodJob>, crate::food::FoodRes),
    CardsFile(crate::filetalk::CardsRes),
    Smart(Box<crate::smart::SmartOut>),
}

fn rand_pick(rng: &mut zenko_sound::mt::PyRandom, v: &[&str]) -> String {
    rng.choice(v).to_string()
}

impl Job {
    /// runs on a background thread
    pub fn run(self) -> JobOut {
        match self {
            Job::Web { kind, arg, unit, learn, model, intro } => JobOut::Web(web_worker(&kind, &arg, &unit, learn, model, intro)),
            Job::Llm { text, ctx, model, hist } => llm_worker(&text, &ctx, &model, hist),
            Job::Nb(j) => {
                let r = crate::nbbrain::nb_answer(&j);
                JobOut::Nb(j, r)
            }
            Job::Smart(j) => JobOut::Smart(Box::new(j.run())),
            Job::Food(j) => {
                let r = crate::food::food_job(&j);
                JobOut::Food(j, r)
            }
            Job::Sum(j) => JobOut::Reply(crate::filetalk::sum_job(&j)),
            Job::Cards(j) => JobOut::CardsFile(crate::filetalk::cards_job(&j)),
            Job::Src(j) => JobOut::Src(crate::sources::src_job(&j)),
            Job::Pull(n) => {
                let r = crate::pull::pull_run(&n);
                JobOut::Pull(n, r)
            }
            Job::Files(j) => JobOut::Files(crate::files::files_job(&j)),
            Job::Shot(j) => JobOut::Shot(crate::eyes::shot_answer(&j)),
            Job::Screen(j) => JobOut::Screen(j.model.clone(), crate::eyes::screen_answer(&j)),
            Job::Cmd { cmd, model } => {
                if let Some(w) = cmd.strip_prefix("define:") {
                    return JobOut::Reply(lookup::define_word(w));
                }
                if let Some(r) = cmd.strip_prefix("translate:") {
                    let mut p = r.splitn(4, ':');
                    let (code, scode, dt, txt) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
                    return JobOut::Reply(crate::web::translate_text(txt, code, scode).map(|(out, roman, eng)| {
                        let extra = if !roman.is_empty() && roman.to_lowercase() != out.to_lowercase() { format!("\n({roman})") } else { String::new() };
                        format!("\u{201c}{}\u{201d} in {dt}:\n{out}{extra}\n({eng})", crate::session::clip(txt, 60))
                    }));
                }
                if let Some(t) = cmd.strip_prefix("quiz_start:") {
                    return JobOut::Quiz(quiz_job(t, model.as_deref()));
                }
                JobOut::Reply(Err(format!("Uu~ that didn't work ({cmd}).")))
            }
        }
    }
}

/// do_research's work for web_worker
fn do_research(query: &str, question: &str, explicit: bool, learn: bool, model: Option<String>, intro: String) -> Result<String, String> {
    if !explicit
        && let Some(old) = lookup::fact_recall(question, 12.0 * 3600.0) {
        return Ok(old + "\n(Ehehe~ I looked this up earlier, so I remembered it!)");
    }
    let m = model.and_then(|w| pick_model(&brain::ollama_models().unwrap_or_default(), &w));
    let (ans, src) = lookup::research(query, Some(question), m.as_deref(), brain::text("FOX_VOICE"))?;
    let out = lookup::research_text(&ans, &src, &intro);
    if learn {
        lookup::fact_store(question, &out);
    }
    Ok(out)
}

fn web_worker(kind: &str, arg: &WebArg, unit: &str, learn: bool, model: Option<String>, intro: String) -> Result<String, String> {
    let text = |a: &WebArg| match a { WebArg::Text(s) => s.clone(), WebArg::Search(q, _, _) => q.clone(), WebArg::Convert(..) => String::new() };
    match kind {
        "weather" => lookup::weather_text(&text(arg), unit),
        "time" => lookup::time_text(&text(arg)),
        "news" => lookup::news_text(&text(arg)),
        "convert" => match arg {
            WebArg::Convert(a, f, t) => lookup::convert_text(*a, f, t),
            _ => Err("Something went wrong with that lookup (bad convert).".into()),
        },
        _ => match arg {
            WebArg::Search(q, question, explicit) => do_research(q, question, *explicit, learn, model, intro),
            WebArg::Text(q) => do_research(q, q, true, learn, model, intro),
            WebArg::Convert(..) => Err("Something went wrong with that lookup.".into()),
        },
    }
}

fn llm_worker(text: &str, ctx: &str, model: &str, hist: Vec<Value>) -> JobOut {
    let Some(names) = brain::brain_names() else { return JobOut::Llm("none".into(), text.into(), String::new()) };
    if names.is_empty() {
        if crate::ollama::is_modern() {
            return JobOut::Llm("err".into(), format!("{}.", crate::ollama::NO_MODEL), String::new());
        }
        return JobOut::Llm("err".into(), "Ollama is running but has no model yet. Open Command Prompt and run:  ollama pull llama3.2:3b".into(), String::new());
    }
    let mut model = model.to_string();
    if !names.contains(&model) {
        let base = model.split(':').next().unwrap_or("").to_string();
        model = names.iter().find(|n| n.split(':').next() == Some(base.as_str())).unwrap_or(&names[0]).clone();
    }
    let mut msgs = vec![json!({"role": "system", "content": format!("{}\n\nContext: {ctx}", brain::text("BRAIN_PROMPT"))})];
    msgs.extend(hist);
    msgs.push(json!({"role": "user", "content": text}));
    match ollama_json("/api/chat", Some(json!({"model": model, "messages": msgs, "stream": false, "format": "json", "online": true,
                                               "options": {"temperature": 0.2, "num_predict": 300}})), 180.0) {
        Ok(j) => JobOut::Llm("ok".into(), text.into(), j["message"]["content"].as_str().unwrap_or("").to_string()),
        Err(e) if crate::ollama::is_modern() => JobOut::Llm("err".into(), format!("My smart brain couldn't answer: {e}."), String::new()),
        Err(e) => JobOut::Llm("err".into(), format!("The smart brain had a problem ({e})."), String::new()),
    }
}

fn quiz_job(topic: &str, model: Option<&str>) -> Result<(String, Vec<(String, String)>), String> {
    let (title, mut text) = lookup::wiki_long(topic, 6000).map_err(|e| e.to_string())?;
    if text.chars().count() < 400 {
        let (res, _) = lookup::search_results(topic, 3);
        for r in res.iter().take(2) {
            text += &format!("\n{}", lookup::page_text(&r.url, 7000).1);
        }
    }
    let mut cards: Vec<(String, String)> = vec![];
    let names = if model.is_some() { brain::brain_names() } else { None };
    if let (Some(names), Some(model)) = (names.filter(|n| !n.is_empty()), model) {
        let m = pick_model(&names, model).unwrap_or_default();
        let prompt = format!("Make 6 short study flashcards about '{topic}' from this text. Reply as JSON {{\"cards\":[{{\"q\":\"question\",\"a\":\"short answer (1-4 words)\"}}]}}.\n\n{}",
                             text.chars().take(5000).collect::<String>());
        if let Ok(j) = ollama_json("/api/chat", Some(json!({"model": m, "stream": false, "format": "json", "online": true,
                                                           "options": {"temperature": 0.4, "num_predict": 700},
                                                           "messages": [{"role": "user", "content": prompt}]})), 120.0)
            && let Ok(v) = serde_json::from_str::<Value>(&json_latex_fix(j["message"]["content"].as_str().unwrap_or("{}"))) {
            let s = |v: &Value| match v { Value::String(s) => s.trim().to_string(), o => crate::squarelink::py_dumps(o) };
            cards = v["cards"].as_array().cloned().unwrap_or_default().iter()
                .filter(|c| crate::plan::truthy(&c["q"]) && crate::plan::truthy(&c["a"])).take(6).map(|c| (s(&c["q"]), s(&c["a"]))).collect();
        }
    }
    let title = title.filter(|t| !t.is_empty());
    if cards.len() < 3 {
        cards = lookup::make_flashcards(title.as_deref().unwrap_or(topic), &text, 6);
    }
    if cards.is_empty() {
        return Err(format!("Uu~ I couldn't make flashcards on '{topic}'. Try a more specific topic?"));
    }
    Ok((title.unwrap_or_else(|| topic.to_string()), cards))
}

const FALLBACK: [&str; 3] = ["Uu~ I only know focus things. Type 'help' to see what I can do~kon!",
                             "Auu... I'm a small fox with a small brain. Try 'help'!",
                             "Hmm hmm~ not sure about that one. Try 'help', or 'tip' for a focus tip, ne~?"];

/// the brain state that lives on the companion (llm_busy, llm_hist, _llm_text, web_busy)
#[derive(Default, Clone, Debug)]
pub struct BrainState {
    pub llm_busy: bool,
    pub web_busy: bool,
    pub hist: Vec<Value>,
    pub llm_text: String,
}

impl Companion {
    /// user_profile_text()
    pub fn user_profile_text(&self) -> String {
        let c = &self.cfg;
        let mut bits = vec![];
        let g = |k: &str| c.s(k, "").trim().to_string();
        if !g("user_name").is_empty() {
            bits.push(format!("The user's name is {}.", g("user_name")));
        }
        if !g("user_role").is_empty() {
            bits.push(format!("They are: {}.", g("user_role")));
        }
        if !g("user_studying").is_empty() {
            bits.push(format!("They are working on / studying: {}.", g("user_studying")));
        }
        if !g("user_goals").is_empty() {
            bits.push(format!("Their goals: {}.", g("user_goals")));
        }
        if !g("user_notes").is_empty() {
            bits.push(format!("Other things they told you: {}", g("user_notes").chars().take(600).collect::<String>()));
        }
        let fb = self.facts_for_brain();
        if !fb.is_empty() {
            bits.push(fb);
        }
        bits.join(" ")
    }

    /// facts_for_brain()
    pub fn facts_for_brain(&self) -> String {
        let life = self.life_now();
        let mut bits: Vec<String> = life["facts"].as_object().map(|f| f.iter().map(|(k, v)| {
            format!("{k}: {}", match v { Value::String(s) => s.clone(), o => o.to_string() })
        }).collect()).unwrap_or_default();
        let notes = life["notes"].as_array().cloned().unwrap_or_default();
        bits.extend(notes.iter().skip(notes.len().saturating_sub(6)).map(|n| n.as_str().unwrap_or("").to_string()));
        if bits.is_empty() { String::new() } else { format!("Things the user told you about themselves: {}.", bits.join("; ")) }
    }

    /// llm_context()
    pub fn llm_context(&self) -> String {
        let ctx = match &self.session {
            Some(s) => format!("A focus session is running: {}, {} min left.", s.task, crate::session::mins((s.planned - s.elapsed).max(0.0))),
            None => "No focus session is running.".into(),
        };
        let ld = crate::watch::load_learned();
        let learned = if self.cfg.b("learn_habits", true) && ld["sessions"].as_array().is_some_and(|a| !a.is_empty()) {
            crate::chat::learned_summary().replace('\n', " ")
        } else { String::new() };
        let al = if self.cfg.b("learn_style", true) { crate::chat::shorthand_aliases() } else { vec![] };
        let talk = if al.is_empty() { String::new() } else {
            format!("The user's shorthand: {}.", al.iter().skip(al.len().saturating_sub(10)).map(|(a, b)| format!("{a} = {b}")).collect::<Vec<_>>().join(", "))
        };
        let (_, _, _, h, m, _) = crate::local_now();
        format!("{}{} {ctx} Today's timetable: {}. Time now: {h:02}:{m:02}. {} {talk}", self.user_profile_text(), { let m = self.memory_brief("", 400); if m.is_empty() { m } else { format!(" {m}") } }, self.tt_text().replace('\n', "; "),
                if learned.is_empty() { String::new() } else { format!("What Zenko has learned about the user: {learned}") })
    }

    pub fn can_auto_search(&self) -> bool {
        self.cfg.b("web_enabled", true) && self.cfg.b("auto_search", true)
    }

    /// lookup_or_fallback(q, brain_hint)
    pub fn lookup_or_fallback(&mut self, now: f64, q: &str, brain_hint: bool) -> String {
        if self.can_auto_search() && lookup::wants_lookup(q) {
            let m = self.start_web(now, "search", WebArg::Search(q.into(), q.into(), false));
            let why = if brain_hint { crate::ollama::why() } else { String::new() };
            return if why.is_empty() { m } else { format!("{m}\n(My smart brain can't help yet: {why}.)") };
        }
        let mut m = rand_pick(&mut self.brain.rng, &FALLBACK);
        if brain_hint || !self.cfg.b("llm_enabled", true) {
            let why = crate::ollama::why();
            if brain_hint && !why.is_empty() {
                m += &format!("\n(My smart brain can't help yet: {why}.)");
            } else {
                m += brain::text("NO_BRAIN");
            }
        }
        m
    }

    /// ask_llm(text): nothing offline understood it
    pub fn ask_llm(&mut self, now: f64, text: &str) {
        if !self.cfg.b("llm_enabled", true) {
            let m = self.lookup_or_fallback(now, text, false);
            self.chat_line(now, "Fox", &m);
            return;
        }
        if self.agent_on() {
            let many = self.smart.pending.take().is_some_and(|p| p.1);
            self.agent_ask(now, text, many);
            return;
        }
        if self.bstate.llm_busy {
            self.chat_line(now, "Fox", "One thing at a time, please - still thinking!");
            return;
        }
        self.bstate.llm_busy = true;
        self.chat_line(now, "Fox", "(thinking...)");
        self.set_mood(now, "happy", 1.5);
        let model = { let m = self.cfg.s("llm_model", ""); if m.is_empty() { "llama3.2:3b".to_string() } else { m } };
        let ctx = self.llm_context();
        self.jobs.push(Job::Llm { text: text.into(), ctx, model, hist: self.bstate.hist.clone() });
    }

    /// start_web(kind, arg)
    pub fn start_web(&mut self, now: f64, kind: &str, arg: WebArg) -> String {
        if !self.cfg.b("web_enabled", true) {
            return "Internet lookups are switched off. Right-click me > Internet lookups to turn them on.".into();
        }
        if self.bstate.web_busy {
            return "One lookup at a time, please - still fetching!".into();
        }
        let mut arg = arg;
        if kind == "weather" || kind == "time" {
            if let WebArg::Text(a) = &arg
                && a.is_empty() {
                let c = self.cfg.s("home_city", "Basseterre");
                if c.is_empty() {
                    return "Which city? Try 'weather in Paris' or 'home city Paris'.".into();
                }
                arg = WebArg::Text(c);
            }
        }
        let mut explicit = true;
        if kind == "search" {
            if let WebArg::Text(t) = &arg {
                arg = WebArg::Search(t.clone(), t.clone(), true);
            }
            if let WebArg::Search(q, _, e) = &arg {
                if q.trim().is_empty() {
                    return "Search for what? Try 'search black holes'.".into();
                }
                explicit = *e;
            }
        }
        self.bstate.web_busy = true;
        self.set_mood(now, "happy", 1.5);
        let model = if self.cfg.b("llm_enabled", true) {
            Some({ let m = self.cfg.s("llm_model", ""); if m.is_empty() { "llama3.2:3b".to_string() } else { m } })
        } else { None };
        let mut intro = String::new();
        // do_research's intro (random.choice in the worker in zenko.py); none when it answers from memory
        let recalled = !explicit && matches!(&arg, WebArg::Search(_, qn, _) if lookup::fact_recall(qn, 12.0 * 3600.0).is_some());
        if kind == "search" && !recalled {
            intro = if explicit { rand_pick(&mut self.brain.rng, &["Kon! Yatta, I found it~", "Kon kon~ here's what I found!"]) } else {
                rand_pick(&mut self.brain.rng, &["Kon! I didn't know that, so I sniffed around the web~", "Uwaa~ I had to look that one up! Here's what I found, kon:"])
            };
        }
        self.jobs.push(Job::Web { kind: kind.into(), arg, unit: self.cfg.s("temp_unit", "C"), learn: self.cfg.b("learn_habits", true), model, intro });
        if kind == "search" {
            return if !explicit {
                rand_pick(&mut self.brain.rng, &["Hmm hmm~ I don't know that one yet! Let me sniff around the web...",
                                                 "Ne~ I don't know that yet... let me search the web, kon!"])
            } else {
                rand_pick(&mut self.brain.rng, &["Kon! Searching the web and reading the top pages~", "Fumu fumu~ let me look that up, kon!"])
            };
        }
        "Looking that up...".into()
    }

    /// web_job(cmd, intro): a lookup on a thread, its answer by fox_reply
    pub fn web_job(&mut self, _now: f64, cmd: String, intro: &str) -> String {
        if !self.cfg.b("web_enabled", true) {
            return "Internet lookups are off. Turn them on in Settings (or right-click me) and ask again~".into();
        }
        self.jobs.push(Job::Cmd { cmd, model: None });
        intro.to_string()
    }

    /// quiz_start(topic)
    pub fn quiz_start(&mut self, _now: f64, topic: &str) -> String {
        if !self.cfg.b("web_enabled", true) {
            return "Internet lookups are off, so I can't fetch flashcards. Turn them on in Settings~".into();
        }
        let model = if self.cfg.b("llm_enabled", true) { Some(self.cfg.s("llm_model", "")) } else { None };
        self.jobs.push(Job::Cmd { cmd: format!("quiz_start:{topic}"), model: model.filter(|m| !m.is_empty()) });
        format!("Kon kon~ making flashcards on '{topic}'... (one moment)")
    }

    /// the window side takes the jobs to run them on threads
    pub fn take_jobs(&mut self) -> Vec<Job> {
        std::mem::take(&mut self.jobs)
    }

    /// poll_llm / poll_web / web_job's done: a job's answer
    pub fn job_done(&mut self, now: f64, out: JobOut) {
        match out {
            JobOut::Nb(j, r) => self.nb_finish(now, &j, r),
            JobOut::Smart(o) => self.smart_done(now, *o),
            JobOut::Food(j, r) => self.food_done(now, &j, r),
            JobOut::Files(r) => self.files_done(now, r),
            JobOut::Pull(n, r) => self.pull_fin(now, &n, r),
            JobOut::CardsFile(r) => self.cards_file_done(now, r),
            JobOut::Src(r) => self.src_done(now, r),
            JobOut::Shot(r) => self.shot_finish(now, r),
            JobOut::Screen(m, r) => self.screen_finish(now, &m, r),
            JobOut::Web(r) => {
                self.bstate.web_busy = false;
                let (msg, err) = match r {
                    Ok(m) => (m, false),
                    Err(e) => (crate::chat::fox_voice(&e, "sad", false, self.cfg.f("voice_level", 1.0) as i64, &mut self.brain.rng), true),
                };
                self.chat_line(now, "Fox", &msg);
                self.say(msg.split('\n').next().unwrap_or(""), 14.0);
                self.set_mood(now, "happy", 2.0);
                self.events.push(Ev::Beep { kind: if err { "sad" } else { "hello" }.into(), variety: false });
            }
            JobOut::Llm(kind, a, raw) => {
                self.bstate.llm_busy = false;
                let msg = match kind.as_str() {
                    "none" => self.lookup_or_fallback(now, &a, true),
                    "err" => a.clone(),
                    _ => {
                        let d = parse_brain(&raw);
                        self.bstate.hist.push(json!({"role": "user", "content": a}));
                        self.bstate.hist.push(json!({"role": "assistant", "content": raw}));
                        let n = self.bstate.hist.len();
                        self.bstate.hist.drain(..n.saturating_sub(6));
                        self.bstate.llm_text = a.clone();
                        let act = py_str_or(&d["action"], "chat").to_lowercase();
                        let reply = py_text(&d["reply"]);
                        if act == "chat" && self.can_auto_search() && lookup::wants_lookup(&a)
                            && rx!(r"(?i)not sure|don'?t know|do not know|no idea|can'?t (?:browse|access|check)|cannot (?:browse|access)|as of my|my (?:knowledge|training)|real[- ]time|i'?m unable|not able to").is_match(&reply) {
                            self.start_web(now, "search", WebArg::Search(a.clone(), a.clone(), false))
                        } else {
                            self.run_action(now, &d["action"], &d["args"], &d["reply"])
                        }
                    }
                };
                self.chat_line(now, "Fox", &msg);
                let first = crate::mdtext::md_plain(&msg).split('\n').next().unwrap_or("").to_string();
                self.say(&first, 12.0);
                self.set_mood(now, "happy", 2.0);
                self.events.push(Ev::Beep { kind: if kind == "err" { "sad" } else { "hello" }.into(), variety: false });
            }
            JobOut::Reply(r) => {
                let m = r.unwrap_or_else(|e| e);
                self.fox_reply(now, &m);
            }
            JobOut::Quiz(r) => match r {
                Err(e) => self.fox_reply(now, &e),
                Ok((title, cards)) => {
                    let first = cards[0].0.clone();
                    let n = cards.len();
                    self.quiz = Some(crate::lifechat::Quiz { cards: cards.into_iter().map(|(q, a)| json!({"q": q, "a": a})).collect(), i: 0, score: 0,
                                                             topic: title.clone(), t: crate::unix_now(), srs: None, saved: None });
                    self.fox_reply(now, &format!("Kon! {n} flashcards on {title}. Type your answer, or 'hint', 'skip', 'stop quiz'.\n\nQ1/{n}: {first}"));
                }
            },
        }
    }

    /// run_action(act, args, reply): what the brain asked for (Zenko's add_reminder, then FoxBuddy's)
    pub fn run_action(&mut self, now: f64, act: &Value, args: &Value, reply: &Value) -> String {
        let act = py_str_or(act, "chat").to_lowercase().trim().to_string();
        let empty = json!({});
        let args = if args.is_object() { args } else { &empty };
        let reply = py_str_or(reply, "").trim().to_string();
        let or = |r: &str, d: String| if r.is_empty() { d } else { r.to_string() };
        let num = |v: &Value, d: i64| -> i64 {
            match v {
                Value::Number(n) => n.as_f64().map(|f| f.trunc() as i64).unwrap_or(d),
                Value::String(s) => s.trim().parse::<f64>().map(|f| if f.is_finite() { f.trunc() as i64 } else { d }).unwrap_or(d),
                Value::Bool(b) => *b as i64,
                _ => d,
            }
        };
        let sarg = |k: &str| -> String { if crate::plan::truthy(&args[k]) { py_text(&args[k]) } else { String::new() } };
        if act == "add_reminder" {
            let (txt, at, rep) = crate::ema::ema_parse(&format!("{} {}", sarg("text"), sarg("when")), crate::unix_now());
            if txt.is_empty() {
                return or(&reply, "What should I remind you about?".into());
            }
            let e = self.ema_add(&txt, at, rep);
            let t = e["text"].as_str().unwrap_or("").to_string();
            return if at.is_some() {
                format!("Hung an ema: \u{201c}{t}\u{201d} \u{b7} {}. I'll say it out loud then~", crate::ema::ema_when(at, crate::unix_now(), false))
            } else {
                format!("Hung an ema: \u{201c}{t}\u{201d} (anytime).")
            };
        }
        if act == "start_session" {
            if self.session.is_some() {
                return "A session is already running. Say 'stop' first.".into();
            }
            let t0 = sarg("task");
            let task: String = { let t = if t0.is_empty() { "Focus session".to_string() } else { t0 }; let t: String = t.trim().chars().take(60).collect(); if t.is_empty() { "Focus session".into() } else { t } };
            let m = num(&args["minutes"], self.cfg.f("last_minutes", 25.0) as i64).clamp(1, 240);
            let cap = { let mut c = task.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
            self.start_session(now, &cap, m as f64);
            return or(&reply, format!("Started {m} min on \u{201c}{task}\u{201d}. Go!"));
        }
        if act == "add_item" {
            let st = crate::tt::parse_clock(&sarg("time"));
            let task = sarg("task").trim().to_string();
            let (Some(st), false) = (st, task.is_empty()) else {
                return or(&reply, "I couldn't work out the time or the task. Try: add 4pm study 45".into());
            };
            let day = crate::plan::parse_iso(&crate::today_iso()).unwrap_or(0) + if crate::plan::truthy(&args["tomorrow"]) { 1 } else { 0 };
            let ln = num(&args["minutes"], 30).clamp(1, 480);
            let cap = { let mut c = task.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
            self.tt.push(json!({"start": st, "mins": ln, "task": cap, "daily": crate::plan::truthy(&args["daily"]), "date": crate::plan::iso(day), "done": []}));
            crate::tt::save_tt(&self.tt);
            return or(&reply, format!("Added {st} \u{2013} {task} ({ln} min)."));
        }
        let direct = [("show_timetable", "timetable"), ("time_left", "time left"), ("next", "next"), ("stats", "stats"),
                      ("pause", "pause"), ("resume", "resume"), ("stop", "stop")];
        if let Some((_, q)) = direct.iter().find(|(k, _)| *k == act) {
            return self.answer_local(now, q, (0, 0)).unwrap_or_else(|| or(&reply, "Done.".into()));
        }
        if act == "break" {
            let m = num(&args["minutes"], 0);
            let m = if m == 0 { self.cfg.f("break_minutes", 5.0) as i64 } else { m };
            self.start_break(now, Some(m));
            return format!("Break started: {m} min. I'll wake you when it's over.");
        }
        if act == "music" {
            let d0 = sarg("do").to_lowercase();
            let mut d = if d0.is_empty() { "play".to_string() } else { d0 };
            if d == "volume" {
                let v = num(&args["volume"], 50).to_string();
                return self.music(now, "volume", Some(&v)).unwrap_or_else(|| "On it...".into());
            }
            if d == "stop" || d == "off" {
                d = "pause".into();
            }
            if !["play", "pause", "next", "previous", "now"].contains(&d.as_str()) {
                d = "play".into();
            }
            let qy = sarg("query");
            return self.music(now, &d, if d == "play" { Some(&qy) } else { None }).unwrap_or_else(|| "On it...".into());
        }
        if act == "open_app" {
            return self.open_app(&sarg("name"));
        }
        if act == "deadlines" {
            return self.deadline_route(now, "what's due").unwrap_or(reply);
        }
        if act == "add_deadline" {
            let ds: String = py_text(&args["date"]).chars().take(10).collect();
            let Some(d) = crate::plan::parse_iso(&ds).filter(|&d| crate::plan::iso(d) == ds) else {
                return "When is it? e.g. 'add exam renal 12 Dec'.".into();
            };
            let t0 = sarg("title");
            let title = if t0.trim().is_empty() { "Deadline".to_string() } else { t0.trim().to_string() };
            let tm = py_text(&args["time"]);
            let tm = if rx!(r"^\d\d:\d\d$").is_match(&tm) { tm } else { String::new() };
            self.add_deadline(now, &title, &crate::plan::iso(d), &tm, None, "typed");
            return format!("Added: {title} on {} ({}).", crate::lifechat::a_d_b(d), crate::study::when_text(&crate::plan::iso(d), crate::plan::parse_iso(&crate::today_iso()).unwrap_or(0)));
        }
        if act == "screen" {
            let qq = { let q = sarg("question"); if q.is_empty() { "What is on my screen?".to_string() } else { q } };
            return self.ask_screen(&qq);
        }
        if act == "notes" {
            let d0 = sarg("do").to_lowercase();
            let mut d = if d0.is_empty() { "list".to_string() } else { d0 };
            if d == "list" {
                return self.notes_route(now, "notes").unwrap_or_default();
            }
            if !["show", "summary", "quiz", "ask"].contains(&d.as_str()) {
                d = "summary".into();
            }
            return self.notes_llm(now, &d, &sarg("name"), &sarg("question"));
        }
        if ["weather", "time", "news", "search", "convert"].contains(&act.as_str()) {
            let arg = match act.as_str() {
                "convert" => {
                    let amt = match &args["amount"] {
                        Value::Number(n) => n.as_f64(),
                        Value::String(s) => s.trim().parse().ok(),
                        Value::Bool(b) => Some(*b as i64 as f64),
                        _ => None,
                    };
                    let Some(amt) = amt else { return or(&reply, "Try: convert 100 usd to eur".into()) };
                    WebArg::Convert(amt, sarg("from"), sarg("to"))
                }
                "news" => WebArg::Text(sarg("topic").trim().to_string()),
                "search" => {
                    let lt = self.bstate.llm_text.clone();
                    let q0 = sarg("query");
                    WebArg::Search(if q0.is_empty() { lt.clone() } else { q0 }.trim().to_string(), lt, false)
                }
                _ => WebArg::Text(sarg("city").trim().to_string()),
            };
            self.start_web(now, &act, arg);
            return or(&reply, "Checking...".into());
        }
        or(&reply, rand_pick(&mut self.brain.rng, &FALLBACK))
    }
}

/// str(v or default)
fn py_str_or(v: &Value, d: &str) -> String {
    if crate::plan::truthy(v) { py_text(v) } else { d.to_string() }
}

/// str(v) the way Python prints it
pub(crate) fn py_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True".into() } else { "False".into() },
        Value::Number(n) => {
            if n.is_f64() { crate::bookgen::py_repr(n.as_f64().unwrap()) } else { n.to_string() }
        }
        o => crate::squarelink::py_dumps(o),
    }
}
