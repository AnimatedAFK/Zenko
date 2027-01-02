//! The smart fox: what the PC can run, several actions from one message, memory, and the yes before a delete. The brain
//! is a stand-in here; the real models were tried by hand (see PROGRESS.md).
use serde_json::{Value, json};
use std::sync::Mutex;
use zenko_desktop::agent::{self, AgentRes};
use zenko_desktop::brainflow::{Job, JobOut};
use zenko_desktop::memory::{self, Kind};
use zenko_desktop::pcfit::{self, Pc};
use zenko_desktop::smart::{SmartJob, SmartOut};
use zenko_desktop::{Cfg, Companion, Ev, plan, recall};

static LOCK: Mutex<()> = Mutex::new(());
const NOW: f64 = 1798889760.0; // Sat 2027-01-02 11:36 UTC

fn fox(name: &str) -> (std::sync::MutexGuard<'static, ()>, Companion) {
    let g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join(format!("zk_smart_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    unsafe { std::env::set_var("APPDATA", &d); std::env::set_var("TZ", "UTC") };
    zenko_desktop::set_fake_now(Some(NOW));
    recall::reset(true);
    let mut f = Companion::new(Cfg::from(json!({"agent_on": true, "memory_on": true, "recall_on": true, "web_enabled": false})), 1.0, 1000.0);
    f.tt = vec![json!({"task": "Bio: enzymes", "start": "14:00", "mins": 45, "date": "2027-01-02", "daily": false, "done": []}),
                json!({"task": "Chem: equilibrium", "start": "17:30", "mins": 60, "date": "2027-01-02", "daily": false, "done": []}),
                json!({"task": "Math: integration", "start": "10:00", "mins": 60, "date": "2027-01-03", "daily": false, "done": []})];
    zenko_desktop::tt::save_tt(&f.tt);
    f.ema_add("print EE draft", Some(NOW + 72000.0), None);
    f.add_deadline(0.0, "Psych IA draft", "2027-01-11", "", None, "typed");
    (g, f)
}

/// sends a message and answers for the brain
fn talk(f: &mut Companion, q: &str, acts: Value, reply: &str) -> String {
    f.jobs.clear();
    if f.chat_send(10.0, q, (0, 0)) != zenko_desktop::chat::Sent::Answered {
        f.brain_fallback(10.0);
    }
    for j in f.take_jobs() {
        if let Job::Smart(s) = j
            && let SmartJob::Agent(a) = *s {
            f.job_done(11.0, JobOut::Smart(Box::new(SmartOut::Agent(a, AgentRes::Ok(json!({"do": acts, "reply": reply}))))));
            break;
        }
    }
    f.chat_log.last().unwrap().1.clone()
}

fn id(f: &Companion, label: &str) -> String {
    f.agent_items().iter().find(|i| i.label.contains(label)).unwrap_or_else(|| panic!("{label}")).id.clone()
}

#[test]
fn the_brain_fits_the_pc() {
    let g = 1_073_741_824.0;
    let pc = |ram: f64, disk: f64, gpu: Option<(&str, f64)>| Pc { ram: ram * g, free: ram * g * 0.6, cores: 8, gpu: gpu.map(|x| (x.0.into(), x.1 * g)), disk: disk * g };
    let m = |p: &Pc| pcfit::choose(p).map(|c| c.model);
    assert_eq!(m(&pc(15.7, 300.0, None)), Some("qwen3.5:4b")); // the user's laptop
    assert_eq!(m(&pc(15.7, 300.0, Some(("NVIDIA GeForce RTX 4060", 8.0)))), Some("qwen3.5:9b"));
    assert_eq!(m(&pc(7.8, 300.0, None)), Some("qwen3.5:2b"));
    assert_eq!(m(&pc(3.9, 300.0, None)), Some("qwen3.5:0.8b"));
    assert_eq!(m(&pc(15.7, 6.5, None)), Some("qwen3.5:2b"));
    assert!(pcfit::choose(&pc(15.7, 6.5, None)).unwrap().why.contains("free"));
    assert_eq!(m(&pc(15.7, 2.0, None)), None);
    let mut low = pc(15.7, 300.0, None);
    low.free = 2.0 * g;
    assert!(pcfit::choose(&low).unwrap().warn.contains("2.0 GB"));
    for (n, i) in [("Intel(R) UHD Graphics 620", true), ("Intel(R) Arc(TM) Graphics", true), ("Intel(R) Arc(TM) A750 Graphics", false), ("AMD Radeon(TM) Graphics", true),
                   ("AMD Radeon RX 6600", false), ("NVIDIA GeForce GTX 1650", false), ("Intel(R) Iris(R) Xe Graphics", true)] {
        assert_eq!(pcfit::is_integrated(n), i, "{n}");
    }
    assert_eq!(pcfit::verdict("qwen3.5:4b", 2.0, None).1, Some("qwen3.5:2b"));
    assert_eq!(pcfit::verdict("qwen3.5:4b", 40.0, Some(&pc(15.7, 300.0, None))).1, Some("qwen3.5:9b"));
    assert_eq!(pcfit::verdict("qwen3.5:4b", 6.0, None).1, None);
}

#[test]
fn one_click_downloads_both_then_tests_the_speed() {
    let (_g, mut f) = fox("setup");
    zenko_desktop::pull::set(None);
    f.brain_setup(1.0, "qwen3.5:4b", &["llama3.2:3b".into()]);
    assert!(matches!(&f.take_jobs()[..], [Job::Pull(n)] if n == "qwen3.5:4b"));
    assert_eq!(f.cfg.s("llm_model", ""), ""); // only once it is here
    f.pull_fin(1.0, "qwen3.5:4b", Ok("success".into()));
    assert_eq!((f.cfg.s("llm_model", ""), f.cfg.s("vision_model", "")), ("qwen3.5:4b".into(), "qwen3.5:4b".into()));
    assert!(matches!(&f.take_jobs()[..], [Job::Pull(n)] if n == pcfit::EMBED));
    f.pull_fin(1.0, pcfit::EMBED, Ok("success".into()));
    let j = f.take_jobs();
    assert!(j.iter().any(|j| matches!(j, Job::Smart(s) if matches!(&**s, SmartJob::Speed(_)))), "{j:?}");
    f.job_done(1.0, JobOut::Smart(Box::new(SmartOut::Speed("qwen3.5:4b".into(), Ok(2.0)))));
    assert_eq!(f.smart.setup.offer.as_deref(), Some("qwen3.5:2b"));
    // a download that broke can be started again
    zenko_desktop::pull::set(None);
    f.brain_setup(1.0, "qwen3.5:9b", &[]);
    f.take_jobs();
    f.pull_fin(1.0, "qwen3.5:9b", Err("lost the connection".into()));
    assert!(f.smart.setup.note.contains("carries on"));
    assert_eq!(f.cfg.s("llm_model", ""), "qwen3.5:4b");
    assert!(f.take_jobs().is_empty());
}

#[test]
fn several_jobs_in_one_message() {
    for (q, m) in [("Move bio to 5, make 10 cards on enzymes and start a lock-in", true), ("cancel the math thing tmrw and remind me to text sam at 8pm", true),
                   ("add 4pm study 45", false), ("remind me to buy milk and eggs", false), ("explain how enzymes work and why temperature matters", false),
                   ("play lofi", false), ("delete my history reminder", false)] {
        assert_eq!(agent::many(q), m, "{q}");
    }
    let (_g, mut f) = fox("many");
    let bio = id(&f, "Bio");
    let r = talk(&mut f, "Move bio to 5, make 10 cards on enzymes and start a lock-in",
                 json!([{"a": "move", "id": bio, "time": "05:00"}, {"a": "cards", "topic": "enzymes", "count": 10}, {"a": "lock_in", "task": "enzymes", "minutes": 25}]), "Done at 5!");
    assert_eq!(f.tt.iter().find(|t| t["task"] == "Bio: enzymes").unwrap()["start"], "17:00");
    assert!(r.contains("17:00") && r.contains("overlaps") && r.contains("10 flashcards") && r.contains("Lock-in is on for 50 min"), "{r}");
    assert!(f.lockin.is_some() && f.session.as_ref().unwrap().task == "Enzymes");
    assert!(f.take_jobs().iter().any(|j| matches!(j, Job::Smart(s) if matches!(&**s, SmartJob::Cards { n: 10, quiz: false, .. }))));
    // and it can be put back
    f.chat_send(20.0, "undo that", (0, 0));
    assert_eq!(f.tt.iter().find(|t| t["task"] == "Bio: enzymes").unwrap()["start"], "14:00");
}

#[test]
fn nothing_goes_before_a_yes() {
    let (_g, mut f) = fox("del");
    let m = id(&f, "Math");
    let a = json!([{"a": "delete", "id": m}, {"a": "remind", "text": "text sam", "when": "8pm"}]);
    let r = talk(&mut f, "cancel the math thing tmrw and remind me to text sam at 8pm", a.clone(), "ok");
    assert!(r.contains("Delete \u{201c}Math: integration\u{201d}") && r.contains("text sam"), "{r}");
    assert_eq!(f.tt.len(), 3);
    assert_eq!(f.ema_active().len(), 2);
    assert!(f.events.iter().any(|e| matches!(e, Ev::Say { choices, .. } if choices.len() == 2 && choices[0].1 == "agent_yes")));
    f.chat_send(12.0, "no", (0, 0));
    assert_eq!(f.tt.len(), 3);
    talk(&mut f, "cancel the math thing tmrw and remind me to text sam at 8pm", a, "ok");
    f.chat_send(12.0, "yes pls", (0, 0));
    assert_eq!(f.tt.len(), 2);
    f.chat_send(13.0, "undo", (0, 0));
    assert_eq!(f.tt.len(), 3);
    // an id for something they didn't mean
    let r1 = id(&f, "EE draft");
    let r = talk(&mut f, "can u get rid of my history reminder thing", json!([{"a": "delete", "id": r1}]), "Gone!");
    assert!(r.contains("deleted nothing") && !r.contains("Gone"), "{r}");
    // the quick commands ask too
    let n = f.ema_active().len();
    f.chat_send(14.0, "delete reminder 1", (0, 0));
    let last = f.chat_log.last().unwrap().1.clone();
    assert!(last.contains("yes / no"), "{last}");
    assert_eq!(f.ema_active().len(), n);
    f.chat_send(15.0, "yes", (0, 0));
    assert_eq!(f.ema_active().len(), n - 1);
}

#[test]
fn what_the_model_makes_up_is_caught() {
    let (_g, mut f) = fox("guard");
    let d = id(&f, "Psych");
    let r = talk(&mut f, "push my psych ia to friday and plan an hour on it tmrw at 3",
                 json!([{"a": "move", "id": d, "date": "2027-01-08", "time": "03:00"}, {"a": "plan", "task": "psych ia", "date": "2027-01-03", "time": "03:00", "minutes": 60}]), "Kon!");
    let due = plan::load_deadlines();
    assert_eq!((due[0]["date"].as_str(), due[0]["time"].as_str()), (Some("2027-01-08"), Some("")), "{r}");
    assert!(f.tt.iter().any(|t| t["task"] == "Psych ia" && t["start"] == "15:00" && t["date"] == "2027-01-03" && t["mins"] == 60), "{r}");
    let r = talk(&mut f, "plan history for yesterday at 4pm and open spotify", json!([{"a": "plan", "task": "history", "date": "2027-01-01", "time": "16:00", "minutes": 30}]), "Planned!");
    assert!(r.contains("in the past") && !r.contains("Planned!"), "{r}");
    // a break after the session, not instead of it
    let r = talk(&mut f, "start a 25 min chem session then take a 10 min break", json!([{"a": "start_session", "task": "chem", "minutes": 25}, {"a": "break", "minutes": 10}]), "Go!");
    assert!(f.brk.is_none() && f.session.is_some() && f.smart.break_after == Some(10), "{r}");
    f.end_session(30.0, true);
    assert_eq!(f.watch.auto_break.map(|b| b.1), Some(10));
    // "8 cards" in her own words while nothing was made
    let r = talk(&mut f, "whats up with the weather lol idk", json!([]), "It's a cosy day for studying, ne~");
    assert!(r.contains("cosy"), "{r}");
    // half an answer still counts
    match agent::read(r#"{"do":[{"a":"pause"},{"a":"quiz","topic":"cells"},{"a":"te"#) {
        AgentRes::Ok(v) => assert_eq!(v["do"].as_array().unwrap().len(), 2),
        o => panic!("{o:?}"),
    }
}

#[test]
fn she_remembers_and_forgets() {
    let n = |q: &str| memory::notice(q).into_iter().map(|(k, t)| format!("{}:{t}", k.key())).collect::<Vec<_>>();
    assert_eq!(n("my goal is a 7 in bio, and im weak at genetics"), ["goal:a 7 in bio", "weak:genetics"]);
    assert_eq!(n("i keep messing up redox half equations, can u explain how to balance them"), ["weak:redox half equations"]);
    assert!(n("what am i weak at?").is_empty());
    assert!(n("why do i keep forgetting it").is_empty());
    let (_g, mut f) = fox("mem");
    talk(&mut f, "my goal is a 7 in bio, and im weak at genetics", json!([{"a": "remember", "text": "Goal: a 7 in biology", "kind": "goal"}, {"a": "remember", "text": "Weak at genetics", "kind": "weak"}]), "Got it!");
    let m = memory::load();
    assert_eq!(m.iter().filter(|m| m.kind == Kind::Weak).count(), 1, "{m:?}");
    f.srs_update(0.0, &json!({"q": "What is codominance?", "a": "both alleles show"}), false, "genetics");
    let b = f.memory_brief("teach me codominance", 500);
    assert!(b.contains("7 in bio") && b.contains("enetics") && b.contains("codominance"), "{b}");
    // none of it goes online
    let mut ms = json!([{"role": "user", "content": format!("hello {b} there")}]);
    memory::strip_msgs(&mut ms, true);
    assert_eq!(ms[0]["content"], "hello  there");
    f.srs_update(0.0, &json!({"q": "What is codominance?", "a": "both alleles show"}), true, "genetics");
    assert!(!memory::load().iter().any(|m| m.kind == Kind::Mistake));
    f.chat_send(1.0, "forget that i'm weak at genetics", (0, 0));
    assert!(!memory::load().iter().any(|m| m.kind == Kind::Weak), "{:?}", memory::load());
    // all of it can be seen and erased
    f.chat_send(1.0, "my favourite subject is biology", (0, 0));
    f.chat_send(1.0, "when I say brb I mean be right back", (0, 0));
    zenko_desktop::update_config(&mut f.cfg, |c| c["user_goals"] = json!("38 points"));
    let all = |f: &Companion| memory::everything(&f.cfg.raw).iter().map(|g| g.rows.len()).sum::<usize>();
    assert!(all(&f) >= 4, "{}", f.memory_text());
    f.chat_send(1.0, "forget everything you know about me", (0, 0));
    assert!(all(&f) >= 4);
    f.chat_send(1.0, "yes", (0, 0));
    assert_eq!(all(&f), 0, "{}", f.memory_text());
    // off means off
    f.cfg.raw["memory_on"] = json!(false);
    f.chat_send(1.0, "im weak at stoichiometry", (0, 0));
    assert!(memory::load().is_empty() && f.memory_brief("x", 99).is_empty());
}

#[test]
fn what_the_brain_is_told() {
    let (_g, mut f) = fox("ctx");
    f.remember(Kind::Goal, "38 points", "you told me");
    let it = f.agent_items();
    let c = f.agent_context(&it, "hi");
    for s in ["today is Sat 2027-01-02 11:36", "Fri 2027-01-08", "[T1] Bio: enzymes, today 14:00 45 min", "[T3] Math: integration, Sun 2027-01-03 10:00", "[R1] print EE draft", "[D1] Psych IA draft, 2027-01-11", "38 points"] {
        assert!(c.contains(s), "{s}\n{c}");
    }
    let s = agent::schema(&it).to_string();
    assert!(s.contains("\"T3\"") && !s.contains("\"T4\""));
    assert!(!agent::schema(&[]).to_string().contains("delete"));
}

#[test]
fn clearing_a_day_leaves_the_other_days() {
    let (_g, mut f) = fox("day");
    let acts: Vec<Value> = f.agent_items().iter().map(|i| json!({"a": "delete", "id": i.id})).collect();
    let r = talk(&mut f, "can you clear everything i have tomorrow", json!(acts), "ok");
    assert!(r.contains("Math: integration") && r.contains("print EE draft") && !r.contains("Bio") && !r.contains("Psych"), "{r}");
    assert_eq!(f.tt.len(), 3);
    f.agent_answer(12.0, true);
    assert_eq!(f.tt.len(), 2);
}

#[test]
fn nothing_nobody_asked_for() {
    let (_g, mut f) = fox("asked");
    let n = f.ema_active().len();
    let r = talk(&mut f, "my psych IA is stressing me. what should i focus on this week?",
                 json!([{"a": "remind", "text": "Submit the IA", "when": "11 Jan 9am"}, {"a": "plan", "task": "Psych", "date": "2027-01-04", "time": "16:00"}]), "Start with the IA draft, 45 minutes today.");
    assert!(r.starts_with("Start with the IA draft") && f.ema_active().len() == n && f.tt.len() == 3, "{r}");
    // the day the brain made up
    let r = talk(&mut f, "what's the difference between mitosis and meiosis, and remind me to revise it at 7pm", json!([{"a": "remind", "text": "Revise mitosis", "when": "tomorrow 7pm"}]), "ok");
    assert!(r.contains("Today 7:00 PM"), "{r}");
    let r = talk(&mut f, "remind me tomorrow at 7pm to revise osmosis and plan 30 min of bio at 20:00", json!([{"a": "remind", "text": "Revise osmosis", "when": "tomorrow 7pm"}, {"a": "plan", "task": "Bio", "time": "20:00", "minutes": 30, "date": "2027-01-02"}]), "ok");
    assert!(r.contains("Tomorrow 7:00 PM") && r.contains("today at 20:00"), "{r}");
    assert!(agent::names_day("chem on friday") && !agent::names_day("remind me at 7pm to revise"));
}
