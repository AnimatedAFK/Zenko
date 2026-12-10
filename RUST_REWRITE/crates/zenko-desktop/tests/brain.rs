//! Web lookups and the smart brains (lookup.rs, brain.rs, brainflow.rs) against zenko.py (golden/brain.json from
//! tools/make_golden_brain.py). The harness ran zenko.py against a stub internet and recorded every request with its
//! answer; here a mock fetcher serves the same answers, and the test checks the same requests go out (same method,
//! path + query and body) and the same results / chat lines come back.
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use zenko_desktop::chat::Sent;
use zenko_desktop::lookup::{self, Doc, WebArg};
use zenko_desktop::{Cfg, Companion, brain, web};
use zenko_sound::mt::PyRandom;

fn golden() -> Value {
    serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/brain.json")).unwrap()).unwrap()
}

/// the stub's answers for this step, and the requests that were made
#[derive(Default)]
struct Stub {
    log: Vec<Value>,
    used: Vec<bool>,
    got: Vec<Value>,
}

static STUB: Mutex<Option<Stub>> = Mutex::new(None);

fn path_of(url: &str) -> String {
    match url.find("://") {
        Some(i) => {
            let r = &url[i + 3..];
            r.find('/').map(|j| r[j..].to_string()).unwrap_or_else(|| "/".into())
        }
        None => url.to_string(),
    }
}

fn install() {
    web::set_fetch(Arc::new(|r: &web::Req, chunk: &mut dyn FnMut(&[u8], u64) -> bool| -> Result<u32, String> {
        if r.url.contains("127.0.0.1:1/") {
            return Err("<urlopen error [Errno 111] Connection refused>".into());
        }
        // zenko.py reached only the stub: anything else failed there with no record (no DNS in the harness)
        if !r.url.contains("127.0.0.1") && !r.url.contains("localhost") {
            return Err("<urlopen error [Errno -2] Name or service not known>".into());
        }
        let method = if r.method.is_empty() { "GET".to_string() } else { r.method.clone() };
        let p = path_of(&r.url);
        let body = String::from_utf8_lossy(&r.body).to_string();
        let mut g = STUB.lock().unwrap();
        let s = g.as_mut().unwrap();
        s.got.push(json!([method, p, body, r.url]));
        let hit = (0..s.log.len()).find(|&i| !s.used[i] && s.log[i][0] == method && s.log[i][1] == p);
        let Some(i) = hit else { return Err("<urlopen error unexpected request>".into()) };
        s.used[i] = true;
        let e = s.log[i].clone();
        drop(g);
        let st = e[3].as_u64().unwrap() as u32;
        web::set_content_type(e[4].as_str().unwrap());
        let b = e[5].as_str().unwrap().as_bytes();
        chunk(b, b.len() as u64);
        if st >= 400 { Err(format!("HTTP Error {st}")) } else { Ok(st) }
    }));
}

fn arm(log: &Value) {
    let log = log.as_array().unwrap().clone();
    *STUB.lock().unwrap() = Some(Stub { used: vec![false; log.len()], log, got: vec![] });
}

fn body_eq(a: &str, b: &str) -> bool {
    match (serde_json::from_str::<Value>(a), serde_json::from_str::<Value>(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// the requests made must be the recorded ones (any order: page reads run in parallel)
fn check_requests(name: &str, bad: &mut Vec<String>) {
    let s = STUB.lock().unwrap().take().unwrap();
    let mut want: Vec<Value> = s.log.iter().map(|e| json!([e[0], e[1], e[2]])).collect();
    let mut extra = vec![];
    for g in &s.got {
        match want.iter().position(|w| w[0] == g[0] && w[1] == g[1] && body_eq(w[2].as_str().unwrap(), g[2].as_str().unwrap())) {
            Some(i) => {
                want.remove(i);
            }
            None => extra.push(g.clone()),
        }
    }
    if !want.is_empty() || !extra.is_empty() {
        let cut = |v: &Vec<Value>| v.iter().map(|x| x.to_string().chars().take(900).collect::<String>()).collect::<Vec<_>>().join("\n      ");
        bad.push(format!("{name}: requests differ\n    missing {}\n    extra   {}", cut(&want), cut(&extra)));
    }
}

fn arg_json(a: &WebArg) -> Value {
    match a {
        WebArg::Text(t) => json!(t),
        WebArg::Search(q, question, explicit) => json!([q, question, explicit]),
        WebArg::Convert(n, a, b) => json!([n, a, b]),
    }
}

fn doc_json(d: &Doc) -> Value {
    json!({"title": d.title, "url": d.url, "text": d.text})
}

fn res<T>(r: Result<T, String>, f: impl FnOnce(T) -> Value) -> Value {
    match r {
        Ok(v) => json!(["ok", f(v)]),
        Err(e) => json!(["err", e]),
    }
}

fn srcs(s: Vec<(String, String)>) -> Value {
    json!(s.into_iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>())
}

fn ok(v: Value) -> Value {
    json!(["ok", v])
}

fn s_(v: &Value) -> &str {
    v.as_str().unwrap()
}

#[test]
fn pure_helpers_match_zenko_py() {
    let g = golden();
    let p = &g["pure"];
    let mut bad = vec![];
    let mut chk = |what: &str, inp: &Value, got: Value, want: &Value| {
        if got != *want {
            bad.push(format!("{what} {inp}\n  want {want}\n  got  {got}"));
        }
    };
    for c in p["web_route"].as_array().unwrap() {
        let got = lookup::web_route(s_(&c[0])).map(|(k, a)| json!([k, arg_json(&a)])).unwrap_or(Value::Null);
        chk("web_route", &c[0], got, &c[1]);
    }
    for c in p["wants_lookup"].as_array().unwrap() {
        chk("wants_lookup", &c[0], json!(lookup::wants_lookup(s_(&c[0]))), &c[1]);
    }
    for c in p["clean_query"].as_array().unwrap() {
        let t = s_(&c[0]);
        chk("clean_query", &c[0], json!([t, lookup::clean_query(t), lookup::wiki_topic(t), lookup::looks_like_question(t)]), c);
    }
    for c in p["cur_code"].as_array().unwrap() {
        chk("cur_code", &c[0], json!(lookup::cur_code(s_(&c[0]))), &c[1]);
    }
    for c in p["latex_fix"].as_array().unwrap() {
        chk("latex_fix", &c[0], json!(brain::json_latex_fix(s_(&c[0]))), &c[1]);
    }
    for c in p["parse_brain"].as_array().unwrap() {
        chk("parse_brain", &c[0], brain::parse_brain(s_(&c[0])), &c[1]);
    }
    for c in p["pick"].as_array().unwrap() {
        let names: Vec<String> = c[0].as_array().unwrap().iter().map(|x| s_(x).to_string()).collect();
        let w = s_(&c[1]);
        chk("pick", c, json!([c[0], w, brain::pick_model(&names, w), brain::pick_vision(&names, w)]), c);
    }
    let ins = [json!([{"role": "system", "content": "S"}, {"role": "user", "content": "u"}]), json!([{"role": "user", "content": "u"}]),
               json!([{"role": "system", "content": "Terminology rule: x"}])];
    for (i, c) in p["ib_msgs"].as_array().unwrap().iter().enumerate() {
        chk("ib_msgs", &ins[i], json!(brain::ib_msgs(ins[i].as_array().unwrap())), c);
    }
    for c in p["strip_think"].as_array().unwrap() {
        chk("strip_think", &c[0], json!(brain::strip_think(s_(&c[0]))), &c[1]);
    }
    for c in p["trim"].as_array().unwrap() {
        chk("trim", &c[0], json!(lookup::trim_sentences(s_(&c[0]), 2, 60)), &c[1]);
    }
    for c in p["text_grab"].as_array().unwrap() {
        let (t, out) = lookup::text_grab(s_(&c[0]));
        chk("text_grab", &json!(""), json!([c[0], t, out]), c);
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}

fn env(g: &Value) {
    let base = s_(&g["base"]).to_string();
    unsafe {
        std::env::set_var("FOX_WEB_BASE", &base);
        std::env::set_var("FOX_GEMINI_BASE", format!("{base}/gemini"));
        std::env::set_var("FOX_OPENAI_BASE", format!("{base}/openai"));
    }
}

fn ollama(on: bool, base: &str) {
    unsafe { std::env::set_var("FOX_OLLAMA", if on { format!("{base}/ollama") } else { "http://127.0.0.1:1".into() }) };
}

#[test]
fn lookups_and_brains_match_zenko_py() {
    let _l = web::test_lock();
    let g = golden();
    env(&g);
    let base = s_(&g["base"]).to_string();
    install();
    zenko_desktop::set_fake_now(Some(1765443600.0));
    ollama(false, &base);
    brain::online_do(|o| {
        o.gem_model = None;
        o.cool = 0.0;
    });
    let cfg = json!({"online_on": true, "online_provider": "gemini", "online_keys": {"gemini": " k1 ", "groq": "k2"}, "online_model": ""});
    let mut bad = vec![];
    for c in g["calls"].as_array().unwrap() {
        let name = s_(&c["name"]);
        let a = &c["args"];
        // the state changes the harness made before this call
        match name {
            "research_model" | "ollama_models" => ollama(true, &base),
            "research_none" => ollama(false, &base),
            "online_ready" => brain::online_set(&cfg),
            "online_404" => brain::online_do(|o| o.gem_model = None),
            "groq" => {
                brain::online_do(|o| o.cool = 0.0);
                brain::online_set(&json!({"online_on": true, "online_provider": "groq", "online_keys": cfg["online_keys"], "online_model": ""}));
            }
            "bad_provider_name" => brain::online_set(&json!({"online_on": true, "online_provider": "nope", "online_keys": cfg["online_keys"], "online_model": " m "})),
            "ollama_json_online_off" => brain::online_set(&json!({})),
            _ => {}
        }
        arm(&c["log"]);
        let docs4 = || -> Vec<Doc> {
            [("T", "x".repeat(2000)), ("U", "y".repeat(4000)), ("V", String::new()), ("W", "z".repeat(900))]
                .into_iter().map(|(t, x)| Doc { title: t.into(), url: String::new(), text: x }).collect()
        };
        let got = match name {
            "research" => res(lookup::research("how do volcanoes work", None, None, ""), |(t, s)| json!([t, srcs(s)])),
            "research_model" => res(lookup::research("volcano eruptions", Some("why do volcanoes erupt?"), Some("llama3.2:3b"), brain::text("FOX_VOICE")),
                                    |(t, s)| json!([t, srcs(s)])),
            "research_none" => res(lookup::research("zzzz qqqq", None, None, ""), |(t, s)| json!([t, srcs(s)])),
            "research_text" => {
                let s: Vec<(String, String)> = a[1].as_array().unwrap().iter().map(|x| (s_(&x[0]).into(), s_(&x[1]).into())).collect();
                ok(json!(lookup::research_text(s_(&a[0]), &s, "Kon! Yatta, I found it~")))
            }
            "weather" | "weather_none" => res(lookup::weather_text(s_(&a[0]), "C"), |v| json!(v)),
            "weather_us" => res(lookup::weather_text(s_(&a[0]), s_(&a[1])), |v| json!(v)),
            "time" => res(lookup::time_text(s_(&a[0])), |v| json!(v)),
            "wiki" | "wiki_disamb" => res(lookup::wiki_text(s_(&a[0])), |v| json!(v)),
            n if n.starts_with("news") => res(lookup::news_text(s_(&a[0])), |v| json!(v)),
            n if n.starts_with("convert") => res(lookup::convert_text(a[0].as_f64().unwrap(), s_(&a[1]), s_(&a[2])), |v| json!(v)),
            n if n.starts_with("define") => res(lookup::define_word(s_(&a[0])), |v| json!(v)),
            "wiki_long" => res(lookup::wiki_long("photosynthesis", 6000), |(t, x)| json!([t, x])),
            "flashcards" => {
                let txt = lookup::wiki_long("photosynthesis", 6000).map(|x| x.1).unwrap_or_default();
                ok(json!(lookup::make_flashcards("photosynthesis", &txt, 6).into_iter().map(|(q, a)| json!({"q": q, "a": a})).collect::<Vec<_>>()))
            }
            "page_text" => {
                let (t, x) = lookup::page_text(&format!("{base}/page/volcano1"), 7000);
                ok(json!([t, x]))
            }
            "page_skip" => {
                let (t, x) = lookup::page_text("https://www.youtube.com/watch?v=1", 7000);
                ok(json!([t, x]))
            }
            "search" => {
                // zenko.py: [search_results(q)[1], search_results(q)[0]], two calls
                let (_, e) = lookup::search_results("black holes", 6);
                let (r, _) = lookup::search_results("black holes", 6);
                ok(json!([e, r.iter().map(|h| json!({"title": h.title, "url": h.url, "snippet": h.snippet})).collect::<Vec<_>>()]))
            }
            "ddg_instant" => ok(lookup::ddg_instant(s_(&a[0])).map(|d| doc_json(&d)).unwrap_or(Value::Null)),
            "wiki_extract" => ok(lookup::wiki_extract(s_(&a[0])).map(|d| doc_json(&d)).unwrap_or(Value::Null)),
            "ollama_models" => ok(json!(brain::ollama_models())),
            "brain_names" => ok(json!(brain::brain_names())),
            "summarise_llm" => res(brain::summarise_llm("q?", &docs4(), "llama3.2:3b", "S"), |v| json!(v)),
            "online_ready" | "online_ready_cool" => ok(json!(brain::online_ready())),
            "online_chat" => {
                let m = json!([{"role": "system", "content": "S1"}, {"role": "system", "content": "S2"}, {"role": "user", "content": "hi"},
                               {"role": "user", "content": "again", "images": ["/9j/abc"]}, {"role": "assistant", "content": ""}]);
                res(brain::online_chat(m.as_array().unwrap(), true, false, 90.0, 300, 0.3), |(t, s)| json!([t, srcs(s)]))
            }
            "online_404" => res(brain::online_chat(json!([{"role": "user", "content": "x"}]).as_array().unwrap(), false, true, 90.0, 1500, 0.3),
                                |(t, s)| json!([t, srcs(s)])),
            "groq" => res(brain::online_chat(json!([{"role": "user", "content": "hi", "images": ["iVBOR"]}]).as_array().unwrap(), true, false, 90.0, 1500, 0.3),
                          |(t, s)| json!([t, srcs(s)])),
            "online_test" | "online_429" | "groq_test" => {
                let (o, m) = brain::online_test();
                ok(json!([o, m]))
            }
            "online_name" | "online_name2" | "groq_name" | "bad_provider_name" => ok(json!(brain::online_name())),
            "ollama_json_online_off" => res(brain::ollama_json("/api/chat", Some(json!({"model": "llama3.2:3b", "online": true,
                                                                                         "messages": [{"role": "user", "content": "plain"}]})), 30.0), |v| v),
            _ => panic!("unknown call {name}"),
        };
        if got != c["out"] {
            bad.push(format!("{name}\n  want {}\n  got  {got}", c["out"]));
        }
        check_requests(name, &mut bad);
    }
    zenko_desktop::set_fake_now(None);
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}

/// a Zenko23 answering a scripted conversation through the real ask_llm / start_web / run_action flow; the worker
/// jobs run at once (as the harness made zenko.py's threads do)
#[test]
fn brain_chat_matches_zenko_py() {
    let _l = web::test_lock();
    let g = golden();
    env(&g);
    let base = s_(&g["base"]).to_string();
    install();
    let d = std::env::temp_dir().join(format!("zk_brain_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    unsafe { std::env::set_var("APPDATA", &d) };
    let steps = g["chat"].as_array().unwrap();
    zenko_desktop::set_fake_now(Some(steps[0]["now"].as_f64().unwrap()));
    let mut fox = Companion::new(Cfg::from(json!({"robe": "none", "ema_plan": false})), 1.0, 1000.0);
    // where the calls part left zenko.py's ONLINE: the 404 retry settled on gemini-flash-latest
    brain::online_do(|o| {
        o.gem_model = Some("gemini-flash-latest".into());
        o.cool = 0.0;
    });
    let mut bad = vec![];
    for (i, e) in steps.iter().enumerate() {
        let q = s_(&e["q"]);
        let now = e["now"].as_f64().unwrap();
        zenko_desktop::set_fake_now(Some(now));
        ollama(e["ollama"].as_bool().unwrap(), &base);
        fox.cfg.raw["online_on"] = e["online"].clone();
        fox.cfg.raw["online_provider"] = json!("gemini");
        fox.cfg.raw["online_keys"] = json!({"gemini": "k1"});
        brain::online_set(&fox.cfg.raw);
        fox.brain.rng = PyRandom::new(2000 + i as u64);
        fox.chat_log.clear();
        arm(&e["log"]);
        if let Sent::Brain(_) = fox.chat_send(now, q, (0, 0)) {
            fox.brain_fallback(now);
        }
        for _ in 0..20 {
            let jobs = fox.take_jobs();
            if jobs.is_empty() {
                break;
            }
            for j in jobs {
                let o = j.run();
                fox.job_done(now, o);
            }
        }
        let got: Vec<Value> = fox.chat_log.iter().map(|(w, t)| json!(["line", w, t])).collect();
        let sess = fox.session.as_ref().map(|s| json!({"task": s.task, "planned": s.planned})).unwrap_or(Value::Null);
        let brk = fox.brk.as_ref().map(|b| json!({"planned": b.planned})).unwrap_or(Value::Null);
        let quiz = fox.quiz.as_ref().map(|z| json!({"topic": z.topic, "cards": z.cards})).unwrap_or(Value::Null);
        let ema = Value::Array(fox.ema_list().iter().map(|x| json!([x["text"], x["at"]])).collect());
        let tt = Value::Array(fox.tt.iter().map(|x| json!([x["start"], x["mins"], x["task"], x["daily"], x["date"]])).collect());
        let dl = Value::Array(zenko_desktop::plan::load_deadlines().iter().map(|x| json!([x["title"], x["date"], x["time"], x["source"]])).collect());
        let hist = json!(fox.bstate.hist);
        let mut diff = vec![];
        for (k, gv) in [("out", Value::Array(got)), ("session", sess), ("brk", brk), ("quiz", quiz), ("ema", ema), ("tt", tt),
                        ("deadlines", dl), ("hist", hist)] {
            if gv != e[k] {
                diff.push(format!("  {k}\n    want {}\n    got  {gv}", e[k]));
            }
        }
        if !diff.is_empty() {
            bad.push(format!("#{i} {q:?}\n{}", diff.join("\n")));
        }
        check_requests(&format!("#{i} {q:?}"), &mut bad);
    }
    zenko_desktop::set_fake_now(None);
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}

/// the study books' tutor: command_term, ib_notes_for, cards_from_text and nb_answer (notes + web summary, the
/// subject model, the online brain re-checked on the PC, the calculator, French verbs)
#[test]
fn notebook_tutor_matches_zenko_py() {
    use zenko_desktop::nbbrain::{self, NbJob};
    let _l = web::test_lock();
    let g = golden();
    env(&g);
    let base = s_(&g["base"]).to_string();
    install();
    zenko_desktop::set_fake_now(Some(1765443600.0 + 11.0 * 36.0));
    let p = &g["nb_pure"];
    let mut bad = vec![];
    for c in p["command_term"].as_array().unwrap() {
        let got = json!(nbbrain::command_term(s_(&c[0])));
        if got != c[1] {
            bad.push(format!("command_term {}: want {} got {got}", c[0], c[1]));
        }
    }
    for c in p["ib_notes_for"].as_array().unwrap() {
        let got = json!(nbbrain::ib_notes_for(c[0].as_str(), s_(&c[1]), 2.max(if s_(&c[1]).contains("multi-store") { 3 } else { 2 }))
            .into_iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>());
        if got != c[2] {
            bad.push(format!("ib_notes_for {} {}: want {} got {got}", c[0], c[1], c[2]));
        }
    }
    let names = json!({"bio": "Biology HL", "chem": "Chemistry HL"});
    for c in p["cards"].as_array().unwrap() {
        let subj = c[0].as_str().map(|s| s_(&names[s])).unwrap_or_else(|| "notes".into());
        let got = json!(nbbrain::cards_from_text(s_(&c[1]), &subj).into_iter().map(|(q, a)| json!({"q": q, "a": a})).collect::<Vec<_>>());
        if got != c[2] {
            bad.push(format!("cards {}: want {} got {got}", c[1], c[2]));
        }
    }
    brain::online_do(|o| {
        o.gem_model = Some("gemini-flash-latest".into());
        o.cool = 0.0;
    });
    for c in g["nb"].as_array().unwrap() {
        ollama(c["ollama"].as_bool().unwrap(), &base);
        brain::online_set(&json!({"online_on": c["online"], "online_provider": "gemini", "online_keys": {"gemini": "k1"}}));
        arm(&c["log"]);
        let j = NbJob {
            sid: c["sid"].as_str().map(String::from), q: s_(&c["q"]).into(), mode: s_(&c["mode"]).into(), name: s_(&c["name"]).into(),
            model: c["model"].as_str().map(String::from), web: c["web"].as_bool().unwrap(), hist: c["hist"].as_array().unwrap().clone(),
            prof: s_(&c["prof"]).into(), subject_models: true, online_check: true, llm_model: String::new(), web_enabled: true, to_chat: false,
        };
        let got = res(nbbrain::nb_answer(&j), |(t, s)| json!([t, srcs(s)]));
        let name = format!("nb {} {}", c["sid"], c["q"]);
        if got != c["out"] {
            bad.push(format!("{name}\n  want {}\n  got  {got}", c["out"]));
        }
        check_requests(&name, &mut bad);
    }
    zenko_desktop::set_fake_now(None);
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}

/// her eyes: image_dims, dib_to_png, SCREEN_PROMPT, chat_image (online / the PC's eyes + subject brain / no Ollama /
/// no vision model) and ask_screen (the JSON answer and the spot to point at)
#[test]
fn eyes_match_zenko_py() {
    let _l = web::test_lock();
    let g = golden();
    env(&g);
    let base = s_(&g["base"]).to_string();
    install();
    let b64 = |s: &Value| {
        let al = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let (mut out, mut acc, mut n) = (vec![], 0u32, 0);
        for c in s_(s).bytes().filter(|&c| c != b'=') {
            acc = (acc << 6) | al.iter().position(|&a| a == c).unwrap() as u32;
            n += 6;
            if n >= 8 {
                n -= 8;
                out.push((acc >> n) as u8);
            }
        }
        out
    };
    let p = &g["eyes_pure"];
    let mut bad = vec![];
    for d in p["dims"].as_array().unwrap() {
        let got = zenko_desktop::eyes::image_dims(&b64(&d[0])).map(|(w, h)| json!([w, h])).unwrap_or(Value::Null);
        if got != d[1] {
            bad.push(format!("image_dims {}: want {} got {got}", d[0], d[1]));
        }
    }
    for d in p["dib"].as_array().unwrap() {
        // the same pixels (zlib's and miniz's deflate bytes differ)
        let got = zenko_desktop::eyes::dib_to_png(&b64(&d[0])).unwrap();
        let (a, b) = (zenko_desktop::eyes::png_decode(&got), zenko_desktop::eyes::png_decode(&b64(&d[1])));
        if a.is_none() || a.map(|x| (x.0, x.1, x.2)) != b.map(|x| (x.0, x.1, x.2)) {
            bad.push(format!("dib_to_png {}", d[0]));
        }
    }
    for d in p["screen_prompt"].as_array().unwrap() {
        let got = zenko_desktop::eyes::screen_prompt(s_(&d[0]), 1280, 720);
        if got != s_(&d[1]) {
            bad.push(format!("screen_prompt\n want {}\n got  {got}", d[1]));
        }
    }
    let shot = b64(&p["shot"]);
    let d = std::env::temp_dir().join(format!("zk_eyes_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    unsafe { std::env::set_var("APPDATA", &d) };
    let mut fox = Companion::new(Cfg::from(json!({"robe": "none", "ema_plan": false})), 1.0, 1000.0);
    brain::online_do(|o| {
        o.gem_model = Some("gemini-flash-latest".into());
        o.cool = 0.0;
    });
    for (i, e) in g["eyes"].as_array().unwrap().iter().enumerate() {
        let q = s_(&e["q"]);
        let now = e["now"].as_f64().unwrap();
        zenko_desktop::set_fake_now(Some(now));
        ollama(e["ollama"].as_bool().unwrap(), &base);
        fox.cfg.raw["online_on"] = e["online"].clone();
        fox.cfg.raw["online_provider"] = json!("gemini");
        fox.cfg.raw["online_keys"] = json!({"gemini": "k1"});
        fox.cfg.raw["llm_enabled"] = e["llm"].clone();
        brain::online_set(&fox.cfg.raw);
        fox.chat_log.clear();
        fox.events.clear();
        fox.screen_busy = false;
        arm(&e["log"]);
        if s_(&e["kind"]) == "shot" {
            fox.chat_image(now, q, "shot.png", shot.clone());
        } else {
            fox.ask_screen_shot(shot.clone(), (1280, 720), (2560, 1440), q);
        }
        for j in fox.take_jobs() {
            let o = j.run();
            fox.job_done(now, o);
        }
        let got: Vec<Value> = fox.chat_log.iter().map(|(w, t)| json!(["line", w, t])).collect();
        let ptr: Vec<Value> = fox.events.iter().filter_map(|ev| match ev {
            zenko_desktop::Ev::Command(c) => c.strip_prefix("show_pointer:").map(|r| {
                let v: Vec<&str> = r.splitn(3, ':').collect();
                json!([v[0].parse::<i64>().unwrap(), v[1].parse::<i64>().unwrap(), v[2]])
            }),
            _ => None,
        }).collect();
        if Value::Array(got.clone()) != e["out"] || Value::Array(ptr.clone()) != e["pointer"] {
            bad.push(format!("eyes #{i} {q:?}\n    want {} {}\n    got  {} {}", e["out"], e["pointer"], json!(got), json!(ptr)));
        }
        check_requests(&format!("eyes #{i} {q:?}"), &mut bad);
    }
    zenko_desktop::set_fake_now(None);
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}
