//! The reMarkable reader (remarkable.rs) against zenko.py with the real rmscene package (golden/remarkable.json from
//! tools/make_golden_rm.py): rm_page_content's strokes and typed text, render_strokes_png's pixels, rm_pages' order,
//! rm_safe, rm_ls's parse and _check_windows_exe.
use serde_json::{Value, json};
use zenko_desktop::remarkable as rm;

fn golden() -> Value {
    serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/remarkable.json")).unwrap()).unwrap()
}

fn b64(s: &Value) -> Vec<u8> {
    let al = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut acc, mut n) = (vec![], 0u32, 0);
    for c in s.as_str().unwrap().bytes().filter(|&c| c != b'=') {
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
fn remarkable_reader_matches_zenko_py() {
    let g = golden();
    let mut bad = vec![];
    for (i, p) in g["pages"].as_array().unwrap().iter().enumerate() {
        let (typed, strokes) = rm::rm_page_content(&b64(&p["rm"]));
        let sj = json!(strokes.iter().map(|s| s.iter().map(|&(x, y, w)| json!([x, y, w])).collect::<Vec<_>>()).collect::<Vec<_>>());
        if typed != p["typed"].as_str().unwrap() || sj != p["strokes"] {
            bad.push(format!("page {i}\n  want {:?} {}\n  got  {typed:?} {sj}", p["typed"], p["strokes"]));
        }
        let png = if strokes.is_empty() { None } else { rm::render_strokes_png(&strokes, 900.0) };
        match (png, p["png"].as_array()) {
            (None, None) => {}
            (Some(png), Some(w)) => {
                let (ww, hh, px) = zenko_desktop::eyes::png_decode(&png).unwrap();
                let gray: Vec<u8> = px.iter().map(|p| p[0]).collect();
                if ww as u64 != w[0].as_u64().unwrap() || hh as u64 != w[1].as_u64().unwrap() || gray != b64(&w[2]) {
                    bad.push(format!("page {i} png: {ww}x{hh} vs {}x{}", w[0], w[1]));
                }
            }
            (a, b) => bad.push(format!("page {i} png {:?} vs {b:?}", a.map(|x| x.len()))),
        }
    }
    for (i, d) in g["docs"].as_array().unwrap().iter().enumerate() {
        let got: Vec<Value> = rm::rm_pages(&b64(&d["zip"])).unwrap().into_iter().map(|(k, b)| json!([k, b])).collect();
        let want: Vec<Value> = d["pages"].as_array().unwrap().iter().map(|x| json!([x[0], b64(&x[1])])).collect();
        if got != want {
            bad.push(format!("rm_pages doc {i}"));
        }
    }
    for e in g["safe"].as_array().unwrap() {
        if rm::rm_safe(e[0].as_str().unwrap()) != e[1].as_str().unwrap() {
            bad.push(format!("rm_safe {}", e[0]));
        }
    }
    let ls: Vec<Value> = rm::ls_parse(g["ls"][0].as_str().unwrap()).into_iter().map(|(a, b)| json!([a, b])).collect();
    if Value::Array(ls.clone()) != g["ls"][1] {
        bad.push(format!("ls {ls:?} vs {}", g["ls"][1]));
    }
    for e in g["exe"].as_array().unwrap() {
        if rm::check_windows_exe(&b64(&e[0])) != e[1].as_bool().unwrap() {
            bad.push(format!("check_windows_exe {}", e[0]));
        }
    }
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}
