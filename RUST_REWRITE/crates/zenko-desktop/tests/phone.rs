//! Phone companion (phone.rs): sealing round trip, the shared test vector the Android app also checks, pairing codes,
//! the agenda (repeats, daily emas, anytime and late plaques, deadlines, soon list), size trimming and health merging.
use serde_json::{Value, json};
use zenko_desktop::phone::*;

const KEY: [u8; 32] = {
    let mut k = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        k[i] = i as u8;
        i += 1;
    }
    k
};
const NONCE: [u8; 12] = [9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 1, 2];
/// the same vector is in android/core/src/test/kotlin/zenko/core/CryptoTest.kt
const VECTOR_PLAIN: &str = r#"{"t":"agenda","hello":"Kon! Kon! 稲荷"}"#;

#[test]
fn seal_open_and_shared_vector() {
    let s = seal_with(&KEY, &NONCE, VECTOR_PLAIN.as_bytes());
    println!("VECTOR {s}");
    assert!(s.starts_with("z1."));
    assert_eq!(open(&KEY, &s).unwrap(), serde_json::from_str::<Value>(VECTOR_PLAIN).unwrap());
    // fixed output: if this changes, update the Kotlin test too
    assert_eq!(s, include_str!("../../../../android/core/src/test/resources/vector_rust.txt").trim());
    // the phone's own sealing (java.util.zip.Deflater + javax.crypto AES/GCM), made by the Kotlin test
    let k = include_str!("../../../../android/core/src/test/resources/vector_kotlin.txt").trim();
    assert_eq!(open(&KEY, k).unwrap(), serde_json::from_str::<Value>(VECTOR_PLAIN).unwrap());
    // wrong key, tampering, foreign text
    let mut k2 = KEY;
    k2[0] ^= 1;
    assert!(open(&k2, &s).is_none());
    let mut bad = s.clone().into_bytes();
    let n = bad.len() - 5;
    bad[n] = if bad[n] == b'A' { b'B' } else { b'A' };
    assert!(open(&KEY, std::str::from_utf8(&bad).unwrap()).is_none());
    assert!(open(&KEY, "hello").is_none());
    let r = seal(&KEY, &json!({"a": 1}));
    assert_ne!(r, seal(&KEY, &json!({"a": 1})), "fresh nonce every time");
    assert_eq!(open(&KEY, &r).unwrap(), json!({"a": 1}));
}

#[test]
fn pairing() {
    let mut b = [0u8; 50];
    for (i, x) in b.iter_mut().enumerate() {
        *x = (i * 7) as u8;
    }
    let p = Pair::from_random(&b);
    assert_eq!(p.topic.len(), 26);
    assert!(p.topic.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    assert_eq!(p.to_phone(), format!("{}d", p.topic));
    assert_eq!(p.from_phone(), format!("{}p", p.topic));
    assert_eq!(Pair::from_json(&p.to_json()).unwrap(), p);
    assert_ne!(Pair::new(), Pair::new());
    use base64::Engine;
    let dec = |c: &str| -> Value {
        serde_json::from_slice(&base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(c.strip_prefix("ZENKO1:").unwrap()).unwrap()).unwrap()
    };
    let j = dec(&pair_code(&p, "Anya", "", "gemini-x"));
    assert_eq!(j["t"], json!(p.topic));
    assert_eq!(j["n"], json!("Anya"));
    assert!(j.get("g").is_none() && j.get("m").is_none());
    let j = dec(&pair_code(&p, "Anya", " AIzaKEY ", "gemini-x"));
    assert_eq!((j["g"].as_str(), j["m"].as_str()), (Some("AIzaKEY"), Some("gemini-x")));
    let html = pair_html(&pair_code(&p, "A", "", ""), false);
    assert!(html.contains("<svg") && html.contains("ZENKO1:"));
    for w in ["phone", "Pair phone!", "link my phone", "new phone code"] {
        assert!(is_pair_cmd(&w.to_lowercase()), "{w}");
    }
    assert!(!is_pair_cmd("phone mum at 5"));
}

/// 2026-12-10 (Thursday) 14:30 in UTC+5:30
const OFF: i64 = 19800;
fn now() -> f64 {
    let day = 20797; // 2026-12-10
    (day * 86400 + 14 * 3600 + 30 * 60 - OFF) as f64
}
fn local(day: i64, h: i64, m: i64) -> i64 {
    (20797 + day) * 86400 + h * 3600 + m * 60 - OFF
}

#[test]
fn agenda_items() {
    assert_eq!(zenko_desktop::plan::iso(20797), "2026-12-10");
    let tt = vec![
        json!({"task": "Bio HL revision", "start": "16:00", "mins": 60, "daily": true, "date": "2026-12-01", "done": ["2026-12-10"], "zid": "b1", "cat": "study"}),
        json!({"task": "Dentist", "start": "09:15", "mins": 30, "daily": false, "date": "2026-12-11", "done": []}),
        json!({"task": "Gym", "start": "18:00", "mins": 45, "daily": false, "date": "2026-12-07", "repeat": "weekly", "done": [], "zid": "g"}),
        json!({"task": "Skipped", "start": "07:00", "mins": 10, "daily": true, "date": "2026-12-01", "skip": ["2026-12-10"], "done": [], "zid": "s"}),
    ];
    let dls = vec![
        json!({"title": "Chem IA draft", "date": "2026-12-12", "time": "", "kind": "IA", "zid": "c"}),
        json!({"title": "Maths test", "date": "2026-12-15", "time": "08:30", "kind": "Test", "zid": "m", "done": false}),
        json!({"title": "Mocks", "date": "2027-01-20", "kind": "Exam"}),
        json!({"title": "Far", "date": "2027-06-01", "kind": "Exam"}),
        json!({"title": "Old done", "date": "2027-01-02", "done": true}),
    ];
    let emas = vec![
        json!({"id": "e1", "text": "Call mum", "at": local(0, 19, 0) as f64 + 0.5, "done": false}),
        json!({"id": "e2", "text": "Water plants", "at": null, "done": false}),
        json!({"id": "e3", "text": "Pack bag", "at": local(-2, 8, 0), "done": false}),
        json!({"id": "e4", "text": "Old", "at": local(-2, 8, 0), "done": true}),
        json!({"id": "e5", "text": "Vitamins", "at": local(0, 21, 0) + 600, "base_at": local(-5, 21, 0), "repeat": "daily", "done": true}),
        json!({"id": 77, "text": "Numeric id", "at": local(1, 7, 5), "done": false}),
    ];
    let a = agenda(&tt, &dls, &emas, now(), OFF, "Anya");
    assert_eq!(a["day"], "2026-12-10");
    assert_eq!(a["name"], "Anya");
    let items = a["items"].as_array().unwrap();
    let find = |id: &str| items.iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("{id} missing: {a}")).clone();
    let bio = find("tt:b1:2026-12-10");
    assert_eq!((bio["at"].as_i64(), bio["mins"].as_i64(), bio["done"].as_bool(), bio["cat"].as_str()), (Some(local(0, 16, 0)), Some(60), Some(true), Some("study")));
    assert_eq!(find("tt:b1:2026-12-11")["done"], false);
    assert_eq!(items.iter().filter(|x| x["id"].as_str().unwrap().starts_with("tt:b1:")).count(), 7);
    let dentist: Vec<&Value> = items.iter().filter(|x| x["title"] == "Dentist").collect();
    assert_eq!(dentist.len(), 1);
    assert_eq!(dentist[0]["at"].as_i64(), Some(local(1, 9, 15)));
    // weekly from Monday 7th: next Monday is the 14th
    let gym: Vec<i64> = items.iter().filter(|x| x["title"] == "Gym").map(|x| x["at"].as_i64().unwrap()).collect();
    assert_eq!(gym, vec![local(4, 18, 0)]);
    assert!(!items.iter().any(|x| x["id"] == "tt:s:2026-12-10"));
    assert!(items.iter().any(|x| x["id"] == "tt:s:2026-12-11"));
    let chem = find("dl:c");
    assert_eq!((chem["allday"].as_bool(), chem["at"].as_i64(), chem["cat"].as_str()), (Some(true), Some(local(2, 0, 0)), Some("IA")));
    assert_eq!(find("dl:m")["at"].as_i64(), Some(local(5, 8, 30)));
    assert_eq!(find("ema:e1")["at"].as_i64(), Some(local(0, 19, 0)));
    assert_eq!(find("ema:e3")["late"], true);
    assert!(!items.iter().any(|x| x["id"] == "ema:e4"));
    // daily: today's snoozed time, then the base time every other day; done only today
    let v0 = find("ema:e5:2026-12-10");
    assert_eq!((v0["at"].as_i64(), v0["done"].as_bool()), (Some(local(0, 21, 0) + 600), Some(true)));
    let v1 = find("ema:e5:2026-12-11");
    assert_eq!((v1["at"].as_i64(), v1["done"].as_bool()), (Some(local(1, 21, 0)), Some(false)));
    assert_eq!(find("ema:77")["title"], "Numeric id");
    assert_eq!(a["anytime"], json!([{"id": "ema:e2", "k": "ema", "title": "Water plants", "done": false}]));
    assert_eq!(a["soon"], json!([{"title": "Mocks", "date": "2027-01-20", "kind": "Exam"}]));
    let ats: Vec<i64> = items.iter().map(|x| x["at"].as_i64().unwrap()).collect();
    assert!(ats.windows(2).all(|w| w[0] <= w[1]), "sorted");
    // hash ignores the timestamp, sees real changes
    let mut b = a.clone();
    b["at"] = json!(1);
    assert_eq!(agenda_hash(&a), agenda_hash(&b));
    b["items"][0]["done"] = json!(true);
    assert_ne!(agenda_hash(&a), agenda_hash(&b));
}

#[test]
fn big_agenda_is_trimmed_to_one_message() {
    let tt: Vec<Value> = (0..40).map(|i| json!({"task": format!("Block {i} {:x} {:x}", (i as u64 + 3).wrapping_mul(0x9e3779b97f4a7c15), (i as u64 + 11).wrapping_mul(0xbf58476d1ce4e5b9)),
                                                "start": format!("{:02}:{:02}", 6 + i / 3, (i % 3) * 20), "mins": 20, "daily": true,
                                                "date": "2026-12-01", "done": [], "zid": format!("{:x}", (i as u64 + 5).wrapping_mul(0x94d049bb133111eb))})).collect();
    let a = agenda(&tt, &[], &[], now(), OFF, "A");
    assert!(seal(&KEY, &a).len() > MAX_BODY);
    let s = seal_agenda(&KEY, &a);
    assert!(s.len() <= MAX_BODY, "{}", s.len());
    let back = open(&KEY, &s).unwrap();
    let first = back["items"][0]["id"].as_str().unwrap();
    assert!(first.ends_with("2026-12-10"), "today is kept: {first}");
    assert!(back["items"].as_array().unwrap().len() >= 40, "{}", back["items"].as_array().unwrap().len());
}

#[test]
fn from_phone_and_health() {
    let h = json!({"t": "health", "days": [{"d": "2026-12-10", "steps": 8241, "sleep_min": 432, "rhr": 58, "kcal": 2140,
                                            "workouts": [{"type": "Run", "mins": 32}]}, {"d": "nope"}]});
    let Some(FromPhone::Health(days)) = read_phone(&h) else { panic!() };
    assert_eq!(days.len(), 1);
    assert_eq!(read_phone(&json!({"t": "done", "ref": "ema:e1"})), Some(FromPhone::Done("ema:e1".into())));
    assert_eq!(read_phone(&json!({"t": "x"})), None);
    let mut store = Value::Null;
    health_merge(&mut store, &days, 5.0);
    health_merge(&mut store, &[json!({"d": "2026-12-09", "steps": 10})], 6.0);
    assert_eq!(store["synced"], 6);
    assert_eq!(store["days"].as_object().unwrap().keys().collect::<Vec<_>>(), vec!["2026-12-09", "2026-12-10"]);
    assert_eq!(health_line(&store, "2026-12-10"), "8,241 steps  ·  slept 7h 12m  ·  resting 58 bpm  ·  2,140 kcal  ·  Run 32m");
    assert_eq!(health_line(&store, "2026-12-01"), "");
    let many: Vec<Value> = (0..70).map(|i| json!({"d": zenko_desktop::plan::iso(20700 + i), "steps": i})).collect();
    health_merge(&mut store, &many, 7.0);
    assert_eq!(store["days"].as_object().unwrap().len(), 60);
}

#[test]
fn remote_status_and_commands() {
    // status: what the phone's remote shows
    let st = status(Some(("Bio HL", 1500.0, 61.7, false, 3.2, Some("tt:abc:2026-12-12".into()))), None, Some(1_800_000_500.4), 3600.9,
                    1_800_000_000.0);
    assert_eq!(st, json!({"t": "status", "v": 1, "at": 1_800_000_000i64,
        "s": {"task": "Bio HL", "planned": 1500, "elapsed": 61, "paused": false, "dist": 3, "ref": "tt:abc:2026-12-12"},
        "brk": null, "lock": 1_800_000_500i64, "today": 3600}));
    let idle = status(None, Some((300.0, 10.0)), None, 0.0, 5.0);
    assert_eq!(idle["s"], Value::Null);
    assert_eq!(idle["brk"], json!({"planned": 300, "elapsed": 10}));
    // the hash moves on real changes and every 3 minutes of running, not every second
    let at = |e: f64, paused: bool| status_hash(&status(Some(("A", 1500.0, e, paused, 0.0, None)), None, None, 0.0, 9.0));
    assert_eq!(at(10.0, false), at(170.0, false));
    assert_ne!(at(10.0, false), at(190.0, false));
    assert_ne!(at(10.0, false), at(10.0, true));
    // the remote's commands
    assert_eq!(read_phone(&json!({"t": "cmd", "c": "pause"})), Some(FromPhone::Cmd("pause".into(), json!({"t": "cmd", "c": "pause"}))));
    assert_eq!(read_phone(&json!({"t": "cmd", "c": "format_disk"})), None);
    assert_eq!(read_phone(&json!({"t": "cmd"})), None);

    let dir = std::env::temp_dir().join(format!("zenko-remote-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    unsafe { std::env::set_var("APPDATA", &dir) };
    let mut fox = zenko_desktop::Companion::new(zenko_desktop::Cfg::from(json!({"robe": "none", "ema_plan": false})), 1.0, 1000.0);
    fox.tt = vec![json!({"task": "Chem HL past paper", "start": "16:00", "mins": 45, "zid": "z9"})];
    assert!(fox.phone_command(1000.0, "ping", &json!({})));
    assert!(!fox.phone_command(1000.0, "pause", &json!({})), "nothing to pause");
    assert!(fox.phone_command(1000.0, "start", &json!({"ref": "tt:z9:2026-12-12"})));
    let s = fox.session.as_ref().unwrap();
    assert_eq!((s.task.as_str(), s.planned, s.item), ("Chem HL past paper", 2700.0, Some(0)));
    assert_eq!(fox.phone_status()["s"]["ref"].as_str().unwrap().split(':').nth(1), Some("z9"));
    assert!(!fox.phone_command(1001.0, "start", &json!({"task": "other"})), "one session at a time");
    assert!(fox.phone_command(1002.0, "pause", &json!({})));
    assert!(fox.session.as_ref().unwrap().paused);
    assert!(!fox.phone_command(1003.0, "pause", &json!({})), "already paused");
    assert!(fox.phone_command(1004.0, "resume", &json!({})));
    assert!(!fox.session.as_ref().unwrap().paused);
    assert!(fox.phone_command(1005.0, "stop", &json!({})));
    assert!(fox.session.is_none());
    assert!(fox.phone_command(1006.0, "start", &json!({"task": "  Psych notes ", "mins": 999})));
    assert_eq!((fox.session.as_ref().unwrap().task.as_str(), fox.session.as_ref().unwrap().planned), ("Psych notes", 240.0 * 60.0));
    assert!(fox.phone_command(1007.0, "break", &json!({"mins": 10})));
    assert_eq!(fox.brk.as_ref().unwrap().planned, 600.0);
    assert!(fox.session.as_ref().unwrap().paused, "a break pauses the session");
    assert!(fox.phone_command(1008.0, "endbreak", &json!({})));
    assert!(fox.brk.is_none() && !fox.session.as_ref().unwrap().paused);
    assert!(fox.phone_command(1009.0, "finish", &json!({})));
    assert!(fox.session.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
