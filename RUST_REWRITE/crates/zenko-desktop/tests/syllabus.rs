//! (Rust) The syllabus window: every subject file parses into sections, topics, notes and cards; ratings, the
//! weakest-first pick, the card run and the window's commands work without a panic at several sizes.
use serde_json::json;
use zenko_desktop::syllabus::{self, KEYS, Mode, SylWin, Want, all, key_of, more_url, rating, set_rating, subject, summary, weakest};
use zenko_desktop::toolwin::ToolFonts;
use zenko_desktop::ui::Ui;

struct F;
impl zenko_desktop::ui::Fonts for F {
    fn width(&self, f: &zenko_desktop::ui::Font, s: &str) -> i32 {
        (s.chars().count() as i32) * (f.size.abs().max(6) * 3 / 4)
    }
    fn metrics(&self, f: &zenko_desktop::ui::Font) -> (i32, i32) {
        let s = f.size.abs().max(6);
        (s, s / 3)
    }
}

#[test]
fn every_subject_is_complete() {
    assert_eq!(all().len(), 6);
    let mut total_cards = 0;
    for k in KEYS {
        let s = subject(k).unwrap();
        assert!(!s.title.is_empty() && !s.kanji.is_empty() && !s.sub.is_empty(), "{k} header");
        assert!(!s.more.is_empty(), "{k} links");
        for (_, u) in &s.more {
            assert!(u.starts_with("https://"), "{k} {u}");
        }
        let mut codes = std::collections::HashSet::new();
        for at in s.flat() {
            let t = s.topic(at);
            assert!(codes.insert(t.code.clone()), "{k}: duplicate {}", t.code);
            assert!(!t.title.is_empty(), "{k} {}", t.code);
            assert!(t.notes.len() >= 2, "{k} {} has {} note lines", t.code, t.notes.len());
            assert!(t.cards.len() >= 2, "{k} {} has {} cards", t.code, t.cards.len());
            for (q, a) in &t.cards {
                assert!(!q.is_empty() && !a.is_empty(), "{k} {} empty card", t.code);
            }
            assert!(["", "SL", "HL"].contains(&t.level.as_str()), "{k} {} level {}", t.code, t.level);
        }
        total_cards += s.n_cards();
    }
    // the biggest subjects carry the most
    assert_eq!(subject("bio").unwrap().n_topics(), 40);
    assert_eq!(subject("chem").unwrap().n_topics(), 22);
    assert!(total_cards > 650, "{total_cards} cards");
}

#[test]
fn ratings_summary_and_weakest() {
    let s = subject("chem").unwrap();
    let mut life = json!({});
    assert!(summary(&life, s).contains("22 topics"));
    let flat = s.flat();
    for at in &flat {
        set_rating(&mut life, "chem", &s.topic(*at).code, 4);
    }
    let weak = &s.topic(flat[5]).code;
    set_rating(&mut life, "chem", weak, 1);
    assert_eq!(rating(&life, "chem", weak), 1);
    assert_eq!(weakest(&life, s, None), Some(5));
    assert!(summary(&life, s).starts_with("Rated 22 of 22"));
    set_rating(&mut life, "chem", weak, 0);
    assert_eq!(rating(&life, "chem", weak), 0);
    assert_eq!(key_of("Biology"), Some("bio"));
    assert_eq!(key_of("maths"), Some("math"));
    assert_eq!(key_of("français"), Some("french"));
    assert_eq!(key_of("history"), None);
    let u = more_url("https://x.test/?q={q}&t={t}", s.topic(flat[0]));
    assert!(u.contains("q=S1.1+Introduction") && !u.contains(' '), "{u}");
}

#[test]
fn the_window_runs_every_topic_and_card() {
    let cfg = zenko_desktop::Cfg::from(json!({"shrine_look": true}));
    let th = zenko_desktop::theme::theme(&cfg);
    let tf = ToolFonts { ui: "Segoe UI".into(), serif: "Georgia".into(), jp: "Yu Mincho".into() };
    let mut life = json!({});
    for k in KEYS {
        let mut ui = Ui::new(&th.paper);
        let mut w = SylWin::build(&mut ui, &th, &tf, k, &life);
        for (ww, hh) in [(1040, 740), (560, 420), (1500, 1000)] {
            w.fit(&mut ui, &F, ww, hh);
        }
        let rows = w.rows.len();
        for r in 0..rows {
            let _ = w.cmd(&mut ui, &format!("syl_row:{r}"), &life);
            if w.rows[r].is_none() {
                // a heading picks its first topic; that topic gets its own row next
                continue;
            }
            // rate, run all the cards (miss every other one), then back to the notes
            let wants = w.cmd(&mut ui, "syl_conf:3", &life);
            for x in wants {
                if let Want::Rate(sk, code, v) = x {
                    set_rating(&mut life, &sk, &code, v);
                }
            }
            let n = w.topic().cards.len();
            let _ = w.cmd(&mut ui, "syl_cards", &life);
            let mut deck = 0;
            for i in 0..n {
                let _ = w.cmd(&mut ui, "syl_show", &life);
                let got = w.cmd(&mut ui, if i % 2 == 0 { "syl_got" } else { "syl_miss" }, &life);
                deck += got.iter().filter(|x| matches!(x, Want::Deck(..))).count();
            }
            assert_eq!(deck, n / 2);
            assert!(matches!(&w.mode, Mode::Cards { i, .. } if *i == n));
            let _ = w.cmd(&mut ui, "syl_redo", &life);
            let _ = w.cmd(&mut ui, "syl_notes", &life);
            assert_eq!(w.mode, Mode::Notes);
            w.fit(&mut ui, &F, 1040, 740);
        }
        let more = w.cmd(&mut ui, "syl_more:0", &life);
        assert!(matches!(more.first(), Some(Want::Url(u)) if u.starts_with("https://")));
        // every topic rated 3 now
        let s = syllabus::subject(k).unwrap();
        assert!(s.flat().iter().all(|at| rating(&life, k, &s.topic(*at).code) == 3), "{k}");
        // pressing the same rating again clears it
        let wants = w.cmd(&mut ui, "syl_conf:3", &life);
        assert!(matches!(wants.first(), Some(Want::Rate(_, _, 0))));
        // switch subject through a chip
        let other = w.chips.iter().find(|c| c.1 != k).unwrap().0;
        assert!(w.click(&mut ui, other, &life));
        assert_ne!(w.key, k);
    }
}
