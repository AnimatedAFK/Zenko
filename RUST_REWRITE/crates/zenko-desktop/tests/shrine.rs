//! Shrine sync (shrine.rs) against zenko24's ZenkoShrine: golden/shrine.json from tools/make_golden_shrine.py (TZ=UTC).
//! The same made-up data folder goes through shrine_doc, two rounds of website patches (shrine_apply + shrine_store)
//! and the files Zenko keeps are compared, plus the pure helpers (apply, weekly/weekday repeats, url_page, blocks).
use serde_json::{Value, json};
use zenko_desktop::shrine::*;
use zenko_desktop::{Cfg, Companion};

fn golden() -> Value {
    serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/shrine.json")).unwrap()).unwrap()
}

/// equal as JSON, with 4 and 4.0 the same number (Python writes float(4) as 4.0)
fn same(a: &Value, b: &Value, at: &str, bad: &mut Vec<String>) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            if x.as_f64() != y.as_f64() {
                bad.push(format!("{at}: {a} != {b}"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                same(x.get(k).unwrap_or(&Value::Null), y.get(k).unwrap_or(&Value::Null), &format!("{at}.{k}"), bad);
            }
            if x.len() != y.len() {
                bad.push(format!("{at}: keys {:?} vs {:?}", x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>()));
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                bad.push(format!("{at}: {} items vs {}: {a} vs {b}", x.len(), y.len()));
                return;
            }
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                same(p, q, &format!("{at}[{i}]"), bad);
            }
        }
        _ => {
            if a != b {
                bad.push(format!("{at}: {a} != {b}"));
            }
        }
    }
}

fn check(a: &Value, b: &Value, at: &str) {
    let mut bad = vec![];
    same(a, b, at, &mut bad);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn read(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(zenko_desktop::data_dir().join(name)).unwrap()).unwrap()
}

#[test]
fn shrine_sync_matches_zenko_py() {
    let g = golden();
    let dir = std::env::temp_dir().join(format!("zk_shrine_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    unsafe { std::env::set_var("APPDATA", &dir) };
    let dd = zenko_desktop::data_dir();
    std::fs::create_dir_all(&dd).unwrap();
    for (k, v) in g["files_in"].as_object().unwrap() {
        std::fs::write(dd.join(k), serde_json::to_string(v).unwrap()).unwrap();
    }
    std::fs::write(dd.join("zenko_life.json"), serde_json::to_string(&g["life_in"]).unwrap()).unwrap();
    zenko_desktop::set_fake_now(Some(g["now"].as_f64().unwrap()));
    assert_eq!(zenko_desktop::today_iso(), g["today"].as_str().unwrap(), "run the golden and the test on the same day");
    let mut fox = Companion::new(Cfg::from(json!({"user_name": "Anya Fox"})), 1.0, 1000.0);
    check(&fox.shrine_doc(), &g["doc0"], "doc0");
    for (n, st) in g["steps"].as_array().unwrap().iter().enumerate() {
        let mut doc = fox.shrine_doc();
        let before = doc.clone();
        shrine_apply(&mut doc, &st["ops"]);
        check(&doc, &st["applied"], &format!("step{n}.applied"));
        fox.shrine_store(&doc, &before);
        let f = &st["files"];
        for k in ["timetable.json", "deadlines.json", "shrine.json"] {
            let mut got = read(k);
            if k == "deadlines.json" {
                // the real credit_minutes asks plan_targets, which gives every deadline an "id" (the golden stubs it)
                for d in got.as_array_mut().unwrap() {
                    d.as_object_mut().unwrap().shift_remove("id");
                }
            }
            check(&got, &f[k], &format!("step{n}.{k}"));
        }
        let life = read("zenko_life.json");
        for k in ["slog", "journal", "goals", "subject_names", "ema"] {
            check(&life[k], &f["life"][k], &format!("step{n}.life.{k}"));
        }
        check(&life["gym"]["weights"], &f["life"]["weights"], &format!("step{n}.weights"));
        check(&fox.shrine_doc(), &st["doc"], &format!("step{n}.doc"));
    }
    // pure helpers
    let a = &g["apply"];
    let mut d = a[0].clone();
    shrine_apply(&mut d, &a[1]);
    check(&d, &a[2], "apply");
    let items = g["files_in"]["timetable.json"].as_array().unwrap();
    let t0 = zenko_desktop::plan::parse_iso(g["today"].as_str().unwrap()).unwrap();
    for r in g["repeats"].as_array().unwrap() {
        let day = zenko_desktop::plan::iso(t0 + r[0].as_i64().unwrap());
        let got: Vec<Value> = items.iter().filter(|i| tt_repeats_on(i, &day)).map(|i| i["zid"].clone()).collect();
        assert_eq!(json!(got), r[1], "repeats {day}");
    }
    let tt = zenko_desktop::tt::load_tt();
    for r in g["tt_today"].as_array().unwrap() {
        let got: Vec<Value> = zenko_desktop::tt::tt_today(&tt, r[0].as_str().unwrap()).into_iter().map(|i| tt[i]["zid"].clone()).collect();
        assert_eq!(json!(got), r[1], "tt_today {}", r[0]);
    }
    for r in g["url_page"].as_array().unwrap() {
        assert_eq!(json!(url_page(r[0].as_str().unwrap())), r[1], "url_page {}", r[0]);
    }
    for (i, b) in g["blocks"].as_array().unwrap().iter().enumerate() {
        if b[0].get("task").is_some() {
            let mut it = b[0].clone();
            if it.get("zid").is_none() {
                it["zid"] = json!("z");
            }
            check(&shrine_tt_block(&it), &b[1], &format!("block{i}"));
        } else {
            let mut got = shrine_block_tt(&b[0], Some(json!({"plan": "keep", "skip": ["x"]})), 0.5);
            if b[0].get("date").is_none() {
                got.as_object_mut().unwrap().shift_remove("date");
            }
            check(&got, &b[1], &format!("block{i}"));
        }
    }
    // the routes: an unknown page can't read; it can ask, then a "Link them" lets it in
    let o = "https://zenkoshrine.vercel.app";
    assert_eq!(fox.shrine_route("GET", "/zenko/hello", "", b"").0, 403);
    assert_eq!(fox.shrine_route("GET", "/zenko/state", "https://evil.example", b"").0, 401);
    let (c, b, _) = fox.shrine_route("GET", "/zenko/hello", o, b"");
    assert_eq!((c, b["paired"].clone()), (200, json!(false)));
    let (_, b, _) = fox.shrine_route("POST", "/zenko/pair", o, b"{}");
    assert_eq!(b, json!({"paired": false, "pending": true}));
    assert!(fox.shrine_command(&format!("shrine_allow:{o}")));
    let (c, b, _) = fox.shrine_route("GET", "/zenko/state", o, b"");
    assert_eq!(c, 200);
    let rev = b["rev"].as_str().unwrap().to_string();
    check(&b["doc"], &fox.shrine_doc(), "route doc");
    assert_eq!(fox.cfg.s("shrine_url", ""), o);
    let (_, b, _) = fox.shrine_route("GET", &format!("/zenko/state?rev={rev}"), o, b"");
    assert_eq!(b, json!({"rev": rev, "same": true}));
    let body = json!({"ops": [{"p": ["goals", "#x1"], "o": "set", "v": {"id": "x1", "text": "Route test", "date": "2030-01-02", "done": false}}]});
    let (_, b, _) = fox.shrine_route("POST", "/zenko/state", o, body.to_string().as_bytes());
    assert!(b["doc"]["goals"].as_array().unwrap().iter().any(|g| g["text"] == "Route test"));
    assert!(zenko_desktop::plan::load_deadlines().iter().any(|d| d["title"] == "Route test"));
    fox.events.clear();
    let (c, _, _) = fox.shrine_route("POST", "/zenko/open", o, br#"{"where":"library"}"#);
    assert_eq!(c, 200);
    assert!(fox.events.iter().any(|e| matches!(e, zenko_desktop::Ev::Command(c) if c == "open_hub:notebook")));
    assert_eq!(fox.shrine_route("GET", "/zenko/nope", o, b"").0, 404);
    zenko_desktop::set_fake_now(None);
    let _ = std::fs::remove_dir_all(&dir);
}
