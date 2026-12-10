//! zenko.py's "Edit ema" window (golden/emaedit.json, recorded through the real Tk dialog): the When box it starts
//! with, the line Save shows for an empty ema or an unreadable time, and the ema's new text / time / repeat.
use serde_json::{Value, json};
use zenko_desktop::ema::{ema_edit_read, ema_when_text};

#[test]
fn ema_edit_matches_zenko_py() {
    let g: Value = serde_json::from_str(&std::fs::read_to_string("../../golden/emaedit.json").unwrap()).unwrap();
    let now = g["now"].as_f64().unwrap();
    let dir = std::env::temp_dir().join(format!("zk_emaedit_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("FoxBuddy")).unwrap();
    unsafe { std::env::set_var("APPDATA", &dir) };
    zenko_desktop::set_fake_now(Some(now));
    for (i, c) in g["cases"].as_array().unwrap().iter().enumerate() {
        let b = &c["before"];
        assert_eq!(ema_when_text(b["at"].as_f64(), now), c["start_when"].as_str().unwrap(), "case {i} start");
        assert_eq!(b["repeat"] == "daily", c["start_daily"].as_bool().unwrap(), "case {i} daily box");
        let ty = c["typed"].as_array().unwrap();
        let r = ema_edit_read(ty[0].as_str().unwrap(), ty[1].as_str().unwrap(), now);
        match &c["after"] {
            Value::Null => assert_eq!(r.err(), c["error"].as_str(), "case {i} error"),
            a => {
                let (text, at) = r.unwrap_or_else(|e| panic!("case {i}: {e}"));
                // ema_rewrite on the rack, as Save does
                let mut life = json!({"ema": [{"id": "e1", "text": b["text"], "at": b["at"], "repeat": b["repeat"],
                                               "done": false, "rang": true}]});
                std::fs::write(dir.join("FoxBuddy").join("zenko_life.json"), life.to_string()).unwrap();
                let mut fox = zenko_desktop::Companion::new(zenko_desktop::Cfg::from(json!({"robe": "none"})), 1.0, now);
                fox.ema_rewrite("e1", &text, at, ty[2].as_bool().unwrap());
                life = serde_json::from_str(&std::fs::read_to_string(dir.join("FoxBuddy").join("zenko_life.json")).unwrap()).unwrap();
                let e = &life["ema"][0];
                for k in ["text", "repeat", "rang"] {
                    assert_eq!(e[k], a[k], "case {i} {k}");
                }
                assert_eq!(e["at"].as_f64(), a["at"].as_f64(), "case {i} at");
            }
        }
    }
    zenko_desktop::set_fake_now(None);
}
