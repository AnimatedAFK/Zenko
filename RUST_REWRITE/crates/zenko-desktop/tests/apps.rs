//! open_app (apps.rs) and the model download (pull.rs) against zenko.py (golden/apps.json from tools/make_golden_apps.py),
//! plus brain_pull's stream, finish and chat answer.
use serde_json::{Value, json};
use std::sync::Arc;
use zenko_desktop::{apps, pull, web};

fn golden() -> Value {
    serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/apps.json")).unwrap()).unwrap()
}

/// open_app's clean-up (Companion::open_app) then its Windows half
fn clean(name: &str) -> String {
    let n = regex::Regex::new(r"\b(the|app|application|program|please|for me|up)\b").unwrap().replace_all(&name.to_lowercase(), " ").into_owned();
    regex::Regex::new(r"\s+").unwrap().replace_all(&n, " ").trim_matches([' ', '.', '!', '?']).to_string()
}

#[test]
fn open_app_matches_zenko_py() {
    let g = golden();
    let menu: Vec<(String, String)> = [("Spotify", "C:/sm/Spotify.lnk"), ("Microsoft Word", "C:/sm/Word.lnk"), ("Anki", "C:/sm/Anki.lnk"),
        ("reMarkable", "C:/sm/reMarkable.lnk"), ("Visual Studio Code", "C:/sm/Code.lnk"), ("GeoGebra Classic 6", "C:/sm/GG.lnk"),
        ("Steam", "C:/sm/Steam.url"), ("Obsidian", "C:/sm/Obsidian.lnk"), ("Desmos", "C:/sm/Desmos.url")]
        .iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let fail = ["obsidian:", "notion:", "brave", "minecraft"];
    for c in g["apps"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let n = clean(name);
        let log = std::cell::RefCell::new(vec![]);
        let r = if n.is_empty() {
            "Open what? e.g. 'open spotify'.".to_string()
        } else {
            apps::open_app_with(&n, name, &|| menu.clone(), &mut |t| {
                log.borrow_mut().push(json!(["start", t]));
                !fail.contains(&t)
            }, &mut |u| log.borrow_mut().push(json!(["browse", u])))
        };
        assert_eq!(r, c["reply"].as_str().unwrap(), "{name}");
        assert_eq!(Value::Array(log.into_inner()), c["log"], "{name}");
    }
}

#[test]
fn start_menu_walk() {
    let d = std::env::temp_dir().join(format!("zk_sm_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Sub")).unwrap();
    for f in ["A.lnk", "Uninstall A.lnk", "b.txt", "Sub/C.url", "Sub/A.lnk"] {
        std::fs::write(d.join(f), b"").unwrap();
    }
    let mut got = apps::start_menu_apps(&[d.clone()]);
    got.sort();
    let names: Vec<&str> = got.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(names, ["A", "C"]);
    assert!(got[0].1.ends_with("A.lnk") && !got[0].1.contains("Sub"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn pull_matches_zenko_py() {
    let _l = web::test_lock();
    let g = golden();
    let now = g["now"].as_f64().unwrap();
    for c in g["pulls"].as_array().unwrap() {
        let s = &c["state"];
        pull::set((!s.is_null()).then(|| pull::Pull {
            name: s["name"].as_str().unwrap().into(), done: s["done"].as_f64().unwrap(), total: s["total"].as_f64().unwrap(),
            status: s["status"].as_str().unwrap().into(), t0: s["t0"].as_f64().unwrap(), end: s["end"].as_f64(),
            err: s["err"].as_str().map(String::from), said: 0.0,
        }));
        assert_eq!(pull::pull_text(now), c["text"].as_str().unwrap(), "{s}");
    }
    pull::set(None);
}

#[test]
fn brain_pull_streams_and_finishes() {
    let _l = web::test_lock();
    unsafe { std::env::set_var("FOX_OLLAMA", "http://127.0.0.1:9") };
    web::set_fetch(Arc::new(|r: &web::Req, chunk: &mut dyn FnMut(&[u8], u64) -> bool| -> Result<u32, String> {
        assert_eq!(r.url, "http://127.0.0.1:9/api/pull");
        assert_eq!(r.method, "POST");
        let b: Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(b, json!({"model": "qwen2.5vl:3b", "stream": true}));
        // a line split over two pieces, a bad line, progress, then success
        for piece in [&b"{\"status\":\"pulling manifest\"}\n{\"status\":\"pulling ab"[..], b"c\",\"total\":100,\"completed\":40}\nnot json\n",
                      b"{\"status\":\"success\"}"] {
            if !chunk(piece, 0) {
                break;
            }
        }
        Ok(200)
    }));
    pull::set(None);
    let mut fox = zenko_desktop::Companion::new(zenko_desktop::Cfg::from(json!({"robe": "none", "ema_plan": false})), 1.0, 1000.0);
    fox.events.clear();
    fox.brain_pull(0.0, "qwen2.5vl:3b");
    let p = pull::get().unwrap();
    assert_eq!((p.name.as_str(), p.status.as_str(), p.end), ("qwen2.5vl:3b", "starting", None));
    fox.brain_pull(0.0, "other");
    let jobs = fox.take_jobs();
    assert_eq!(jobs.len(), 1);
    for j in jobs {
        let o = j.run();
        fox.job_done(0.0, o);
    }
    let p = pull::get().unwrap();
    assert_eq!((p.status.as_str(), p.total, p.done, p.err.clone()), ("success", 100.0, 40.0, None));
    assert!(p.end.is_some());
    assert_eq!(pull::pull_text(0.0), "finished");
    let says: Vec<String> = fox.events.drain(..).filter_map(|e| match e {
        zenko_desktop::Ev::Say { text, .. } => Some(text),
        _ => None,
    }).collect();
    assert_eq!(says, ["Downloading qwen2.5vl:3b~ I'll show the progress in the book and tell you when it's done.",
                      "I'm already downloading qwen2.5vl:3b (starting...)~", "Got qwen2.5vl:3b! The tutor in this book uses it now~"]);
    assert_eq!(fox.pull_status_reply(0.0).unwrap(), "qwen2.5vl:3b: finished");
    assert!(pull::card(zenko_desktop::unix_now()).is_some_and(|(t, f)| t == "Downloading qwen2.5vl:3b: finished" && f == 1.0));
    // the error line ends it
    web::set_fetch(Arc::new(|_r: &web::Req, chunk: &mut dyn FnMut(&[u8], u64) -> bool| -> Result<u32, String> {
        chunk(b"{\"status\":\"pulling manifest\"}\n{\"error\":\"pull model manifest: file does not exist\"}\n", 0);
        Ok(200)
    }));
    fox.brain_pull(0.0, "qwen2.5vl:3b");
    for j in fox.take_jobs() {
        let o = j.run();
        fox.job_done(0.0, o);
    }
    assert_eq!(pull::get().unwrap().err.as_deref(), Some("pull model manifest: file does not exist"));
    assert_eq!(pull::pull_text(0.0), "failed: pull model manifest: file does not exist");
    assert!(fox.events.iter().any(|e| matches!(e, zenko_desktop::Ev::Say { text, .. }
        if text == "Couldn't download qwen2.5vl:3b (pull model manifest: file does not exist). Is Ollama running?")));
    pull::set(None);
}
