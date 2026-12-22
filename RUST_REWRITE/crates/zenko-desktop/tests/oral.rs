//! (Rust) The French oral practice: every question has its words, starter, model answer and recording; the feedback
//! finds the usual mistakes and leaves correct French alone; and the window runs a whole mock, quick questions and
//! picture talks, with late transcripts, a dead microphone and early stops.
use serde_json::{Value, json};
use zenko_desktop::oral::{self, bank, check};
use zenko_desktop::oralwin::{OralWin, PREP, RunKind, Stage, Turn, Want};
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
fn the_bank_is_complete() {
    let b = bank();
    assert_eq!((b.themes.len(), b.scenes.len(), b.qs.len(), b.says.len()), (5, 10, 80, 5));
    let mut ids = std::collections::HashSet::new();
    for q in &b.qs {
        assert!(ids.insert(&q.id), "{} twice", q.id);
        assert!(["present", "past", "future", "conditional"].contains(&q.tense.as_str()), "{} {}", q.id, q.tense);
        assert!(!q.fr.is_empty() && !q.en.is_empty() && !q.start.is_empty() && b.theme(&q.theme).is_some(), "{}", q.id);
        assert!(oral::clip_secs(&format!("q:{}", q.id)) > 0.8 && oral::clip_secs(&format!("m:{}", q.id)) > 5.0, "{} recording", q.id);
    }
    for t in &b.themes {
        assert_eq!(b.scenes.iter().filter(|s| s.theme == t.id).count(), 2);
        assert_eq!(b.qs.iter().filter(|q| q.theme == t.id && q.scene.is_empty()).count(), 8);
    }
    for s in &b.scenes {
        assert_eq!((s.words.len(), b.qs.iter().filter(|q| q.scene == s.id).count()), (5, 4), "{}", s.id);
        assert!(oral::clip_secs(&format!("p:{}", s.id)) > 20.0);
        let p = oral::photo(&s.id, 456).unwrap();
        assert_eq!((p.w, p.h, p.px.len()), (456, 304, 456 * 304));
    }
    for s in &b.says {
        assert!(oral::clip_secs(&format!("say:{}", s.0)) > 1.0);
    }
}

#[test]
fn recordings_decode_to_their_length() {
    for id in ["q:id1", "m:pl3", "p:neige", "say:end"] {
        let w = oral::clip_wav(id).unwrap();
        assert_eq!((&w[..4], &w[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
        let rate = u32::from_le_bytes(w[24..28].try_into().unwrap()) as f64;
        let secs = (w.len() - 44) as f64 / 2.0 / rate;
        assert!((secs - oral::clip_secs(id)).abs() < 0.1, "{id}: {secs} against {}", oral::clip_secs(id));
        assert!(zenko_desktop::voice::mic_peak(&w[44..]) > 8000, "{id} is too quiet");
    }
    assert!(oral::clip_wav("q:none").is_none());
}

/// the model answers are correct French: no "Fix this", and they show what the checklist asks for
#[test]
fn model_answers_pass_their_own_check() {
    let (mut ok, mut of) = (0, 0);
    for q in &bank().qs {
        let f = check(&q.model, 20.0, &q.tense, false);
        assert!(f.fixes.is_empty(), "{}: {:?}", q.id, f.fixes);
        assert!(f.words >= 20, "{}: {} words", q.id, f.words);
        if q.tense != "present" {
            assert!(f.points.last().unwrap().ok, "{} ({}): {}", q.id, q.tense, q.model);
        }
        (ok, of) = (ok + f.score().0, of + f.score().1);
    }
    assert!(ok * 100 / of >= 70, "{ok} of {of}");
    for s in &bank().scenes {
        let f = check(&s.model, 80.0, "present", true);
        assert!(f.fixes.is_empty(), "{}: {:?}", s.id, f.fixes);
        assert_eq!(f.score().0, f.score().1, "{}: {:?}", s.id, f.points);
    }
}

#[test]
fn usual_mistakes_are_found() {
    for (said, want) in [
        ("Je suis 17 ans", "j'ai 17 ans"),
        ("Euh, je suis très faim", "j'ai très faim"),
        ("Hier j\u{2019}ai allé au parc", "je suis allé(e)"),
        ("J'ai beaucoup des amis", "beaucoup d'amis"),
        ("il y a trop des voitures", "trop de voitures"),
        ("je vais à le cinéma", "au cinéma"),
        ("je joue le foot", "joue au foot"),
        ("je joue le piano", "joue du piano"),
        ("j'écoute à la musique", "écoute la musique"),
        ("je veux que aller à Paris", "je veux aller"),
        ("j'ai visité mes grands-parents", "rendre visite à mes grands-parents"),
        ("c'est plus bon", "meilleur(e)"),
        ("il est chaud en été", "il fait chaud en été"),
        ("elle porte une rouge robe", "une robe rouge"),
        ("mon famille est grande", "ma famille"),
        ("j'aime pas le sport", "je n'aime pas"),
        ("les gens est contents", "les gens sont"),
    ] {
        let f = check(said, 5.0, "present", false);
        assert!(f.fixes.iter().any(|x| x.1 == want), "{said}: {:?}", f.fixes);
    }
    // correct French that looks close to a mistake
    for said in ["Je n'aime pas le sport", "Beaucoup de gens parlent", "Il est beau", "Je suis allé au lycée", "J'ai visité le musée",
                 "Je ne sais pas", "un vert foncé", "j'ai parlé avec mon amie", "Il est facile de le faire", "la vie est belle"] {
        assert!(check(said, 5.0, "present", false).fixes.is_empty(), "{said}: {:?}", check(said, 5.0, "present", false).fixes);
    }
}

#[test]
fn tenses_are_told_apart() {
    use oral::{has_conditional, has_future, has_past};
    for s in ["j'ai mangé", "nous avons fait", "je suis allé", "c'était bien", "je jouais au parc", "ma mère a préparé"] {
        assert!(has_past(s), "{s}");
        assert!(!has_future(s) && !has_conditional(s), "{s}");
    }
    for s in ["je vais manger", "il y aura", "nous irons", "je serai médecin", "ils prendront le train", "on va faire"] {
        assert!(has_future(s), "{s}");
        assert!(!has_past(s) && !has_conditional(s), "{s}");
    }
    for s in ["je voudrais", "ce serait bien", "j'irais", "ils pourraient", "il ferait chaud"] {
        assert!(has_conditional(s), "{s}");
        assert!(!has_past(s) && !has_future(s), "{s}");
    }
    for s in ["j'aime le sport", "il a aussi un chat", "c'est vrai", "je fais du vélo", "je vais au parc", "un opéra", "j'ai trois sœurs"] {
        assert!(!has_past(s) && !has_future(s) && !has_conditional(s), "{s}");
    }
}

#[test]
fn feedback_without_words_and_with_them() {
    let f = check("", 12.0, "present", false);
    assert!(f.md(false).contains("Nothing written down"));
    let f = check("J'aime le sport parce que c'est bien, mais je pense que c'est très fatigant.", 10.0, "present", false);
    assert_eq!(f.richer.len(), 3);
    let md = f.md(true);
    assert!(md.contains("Better phrases") && md.contains("words a minute"), "{md}");
}

fn setup(ears: bool) -> (Ui, OralWin, Value) {
    let th = zenko_desktop::theme::theme(&zenko_desktop::Cfg::from(json!({"theme": "snow", "shrine_look": true})));
    let f = ToolFonts { ui: "Segoe UI".into(), serif: "Georgia".into(), jp: "Yu Mincho".into() };
    let mut ui = Ui::new(&th.paper);
    let life = json!({});
    let o = OralWin::build(&mut ui, &th, &f, 1.0, ears, "", 42, &life);
    (ui, o, life)
}

fn run(o: &mut OralWin, ui: &mut Ui, t: &mut f64, secs: f64, life: &Value) -> Vec<Want> {
    let mut w = vec![];
    let end = *t + secs;
    while *t < end {
        *t += 0.1;
        w.extend(o.tick(ui, *t, life).0);
    }
    o.fit(ui, &F, 1080, 760);
    w
}

#[test]
fn a_whole_mock() {
    let (mut ui, mut o, mut life) = setup(true);
    let mut t = 100.0;
    assert_eq!(o.cmd(&mut ui, "or_mock", t, &life), vec![Want::Say(vec!["say:hello".into()])]);
    assert_eq!(o.stage, Stage::Pick);
    let th = |id: &str| bank().scene(id).unwrap().theme.clone();
    assert_ne!(th(&o.pair[0]), th(&o.pair[1]));
    let _ = o.cmd(&mut ui, "or_choose:1", t, &life);
    assert_eq!((o.stage, &o.scene), (Stage::Prep, &o.pair[1]));
    // the exam starts by itself after the 15 minutes
    assert!(run(&mut o, &mut ui, &mut t, PREP - 5.0, &life).is_empty());
    assert_eq!(o.stage, Stage::Prep);
    let w = run(&mut o, &mut ui, &mut t, 5.5, &life);
    assert_eq!(w, vec![Want::Say(vec!["say:present".into()])]);
    assert_eq!(o.turns.len(), 10);
    let mine = th(&o.scene);
    let part3: Vec<String> = o.turns.iter().filter_map(|x| match x { Turn::Ask(q, 3) => Some(bank().q(q).unwrap().theme.clone()), _ => None }).collect();
    assert!(part3.len() == 5 && !part3.contains(&mine));
    let mut nums = vec![];
    for i in 0..10 {
        assert_eq!((o.stage, o.at), (Stage::Speak, i));
        let w = run(&mut o, &mut ui, &mut t, 20.0, &life);
        let n = o.answers[i].num;
        assert_eq!(w, vec![Want::Rec(n)], "turn {i}");
        let w = o.key(&mut ui, 0x20, t, &life);
        assert!(w.contains(&Want::Stop(n, true)), "{w:?}");
        nums.push(n);
        if i == 4 {
            // part 3 is announced
            assert!(w.iter().any(|x| matches!(x, Want::Say(s) if s[0] == "say:part3" && s.len() == 2)), "{w:?}");
        }
    }
    assert_eq!(o.stage, Stage::Report);
    // the transcripts come in late: the mock is remembered once, after the last of them
    let mut mocks = 0;
    for (i, n) in nums.iter().enumerate() {
        let m = match &o.turns[i] { Turn::Present(s) => bank().scene(s).unwrap().model.clone(), Turn::Ask(q, _) => bank().q(q).unwrap().model.clone() };
        for w in o.heard(&mut ui, *n, Ok(m), t, &life) {
            match w {
                Want::Note(id, sc) => oral::note(&mut life, &id, sc, "2026-12-22"),
                Want::Mock(s, secs, words, sc) => {
                    mocks += 1;
                    assert_eq!(i, 9);
                    assert!(secs > 100.0 && words > 300 && sc.0 <= sc.1);
                    oral::note_mock(&mut life, "2026-12-22", &s, secs, words, sc);
                }
                _ => {}
            }
        }
    }
    assert_eq!(mocks, 1);
    assert_eq!(life["oral"]["mocks"].as_array().unwrap().len(), 1);
    assert_eq!(life["oral"]["q"].as_object().unwrap().len(), 10);
    assert!(o.report_md().contains("Part 3") && o.report_md().contains("isn't an IB mark"));
    // go through the answers, back to the report, home
    let _ = o.cmd(&mut ui, "or_review", t, &life);
    for _ in 0..10 {
        assert_eq!(o.stage, Stage::Check);
        o.fit(&mut ui, &F, 900, 600);
        let _ = o.cmd(&mut ui, "or_next", t, &life);
    }
    assert_eq!(o.stage, Stage::Report);
    let _ = o.cmd(&mut ui, "or_home", t, &life);
    assert_eq!(o.stage, Stage::Home);
}

#[test]
fn quick_questions_retry_and_late_transcripts() {
    let (mut ui, mut o, mut life) = setup(true);
    for q in ["id1", "id2", "id3", "id4", "id5", "id6", "id7"] {
        oral::note(&mut life, q, (2, 5), "2026-12-22");
    }
    assert_eq!(oral::practised(&life, "id"), (7, 16));
    let mut t = 0.0;
    let _ = o.cmd(&mut ui, "or_quick:id", t, &life);
    assert_eq!((o.kind, o.turns.len()), (RunKind::Quick, 8));
    assert_eq!(o.turns[0], Turn::Ask("id8".into(), 3), "the one never practised comes first");
    run(&mut o, &mut ui, &mut t, 12.0, &life);
    let _ = o.cmd(&mut ui, "or_done", t, &life);
    let old = o.answers[0].num;
    assert!(o.stage == Stage::Check && o.answers[0].waiting);
    // try again before the first transcript arrives: it is dropped, not put on the second try
    let _ = o.cmd(&mut ui, "or_retry", t, &life);
    assert!(o.heard(&mut ui, old, Ok("premier essai".into()), t, &life).is_empty());
    assert_eq!(o.answers[0].said, "");
    run(&mut o, &mut ui, &mut t, 12.0, &life);
    let _ = o.cmd(&mut ui, "or_done", t, &life);
    let n = o.answers[0].num;
    let w = o.heard(&mut ui, n, Ok("Je parle anglais.".into()), t, &life);
    assert!(matches!(&w[..], [Want::Note(id, _)] if id == "id8"));
    assert!(matches!(&o.cmd(&mut ui, "or_model", t, &life)[..], [Want::Say(s)] if s[0] == "m:id8"));
    assert!(matches!(&o.cmd(&mut ui, "or_card", t, &life)[..], [Want::Deck(q, a)] if q.contains("French oral") && a.chars().count() <= 200));
    assert!(matches!(&o.cmd(&mut ui, "or_brain", t, &life)[..], [Want::Brain(..)]));
    // a button from the last screen does nothing
    assert!(o.cmd(&mut ui, "or_choose:0", t, &life).is_empty());
    // skip the rest
    let _ = o.cmd(&mut ui, "or_next", t, &life);
    for _ in 1..8 {
        assert_eq!(o.stage, Stage::Speak);
        let w = o.cmd(&mut ui, "or_skip", t, &life);
        assert!(!w.iter().any(|x| matches!(x, Want::Stop(_, true))));
    }
    assert_eq!(o.stage, Stage::Report);
}

#[test]
fn no_ears_no_microphone_and_the_time_limit() {
    let (mut ui, mut o, life) = setup(false);
    let mut t = 0.0;
    assert_eq!(o.cmd(&mut ui, "or_ears:base", t, &life), vec![Want::Ears("base")]);
    let _ = o.cmd(&mut ui, "or_picture", t, &life);
    let _ = o.cmd(&mut ui, "or_choose:0", t, &life);
    assert_eq!(o.stage, Stage::Speak);
    run(&mut o, &mut ui, &mut t, 10.0, &life);
    o.mic_failed(&mut ui, "I can't open a microphone");
    // two and a half minutes is the most a presentation gets
    let w = run(&mut o, &mut ui, &mut t, 160.0, &life);
    assert!(w.iter().any(|x| matches!(x, Want::Stop(_, true))));
    assert_eq!(o.stage, Stage::Check);
    assert!(!o.answers[0].waiting && !o.answers[0].recorded && o.answers[0].secs >= 149.0);
    // stop in the middle of the next question: the report, because something was said
    let _ = o.cmd(&mut ui, "or_next", t, &life);
    run(&mut o, &mut ui, &mut t, 1.0, &life);
    let w = o.cmd(&mut ui, "or_stop", t, &life);
    assert!(w.contains(&Want::Hush));
    assert_eq!(o.stage, Stage::Report);
}

#[test]
fn the_next_oral_is_counted_down() {
    let d = [json!({"title": "French final oral", "date": "2027-03-01"}), json!({"title": "French mock oral", "date": "2027-02-08"}),
             json!({"title": "French oral notes", "date": "2026-12-01"}), json!({"title": "Bio IA", "date": "2026-12-25"})];
    assert_eq!(oral::coming(&d, "2026-12-22"), "French mock oral in 48 days.");
    assert_eq!(oral::coming(&d, "2027-02-28"), "French final oral is tomorrow.");
    assert_eq!(oral::coming(&d[3..], "2026-12-22"), "");
}

#[test]
fn french_ears_get_french_settings() {
    use std::path::Path;
    let (a, _) = zenko_desktop::voice::stt_args_fr(Path::new("w"), Path::new("m"), Path::new("x.wav"), 2);
    let i = a.iter().position(|x| x == "-l").unwrap();
    assert_eq!(a[i + 1], "fr");
    assert!(a[a.iter().position(|x| x == "--prompt").unwrap() + 1].starts_with("Bonjour"));
    // an English-only model isn't French ears
    let d = std::env::temp_dir().join(format!("zk_oral_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for f in ["whisper-cli.exe", "ggml-base.en-q5_1.bin"] {
        std::fs::write(d.join(f), b"x").unwrap();
    }
    assert!(zenko_desktop::voice::stt_paths_fr(&d.to_string_lossy()).1.is_none());
    for f in ["ggml-base-q5_1.bin", "ggml-small-q5_1.bin"] {
        std::fs::write(d.join(f), b"x").unwrap();
    }
    let (c, m) = zenko_desktop::voice::stt_paths_fr(&d.to_string_lossy());
    assert!(c.is_some() && m.unwrap().ends_with("ggml-small-q5_1.bin"));
    std::fs::remove_dir_all(&d).unwrap();
}
