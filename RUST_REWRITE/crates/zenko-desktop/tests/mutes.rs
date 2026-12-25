//! The three mute buttons (sounds, speech, music): each has its own setting and silences only its own kind. And the
//! settings that used to be saved without anything reading them.
use serde_json::json;
use std::sync::Mutex;
use zenko_desktop::sound::{MUTES, Mute, SoundCfg, Variety, beep_file, migrate_mutes, mute_words, mutes, ui_file};
use zenko_desktop::{Cfg, Companion, Ev};

static LOCK: Mutex<()> = Mutex::new(());

fn scratch(name: &str) -> std::sync::MutexGuard<'static, ()> {
    let g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join(format!("zk_mutes_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    unsafe { std::env::set_var("APPDATA", &d) };
    g
}

#[test]
fn each_mute_silences_only_its_own_kind() {
    let _g = scratch("each");
    for off in 0..8u8 {
        let m = [off & 1 != 0, off & 2 != 0, off & 4 != 0];
        let mut fox = Companion::new(Cfg::from(json!({"mute_split": true, "voice_clips": "synth"})), 0.5, 0.0);
        fox.music_apply();
        for (i, k) in MUTES.into_iter().enumerate() {
            k.set(&mut fox.cfg, m[i]);
        }
        assert_eq!(mutes(&fox.cfg), m);
        // sounds: chirps and interface sounds
        let sc = SoundCfg::from(&fox.cfg);
        assert_eq!(beep_file("hello", false, &mut Variety::default(), 10.0, &sc, 0.5).is_none(), m[0], "{m:?} chirp");
        assert_eq!(ui_file("tap", &sc).is_none(), m[0], "{m:?} interface sound");
        // speech: a reminder read aloud (muted, it only chimes)
        fox.events.clear();
        fox.cfg.raw["remind_voice"] = json!("english");
        fox.remind_aloud("Kon! Chemistry starts now");
        assert_eq!(fox.events.iter().any(|e| matches!(e, Ev::SayAloud(_))), !m[1], "{m:?} speech");
        // music
        fox.music_sync();
        assert_eq!(fox.music.bgm_state.as_ref().unwrap().0, !m[2], "{m:?} music");
        // saved, so the next start is the same
        assert_eq!(mutes(&Cfg::load()), m);
    }
}

#[test]
fn an_old_mute_stays_as_quiet_as_it_was() {
    for (old, want) in [(json!({}), [false; 3]), (json!({"voice_muted": true}), [true, true, false]),
                        (json!({"sound": false, "bgm": false}), [true, true, true])] {
        let _g = scratch("old");
        zenko_desktop::update_config(&mut Cfg::from(json!({})), |v| *v = old.clone());
        let mut c = Cfg::load();
        migrate_mutes(&mut c);
        assert_eq!(mutes(&c), want, "{old}");
        // once only: unmuting one of them later isn't undone
        Mute::Sounds.set(&mut c, false);
        let mut c = Cfg::load();
        migrate_mutes(&mut c);
        assert_eq!(mutes(&c), [false, want[1], want[2]]);
    }
}

#[test]
fn chat_mute_words() {
    let w = |s: &str| mute_words(s).map(|(v, off)| (v.iter().map(|m| m.key()).collect::<Vec<_>>(), off));
    assert_eq!(w("mute the music"), Some((vec!["music"], true)));
    assert_eq!(w("unmute your voice"), Some((vec!["speech"], false)));
    assert_eq!(w("mute your sounds!"), Some((vec!["sounds"], true)));
    assert_eq!(w("mute"), Some((vec!["sounds", "speech", "music"], true)));
    assert_eq!(w("unmute everything"), Some((vec!["sounds", "speech", "music"], false)));
    assert_eq!(w("mute my phone"), None);
    assert_eq!(w("what does mute mean"), None);
}

#[test]
fn music_settings_take_effect_at_once() {
    let _g = scratch("music");
    let mut fox = Companion::new(Cfg::from(json!({})), 0.5, 0.0);
    fox.music_apply();
    fox.events.clear();
    fox.cfg.raw["bgm_volume"] = json!(6);
    fox.music_sync();
    assert!(fox.events.iter().any(|e| matches!(e, Ev::Bgm(Some((_, 6))))));
    fox.events.clear();
    fox.music_sync();
    assert!(fox.events.is_empty(), "only on a change");
}

/// every switch and choice on the Settings and Customize pages saves to a name that something else reads
#[test]
fn no_setting_is_saved_for_nothing() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let mut pages = String::new();
    let mut rest = String::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if !n.ends_with(".rs") {
            continue;
        }
        let s = std::fs::read_to_string(e.path()).unwrap();
        if n == "setpage.rs" || n == "custpage.rs" { pages += &s } else { rest += &s }
    }
    let re = regex::Regex::new(r#"check\([^;]*?,\s*"([a-z0-9_]+)",\s*(?:true|false)\)|\],\s*"([a-z0-9_]+)",\s*&"#).unwrap();
    // (rows only zenko.py's own look has)
    let old = ["borderless", "title_font"];
    let mut n = 0;
    for c in re.captures_iter(&pages) {
        let k = c.get(1).or(c.get(2)).unwrap().as_str();
        n += 1;
        assert!(old.contains(&k) || rest.contains(&format!("\"{k}\"")), "nothing reads the setting {k:?}");
    }
    assert!(n > 50, "found only {n}");
}

#[test]
fn a_file_is_summarised_and_makes_cards() {
    let _g = scratch("file");
    let text = "Osmosis: the movement of water across a partially permeable membrane.\nDiffusion is the net movement of \
                particles from a high to a low concentration.\nActive transport uses energy from ATP to move particles \
                against their gradient.\nEnzyme: a protein that speeds up a reaction without being used up.\n";
    let s = zenko_desktop::filetalk::summarise_offline("bio notes.txt", text);
    assert!(s.starts_with("Kon! The key points of") && s.contains('\u{2022}'), "{s}");
    let p = std::env::temp_dir().join(format!("zk_bio notes_{}.txt", std::process::id()));
    std::fs::write(&p, text).unwrap();
    let mut fox = Companion::new(Cfg::from(json!({"llm_enabled": false})), 0.5, 0.0);
    fox.cards_from_file(p, "bio");
    let jobs = fox.take_jobs();
    assert_eq!(jobs.len(), 1);
    for j in jobs {
        fox.job_done(1.0, j.run());
    }
    let cards = fox.life_now()["cards"].as_array().cloned().unwrap_or_default();
    assert!(cards.iter().any(|c| c["q"] == "What is osmosis?"), "{cards:?}");
}
