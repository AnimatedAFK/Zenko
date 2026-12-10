//! The online food lookup (food.rs) against zenko.py (golden/food.json from tools/make_golden_food.py): food_portion,
//! and food_lookup_part / food_online with the same requests to the USDA / Open Food Facts stub and the same cache.
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use zenko_desktop::{food, web};

fn golden() -> Value {
    serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/food.json")).unwrap()).unwrap()
}

static LOG: Mutex<Vec<Value>> = Mutex::new(vec![]);
static GOT: Mutex<Vec<String>> = Mutex::new(vec![]);

#[test]
fn food_lookup_matches_zenko_py() {
    let _l = web::test_lock();
    let g = golden();
    unsafe { std::env::set_var("FOX_FOOD_BASE", "http://127.0.0.1:9") };
    let d = std::env::temp_dir().join(format!("zk_food_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    unsafe { std::env::set_var("APPDATA", &d) };
    web::set_fetch(Arc::new(|r: &web::Req, chunk: &mut dyn FnMut(&[u8], u64) -> bool| -> Result<u32, String> {
        let p = r.url.splitn(4, '/').nth(3).map(|s| format!("/{s}")).unwrap_or_default();
        GOT.lock().unwrap().push(p.clone());
        let log = LOG.lock().unwrap();
        let Some(e) = log.iter().find(|e| e[0] == p.as_str()) else { return Err("unexpected request".into()) };
        let b = e[1].as_str().unwrap().as_bytes().to_vec();
        drop(log);
        web::set_content_type("application/json");
        chunk(&b, b.len() as u64);
        Ok(200)
    }));
    let mut bad = vec![];
    for e in g["portion"].as_array().unwrap() {
        let (n, gr, c, u) = food::food_portion(e[0].as_str().unwrap());
        let got = json!([n, gr, c, u]);
        // (Python keeps a word count like "a few" as the int 3; the same number)
        let w = &e[1];
        let same = w[0] == got[0] && w[3] == got[3] && w[1].as_f64() == got[1].as_f64() && w[2].as_f64() == got[2].as_f64();
        if !same {
            bad.push(format!("food_portion {}\n  want {}\n  got  {got}", e[0], e[1]));
        }
    }
    for e in g["parts"].as_array().unwrap() {
        *LOG.lock().unwrap() = e["log"].as_array().unwrap().clone();
        GOT.lock().unwrap().clear();
        let got = food::food_lookup_part(e["part"].as_str().unwrap()).map(|(l, k, p, i)| json!([l, k, p, i])).unwrap_or(Value::Null);
        if got != e["out"] {
            bad.push(format!("food_lookup_part {}\n  want {}\n  got  {got}", e["part"], e["out"]));
        }
        let want: Vec<String> = e["log"].as_array().unwrap().iter().map(|x| x[0].as_str().unwrap().to_string()).collect();
        if *GOT.lock().unwrap() != want {
            bad.push(format!("requests {}\n  want {want:?}\n  got  {:?}", e["part"], GOT.lock().unwrap()));
        }
    }
    let cache: Value = serde_json::from_str(&std::fs::read_to_string(zenko_desktop::data_dir().join("food_cache.json")).unwrap()).unwrap();
    if cache != g["cache"] {
        bad.push(format!("cache\n  want {}\n  got  {cache}", g["cache"]));
    }
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}
