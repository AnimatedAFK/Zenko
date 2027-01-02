//! Finding things in notes and books, the examiner's checks, photos, and "Hey Zenko". The brain is a stand-in.
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use zenko_desktop::examiner::{self, Task};
use zenko_desktop::recall::{self, Doc, Part};
use zenko_desktop::{ollama, photo, wake, web};

static LOCK: Mutex<()> = Mutex::new(());

fn scratch(name: &str) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf) {
    let g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join(format!("zk_notes_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    unsafe { std::env::set_var("APPDATA", &d) };
    recall::reset(true);
    (g, d)
}

/// an Ollama whose "meaning" is: which of a few ideas a text is about
fn serve(with_embed: bool) {
    ollama::modern(|| true);
    web::set_fetch(Arc::new(move |r: &web::Req, chunk: &mut dyn FnMut(&[u8], u64) -> bool| {
        if r.url.ends_with("/api/tags") {
            let m = if with_embed { json!([{"name": "qwen3-embedding:0.6b", "capabilities": ["embedding"]}]) } else { json!([]) };
            chunk(json!({"models": m}).to_string().as_bytes(), 0);
            return Ok(200);
        }
        let p: Value = serde_json::from_slice(&r.body).unwrap();
        let v: Vec<Value> = p["input"].as_array().unwrap().iter().map(|t| {
            let t = t.as_str().unwrap().to_lowercase();
            let ideas = [["squash", "pressure", "le chatelier"], ["osmosis", "water potential", "swell"], ["enjambment", "poem", "verse"]];
            let mut e: Vec<f64> = ideas.iter().map(|i| i.iter().filter(|w| t.contains(**w)).count() as f64).collect();
            e.push(0.3);
            json!(e)
        }).collect();
        chunk(json!({"embeddings": v}).to_string().as_bytes(), 0);
        Ok(200)
    }));
}

#[test]
fn finds_by_meaning_and_by_words() {
    let (_g, d) = scratch("find");
    let n = zenko_desktop::notes::nb_dir().join("Chemistry");
    std::fs::create_dir_all(&n).unwrap();
    std::fs::write(n.join("equilibrium.md"), "Le Chatelier's principle: the system opposes the change.\n\nHigher pressure favours the side with fewer gas moles.").unwrap();
    let f = d.join("My PDFs");
    std::fs::create_dir_all(&f).unwrap();
    std::fs::write(f.join("bio.txt"), "Osmosis moves water from high to low water potential. Animal cells swell and burst in pure water.").unwrap();
    std::fs::write(f.join("photo.exe"), "no").unwrap();
    let folders = vec![f.to_string_lossy().into_owned()];
    serve(false);
    let note = recall::refresh(&folders, true).unwrap();
    assert!(note.contains("by words"), "{note}");
    let (h, m) = recall::find("water potential in cells", &folders, 5).unwrap();
    assert!(!m && h[0].name == "bio.txt", "{h:?}");
    serve(true);
    let note = recall::refresh(&folders, true).unwrap();
    assert!(note.contains("(0 new"), "{note}");
    let (docs, parts, vecs, _) = recall::counts();
    assert!(docs > 7 && parts == vecs, "{docs} {parts} {vecs}");
    let (h, m) = recall::find("what happens if you squash the gases", &folders, 5).unwrap();
    assert!(m && h.iter().take(3).any(|h| h.name == "Chemistry: equilibrium"), "{h:?}");
    // kept on the disk
    recall::reset(false);
    assert_eq!(recall::counts().2, vecs);
    // a changed file is read again, a deleted one goes
    std::fs::write(f.join("bio.txt"), "The poem uses enjambment in every verse, which I wrote about for the commentary.").unwrap();
    std::fs::remove_file(n.join("equilibrium.md")).unwrap();
    let note = recall::refresh(&folders, true).unwrap();
    assert!(note.contains("(1 new"), "{note}");
    assert_eq!(recall::find("poem", &folders, 1).unwrap().0[0].name, "bio.txt");
    assert!(!recall::store().iter().any(|d| d.name.contains("equilibrium")));
    for (q, a) in [("where did I write about le chatelier?", Some("le chatelier")), ("search my notes for osmosis", Some("osmosis")), ("find redox in my pdfs", Some("redox")),
                   ("what do my notes say about the cold war?", Some("the cold war")), ("search black holes", None), ("open my notes", None)] {
        assert_eq!(recall::asked(q).as_deref(), a, "{q}");
    }
}

#[test]
fn passages_and_pages() {
    let t = format!("{}\n\n{}", "One sentence here. ".repeat(80), "Short end.");
    let c = recall::cut(&t, 700);
    assert!(c.len() >= 2 && c.iter().all(|p| p.chars().count() <= 760), "{:?}", c.iter().map(|p| p.len()).collect::<Vec<_>>());
    assert!(recall::cut(&"x".repeat(5000), 700).iter().all(|p| p.len() <= 700));
    let d = vec![Doc { name: "book.pdf".into(), kind: "file".into(), parts: vec![Part { page: 1, text: "Contents".into() }, Part { page: 12, text: "Mitosis makes two identical cells. Meiosis makes four different ones.".into() }], ..Default::default() }];
    let h = recall::find_in(&d, "meiosis", None, 3);
    assert_eq!((h.len(), recall::place(&h[0])), (1, "book.pdf, page 12".into()));
    assert_eq!(recall::best_line(&h[0].text, "meiosis"), "Meiosis makes four different ones.");
    assert!(recall::pdf_pages(b"%PDF-1.4 rubbish").is_err());
}

const SCHEME: &str = "1. Outline osmosis. [2]\nmovement of water;\nfrom high to low water potential;\n2. (a) State one use of ATP. [1]\nactive transport;\n(b) Explain how enzymes lower the activation energy. [4]\na. substrate binds to active site;\nb. enzyme-substrate complex forms;\n3. Draw a cell. [3]\nmembrane shown;\n";

#[test]
fn the_right_part_of_a_markscheme() {
    let long = format!("{SCHEME}{}", "4. Filler about ecology and food webs. energy lost as heat;\n".repeat(200));
    let r = examiner::relevant(&long, "2(b)", "Explain how enzymes lower the activation energy.", 5000);
    assert!(r.contains("substrate binds") && !r.contains("osmosis") && !r.contains("Draw a cell") && !r.contains("active transport"), "{r}");
    let r = examiner::relevant(&long, "", "Explain how enzymes lower the activation energy.", 2000);
    assert!(r.contains("substrate binds") && r.chars().count() <= 2000, "{r}");
    assert_eq!(examiner::relevant(SCHEME, "9", "x", 5000), SCHEME.trim());
    for (s, m) in [("Explain. [4]", Some(4)), ("x (3 marks)", Some(3)), ("[Max 6]", Some(6)), ("in (1984) he", None), ("rate (2)", None)] {
        assert_eq!(examiner::marks_in(s), m, "{s}");
    }
}

#[test]
fn marks_are_checked_and_added_up() {
    let t = Task { subject: "Biology HL".into(), question: "Explain how enzymes work. [2]".into(), scheme: SCHEME.into(), answer: "The substrate fits in the active site. Bonds are weakened.".into(), ..Default::default() };
    let raw = json!({"a_points": [{"p1_point": "binds", "p2_quote": "substrate fits in the active site", "p3_why": "yes", "p4_worth": 1, "p5_given": 1},
                                  {"p1_point": "complex", "p2_quote": "an enzyme-substrate complex forms quickly", "p3_why": "yes", "p4_worth": 1, "p5_given": 1},
                                  {"p1_point": "bonds", "p2_quote": "bonds are weakened", "p3_why": "yes", "p4_worth": 1, "p5_given": 5}],
                     "b_lost": [{"l1_topic": "enzyme-substrate complex", "l2_fix": "Say the complex forms.", "l3_ask": "What forms?"}], "c_better": "x"}).to_string();
    let m = examiner::judge(&t, &raw).unwrap();
    assert_eq!((m.got, m.max, m.points[1].given), (2, 2, 0)); // the made-up quote earns nothing
    assert!(m.lost.is_empty() && !m.guess);
    let m = examiner::judge(&Task { marks: 4, ..t.clone() }, &raw).unwrap();
    assert_eq!((m.got, m.max, m.lost.len()), (2, 4, 1));
    assert!(examiner::report(&m).starts_with("# 2 / 4\n"));
    assert!(examiner::judge(&Task { scheme: "1 (a) mitochondrion; [1]\n1 (b) ATP is produced; [1]".into(), ..t.clone() }, &raw).unwrap().guess, "another question's markscheme");
    assert!(examiner::judge(&Task { scheme: String::new(), ..t.clone() }, &raw).unwrap().guess);
    assert!(examiner::judge(&t, "{\"a_points\": [{").is_err());
    assert!(!examiner::said(&t.answer, "the enzyme is reused"));
}

#[test]
fn photos_are_turned_and_made_small() {
    // 3000 x 20, left half black
    let rgb: Vec<u8> = (0..20).flat_map(|_| (0..3000).flat_map(|x| [if x < 1500 { 0u8 } else { 255 }; 3])).collect();
    let p = photo::ready(&zenko_desktop::eyes::rgb_png(3000, 20, &rgb), 1400).unwrap();
    let (w, h, px) = zenko_desktop::eyes::png_decode(&p).unwrap();
    assert_eq!((w, h, px[10][0], px[1390][0]), (1400, 9, 0, 255));
    // an EXIF header that says "turned a quarter"
    let mut j = vec![0xff, 0xd8, 0xff, 0xe1, 0, 34];
    j.extend(b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
    j.extend([0xff, 0xda, 0, 2]);
    assert_eq!(photo::orientation(&j), 6);
    assert!(photo::ready(b"\0\0\0\x18ftypheic", 1400).unwrap_err().contains("JPG"));
    assert!(photo::ready(b"hello", 1400).is_err());
}

#[test]
fn hey_zenko() {
    for (t, a) in [("Hey Zenko, start a lock-in for 50 minutes.", Some("start a lock-in for 50 minutes.")), ("Hey, Zenko!", Some("")), ("Hey Zanko what's next", Some("what's next")),
                   ("Hey Zen Co, move bio to 5.", Some("move bio to 5.")), ("hi senko play lofi", Some("play lofi")), ("Zenko, quiz me on cells", Some("quiz me on cells")),
                   ("Okay Zenko.", Some("")), ("Hey Jenko stop", Some("stop")),
                   ("Hey Siri what's the time", None), ("I told Zenko about it", None), ("hey send me the notes", None), ("Hey Sarah, come here", None), ("zero degrees today", None),
                   ("hey can you go there", None), ("", None), ("Hey sense of humour", None), ("hello since when", None)] {
        assert_eq!(wake::called(t).as_deref(), a, "{t}");
    }
}

#[test]
fn hey_zenko_heard_twice() {
    use zenko_desktop::wake::sure;
    // (what whisper really wrote, with and without the hint)
    for p in ["Hey Manko, what is on my timetable tomorrow?", "Hey Minko, what am I on my timetable tomorrow?", "Hey Nanko, what in on my timetable tomorrow?"] {
        assert!(sure("Hey Zenko, what am I talking about tomorrow?", p).unwrap().ends_with("on my timetable tomorrow?"), "{p}");
    }
    assert_eq!(sure("Hey Zenko.", "Hey Zanko."), Some(String::new()));
    for (h, p) in [("Hey Zenko, what's next?", ""), ("Hey Zenko.", "machinery whirring"), ("Hey Zen, can you send me the notes?", "Hey man, can you send me the notes?"),
                   ("Hey Zenko.", "Thank you."), ("Hey Zenko, can you send me the notes?", "Hey Ben, can you send me the notes?")] {
        assert_eq!(sure(h, p), None, "{h} / {p}");
    }
}
