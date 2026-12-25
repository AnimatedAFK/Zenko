//! The phone's copy of everything (phonesync.rs): patches, long messages in pieces, and a whole conversation with a
//! phone: first link, a tick on the phone, a change on the laptop, a phone that missed something.
use serde_json::{Value, json};
use zenko_desktop::phone::{open, seal};
use zenko_desktop::phonesync::*;
use zenko_desktop::shrine::shrine_apply;
use zenko_desktop::{Cfg, Companion};

const KEY: [u8; 32] = [7; 32];

#[test]
fn diff_then_apply_gives_the_other_document() {
    let a = json!({"blocks": [{"id": "a", "title": "Bio", "done": {}}, {"id": "b", "title": "Chem"}], "name": "", "intent": {"2026-12-24": "rest"},
                   "gym": {"goal": {"weight": null}, "weights": [{"date": "2026-12-01", "kg": 70}]}});
    let b = json!({"blocks": [{"id": "a", "title": "Bio HL", "done": {"2026-12-25": true}}, {"id": "c", "title": "Gym"}], "name": "Kit", "intent": {},
                   "gym": {"goal": {"weight": 68.5}, "weights": [{"date": "2026-12-01", "kg": 70}, {"date": "2026-12-25", "kg": 69.8}]}});
    let ops = diff(&a, &b);
    let mut c = a.clone();
    shrine_apply(&mut c, &json!(ops));
    assert_eq!(c, b);
    assert!(diff(&b, &b).is_empty());
    // ticking a block is one small patch, not the whole list
    assert!(ops.contains(&json!({"p": ["blocks", "#a", "done", "2026-12-25"], "o": "set", "v": true})), "{ops:?}");
}

#[test]
fn long_messages_travel_in_pieces() {
    // text that doesn't compress away
    let mut x = 88172645463325252u64;
    let noise: String = (0..60_000).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; char::from(33 + (x >> 40) as u8 % 90) }).collect();
    let v = json!({"t": "doc", "full": noise});
    let ps = seal_pieces(&KEY, &v);
    assert!(ps.len() > 5 && ps.iter().all(|p| p.len() <= 4096 && p.starts_with("z1p.")), "{}", ps.len());
    let mut j = Joiner::default();
    let mut got = None;
    for p in ps.iter().rev() {
        assert!(got.is_none());
        got = j.take(p);
        assert_eq!(j.waiting(), got.is_none());
    }
    assert_eq!(open(&KEY, &got.unwrap()).unwrap(), v);
    // short ones pass through untouched, nonsense is dropped
    let s = seal(&KEY, &json!({"t": "sync"}));
    assert_eq!(j.take(&s).as_deref(), Some(s.as_str()));
    assert!(j.take("z1p.x.9.2.abc").is_none() && j.take("z1p.x.0.0.a").is_none() && j.take("z1p.").is_none());
}

fn today() -> String {
    zenko_desktop::today_iso()
}

#[test]
fn a_conversation_with_the_phone() {
    let dir = std::env::temp_dir().join(format!("zenko-phonesync-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("FoxBuddy")).unwrap();
    // SAFETY: the only test in this file that touches the data folder
    unsafe { std::env::set_var("APPDATA", &dir) };
    let day = today();
    std::fs::write(dir.join("FoxBuddy/timetable.json"), json!([{"task": "Bio HL", "start": "16:00", "mins": 45, "date": day, "daily": false, "done": []}]).to_string()).unwrap();
    std::fs::write(dir.join("FoxBuddy/deadlines.json"), json!([{"title": "Chem IA draft", "date": day, "kind": "IA", "done": false}]).to_string()).unwrap();
    let mut fox = Companion::new(Cfg::from(json!({"robe": "none", "ema_plan": false})), 1.0, 1000.0);
    let ap = |doc: &mut Value, m: &Value| {
        if m["full"].is_object() { *doc = m["full"].clone() } else { shrine_apply(doc, &m["ops"]) }
        m["rev"].as_str().unwrap().to_string()
    };

    // first link: the phone has nothing and gets everything
    let m = fox.phone_sync(&[json!({"t": "sync", "n": 0, "rev": "", "hi": 1})]).unwrap();
    let mut phone = Value::Null;
    let mut rev = ap(&mut phone, &m);
    assert_eq!(phone["blocks"][0]["title"], "Bio HL");
    assert_eq!(phone["goals"][0]["text"], "Chem IA draft");
    // opening again with nothing new costs nothing
    assert!(fox.phone_sync(&[json!({"t": "sync", "n": 0, "rev": rev})]).is_none());
    assert!(fox.phone_push().is_none());

    // the phone ticks the block and the deadline, and adds a block; all of it lands in Zenko's own files
    let (bid, gid) = (phone["blocks"][0]["id"].as_str().unwrap().to_string(), phone["goals"][0]["id"].as_str().unwrap().to_string());
    let ops = json!([{"p": ["blocks", format!("#{bid}"), "done", day], "o": "set", "v": true}, {"p": ["goals", format!("#{gid}"), "done"], "o": "set", "v": true},
                     {"p": ["blocks", "#ph1"], "o": "set", "v": {"id": "ph1", "title": "French oral", "cat": "study", "start": 1080, "dur": 30, "repeat": "none", "date": day, "done": {}}}]);
    let m = fox.phone_sync(&[json!({"t": "sync", "n": 41, "rev": rev, "ops": ops})]).unwrap();
    assert_eq!((m["n"].as_i64(), m["from"].as_str()), (Some(41), Some(rev.as_str())));
    rev = ap(&mut phone, &m);
    assert_eq!(fox.tt.len(), 2);
    assert_eq!(fox.tt[0]["done"], json!([day]));
    assert_eq!(fox.tt[1]["task"], "French oral");
    assert!(zenko_desktop::plan::load_deadlines()[0]["done"] == true);
    assert_eq!(phone, fox.shrine_doc());
    // the same change again (its answer was lost): acknowledged, nothing doubled
    let m = fox.phone_sync(&[json!({"t": "sync", "n": 42, "rev": rev, "ops": ops})]).unwrap();
    assert_eq!((m["n"].as_i64(), m["ops"].as_array().map(Vec::len), m["rev"].as_str()), (Some(42), Some(0), Some(rev.as_str())));
    assert_eq!(fox.tt.len(), 2);

    // a change on the laptop while the phone is open goes over as a small patch
    fox.tt[1]["mins"] = json!(50);
    let m = fox.phone_push().unwrap();
    assert_eq!(m["ops"].as_array().unwrap().len(), 1, "{m}");
    ap(&mut phone, &m);
    assert_eq!(phone["blocks"][1]["dur"], 50);
    // a phone that missed that message still holds the old one: it gets everything again
    assert!(fox.phone_sync(&[json!({"t": "sync", "n": 0, "rev": rev})]).unwrap()["full"].is_object());
    // a whole term planned in one go: every block has an id of its own, also after an older Zenko gave two the same
    fox.tt = (0..400).map(|i| json!({"task": format!("Block {i}"), "start": "10:00", "mins": 30, "date": day, "daily": false, "done": [], "zid": if i < 2 { "same" } else { "" }})).collect();
    let doc = fox.shrine_doc();
    let ids: std::collections::HashSet<String> = doc["blocks"].as_array().unwrap().iter().map(|b| b["id"].to_string()).collect();
    assert_eq!(ids.len(), 400);
    let _ = std::fs::remove_dir_all(&dir);
}
