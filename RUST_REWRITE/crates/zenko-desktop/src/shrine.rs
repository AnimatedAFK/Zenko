//! zenko24 · Shrine sync: the Zenko Shrine website and Zenko share one live copy of everything.
//!
//! Zenko runs a tiny server on 127.0.0.1 only (the window side, shrinehost.rs, owns the sockets); this module is
//! zenko.py's ZenkoShrine + _ShrineHandler logic: it builds the website's document from Zenko's own files, writes the
//! website's changes (small path patches) back into them, and answers the routes. A website must be allowed once
//! ("Link them") before it can read or write. Everything not mapped onto Zenko's files lives in shrine.json.
use crate::plan::{iso, load_deadlines, parse_iso, save_deadlines};
use crate::{data_dir, read_json, unix_now, Companion, Ev};
use serde_json::{json, Map, Value};
use std::sync::{Mutex, OnceLock};

/// stay in each browser (never sent to Zenko)
pub const SHRINE_LOCAL: [&str; 6] = ["settings", "timer", "focusRun", "sample", "v", "created"];

pub fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("../data/shrine.json")).expect("shrine.json"))
}

pub fn shrine_home() -> String {
    data()["SHRINE_HOME"].as_str().unwrap_or("").to_string()
}

pub fn ports() -> Vec<u16> {
    data()["SHRINE_PORTS"].as_array().map(|a| a.iter().filter_map(|p| p.as_u64().map(|p| p as u16)).collect()).unwrap_or_default()
}

fn moods() -> Vec<String> {
    data()["SHRINE_MOODS"].as_array().map(|a| a.iter().map(|m| m.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

/// shrine_id(): time in ms (hex) + 3 random hex digits
pub fn shrine_id(rand: f64) -> String {
    format!("{:x}{:03x}", (unix_now() * 1000.0) as i64, (rand * 4096.0) as i64 & 0xfff)
}

/// every item gets a "zid" of its own; true when something was given one. A long plan is numbered within one
/// millisecond, so two items can draw the same id: the later one draws again (patches find items by id)
fn give_ids(items: &mut [Value], mut rand: impl FnMut() -> f64) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut grew = false;
    for it in items {
        while !truthy(&it["zid"]) || !seen.insert(it["zid"].to_string()) {
            it["zid"] = json!(shrine_id(rand()));
            grew = true;
        }
    }
    grew
}

pub fn shrine_load() -> Value {
    match read_json("shrine.json") {
        v @ Value::Object(_) => v,
        _ => json!({}),
    }
}

pub fn shrine_save(d: &Value) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let tmp = dir.join("shrine.json.tmp");
    // json.dump(d, f, ensure_ascii=False)
    if std::fs::write(&tmp, serde_json::to_string(d).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join("shrine.json"));
    }
}

/// a short, stable fingerprint of the document (the page asks "anything new since <rev>?")
pub fn shrine_rev(doc: &Value) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in serde_json::to_string(doc).unwrap_or_default().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn id_of(x: &Value) -> Option<String> {
    match x.get("id")? {
        Value::String(s) => Some(s.clone()),
        Value::Null => Some("None".into()),
        v => Some(v.to_string()),
    }
}

/// shrine_apply(doc, ops): the website's changes. A path step "#id" means the item with that id in a list.
pub fn shrine_apply(doc: &mut Value, ops: &Value) {
    for op in ops.as_array().into_iter().flatten() {
        let path: Vec<Value> = op.get("p").and_then(|p| p.as_array()).cloned().unwrap_or_default();
        let kind = op.get("o").and_then(|o| o.as_str()).unwrap_or("");
        if path.is_empty() || !matches!(kind, "set" | "del") {
            continue;
        }
        if apply_one(doc, &path, kind, op.get("v").cloned().unwrap_or(Value::Null)).is_err() {
            crate::update::log_error(&format!("shrine op {op}"), crate::setpage::APP_VERSION);
        }
    }
}

fn hash_id(k: &Value) -> Option<&str> {
    k.as_str().and_then(|s| s.strip_prefix('#'))
}

fn key_str(k: &Value) -> String {
    match k {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

fn apply_one(doc: &mut Value, path: &[Value], kind: &str, v: Value) -> Result<(), ()> {
    let mut cur = doc;
    for (n, k) in path[..path.len() - 1].iter().enumerate() {
        let next_list = path[n + 1].as_str().is_some_and(|s| s.starts_with('#'));
        cur = match (hash_id(k), cur) {
            (Some(id), Value::Array(a)) => {
                let i = match a.iter().position(|x| x.is_object() && id_of(x).as_deref() == Some(id)) {
                    Some(i) => i,
                    None => {
                        a.push(json!({"id": id}));
                        a.len() - 1
                    }
                };
                &mut a[i]
            }
            (_, Value::Object(m)) => {
                let ks = key_str(k);
                if !matches!(m.get(&ks), Some(Value::Object(_)) | Some(Value::Array(_))) {
                    m.insert(ks.clone(), if next_list { json!([]) } else { json!({}) });
                }
                m.get_mut(&ks).unwrap()
            }
            _ => return Err(()),
        };
    }
    let k = &path[path.len() - 1];
    match (hash_id(k), cur) {
        (Some(id), Value::Array(a)) => {
            let i = a.iter().position(|x| x.is_object() && id_of(x).as_deref() == Some(id));
            match (kind, i) {
                ("del", Some(i)) => {
                    a.remove(i);
                }
                ("del", None) => {}
                (_, None) => a.push(v),
                (_, Some(i)) => a[i] = v,
            }
        }
        (_, Value::Object(m)) => {
            if kind == "del" {
                m.shift_remove(&key_str(k));
            } else {
                m.insert(key_str(k), v);
            }
        }
        _ => {}
    }
    Ok(())
}

fn hm_min(s: &Value) -> i64 {
    let s = match s {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    match s.split_once(':') {
        Some((h, m)) => match (h.trim().parse::<i64>(), m.trim().parse::<i64>()) {
            (Ok(h), Ok(m)) => h * 60 + m,
            _ => 540,
        },
        None => 540,
    }
}

/// _day_ms(day, hour): that local day at hour:00 in ms
pub fn day_ms(day: &str, hour: i64) -> i64 {
    match parse_iso(day) {
        Some(d) => (d * 86400 + hour * 3600 - crate::local_offset_pub()) * 1000,
        None => (unix_now() * 1000.0) as i64,
    }
}

/// date.fromtimestamp(ms / 1000).isoformat()
fn day_of_ms(ms: f64) -> String {
    iso(((ms / 1000.0).floor() as i64 + crate::local_offset_pub()).div_euclid(86400))
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        _ => true,
    }
}

fn s_or<'a>(v: &'a Value, d: &'a str) -> &'a str {
    v.as_str().unwrap_or(d)
}

/// int(x) for a JSON value the way Python's int(...) sees it (None when it can't)
fn as_int(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f.trunc() as i64)),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(*b as i64),
        _ => None,
    }
}

fn as_float(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(*b as i64 as f64),
        _ => None,
    }
}

/// round(x) (half to even)
fn py_round0(x: f64) -> i64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 && (r as i64) % 2 != 0 { (r - x.signum()) as i64 } else { r as i64 }
}

/// shrine_tt_block(it)
pub fn shrine_tt_block(it: &Value) -> Value {
    let rep = match it.get("repeat") {
        Some(r) if truthy(r) => r.clone(),
        _ => json!(if truthy(&it["daily"]) { "daily" } else { "none" }),
    };
    let cat = match it.get("cat") {
        Some(c) if truthy(c) => c.clone(),
        _ => {
            let study = truthy(&it["plan"]) || {
                let t = s_or(&it["task"], "").to_lowercase();
                (t.starts_with("study") || t.starts_with("review"))
                    && !t.chars().nth(if t.starts_with("study") { 5 } else { 6 }).is_some_and(|c| c.is_alphanumeric() || c == '_')
            };
            json!(if study { "study" } else { "life" })
        }
    };
    let date = match it.get("date") {
        Some(d) if truthy(d) => d.clone(),
        _ => json!(crate::today_iso()),
    };
    let done: Map<String, Value> = it["done"].as_array().into_iter().flatten()
        .filter_map(|d| d.as_str().map(|d| (d.to_string(), json!(true)))).collect();
    json!({"id": it["zid"].clone(), "title": it.get("task").cloned().unwrap_or(json!("")), "cat": cat,
           "start": hm_min(it.get("start").unwrap_or(&Value::Null)),
           "dur": it.get("mins").and_then(|m| if truthy(m) { as_int(m) } else { None }).unwrap_or(30),
           "repeat": rep, "date": date, "done": done})
}

/// shrine_block_tt(b, it)
pub fn shrine_block_tt(b: &Value, it: Option<Value>, rand: f64) -> Value {
    let mut it = it.unwrap_or_else(|| json!({}));
    let st = match &b["start"] {
        v if !truthy(v) => 0,
        v => as_int(v).unwrap_or(540),
    };
    let rep = match &b["repeat"] {
        v if truthy(v) => s_or(v, "none").to_string(),
        _ => "none".into(),
    };
    let st = st.clamp(0, 1439);
    let title = match &b["title"] {
        v if truthy(v) => key_str(v),
        _ => "Untitled".into(),
    };
    let mins = match &b["dur"] {
        v if truthy(v) => as_int(v).unwrap_or(60),
        _ => 60,
    };
    let o = it.as_object_mut().unwrap();
    o.insert("task".into(), json!(title.chars().take(120).collect::<String>()));
    o.insert("start".into(), json!(format!("{:02}:{:02}", st / 60, st % 60)));
    o.insert("mins".into(), json!(mins.clamp(5, 900)));
    o.insert("date".into(), match &b["date"] { v if truthy(v) => v.clone(), _ => json!(crate::today_iso()) });
    o.insert("daily".into(), json!(rep == "daily"));
    o.insert("cat".into(), match &b["cat"] { v if truthy(v) => v.clone(), _ => json!("life") });
    o.insert("zid".into(), match &b["id"] { v if truthy(v) => v.clone(), _ => json!(shrine_id(rand)) });
    if rep == "weekdays" || rep == "weekly" {
        o.insert("repeat".into(), json!(rep));
    } else {
        o.shift_remove("repeat");
    }
    let mut done: Vec<String> = b["done"].as_object().into_iter().flatten().filter(|(_, v)| truthy(v)).map(|(k, _)| k.clone()).collect();
    done.sort();
    o.insert("done".into(), json!(done));
    it
}

/// tt_repeats_on(it, day): weekday and weekly blocks made on the website
pub fn tt_repeats_on(it: &Value, day: &str) -> bool {
    let rep = s_or(&it["repeat"], "");
    if rep != "weekdays" && rep != "weekly" {
        return false;
    }
    let d0 = s_or(&it["date"], "");
    if day < d0 {
        return false;
    }
    let Some(dn) = parse_iso(day) else { return false };
    let wd = |d: i64| (d + 3).rem_euclid(7);
    if rep == "weekdays" {
        return wd(dn) < 5;
    }
    parse_iso(d0).is_some_and(|d| wd(d) == wd(dn))
}

/// url_page(url): zenko://open/library -> "notebook"; unknown or empty -> None (just wake her)
pub fn url_page(url: &str) -> Option<String> {
    let rest = url.split_once(':')?.1.trim_matches('/').to_lowercase();
    let first = rest.split(['/', '?', '#']).find(|p| !p.is_empty() && *p != "open")?;
    data()["URL_PAGES"].get(first).and_then(|v| v.as_str()).map(String::from)
}

/// the origins a page may come from (a website, or a local test server)
pub fn origin_ok(o: &str) -> bool {
    static RX: OnceLock<regex::Regex> = OnceLock::new();
    !o.is_empty() && RX.get_or_init(|| regex::Regex::new(r"(?i)^(https://[a-z0-9.-]+|http://(localhost|127\.0\.0\.1)(:\d+)?)$").unwrap()).is_match(o)
}

/// pairing prompts: asked now / declined this run
static ASK: Mutex<(Vec<String>, Vec<String>)> = Mutex::new((Vec::new(), Vec::new()));

fn obj_mut<'a>(v: &'a mut Value, k: &str) -> &'a mut Value {
    if !v[k].is_object() {
        v[k] = json!({});
    }
    &mut v[k]
}

impl Companion {
    /// ZenkoShrine.shrine_doc: the website's document, built from Zenko's own files
    pub fn shrine_doc(&mut self) -> Value {
        let base = shrine_load();
        let mut doc = Map::new();
        for (k, v) in base.as_object().into_iter().flatten() {
            if !k.starts_with('_') {
                doc.insert(k.clone(), v.clone());
            }
        }
        let today = crate::today_iso();
        let td = parse_iso(&today).unwrap_or(0);
        // ---- timetable <-> blocks
        let grew = give_ids(&mut self.tt, || self.brain.rng.random());
        if grew {
            crate::tt::save_tt(&self.tt);
        }
        doc.insert("blocks".into(), Value::Array(self.tt.iter().map(shrine_tt_block).collect()));
        // ---- upcoming: deadlines + emas <-> goals
        let mut dls = load_deadlines();
        let grew = give_ids(&mut dls, || self.brain.rng.random());
        if grew {
            save_deadlines(&mut dls);
        }
        let mut goals: Vec<Value> = dls.iter().map(|d| json!({
            "id": d["zid"].clone(), "text": d.get("title").cloned().unwrap_or(json!("")), "date": d.get("date").cloned().unwrap_or(json!("")),
            "time": match &d["time"] { v if truthy(v) => v.clone(), _ => json!("") },
            "kind": match &d["kind"] { v if truthy(v) => v.clone(), _ => json!("") },
            "done": truthy(&d["done"]), "src": "deadline"})).collect();
        for e in self.ema_list() {
            let at = e["at"].as_f64().filter(|a| *a != 0.0);
            let (date, time) = match at {
                Some(a) => {
                    let l = a.floor() as i64 + crate::local_offset_pub();
                    let s = l.rem_euclid(86400);
                    (iso(l.div_euclid(86400)), format!("{:02}:{:02}", s / 3600, s / 60 % 60))
                }
                None => (String::new(), String::new()),
            };
            goals.push(json!({"id": format!("ema-{}", key_str(&e["id"])), "text": e.get("text").cloned().unwrap_or(json!("")),
                              "date": date, "time": time, "kind": "Reminder", "done": truthy(&e["done"]), "src": "ema",
                              "repeat": e.get("repeat").cloned().unwrap_or(Value::Null)}));
        }
        doc.insert("goals".into(), Value::Array(goals));
        // ---- subjects
        let life = self.life_now();
        let cols = &data()["SUBJECT_COLS"];
        let mut subs: Vec<Value> = crate::notes::subject_defs(&life).into_iter().map(|d| {
            let g = life["goals"].get(&d.sid).and_then(as_float).filter(|g| *g != 0.0).unwrap_or(0.0);
            json!({"id": d.sid, "name": d.name, "short": d.short, "color": cols[&d.sid].clone(), "goal": g, "app": 1})
        }).collect();
        subs.extend(base["subjects"].as_array().into_iter().flatten().filter(|s| s.is_object() && !truthy(&s["app"])).cloned());
        doc.insert("subjects".into(), Value::Array(subs));
        // ---- sessions: the website's own + Zenko's tracked study (per day and subject) + focus minutes
        let mut less: Vec<((String, String), f64)> = vec![];
        for c in base["_credited"].as_object().into_iter().flatten().map(|(_, c)| c) {
            let key = (key_str(&c[0]), key_str(&c[1]));
            let n = c[2].as_f64().unwrap_or(0.0);
            match less.iter_mut().find(|x| x.0 == key) {
                Some(x) => x.1 += n,
                None => less.push((key, n)),
            }
        }
        let first = iso(td - 180);
        let mut ses: Vec<Value> = base["sessions"].as_array().into_iter().flatten().filter(|s| s.is_object() && !truthy(&s["app"])).cloned().collect();
        let mut days: Vec<(&String, &Value)> = life["slog"].as_object().into_iter().flatten().collect();
        days.sort_by(|a, b| a.0.cmp(b.0));
        for (day, v) in days {
            if day.as_str() < first.as_str() || !v.is_object() {
                continue;
            }
            for (sid, secs) in v.as_object().unwrap() {
                let l = less.iter().find(|x| x.0 .0 == *day && x.0 .1 == *sid).map_or(0.0, |x| x.1);
                let mins = py_round0((secs.as_f64().unwrap_or(0.0) - l) / 60.0);
                if mins >= 1 {
                    ses.push(json!({"id": format!("app-{day}-{sid}"), "kind": "study", "subj": sid, "start": day_ms(day, 16),
                                    "mins": mins, "app": 1}));
                }
            }
        }
        let stats = read_json("stats.json");
        let mut sd: Vec<(&String, &Value)> = stats.as_object().into_iter().flatten().collect();
        sd.sort_by(|a, b| a.0.cmp(b.0));
        for (day, secs) in sd {
            let Some(secs) = secs.as_f64() else { continue };
            let mins = (secs / 60.0).floor() as i64;
            if day.as_str() >= first.as_str() && mins >= 1 {
                ses.push(json!({"id": format!("appf-{day}"), "kind": "focus", "start": day_ms(day, 10), "mins": mins, "leaves": 0, "app": 1}));
            }
        }
        doc.insert("sessions".into(), Value::Array(ses));
        // ---- check-ins
        let mut r = match doc.get("reflect") {
            Some(Value::Object(m)) => m.clone(),
            _ => Map::new(),
        };
        let ents = r.get("entries").and_then(|e| e.as_object()).cloned().unwrap_or_default();
        let ms = moods();
        let mut out = Map::new();
        for j in life["journal"].as_array().into_iter().flatten() {
            let Some(k) = j["date"].as_str().filter(|k| !k.is_empty()) else { continue };
            let mut e = ents.get(k).filter(|e| e.is_object()).cloned().unwrap_or_else(|| json!({}));
            let mood = j["mood"].as_str().and_then(|m| ms.iter().position(|x| x == m)).map_or(0, |i| i as i64 + 1);
            e["mood"] = json!(mood);
            e["text"] = j.get("note").cloned().unwrap_or(json!(""));
            e["at"] = json!(as_int(&j["t"]).unwrap_or(0) * 1000);
            for k2 in ["wins", "challenges"] {
                if e.get(k2).is_none() {
                    e[k2] = json!("");
                }
            }
            out.insert(k.to_string(), e);
        }
        r.insert("entries".into(), Value::Object(out));
        r.entry("habits").or_insert(json!([]));
        doc.insert("reflect".into(), Value::Object(r));
        // ---- training
        let g = self.gym_do(|g| g.clone());
        let mut gm = match doc.get("gym") {
            Some(Value::Object(m)) => m.clone(),
            _ => Map::new(),
        };
        gm.insert("weights".into(), Value::Array(g["weights"].as_array().into_iter().flatten().filter(|w| w.is_object()).cloned().collect()));
        let mut rts: Vec<Value> = gm.get("routines").and_then(|r| r.as_array()).into_iter().flatten()
            .filter(|r| r.is_object() && !truthy(&r["app"])).cloned().collect();
        let gdays = data()["GYM_DAYS"].as_array().cloned().unwrap_or_default();
        for (i, dd) in gdays.iter().enumerate() {
            rts.push(json!({"id": format!("zenko-{i}"), "name": dd["name"].clone(), "ex": dd["ex"].clone(), "app": 1}));
        }
        gm.insert("routines".into(), Value::Array(rts));
        let mut logs: Vec<Value> = gm.get("logs").and_then(|r| r.as_array()).into_iter().flatten()
            .filter(|l| l.is_object() && !truthy(&l["app"])).cloned().collect();
        for x in g["log"].as_array().into_iter().flatten() {
            let day = as_int(&x["day"]).unwrap_or(3);
            if x.is_object() && truthy(&x["date"]) && (day as usize) < gdays.len() && day >= 0 {
                let date = key_str(&x["date"]);
                logs.push(json!({"id": format!("appg-{date}-{day}"), "date": date, "routine": format!("zenko-{day}"), "sets": [], "app": 1}));
            }
        }
        gm.insert("logs".into(), Value::Array(logs));
        gm.entry("goal").or_insert(json!({"weight": null, "sessions": 3}));
        doc.insert("gym".into(), Value::Object(gm));
        if !doc.get("name").is_some_and(truthy) {
            doc.insert("name".into(), json!(self.cfg.s("user_name", "")));
        }
        for k in ["objectives", "intent", "badges"] {
            doc.entry(k).or_insert(json!({}));
        }
        for k in ["books", "notes"] {
            doc.entry(k).or_insert(json!([]));
        }
        doc.entry("ward").or_insert(json!({"leaves": [], "env": "moon", "mins": 25, "sessions": 0}));
        Value::Object(doc)
    }

    /// ZenkoShrine.shrine_store: a changed document back into Zenko's files (her parts) and shrine.json (the rest)
    pub fn shrine_store(&mut self, doc: &Value, before: &Value) {
        let mut base = shrine_load();
        let now = unix_now();
        // ---- blocks -> timetable
        if doc["blocks"] != before["blocks"] {
            let mut new = vec![];
            for b in doc["blocks"].as_array().into_iter().flatten() {
                if b.is_object() && truthy(&b["id"]) {
                    let old = self.tt.iter().find(|it| it["zid"] == b["id"]).cloned();
                    new.push(shrine_block_tt(b, old, self.brain.rng.random()));
                }
            }
            self.tt = new;
            crate::tt::save_tt(&self.tt);
        }
        // ---- goals -> deadlines and emas
        if doc["goals"] != before["goals"] {
            let dls = load_deadlines();
            let mut keep = vec![];
            let mut emas: Vec<(String, Value)> = vec![];
            for g in doc["goals"].as_array().into_iter().flatten() {
                if !g.is_object() || !truthy(&g["id"]) {
                    continue;
                }
                let gid = key_str(&g["id"]);
                if let Some(e) = gid.strip_prefix("ema-") {
                    emas.push((e.to_string(), g.clone()));
                    continue;
                }
                let mut d = dls.iter().find(|d| d["zid"] == g["id"]).cloned().unwrap_or_else(|| json!({"zid": g["id"].clone()}));
                let title: String = match &g["text"] { v if truthy(v) => key_str(v), _ => String::new() }.chars().take(90).collect();
                d["title"] = json!(title);
                d["date"] = match &g["date"] { v if truthy(v) => v.clone(), _ => json!(crate::today_iso()) };
                d["time"] = match &g["time"] { v if truthy(v) => v.clone(), _ => json!("") };
                d["done"] = json!(truthy(&g["done"]));
                d["kind"] = if truthy(&g["kind"]) { g["kind"].clone() } else if truthy(&d["kind"]) { d["kind"].clone() } else { json!(crate::lifechat::guess_kind(&title)) };
                keep.push(d);
            }
            save_deadlines(&mut keep);
            self.life_do(|l| {
                let list = l["ema"].as_array().cloned().unwrap_or_default();
                let mut out = vec![];
                for mut e in list {
                    let Some((_, g)) = emas.iter().find(|(id, _)| *id == key_str(&e["id"])) else { continue };
                    let text = match &g["text"] { v if truthy(v) => key_str(v), _ => key_str(&e["text"]) };
                    e["text"] = json!(text.chars().take(160).collect::<String>());
                    e["done"] = json!(truthy(&g["done"]));
                    if let Some(date) = g["date"].as_str().filter(|d| !d.is_empty()) {
                        let tm = match &g["time"] { v if truthy(v) => key_str(v), _ => "09:00".into() };
                        if let (Some(dn), Some((h, m))) = (parse_iso(date), tm.split_once(':')) {
                            if let (Ok(h), Ok(m)) = (h.parse::<i64>(), m.parse::<i64>()) {
                                e["at"] = json!((dn * 86400 + h * 3600 + m * 60 - crate::local_offset_pub()) as f64);
                            }
                        }
                    }
                    out.push(e);
                }
                l["ema"] = Value::Array(out);
            });
            self.z23_after_change();
        }
        // ---- subjects: names and weekly goals
        let mine: Vec<(String, String)> = crate::watch::data().raw["SUBJECTS"].as_array().into_iter().flatten()
            .map(|d| (s_or(&d[0], "").to_string(), s_or(&d[1], "").to_string())).collect();
        if doc["subjects"] != before["subjects"] {
            let subs = doc["subjects"].clone();
            self.life_do(|l| {
                for s in subs.as_array().into_iter().flatten() {
                    let Some((sid, name)) = mine.iter().find(|m| s.is_object() && s["id"] == m.0.as_str()) else { continue };
                    let nm = &s["name"];
                    let names = obj_mut(l, "subject_names");
                    if truthy(nm) && nm != name.as_str() {
                        names[sid.as_str()] = json!(key_str(nm).chars().take(40).collect::<String>());
                    } else if nm == name.as_str() {
                        names.as_object_mut().unwrap().shift_remove(sid);
                    }
                    let g = match &s["goal"] { v if truthy(v) => as_float(v), _ => Some(0.0) };
                    if let Some(g) = g {
                        obj_mut(l, "goals")[sid.as_str()] = json!(g);
                    }
                }
            });
            base["subjects"] = Value::Array(subs.as_array().into_iter().flatten()
                .filter(|s| s.is_object() && !mine.iter().any(|m| s["id"] == m.0.as_str())).cloned().collect());
        }
        // ---- sessions: study logged on the website counts in Zenko too (once)
        let mut web: Vec<Value> = doc["sessions"].as_array().into_iter().flatten()
            .filter(|s| s.is_object() && { let i = key_str(&s["id"]); !i.starts_with("app-") && !i.starts_with("appf-") }).cloned().collect();
        let now_of = |s: &Value| -> Option<Value> {
            let st = as_float(&s["start"])?;
            let mins = match &s["mins"] { v if truthy(v) => as_float(v)?, _ => 0.0 };
            Some(json!([day_of_ms(st), s["subj"].clone(), (mins * 60.0).trunc() as i64]))
        };
        if !base["_credited"].is_object() {
            base["_credited"] = json!({});
        }
        let cred = base["_credited"].as_object().cloned().unwrap_or_default();
        let mut cred_new = cred.clone();
        let sids: Vec<String> = mine.iter().map(|m| m.0.clone()).collect();
        let mut back: Vec<(String, String, f64)> = vec![];
        for (id, c) in &cred {
            let cur = web.iter().find(|s| key_str(&s["id"]) == *id);
            if cur.is_none() || cur.and_then(now_of).as_ref() != Some(c) {
                back.push((key_str(&c[0]), key_str(&c[1]), c[2].as_f64().unwrap_or(0.0)));
                cred_new.shift_remove(id);
            }
        }
        let mut add: Vec<(String, String, String, f64)> = vec![];
        for s in web.iter_mut() {
            if let Some(o) = s.as_object_mut() {
                o.shift_remove("app");
            }
            let id = key_str(&s["id"]);
            if s["kind"] == "study" && s["subj"].as_str().is_some_and(|x| sids.iter().any(|y| y == x)) && !cred_new.contains_key(&id) {
                let (Some(st), mins) = (as_float(&s["start"]), match &s["mins"] { v if truthy(v) => as_float(v), _ => Some(0.0) }) else { continue };
                let Some(mins) = mins else { continue };
                let secs = (mins * 60.0).trunc() as i64;
                if secs <= 0 {
                    continue;
                }
                let day = day_of_ms(st);
                let sub = key_str(&s["subj"]);
                cred_new.insert(id.clone(), json!([day, sub, secs]));
                add.push((id, day, sub, secs as f64));
            }
        }
        if !back.is_empty() || !add.is_empty() {
            self.life_do(|l| {
                for (day, sub, secs) in &back {
                    let dd = obj_mut(obj_mut(l, "slog"), day);
                    let was = dd[sub.as_str()].as_f64().unwrap_or(0.0);
                    dd[sub.as_str()] = num((was - secs).max(0.0));
                }
                for (_, day, sub, secs) in &add {
                    let dd = obj_mut(obj_mut(l, "slog"), day);
                    let was = dd[sub.as_str()].as_f64().unwrap_or(0.0);
                    dd[sub.as_str()] = num(was + secs);
                }
            });
            for (_, _, sub, secs) in &add {
                self.credit_minutes(now, sub, (*secs as i64) / 60);
            }
        }
        base["_credited"] = Value::Object(cred_new);
        base["sessions"] = Value::Array(web);
        // ---- check-ins
        let r = if doc["reflect"].is_object() { doc["reflect"].clone() } else { json!({}) };
        let rb = if before["reflect"].is_object() { &before["reflect"] } else { &Value::Null };
        if r["entries"] != rb["entries"] {
            let ms = moods();
            let ents = r["entries"].clone();
            self.life_do(|l| {
                let old = l["journal"].as_array().cloned().unwrap_or_default();
                let mut ks: Vec<(&String, &Value)> = ents.as_object().into_iter().flatten().collect();
                ks.sort_by(|a, b| a.0.cmp(b.0));
                let mut new = vec![];
                for (k, e) in ks {
                    if !e.is_object() {
                        continue;
                    }
                    let m = as_int(&e["mood"]).unwrap_or(0);
                    let mut j = old.iter().rev().find(|j| j["date"] == k.as_str()).cloned().unwrap_or_else(|| {
                        let at = match &e["at"] { v if truthy(v) => as_float(v).unwrap_or(0.0), _ => unix_now() * 1000.0 };
                        json!({"date": k, "t": (at / 1000.0).trunc() as i64})
                    });
                    j["mood"] = if (1..=5).contains(&m) { json!(ms[(m - 1) as usize]) } else { j.get("mood").cloned().unwrap_or(json!("okay")) };
                    j["note"] = json!(match &e["text"] { v if truthy(v) => key_str(v), _ => String::new() }.chars().take(300).collect::<String>());
                    new.push(j);
                }
                let n = new.len();
                l["journal"] = Value::Array(new.into_iter().skip(n.saturating_sub(400)).collect());
            });
        }
        // ---- training: body weight is shared, website workouts stay on the website
        let gm = if doc["gym"].is_object() { doc["gym"].clone() } else { json!({}) };
        let gb = if before["gym"].is_object() { &before["gym"] } else { &Value::Null };
        if gm["weights"] != gb["weights"] {
            let mut w: Vec<Value> = gm["weights"].as_array().into_iter().flatten()
                .filter(|w| w.is_object() && truthy(&w["date"]) && !matches!(&w["kg"], Value::Null) && w["kg"] != "")
                .filter_map(|w| as_float(&w["kg"]).map(|kg| json!({"date": w["date"].clone(), "kg": crate::bookgen::py_round(kg, 1)}))).collect();
            w.sort_by(|a, b| key_str(&a["date"]).cmp(&key_str(&b["date"])));
            let n = w.len();
            let w: Vec<Value> = w.into_iter().skip(n.saturating_sub(400)).collect();
            self.gym_do(|g| g["weights"] = Value::Array(w));
        }
        // ---- everything else lives in shrine.json
        for (k, v) in doc.as_object().into_iter().flatten() {
            if SHRINE_LOCAL.contains(&k.as_str()) || ["blocks", "goals", "subjects", "sessions"].contains(&k.as_str()) {
                continue;
            }
            base[k.as_str()] = v.clone();
        }
        let mut g2 = gm.as_object().cloned().unwrap_or_default();
        g2.insert("routines".into(), Value::Array(gm["routines"].as_array().into_iter().flatten().filter(|r| r.is_object() && !truthy(&r["app"])).cloned().collect()));
        g2.insert("logs".into(), Value::Array(gm["logs"].as_array().into_iter().flatten().filter(|l| l.is_object() && !truthy(&l["app"])).cloned().collect()));
        g2.shift_remove("weights");
        base["gym"] = Value::Object(g2);
        let mut r2 = r.as_object().cloned().unwrap_or_default();
        let ents: Map<String, Value> = r["entries"].as_object().into_iter().flatten()
            .filter(|(_, e)| e.is_object() && (truthy(&e["wins"]) || truthy(&e["challenges"])))
            .map(|(k, e)| (k.clone(), json!({"wins": e.get("wins").cloned().unwrap_or(json!("")), "challenges": e.get("challenges").cloned().unwrap_or(json!(""))})))
            .collect();
        r2.insert("entries".into(), Value::Object(ents));
        base["reflect"] = Value::Object(r2);
        if truthy(&doc["name"]) && doc["name"] != self.cfg.s("user_name", "").as_str() {
            base["name"] = doc["name"].clone();
        }
        shrine_save(&base);
    }

    /// Zenko24.shrine_sync: patches in, the whole document (or "same") out
    pub fn shrine_sync(&mut self, ops: &Value, origin: &str, query: &str) -> Value {
        let mut doc = self.shrine_doc();
        let has_ops = ops.as_array().is_some_and(|a| !a.is_empty());
        if has_ops {
            let before = doc.clone();
            shrine_apply(&mut doc, ops);
            self.shrine_store(&doc, &before);
            doc = self.shrine_doc();
        }
        if origin.starts_with("https://") && self.cfg.s("shrine_url", "") != origin {
            self.cfg_set("shrine_url", json!(origin));
        }
        let rev = shrine_rev(&doc);
        if !has_ops && query.contains(&format!("rev={rev}")) {
            return json!({"rev": rev, "same": true});
        }
        json!({"rev": rev, "doc": doc, "app": crate::setpage::APP_VERSION})
    }

    fn shrine_allowed(&self) -> Vec<String> {
        self.cfg.raw["shrine_origins"].as_array().into_iter().flatten().filter_map(|o| o.as_str().map(String::from)).collect()
    }

    /// _ShrineHandler._route: (status, body, whether the reply may name the origin for CORS)
    pub fn shrine_route(&mut self, method: &str, target: &str, origin: &str, body: &[u8]) -> (u16, Value, bool) {
        let path = target.split('?').next().unwrap_or("").trim_end_matches('/');
        let query = target.split_once('?').map_or("", |x| x.1);
        let o = origin.trim().trim_end_matches('/');
        if !origin_ok(o) {
            return (403, json!({"error": "origin"}), false);
        }
        let ok = self.shrine_allowed().iter().any(|x| x == o);
        match (path, method) {
            ("/zenko/hello", _) => return (200, json!({"app": "zenko", "version": crate::setpage::APP_VERSION, "paired": ok}), true),
            ("/zenko/pair", "POST") => {
                if !ok {
                    self.shrine_ask(o);
                }
                return (200, json!({"paired": ok, "pending": !ok}), true);
            }
            _ => {}
        }
        if !ok {
            return (401, json!({"error": "not allowed yet"}), true);
        }
        let b: Value = if method == "POST" { serde_json::from_slice(body).unwrap_or(json!({})) } else { json!({}) };
        match (path, method) {
            ("/zenko/state", _) => (200, self.shrine_sync(&b["ops"], o, query), true),
            ("/zenko/open", "POST") => {
                let w = match &b["where"] { v if truthy(v) => key_str(v), _ => "open".into() };
                self.open_url(&format!("zenko://open/{w}"));
                (200, json!({"ok": true}), true)
            }
            _ => (404, json!({"error": "no such thing"}), true),
        }
    }

    /// Zenko24.shrine_ask: allow a website, once (a bubble with Link them / Not now)
    pub fn shrine_ask(&mut self, origin: &str) {
        {
            let mut a = ASK.lock().unwrap();
            if a.0.iter().any(|x| x == origin) || a.1.iter().any(|x| x == origin) || self.shrine_allowed().iter().any(|x| x == origin) {
                return;
            }
            a.0.push(origin.to_string());
        }
        let host = origin.trim_start_matches("https://").trim_start_matches("http://");
        self.events.push(Ev::Say {
            text: format!("Link Zenko Shrine? {host} wants to sync with me: your timetable, deadlines and emas, study time, check-ins, \
                           body weight and everything in the sanctuary. It stays on this PC; nothing is uploaded."),
            secs: 90.0,
            choices: vec![("Link them".into(), format!("shrine_allow:{origin}")), ("Not now".into(), format!("shrine_no:{origin}"))],
        });
        self.events.push(Ev::Beep { kind: "hello".into(), variety: false });
    }

    /// the bubble's Link them / Not now
    pub fn shrine_command(&mut self, c: &str) -> bool {
        if let Some(o) = c.strip_prefix("shrine_allow:") {
            ASK.lock().unwrap().0.retain(|x| x != o);
            let mut l = self.shrine_allowed();
            if !l.iter().any(|x| x == o) {
                l.push(o.to_string());
            }
            self.cfg_set("shrine_origins", json!(l));
            self.say("Kon! The shrine and I are linked now~ Your plans travel both ways.", 8.0);
            self.events.push(Ev::Beep { kind: "happy".into(), variety: false });
            return true;
        }
        if let Some(o) = c.strip_prefix("shrine_no:") {
            let mut a = ASK.lock().unwrap();
            a.0.retain(|x| x != o);
            a.1.push(o.to_string());
            return true;
        }
        false
    }

    /// Zenko23.z23_open_url: zenko://open/<hall> opens the matching hub page
    pub fn open_url(&mut self, url: &str) {
        if let Some(p) = url_page(url) {
            self.events.push(Ev::Command(format!("open_hub:{p}")));
        }
        self.say("Kon! You called me from the shrine~", 6.0);
    }
}

/// a number the way Python keeps it: ints stay ints
fn num(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9e15 { json!(x as i64) } else { json!(x) }
}

// ---- the little local server (127.0.0.1 only) ------------------------------------------------------------------------
use std::io::{Read, Write};
use std::sync::mpsc;

/// one request, handed to the app's own thread (Zenko's data is only touched there)
pub struct Req {
    pub method: String,
    pub target: String,
    pub origin: String,
    pub body: Vec<u8>,
    pub reply: mpsc::Sender<(u16, Value, bool)>,
}

static RX: Mutex<Option<mpsc::Receiver<Req>>> = Mutex::new(None);
static PORT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// the port the server listens on (0 = not running)
pub fn port() -> u16 {
    PORT.load(std::sync::atomic::Ordering::Relaxed)
}

fn reason(c: u16) -> &'static str {
    match c {
        200 => "OK",
        204 => "No Content",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Service Unavailable",
    }
}

fn respond(s: &mut std::net::TcpStream, code: u16, body: Option<&Value>, origin: Option<&str>, preflight: bool) {
    let b = body.map(|v| serde_json::to_string(v).unwrap_or_default()).unwrap_or_default();
    let mut h = format!("HTTP/1.1 {code} {}\r\nServer: Zenko\r\nConnection: close\r\nCache-Control: no-store\r\n", reason(code));
    if body.is_some() {
        h.push_str("Content-Type: application/json; charset=utf-8\r\n");
    }
    if let Some(o) = origin {
        h.push_str(&format!("Access-Control-Allow-Origin: {o}\r\nVary: Origin\r\nAccess-Control-Allow-Private-Network: true\r\n"));
    }
    if preflight {
        h.push_str("Access-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\n\
                    Access-Control-Allow-Private-Network: true\r\nAccess-Control-Max-Age: 600\r\n");
    }
    h.push_str(&format!("Content-Length: {}\r\n\r\n", b.len()));
    let _ = s.write_all(h.as_bytes());
    let _ = s.write_all(b.as_bytes());
    let _ = s.flush();
}

fn handle(mut s: std::net::TcpStream, tx: mpsc::Sender<Req>) {
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(10)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > 64 * 1024 {
            return;
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("/").to_string());
    let (mut origin, mut len) = (String::new(), 0usize);
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "origin" => origin = v.trim().to_string(),
                "content-length" => len = v.trim().parse().unwrap_or(0).min(8 << 20),
                _ => {}
            }
        }
    }
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < len {
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => body.extend_from_slice(&chunk[..n]),
        }
    }
    body.truncate(len);
    if method == "OPTIONS" {
        let o = origin.trim().to_string();
        return respond(&mut s, 204, None, (!o.is_empty()).then_some(o.as_str()), true);
    }
    let (rtx, rrx) = mpsc::channel();
    if tx.send(Req { method, target, origin: origin.clone(), body, reply: rtx }).is_err() {
        return respond(&mut s, 503, Some(&json!({"error": "busy"})), None, false);
    }
    match rrx.recv_timeout(std::time::Duration::from_secs(8)) {
        Ok((code, v, cors)) => {
            let o = origin.trim().trim_end_matches('/').to_string();
            respond(&mut s, code, Some(&v), cors.then_some(o.as_str()), false)
        }
        Err(_) => respond(&mut s, 503, Some(&json!({"error": "busy"})), None, false),
    }
}

/// start listening on the first free port of SHRINE_PORTS (once); false when none was free
pub fn serve() -> bool {
    if port() != 0 {
        return true;
    }
    for p in ports() {
        let Ok(l) = std::net::TcpListener::bind(("127.0.0.1", p)) else { continue };
        let (tx, rx) = mpsc::channel::<Req>();
        *RX.lock().unwrap() = Some(rx);
        PORT.store(p, std::sync::atomic::Ordering::Relaxed);
        std::thread::Builder::new().name("shrine-sync".into()).spawn(move || {
            for s in l.incoming().flatten() {
                let tx = tx.clone();
                let _ = std::thread::Builder::new().name("shrine-req".into()).spawn(move || handle(s, tx));
            }
        }).ok();
        return true;
    }
    false
}

impl Companion {
    /// at start-up (Settings key shrine_sync, on by default)
    pub fn shrine_start(&mut self) {
        if self.cfg.b("shrine_sync", true) && !serve() {
            crate::update::log_error("shrine sync: no free port", crate::setpage::APP_VERSION);
        }
    }

    /// from the app's timer: answer what the server received
    pub fn shrine_pump(&mut self) {
        let reqs: Vec<Req> = match RX.lock().unwrap().as_ref() {
            Some(rx) => rx.try_iter().collect(),
            None => return,
        };
        for r in reqs {
            let out = self.shrine_route(&r.method, &r.target, &r.origin, &r.body);
            let _ = r.reply.send(out);
        }
    }

    /// a zenko:// link that started a second copy (zenko.py's url_wake.txt)
    pub fn url_wake_poll(&mut self) {
        let p = data_dir().join("url_wake.txt");
        if let Ok(u) = std::fs::read_to_string(&p) {
            let _ = std::fs::remove_file(&p);
            self.open_url(u.trim());
        }
    }
}
