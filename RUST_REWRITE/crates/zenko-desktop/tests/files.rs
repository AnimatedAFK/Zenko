//! Files -> deadlines (files.rs) against zenko.py (golden/files.json from tools/make_golden_files.py), plus our PDF
//! reader on the timetable PDF zenko.py writes.
use serde_json::{Value, json};
use zenko_desktop::files;

fn golden() -> Value {
    serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/files.json")).unwrap()).unwrap()
}

fn b64(s: &str) -> Vec<u8> {
    let al = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut acc, mut n) = (vec![], 0u32, 0);
    for c in s.bytes().filter(|&c| c != b'=') {
        acc = (acc << 6) | al.iter().position(|&a| a == c).unwrap() as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
        }
    }
    out
}

#[test]
fn file_reading_matches_zenko_py() {
    let g = golden();
    let today = zenko_desktop::plan::parse_iso(g["today"].as_str().unwrap()).unwrap();
    let mut bad = vec![];
    for e in g["extract"].as_array().unwrap() {
        let got = Value::Array(files::extract_deadlines(e[0].as_str().unwrap(), e[1].as_bool().unwrap(), today));
        if got != e[2] {
            bad.push(format!("extract {:?} {}\n  want {}\n  got  {got}", e[0], e[1], e[2]));
        }
    }
    let d = std::env::temp_dir().join(format!("zk_files_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in g["files"].as_array().unwrap() {
        let p = d.join(f[0].as_str().unwrap());
        std::fs::write(&p, b64(f[1].as_str().unwrap())).unwrap();
        let got = match files::read_any_file(&p, "") {
            Ok((t, r)) => json!(["ok", [t, r]]),
            Err(e) => json!(["err", e]),
        };
        if got != f[2] {
            bad.push(format!("read_any_file {}\n  want {}\n  got  {got}", f[0], f[2]));
        }
    }
    for e in g["llm"].as_array().unwrap() {
        let got = Value::Array(files::llm_items(e[0].as_str().unwrap()));
        if got != e[1] {
            bad.push(format!("llm {}\n  want {}\n  got  {got}", e[0], e[1]));
        }
    }
    if files::deadline_prompt(today) != g["prompt"].as_str().unwrap() {
        bad.push("DEADLINE_PROMPT".into());
    }
    // the PDF reader on a timetable PDF (golden/ttpdf.json's first case comes from zenko.py's make_timetable_pdf)
    let pdf = zenko_desktop::ttpdf::make_timetable_pdf("Timetable - Thursday 11 December 2025",
        &[("09:00".into(), "Bio exam revision".into(), 60, false), ("10:30".into(), "Chem (due 2025-12-19)".into(), 45, true)]);
    let txt = files::pdf_text(&pdf).unwrap();
    for want in ["Timetable - Thursday 11 December 2025", "Bio exam revision", "Chem (due 2025-12-19)", "09:00", "10:30"] {
        if !txt.contains(want) {
            bad.push(format!("pdf_text is missing {want:?}: {txt:?}"));
        }
    }
    let found = files::extract_deadlines(&txt, true, today);
    if !found.iter().any(|f| f["date"] == "2025-12-19") {
        bad.push(format!("pdf deadlines: {found:?}"));
    }
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}
