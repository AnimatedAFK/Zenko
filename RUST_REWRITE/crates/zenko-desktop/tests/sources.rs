//! The study books' sources engine (sources.rs) against zenko.py (golden/sources.json from tools/make_golden_sources.py):
//! passages, ranking, key sentences, the no-brain notes / briefing / answers, the smart brain's requests and answers,
//! and flashcards from notes; then src_add / src_run / src_export end to end on a temp data folder.
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use zenko_desktop::sources::{self, SrcJob, SrcRes};
use zenko_desktop::{brain, web};

fn golden() -> Value {
    serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/sources.json")).unwrap()).unwrap()
}

fn pairs(v: &[(String, String)]) -> Value {
    Value::Array(v.iter().map(|(a, b)| json!([a, b])).collect())
}

fn cards(v: &Value) -> Vec<(String, String)> {
    v.as_array().unwrap().iter().map(|c| (c["q"].as_str().unwrap().into(), c["a"].as_str().unwrap().into())).collect()
}

static LOG: Mutex<Vec<Value>> = Mutex::new(vec![]);

fn stub() {
    web::set_fetch(Arc::new(|r: &web::Req, chunk: &mut dyn FnMut(&[u8], u64) -> bool| -> Result<u32, String> {
        web::set_content_type("application/json");
        if !r.url.starts_with("http://127.0.0.1:7/") {
            return Err("<urlopen error [Errno 111] Connection refused>".into());
        }
        let b = if r.method == "POST" {
            let body: Value = serde_json::from_slice(&r.body).unwrap();
            let path = format!("/{}", r.url.splitn(4, '/').nth(3).unwrap());
            let mut log = LOG.lock().unwrap();
            log.push(json!([path, body]));
            let last = body["messages"].as_array().and_then(|m| m.last()).map(|m| m["content"].as_str().unwrap().to_string()).unwrap_or_default();
            let c = if body["format"] == "json" {
                serde_json::to_string(&json!({"cards": [{"q": "What is osmosis?", "a": "Water moving across a membrane"}, {"q": 5, "a": "five"},
                                                        {"q": "", "a": "skip"}]})).unwrap()
            } else {
                format!("  ## Notes {}\n- point from {} chars  ", log.len(), last.chars().count())
            };
            serde_json::to_vec(&json!({"message": {"role": "assistant", "content": c}})).unwrap()
        } else {
            serde_json::to_vec(&json!({"models": [{"name": "llama3.2:3b"}, {"name": "qwen2.5:7b"}]})).unwrap()
        };
        chunk(&b, b.len() as u64);
        Ok(200)
    }));
}

#[test]
fn sources_engine_matches_zenko_py() {
    let g = golden();
    let items = g["items"].as_array().unwrap().clone();
    let big = g["big"].as_array().unwrap().clone();
    let p = &g["passages"];
    assert_eq!(pairs(&sources::src_passages(&items, 900)), p[0]);
    assert_eq!(pairs(&sources::src_passages(&items, 300)), p[1]);
    assert_eq!(pairs(&sources::src_passages(&big, 5200)), p[2]);
    let ps = sources::src_passages(&items, 900);
    for c in g["rank"].as_array().unwrap() {
        assert_eq!(pairs(&sources::src_rank(&ps, c[0].as_str().unwrap(), 6)), c[1], "{}", c[0]);
    }
    let bio = items[0]["text"].as_str().unwrap();
    let chem = items[1]["text"].as_str().unwrap();
    assert_eq!(json!(sources::src_key_sentences(bio, 10)), g["key"][0]);
    assert_eq!(json!(sources::src_key_sentences(chem, 8)), g["key"][1]);
    assert_eq!(json!(sources::src_key_sentences("short.", 3)), g["key"][2]);
    let life = json!({});
    let name = |sid: &str| zenko_desktop::notes::subject_name(sid, &life, false);
    for c in g["local"].as_array().unwrap() {
        let k = c[0].as_str().unwrap();
        let q = c[1].as_str().unwrap_or("");
        let got = if k == "notes1" { sources::src_local(&name("chem"), "notes", &items[1..], "") } else { sources::src_local(&name("bio"), k, &items, q) };
        assert_eq!(got, c[2].as_str().unwrap(), "{k} {q}");
    }
    let bio_cards = &g["cards_local"][0];
    assert_eq!(pairs(&sources::cards_from_text(bio, None, &name("bio"))), Value::Array(bio_cards.as_array().unwrap().iter()
        .map(|c| json!([c["q"], c["a"]])).collect()));
    assert_eq!(sources::cards_from_text(chem, None, &name("chem")), cards(&g["cards_local"][1]));
}

#[test]
fn sources_brain_matches_zenko_py() {
    let _l = web::test_lock();
    let g = golden();
    let items = g["items"].as_array().unwrap().clone();
    let big = g["big"].as_array().unwrap().clone();
    unsafe { std::env::set_var("FOX_OLLAMA", "http://127.0.0.1:7") };
    brain::online_do(|o| o.on = false);
    stub();
    let life = json!({});
    // (zenko.py's _src_job keeps its message from one call to the next)
    sources::set_state(Some(sources::SrcState::default()));
    for c in g["llm"].as_array().unwrap() {
        let sid = c["sid"].as_str().unwrap();
        let kind = c["kind"].as_str().unwrap();
        let its: Vec<Value> = if c["items"] == "big" { big.clone() } else if c["items"] == 1 { items[1..].to_vec() } else { items.clone() };
        let q = c["q"].as_str().unwrap_or("").to_string();
        let p = if kind == "ask" { sources::src_rank(&sources::src_passages(&its, 900), &q, 6) } else { vec![] };
        LOG.lock().unwrap().clear();
        let j = SrcJob::Run { sid: sid.into(), kind: kind.into(), q: q.clone(), items: its, model: "llama3.2:3b".into(), use_llm: true,
                              name: zenko_desktop::notes::subject_name(sid, &life, false),
                              syllabus: brain::data()["SYLLABUS_2027"][sid].as_str().unwrap_or("").into(), subj_on: true,
                              cards_src: String::new(), p };
        let SrcRes::Text(_, _, _, Ok(t)) = sources::src_job(&j) else { panic!() };
        assert_eq!(t, c["res"].as_str().unwrap(), "{sid} {kind}");
        assert_eq!(Value::Array(LOG.lock().unwrap().clone()), c["log"], "{sid} {kind}");
        assert_eq!(sources::state().unwrap().msg, c["msg"].as_str().unwrap());
    }
    LOG.lock().unwrap().clear();
    let bio = items[0]["text"].as_str().unwrap();
    let got = sources::cards_from_text(bio, Some("llama3.2:3b"), &zenko_desktop::notes::subject_name("bio", &life, false));
    assert_eq!(got, cards(&g["cards_llm"]["cards"]));
    assert_eq!(Value::Array(LOG.lock().unwrap().clone()), g["cards_llm"]["log"]);
    sources::set_state(None);
}

#[test]
fn sources_add_run_export() {
    let _l = web::test_lock();
    unsafe { std::env::set_var("FOX_OLLAMA", "http://127.0.0.1:1") };
    brain::online_do(|o| o.on = false);
    stub();
    let d = std::env::temp_dir().join(format!("zk_src_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    unsafe {
        std::env::set_var("APPDATA", &d);
        std::env::set_var("USERPROFILE", &d);
    }
    let g = golden();
    let f1 = d.join("bio notes.txt");
    std::fs::write(&f1, g["items"][0]["text"].as_str().unwrap()).unwrap();
    let f2 = d.join("tiny.txt");
    std::fs::write(&f2, "too short").unwrap();
    let mut fox = zenko_desktop::Companion::new(zenko_desktop::Cfg::from(json!({"robe": "none", "ema_plan": false})), 1.0, 1000.0);
    fox.events.clear();
    sources::set_state(None);
    fox.src_run(0.0, "bio", "notes", "");
    fox.src_add(0.0, "bio", vec![f1, f2]);
    for j in fox.take_jobs() {
        let o = j.run();
        fox.job_done(0.0, o);
    }
    let items = sources::src_load("bio");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["name"], "bio notes.txt");
    assert!(items[0]["id"].as_str().unwrap().len() >= 12);
    fox.src_run(0.0, "bio", "brief", "");
    fox.src_run(0.0, "bio", "notes", "");
    for j in fox.take_jobs() {
        let o = j.run();
        fox.job_done(0.0, o);
    }
    let says: Vec<String> = fox.events.drain(..).filter_map(|e| match e {
        zenko_desktop::Ev::Say { text, .. } => Some(text),
        _ => None,
    }).collect();
    assert_eq!(says[0], "Add a file to your sources first~");
    assert_eq!(says[1], "Reading your files~");
    let short = zenko_desktop::notes::subject_name("bio", &json!({}), true);
    assert!(says[2].starts_with(&format!("Added 1 file to your {short} sources~ Couldn't read: tiny.txt (no readable text")), "{}", says[2]);
    assert!(says[3].starts_with("I'm still working on the last one~ (Reading your sources...)"));
    let life = fox.life_now();
    let out = life["src_out"]["bio"]["text"].as_str().unwrap();
    assert!(out.starts_with(&format!("Briefing: {}\n\n\u{2022} ", zenko_desktop::notes::subject_name("bio", &json!({}), false))), "{out}");
    assert!(sources::state().unwrap().msg.starts_with("Done in "));
    assert_eq!(sources::status_text("bio", 0.0).unwrap(), "Done in 0s~ ");
    let fp = fox.src_export("bio").unwrap();
    assert_eq!(std::fs::read_to_string(&fp).unwrap(), out);
    assert!(fp.to_string_lossy().contains("Zenko notes") && fp.file_name().unwrap().to_string_lossy().starts_with(&format!("{short} briefing ")));
    fox.src_cards(0.0, "bio");
    let n = fox.life_now()["cards"].as_array().map(|a| a.len()).unwrap_or(0);
    assert!(n > 0);
    let iid = items[0]["id"].as_str().unwrap().to_string();
    fox.src_remove("bio", &iid);
    assert!(sources::src_load("bio").is_empty());
    sources::set_state(None);
    let _ = std::fs::remove_dir_all(&d);
}
