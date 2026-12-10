//! Food looked up online, ported from zenko.py (Zenko14): food_portion ("2 bowls of chicken biryani"), food_online
//! (USDA FoodData Central with DEMO_KEY, then Open Food Facts, cached on this PC) and food_lookup_part, plus
//! gym_food_add's job and fin. FOX_FOOD_BASE points both at a local stub for the tests.
use crate::gym::{clean_num, food_sane};
use crate::web::{http_json, q};
use crate::Companion;
use fancy_regex::Regex as FRegex;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).unwrap())
    }};
}

const PORTION_G: [(&str, f64); 31] = [("cup", 200.0), ("cups", 200.0), ("bowl", 220.0), ("bowls", 220.0), ("katori", 150.0),
    ("katoris", 150.0), ("plate", 330.0), ("plates", 330.0), ("glass", 250.0), ("glasses", 250.0), ("mug", 300.0), ("tbsp", 15.0),
    ("tablespoon", 15.0), ("tablespoons", 15.0), ("tsp", 5.0), ("teaspoon", 5.0), ("teaspoons", 5.0), ("handful", 30.0),
    ("handfuls", 30.0), ("scoop", 30.0), ("scoops", 30.0), ("slice", 30.0), ("slices", 30.0), ("can", 330.0), ("cans", 330.0),
    ("bottle", 500.0), ("bottles", 500.0), ("packet", 60.0), ("packets", 60.0), ("pack", 60.0), ("packs", 60.0)];

/// _FOOD_NUM sorted by -len (stable)
const FOOD_NUM: [(&str, f64); 16] = [("a couple of", 2.0), ("couple of", 2.0), ("a half", 0.5), ("double", 2.0),
    ("three", 3.0), ("a few", 3.0), ("four", 4.0), ("five", 5.0), ("half", 0.5), ("some", 1.0),
    ("one", 1.0), ("two", 2.0), ("six", 6.0), ("few", 3.0), ("an", 1.0), ("a", 1.0)];

fn portions() -> impl Iterator<Item = (&'static str, f64)> {
    PORTION_G.iter().copied()
}

/// Python round(x, 1)
fn r1(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap_or(x)
}

/// food_portion(part) -> (name, grams or None, count, portion word)
pub fn food_portion(part: &str) -> (String, Option<f64>, f64, String) {
    let mut low = clean_num(part.to_lowercase().trim());
    let (mut grams, mut cnt, mut unit) = (None, 1.0f64, String::new());
    if let Some(m) = rx!(r"(\d+(?:\.\d+)?)\s*(kg|g|grams?|gm|gms|ml|l|litres?|liters?|oz)\b").captures(&low) {
        let v: f64 = m[1].parse().unwrap_or(0.0);
        let u = &m[2];
        grams = Some(v * if u == "kg" || u == "l" || u.starts_with("litre") || u.starts_with("liter") { 1000.0 }
                         else if u == "oz" { 28.35 } else { 1.0 });
        let g = m.get(0).unwrap();
        low = format!("{} {}", &low[..g.start()], &low[g.end()..]);
    }
    static NUM: OnceLock<FRegex> = OnceLock::new();
    let num = NUM.get_or_init(|| FRegex::new(r"(?<![\d.])(\d+(?:\.\d+)?|\d+/\d+)(?![\d.])").unwrap());
    if let Ok(Some(m)) = num.captures(&low) {
        let v = m.get(1).unwrap().as_str();
        cnt = match v.split_once('/') {
            Some((a, b)) => a.parse::<f64>().unwrap_or(0.0) / b.parse::<f64>().unwrap_or(1.0),
            None => v.parse().unwrap_or(1.0),
        };
        if !(cnt > 0.0 && cnt <= 20.0) {
            cnt = 1.0;
        }
        let g = m.get(0).unwrap();
        low = format!("{} {}", &low[..g.start()], &low[g.end()..]);
    } else {
        for (w, v) in FOOD_NUM {
            let re = Regex::new(&format!(r"\b{}\b", regex::escape(w))).unwrap();
            if re.is_match(&low) {
                cnt = v;
                low = re.replacen(&low, 1, " ").into_owned();
                break;
            }
        }
    }
    static PORT: OnceLock<Regex> = OnceLock::new();
    let port = PORT.get_or_init(|| {
        let mut ks: Vec<&str> = portions().map(|p| p.0).collect();
        ks.sort_by_key(|k| std::cmp::Reverse(k.len()));
        Regex::new(&format!(r"\b({})\b", ks.iter().map(|k| regex::escape(k)).collect::<Vec<_>>().join("|"))).unwrap()
    });
    if let Some(m) = port.captures(&low) {
        unit = m[1].to_string();
        let g = m.get(0).unwrap();
        low = format!("{} {}", &low[..g.start()], &low[g.end()..]);
    }
    let size = if rx!(r"\b(?:large|big|huge)\b").is_match(&low) { 1.4 } else if rx!(r"\bsmall\b").is_match(&low) { 0.7 } else { 1.0 };
    let name = rx!(r"\b(?:of|a|an|the|some|large|big|huge|small|medium|piece|pieces|pcs|serving|servings|portion|portions|homemade|home made|for (?:breakfast|lunch|dinner)|i ate|ate|had)\b")
        .replace_all(&low, " ").into_owned();
    let name = rx!(r"[^a-z' &-]").replace_all(&name, " ").into_owned();
    let name = rx!(r"\s+").replace_all(&name, " ").trim().to_string();
    if grams.is_none() && !unit.is_empty() {
        grams = Some(portions().find(|p| p.0 == unit).map(|p| p.1).unwrap_or(0.0) * cnt * size);
    } else if let Some(g) = grams
        && cnt != 0.0 && rx!(r"\beach\b").is_match(&part.to_lowercase()) {
        grams = Some(g * cnt);
    }
    let c = if grams.is_none() { cnt * size } else { cnt };
    (name, grams, c, unit)
}

/// _num(v): a number from JSON or text ('43,4' -> 43.4)
fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::String(s) => clean_num(s).replace(',', "").trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// _food_ok(k, p): believable per-100 g values
fn food_ok(k: Option<f64>, p: Option<f64>) -> bool {
    matches!((k, p), (Some(k), Some(p)) if (0.0..=920.0).contains(&k) && (0.0..=95.0).contains(&p) && p * 4.0 <= k * 1.12 + 4.0)
}

/// _food_score(name, words)
fn food_score(name: &str, words: &[String]) -> f64 {
    let low = name.to_lowercase();
    let nw: std::collections::HashSet<&str> = rx!(r"[a-z]+").find_iter(&low).map(|m| m.as_str()).collect();
    let hit = words.iter().filter(|w| nw.contains(w.as_str()) || (w.ends_with('s') && nw.contains(&w[..w.len() - 1]))).count();
    hit as f64 / words.len().max(1) as f64 - 0.02 * (nw.len() as f64 - words.len() as f64).max(0.0)
}

fn bases() -> (String, String) {
    match std::env::var("FOX_FOOD_BASE") {
        Ok(b) if !b.is_empty() => (format!("{b}/usda"), format!("{b}/off")),
        _ => ("https://api.nal.usda.gov/fdc/v1/foods/search".into(), "https://world.openfoodfacts.org/cgi/search.pl".into()),
    }
}

fn cache_path() -> std::path::PathBuf {
    crate::data_dir().join("food_cache.json")
}

/// str.capitalize()
fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
        None => String::new(),
    }
}

fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn pystr(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        v => v.to_string(),
    }
}

/// food_online(name): dict(name, kcal100, p100, serving, src) or None (cached on this PC)
pub fn food_online(name: &str, timeout: f64) -> Option<Value> {
    let key = rx!(r"\s+").replace_all(&name.to_lowercase(), " ").trim().to_string();
    if key.chars().count() < 2 {
        return None;
    }
    let mut cache: Map<String, Value> = std::fs::read_to_string(cache_path()).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    if let Some(v) = cache.get(&key) {
        return if v.is_null() || v.as_object().is_some_and(|o| o.is_empty()) { None } else { Some(v.clone()) };
    }
    let words: Vec<String> = rx!(r"[a-z]+").find_iter(&key).map(|m| m.as_str().to_string())
        .filter(|w| !["with", "and", "of", "in"].contains(&w.as_str())).collect();
    let (usda, off) = bases();
    let (mut best, mut best_sc): (Option<Value>, f64) = (None, 0.45);
    let url = format!("{usda}?api_key=DEMO_KEY&pageSize=12&query={}&dataType={}", q(&key), q("Survey (FNDDS),SR Legacy,Foundation"));
    if let Ok(j) = http_json(&url, timeout) {
        for f in j["foods"].as_array().cloned().unwrap_or_default().iter().take(12) {
            let (mut k, mut p) = (None, None);
            for n in f["foodNutrients"].as_array().cloned().unwrap_or_default() {
                let nm = match &n["nutrientName"] { Value::Null => String::new(), v => pystr(v) };
                let un = match &n["unitName"] { Value::Null => String::new(), v => pystr(v) }.to_uppercase();
                if nm.starts_with("Energy") && un == "KCAL" && k.is_none() {
                    k = num(&n["value"]);
                } else if nm == "Protein" && p.is_none() {
                    p = num(&n["value"]);
                }
            }
            if !food_ok(k, p) {
                continue;
            }
            let desc = match &f["description"] { Value::String(s) => s.clone(), Value::Null => String::new(), v => v.to_string() };
            let sc = food_score(&desc, &words) + if f["dataType"] == "Survey (FNDDS)" { 0.05 } else { 0.0 };
            if sc > best_sc {
                best = Some(json!({"name": take(&capitalize(&desc), 60), "kcal100": r1(k.unwrap()), "p100": r1(p.unwrap()),
                                   "serving": null, "src": "USDA"}));
                best_sc = sc;
            }
        }
    }
    if best_sc < 0.99 {
        let url = format!("{off}?search_terms={}&search_simple=1&action=process&json=1&page_size=15&fields={}", q(&key),
                          "product_name,brands,nutriments,serving_quantity");
        if let Ok(j) = http_json(&url, timeout) {
            for pr in j["products"].as_array().cloned().unwrap_or_default().iter().take(15) {
                let nu = &pr["nutriments"];
                let mut k = num(&nu["energy-kcal_100g"]);
                if k.is_none() && let Some(e) = num(&nu["energy_100g"]) {
                    k = Some(e / 4.184);
                }
                let p = num(&nu["proteins_100g"]);
                let pn = match &pr["product_name"] { Value::String(s) if !s.is_empty() => s.clone(), Value::Null => String::new(),
                                                      Value::String(_) => String::new(), v => v.to_string() };
                if !food_ok(k, p) || pn.is_empty() {
                    continue;
                }
                let sc = food_score(&pn, &words) - 0.04;
                if sc > best_sc {
                    let sv = num(&pr["serving_quantity"]);
                    let brand = pr["brands"].as_str().filter(|b| !b.is_empty())
                        .map(|b| format!(" ({})", b.split(',').next().unwrap_or(""))).unwrap_or_default();
                    best = Some(json!({"name": take(&format!("{pn}{brand}"), 60), "kcal100": r1(k.unwrap()), "p100": r1(p.unwrap()),
                                       "serving": sv.filter(|s| *s != 0.0 && (5.0..=800.0).contains(s)), "src": "Open Food Facts"}));
                    best_sc = sc;
                }
            }
        }
    }
    cache.insert(key, best.clone().unwrap_or(Value::Null));
    if cache.len() > 400 {
        let drop: Vec<String> = cache.keys().take(100).cloned().collect();
        for k in drop {
            cache.shift_remove(&k);
        }
    }
    let _ = std::fs::create_dir_all(crate::data_dir());
    let tmp = cache_path().with_extension("json.tmp");
    if std::fs::write(&tmp, serde_json::to_string(&Value::Object(cache)).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, cache_path());
    }
    best
}

/// food_lookup_part(part) -> (label, kcal, protein, info) or None
pub fn food_lookup_part(part: &str) -> Option<(String, i64, f64, Value)> {
    let (name, grams, cnt, _) = food_portion(part);
    if name.is_empty() {
        return None;
    }
    let hit = food_online(&name, 9.0)?;
    let grams = grams.unwrap_or_else(|| hit["serving"].as_f64().filter(|s| *s != 0.0).unwrap_or(100.0) * cnt).clamp(1.0, 2500.0);
    let (k100, p100) = (hit["kcal100"].as_f64().unwrap_or(0.0), hit["p100"].as_f64().unwrap_or(0.0));
    let (k, p) = food_sane(k100 * grams / 100.0, p100 * grams / 100.0);
    let lab = format!("{} ({}g · {})", take(&capitalize(part.trim()), 40), grams.round_ties_even() as i64, hit["src"].as_str().unwrap_or(""));
    Some((lab, k, p, json!({"g": grams.round_ties_even() as i64, "k100": hit["kcal100"], "p100": hit["p100"], "src": hit["src"], "match": hit["name"]})))
}

/// gym_food_add's job: what the built-in table didn't know, looked up online
#[derive(Clone, Debug)]
pub struct FoodJob {
    pub unknown: Vec<String>,
    pub web: bool,
    /// done(): in chat (fox_reply with the day's total) or on the Exercise page (say the problem)
    pub chat: bool,
}

pub type FoodRes = (Vec<(String, i64, f64, Value)>, Vec<String>);

pub fn food_job(j: &FoodJob) -> FoodRes {
    let (mut found, mut miss) = (vec![], vec![]);
    for part in &j.unknown {
        match if j.web { food_lookup_part(part) } else { None } {
            Some(r) => found.push(r),
            None => miss.push(part.clone()),
        }
    }
    (found, miss)
}

impl Companion {
    /// gym_food_add(text, done)'s online part: the job goes to a thread
    pub fn food_lookup(&mut self, unknown: Vec<String>, chat: bool) {
        let web = self.cfg.b("web_enabled", true);
        self.jobs.push(crate::brainflow::Job::Food(Box::new(FoodJob { unknown, web, chat })));
    }

    /// gym_food_add's fin
    pub fn food_done(&mut self, now: f64, j: &FoodJob, (found, miss): FoodRes) {
        let (j_chat, web) = (j.chat, j.web);
        let t = crate::plan::iso(crate::plan::day_n(crate::plan::naive(crate::unix_now())));
        self.gym_do(|g| {
            if !g["food"][t.as_str()].is_array() {
                g["food"][t.as_str()] = json!([]);
            }
            let day = g["food"][t.as_str()].as_array_mut().unwrap();
            for (lab, k, p, info) in &found {
                day.push(json!({"t": lab, "kcal": k, "p": p, "src": "web", "g": info["g"], "k100": info["k100"],
                                "p100": info["p100"], "match": info["match"]}));
            }
        });
        let err = (!miss.is_empty()).then(|| format!("I couldn't find {}{}. Try a simpler name with a weight, like '150 g rice', or tell me \
the calories: 'protein bar 210 kcal 20 g protein'.", miss.iter().map(|u| crate::session::clip(u, 30)).collect::<Vec<_>>().join(", "),
            if web { "" } else { " (internet lookups are off in Settings)" }));
        if j_chat {
            let msg = err.unwrap_or_else(|| format!("Added~ Today so far: {} kcal.", crate::routes17::fmt_int(self.gym_food_today_sum())));
            self.fox_reply(now, &msg);
        } else if let Some(e) = err {
            self.say(&e, 8.0);
        }
        self.events.push(crate::Ev::Command("gym_refresh".into()));
    }
}
