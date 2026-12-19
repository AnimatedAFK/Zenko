//! (Rust) "Paste a plan": the line format, the checks, and adding without duplicates.
use zenko_desktop::planpaste::{Op, apply, parse, preview, span};

#[test]
fn spans_and_lines() {
    assert_eq!(span("12:30-14:30"), Some(("12:30".into(), 120)));
    assert_eq!(span("9:30 - 10:30"), Some(("09:30".into(), 60)));
    assert_eq!(span("2pm-4:30pm"), Some(("14:00".into(), 150)));
    assert_eq!(span("14:30-12:30"), None);
    let (ops, bad) = parse("ZENKO PLAN\n# a comment\nexam | 2027-04-29 | 13:00 | Psych P1 + P2\n\
deadline | 2026-12-21 | TOK essay: MYA draft\ndeadline | 2027-01-04 | Math IA | plan\nblock | 2026-12-19 | 12:30-14:30 | Bio questions\n\
nonsense line\nblock | 2026-12-40 | 12:30-14:30 | x\n");
    assert_eq!(ops[0], Op::Deadline { title: "Psych P1 + P2".into(), date: "2027-04-29".into(), time: "13:00".into(), kind: "Exam".into(), plan: false });
    assert_eq!(ops[1], Op::Deadline { title: "TOK essay: MYA draft".into(), date: "2026-12-21".into(), time: String::new(), kind: "Deadline".into(), plan: false });
    assert!(matches!(&ops[2], Op::Deadline { plan: true, .. }));
    assert_eq!(ops[3], Op::Block { date: "2026-12-19".into(), start: "12:30".into(), mins: 120, task: "Bio questions".into() });
    assert_eq!(bad.len(), 2);
    assert_eq!((bad[0].0, bad[1].0), (7, 8));
    assert!(preview(&ops, &bad).contains("line 8"));
}

#[test]
fn every_skips_days() {
    // 2026-12-19 is a Saturday; the range has two Sundays (20, 27) and Christmas
    let (ops, bad) = parse("every | 2026-12-19..2026-12-30 | 09:30-10:30 | Psych | skip sun, 2026-12-25");
    assert!(bad.is_empty());
    let days: Vec<String> = ops.iter().map(|o| match o { Op::Block { date, .. } => date.clone(), _ => unreachable!() }).collect();
    assert_eq!(days.len(), 12 - 3);
    for d in ["2026-12-20", "2026-12-25", "2026-12-27"] {
        assert!(!days.contains(&d.to_string()), "{d}");
    }
    assert!(days.contains(&"2026-12-19".to_string()) && days.contains(&"2026-12-30".to_string()));
}

#[test]
fn the_real_plan_reads_cleanly() {
    let txt = include_str!("../data/syllabus/plan_example.txt");
    let (ops, bad) = parse(txt);
    assert!(bad.is_empty(), "{bad:?}");
    assert!(ops.len() > 60);
}

#[test]
fn apply_adds_once() {
    let dir = std::env::temp_dir().join(format!("zk_paste_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: this test binary's only test that touches the data dir
    unsafe {
        std::env::set_var("APPDATA", &dir);
    }
    let (ops, _) = parse("exam | 2027-05-05 | 13:00 | Chem HL P1\nblock | 2026-12-22 | 12:30-14:30 | Chem questions\n");
    let mut tt = vec![];
    assert_eq!(apply(&ops, &mut tt), (2, 0));
    assert_eq!(apply(&ops, &mut tt), (0, 2));
    assert_eq!(tt.len(), 1);
    assert_eq!(tt[0]["mins"], 120);
    let dl = zenko_desktop::plan::load_deadlines();
    assert_eq!(dl.len(), 1);
    assert_eq!(dl[0]["kind"], "Exam");
    assert_eq!(dl[0]["noplan"], true);
    let _ = std::fs::remove_dir_all(&dir);
}
