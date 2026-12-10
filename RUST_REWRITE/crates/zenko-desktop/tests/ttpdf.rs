//! The timetable PDF (ttpdf.rs) against zenko.py make_timetable_pdf (golden/ttpdf.json): byte for byte.
use serde_json::Value;

#[test]
fn timetable_pdf_matches_zenko_py() {
    let g: Vec<Value> = serde_json::from_str(&std::fs::read_to_string("../../golden/ttpdf.json").unwrap()).unwrap();
    for c in &g {
        let rows: Vec<(String, String, i64, bool)> = c["rows"].as_array().unwrap().iter()
            .map(|r| (r[0].as_str().unwrap().into(), r[1].as_str().unwrap().into(), r[2].as_f64().unwrap() as i64, r[3].as_bool().unwrap()))
            .collect();
        let pdf = zenko_desktop::ttpdf::make_timetable_pdf(c["title"].as_str().unwrap(), &rows);
        assert_eq!(zenko_desktop::brain::b64encode(&pdf), c["pdf"].as_str().unwrap(), "{}", c["title"]);
    }
}
