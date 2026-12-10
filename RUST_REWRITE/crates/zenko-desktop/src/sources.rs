//! 資料 my sources (zenko.py ZenkoBooks.src_*): NotebookLM-style notes, briefings, answers and flashcards from the
//! student's own files, per subject. src_passages / src_rank / src_key_sentences / src_local are the no-brain engine,
//! src_llm the smart-brain one; the job's progress ("Reading part 2 of 5...") lives in a static for the book's status line.

use crate::{Companion, Ev};
use serde_json::{Value, json};
use std::sync::Mutex;

fn fre(p: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(p).unwrap()
}

fn split<'a>(r: &fancy_regex::Regex, t: &'a str) -> Vec<&'a str> {
    r.split(t).filter_map(|x| x.ok()).collect()
}

fn s_(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn nchars(s: &str) -> usize {
    s.chars().count()
}

fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn is_stop(w: &str) -> bool {
    crate::chat_data::STOP.contains(&w)
}

/// str.isupper()
fn py_isupper(s: &str) -> bool {
    let mut cased = false;
    for c in s.chars() {
        if c.is_lowercase() {
            return false;
        }
        if c.is_uppercase() {
            cased = true;
        }
    }
    cased
}

/// str.istitle()
fn py_istitle(s: &str) -> bool {
    let (mut cased, mut prev) = (false, false);
    for c in s.chars() {
        if c.is_uppercase() {
            if prev {
                return false;
            }
            prev = true;
            cased = true;
        } else if c.is_lowercase() {
            if !prev {
                return false;
            }
            prev = true;
            cased = true;
        } else {
            prev = false;
        }
    }
    cased
}

/// src_file(sid)
pub fn src_file(sid: &str) -> std::path::PathBuf {
    crate::data_dir().join("sources").join(format!("{sid}.json"))
}

/// src_load(sid)
pub fn src_load(sid: &str) -> Vec<Value> {
    std::fs::read_to_string(src_file(sid)).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

/// src_save(sid, items): json.dump(items, f) (ensure_ascii on, ", " and ": ")
pub fn src_save(sid: &str, items: &[Value]) {
    let p = src_file(sid);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, crate::squarelink::py_dumps(&Value::Array(items.to_vec())));
}

/// src_passages(items, size): [(source name, passage)] in reading order, paragraphs packed into ~size-char passages
pub fn src_passages(items: &[Value], size: usize) -> Vec<(String, String)> {
    let re = fre(r"\n\s*\n|\n(?=[A-Z0-9•\-\*])");
    let mut out = vec![];
    for it in items {
        let name = s_(&it["name"]);
        let text = s_(&it["text"]);
        let mut buf = String::new();
        for para in split(&re, &text) {
            let mut para: String = para.trim().to_string();
            if para.is_empty() {
                continue;
            }
            if nchars(&buf) + nchars(&para) > size && !buf.is_empty() {
                out.push((name.clone(), buf.trim().to_string()));
                buf.clear();
            }
            while nchars(&para) as f64 > size as f64 * 1.6 {
                out.push((name.clone(), take(&para, size)));
                para = para.chars().skip(size).collect();
            }
            buf += &para;
            buf.push('\n');
        }
        if !buf.trim().is_empty() {
            out.push((name, buf.trim().to_string()));
        }
    }
    out
}

fn toks(t: &str) -> Vec<String> {
    let re = fre(r"[a-zA-ZÀ-ÿ0-9]{2,}");
    re.find_iter(&t.to_lowercase()).filter_map(|m| m.ok()).map(|m| m.as_str().to_string()).filter(|w| !is_stop(w)).collect()
}

/// src_rank(passages, query, k): BM25-ish
pub fn src_rank(passages: &[(String, String)], query: &str, k: usize) -> Vec<(String, String)> {
    let mut q: Vec<String> = vec![];
    for w in toks(query) {
        if !q.contains(&w) {
            q.push(w);
        }
    }
    if q.is_empty() {
        return passages.iter().take(k).cloned().collect();
    }
    let docs: Vec<Vec<String>> = passages.iter().map(|p| toks(&p.1)).collect();
    let n = docs.len().max(1) as f64;
    let mut df: std::collections::HashMap<&str, i64> = Default::default();
    for dd in &docs {
        let mut seen = std::collections::HashSet::new();
        for w in dd {
            if seen.insert(w.as_str()) {
                *df.entry(w.as_str()).or_insert(0) += 1;
            }
        }
    }
    let mut avg = docs.iter().map(|d| d.len()).sum::<usize>() as f64 / n;
    if avg == 0.0 {
        avg = 1.0;
    }
    let mut scored: Vec<(f64, usize)> = vec![];
    for (i, dd) in docs.iter().enumerate() {
        // tf in first-seen order (a dict)
        let mut tf: Vec<(&str, i64)> = vec![];
        for w in dd {
            match tf.iter_mut().find(|x| x.0 == w.as_str()) {
                Some(x) => x.1 += 1,
                None => tf.push((w.as_str(), 1)),
            }
        }
        let mut s = 0.0;
        for w in &q {
            let f: i64 = if tf.iter().any(|x| x.0 == w.as_str()) {
                tf.iter().find(|x| x.0 == w.as_str()).unwrap().1
            } else if nchars(w) > 4 {
                let pre = take(w, 5);
                tf.iter().filter(|x| x.0.starts_with(&pre)).map(|x| x.1).sum()
            } else {
                0
            };
            if f != 0 {
                let d = *df.get(w.as_str()).unwrap_or(&1) as f64;
                let idf = (1.0 + (n - d + 0.5) / (d + 0.5)).ln();
                let f = f as f64;
                s += idf * f * 2.2 / (f + 1.2 * (0.25 + 0.75 * dd.len() as f64 / avg));
            }
        }
        scored.push((s, i));
    }
    // sorted(scored, reverse=True): the higher score, then the later passage first
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(b.1.cmp(&a.1)));
    let mut top: Vec<usize> = scored.iter().take(k).filter(|x| x.0 > 0.0).map(|x| x.1).collect();
    top.sort();
    if top.is_empty() {
        return passages.iter().take(k.min(2)).cloned().collect();
    }
    top.into_iter().map(|i| passages[i].clone()).collect()
}

/// src_key_sentences(text, n)
pub fn src_key_sentences(text: &str, n: usize) -> Vec<String> {
    let sents: Vec<String> = split(&fre(r"(?<=[.!?])\s+|\n"), text).into_iter().map(|s| s.trim().to_string())
        .filter(|s| (40..=320).contains(&nchars(s))).collect();
    if sents.is_empty() {
        return vec![];
    }
    let w3 = fre(r"[a-zA-Z]{3,}");
    let mut freq: std::collections::HashMap<String, f64> = Default::default();
    for m in w3.find_iter(&text.to_lowercase()).filter_map(|m| m.ok()) {
        if !is_stop(m.as_str()) {
            *freq.entry(m.as_str().to_string()).or_insert(0.0) += 1.0;
        }
    }
    let def = fre(r"\b(is|are|means|called|defined)\b");
    let score = |s: &str| -> f64 {
        let ws: Vec<String> = w3.find_iter(&s.to_lowercase()).filter_map(|m| m.ok()).map(|m| m.as_str().to_string())
            .filter(|w| !is_stop(w)).collect();
        ws.iter().map(|w| freq.get(w).copied().unwrap_or(0.0).sqrt()).sum::<f64>() / ((ws.len() as f64).powf(0.6) + 1.0)
            + if def.is_match(s).unwrap_or(false) { 1.5 } else { 0.0 }
    };
    let sc: Vec<f64> = sents.iter().map(|s| score(s)).collect();
    let mut idx: Vec<usize> = (0..sents.len()).collect();
    idx.sort_by(|a, b| sc[*b].partial_cmp(&sc[*a]).unwrap_or(std::cmp::Ordering::Equal));
    let mut best: Vec<usize> = idx.into_iter().take(n).collect();
    best.sort();
    best.into_iter().map(|i| sents[i].clone()).collect()
}

/// src_local(sid, kind, items, q): no smart brain, an extractive study guide / briefing / answer with citations
pub fn src_local(name: &str, kind: &str, items: &[Value], q: &str) -> String {
    let allt = items.iter().map(|i| s_(&i["text"])).collect::<Vec<_>>().join("\n\n");
    if kind == "ask" {
        let re = fre(r"(?<=[.!?])\s+|\n");
        let mut sents = vec![];
        for it in items {
            let t = s_(&it["text"]);
            for s in split(&re, &t) {
                if nchars(s.trim()) > 25 {
                    sents.push((s_(&it["name"]), s.trim().to_string()));
                }
            }
        }
        let p = src_rank(&sents, q, 4);
        if p.is_empty() {
            return "I couldn't find that in your sources~".into();
        }
        let mut out = vec!["From your sources:".to_string()];
        for (i, (_, s)) in p.iter().enumerate() {
            out.push(format!("[{}] {s}", i + 1));
        }
        out.push(format!("\nSources: {}", p.iter().enumerate().map(|(i, (nm, _))| format!("[{}] {nm}", i + 1)).collect::<Vec<_>>().join("; ")));
        out.push("(Turn on the free smart brain for a written answer: Settings > Smart brain setup.)".into());
        return out.join("\n");
    }
    if kind == "brief" {
        let pts = src_key_sentences(&allt, 8);
        return format!("Briefing: {name}\n\n") + &pts.iter().map(|p| format!("\u{2022} {p}")).collect::<Vec<_>>().join("\n");
    }
    let mut lines = vec![format!("# {name} study notes"),
                         format!("From: {}", items.iter().map(|i| s_(&i["name"])).collect::<Vec<_>>().join(", ")), String::new()];
    let num = fre(r"^(\d+(\.\d+)*|[A-Z]\d\.\d)\s+\w");
    for it in items {
        let text = s_(&it["text"]);
        let heads: Vec<String> = text.split('\n').filter(|h| {
            let hs = h.trim();
            let l = nchars(hs);
            3 < l && l < 70 && (py_isupper(hs) || num.is_match(hs).unwrap_or(false) || (py_istitle(hs) && h.split_whitespace().count() <= 8))
                && !hs.ends_with('.')
        }).map(|h| h.trim_matches([' ', '#', '•', '-', '*']).to_string()).collect();
        lines.push(format!("## {}", s_(&it["name"])));
        if !heads.is_empty() {
            let mut uniq: Vec<String> = vec![];
            for h in heads.iter().take(14) {
                if !uniq.contains(h) {
                    uniq.push(h.clone());
                }
            }
            lines.push(format!("Outline: {}", uniq.join(" \u{b7} ")));
        }
        for s in src_key_sentences(&text, 10) {
            lines.push(format!("\u{2022} {s}"));
        }
        lines.push(String::new());
    }
    let mut terms: Vec<(String, String)> = vec![];
    for m in fre(r"(?m)^\s*[•\-\*]?\s*([A-Za-z][\w\- ]{2,40}?)\s*(?::| - | – )\s*(.{10,200})$").captures_iter(&allt).filter_map(|m| m.ok()) {
        terms.push((m[1].trim().to_string(), m[2].trim().to_string()));
    }
    for m in fre(r"([A-Z][a-z]+(?: [a-z]+){0,3}) (?:is|are) (?:the |an? )?(.{15,160}?)\.").captures_iter(&allt).filter_map(|m| m.ok()) {
        terms.push((m[1].to_string(), m[2].to_string()));
    }
    let mut seen = std::collections::HashSet::new();
    let mut tl: Vec<String> = vec![];
    for (t, dfn) in terms {
        if !seen.contains(&t.to_lowercase()) && tl.len() < 14 {
            seen.insert(t.to_lowercase());
            tl.push(format!("\u{2022} {t}: {dfn}"));
        }
    }
    if !tl.is_empty() {
        lines.push("## Key terms".into());
        lines.extend(tl.iter().cloned());
        lines.push(String::new());
    }
    let qs: Vec<String> = tl.iter().take(4).map(|t| format!("Define {}.", t.split(':').next().unwrap_or("").chars().skip(2).collect::<String>())).collect();
    if !qs.is_empty() {
        lines.push("## Practise".into());
        lines.extend(qs.iter().map(|x| format!("\u{2022} {x}")));
    }
    lines.push("\n(These notes are picked straight from your files. With the free smart brain on, I write a full study guide.)".into());
    lines.join("\n")
}

// ---- the job ------------------------------------------------------------------------------------------------------

/// self._src_job: which book, what it does, its message, when it ended and started (time.time())
#[derive(Clone, Debug, Default)]
pub struct SrcState {
    pub sid: String,
    pub kind: String,
    pub msg: String,
    pub end: Option<f64>,
    pub t0: f64,
}

static STATE: Mutex<Option<SrcState>> = Mutex::new(None);

pub fn state() -> Option<SrcState> {
    STATE.lock().ok()?.clone()
}

pub fn set_state(s: Option<SrcState>) {
    if let Ok(mut g) = STATE.lock() {
        *g = s;
    }
}

fn set_msg(m: &str) {
    if let Ok(mut g) = STATE.lock()
        && let Some(s) = g.as_mut() {
        s.msg = m.into();
    }
}

/// src_watch's status line for the book `sid` (None: not this book's job)
pub fn status_text(sid: &str, now: f64) -> Option<String> {
    let j = state().filter(|j| j.sid == sid)?;
    let dots = if j.end.is_none() { ".".repeat(1 + ((now * 2.0) as i64 % 3) as usize) } else { String::new() };
    let el = if j.end.is_some() { String::new() } else { format!("({}s)", (now - j.t0) as i64) };
    Some(format!("{}{dots} {el}", j.msg))
}

/// what src_add / src_run hand the background
#[derive(Clone, Debug)]
pub enum SrcJob {
    Add { sid: String, paths: Vec<std::path::PathBuf>, vm: String, ms: u64, rnd: Vec<u64>, now: f64 },
    Run { sid: String, kind: String, q: String, items: Vec<Value>, model: String, use_llm: bool, name: String,
          syllabus: String, subj_on: bool, cards_src: String, p: Vec<(String, String)> },
}

#[derive(Clone, Debug)]
pub enum SrcRes {
    /// (added items, [(file name, why not)])
    Added(String, Vec<Value>, Vec<(String, String)>),
    /// (sid, kind, q, text) or Err
    Text(String, String, String, Result<String, String>),
    Cards(String, Vec<(String, String)>),
}

/// src_add's job
fn add_job(sid: &str, paths: &[std::path::PathBuf], vm: &str, ms: u64, rnd: &[u64], now: f64) -> SrcRes {
    let (mut got, mut bad) = (vec![], vec![]);
    let (sp, nl) = (regex::Regex::new(r"[ \t]+").unwrap(), regex::Regex::new(r"\n{3,}").unwrap());
    for (i, p) in paths.iter().enumerate() {
        let base = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        match crate::files::read_any_file(p, vm) {
            Ok((txt, _)) => {
                let t = sp.replace_all(&txt, " ").into_owned();
                let t = nl.replace_all(&t, "\n\n").trim().to_string();
                if nchars(&t) < 40 {
                    bad.push((base, "no readable text (a scanned PDF? try a photo of the page instead)".to_string()));
                    continue;
                }
                got.push(json!({"id": format!("{:x}{:04x}", ms, rnd.get(i).copied().unwrap_or(0)), "name": base,
                                "path": p.to_string_lossy(), "added": now, "words": t.split_whitespace().count(),
                                "text": take(&t, 400000)}));
            }
            Err(e) => bad.push((base, e)),
        }
    }
    SrcRes::Added(sid.into(), got, bad)
}

/// cards_from_text(text, model, sid): the smart brain's cards if it's on, then the notes' own definitions
pub fn cards_from_text(text: &str, model: Option<&str>, subj: &str) -> Vec<(String, String)> {
    let mut cards: Vec<(String, String)> = vec![];
    let names = if model.is_some() { crate::brain::brain_names() } else { None };
    if let (Some(names), Some(model)) = (names.filter(|n| !n.is_empty()), model) {
        let m = crate::brain::pick_model(&names, model).unwrap_or_default();
        let prompt = format!("Make up to 12 study flashcards from these {subj} notes for an IB DP student. Test the key definitions, \
processes and facts. Reply as JSON {{\"cards\":[{{\"q\":\"question\",\"a\":\"short answer\"}}]}}.\n\n{}", take(text, 7000));
        if let Ok(j) = crate::brain::ollama_json("/api/chat", Some(json!({"model": m, "stream": false, "format": "json", "online": true,
                "options": {"temperature": 0.3, "num_predict": 1400}, "messages": [{"role": "user", "content": prompt}]})), 240.0) {
            let raw = j["message"]["content"].as_str().unwrap_or("{}").to_string();
            if let Ok(v) = serde_json::from_str::<Value>(&crate::brain::json_latex_fix(&raw)) {
                let py = |v: &Value| match v {
                    Value::String(s) => s.trim().to_string(),
                    Value::Bool(b) => if *b { "True".into() } else { "False".into() },
                    o => o.to_string().trim().to_string(),
                };
                let truthy = |v: &Value| crate::plan::truthy(v);
                for c in v["cards"].as_array().into_iter().flatten() {
                    if truthy(&c["q"]) && truthy(&c["a"]) {
                        cards.push((py(&c["q"]), py(&c["a"])));
                    }
                }
            }
        }
    }
    crate::nbbrain::cards_fill(cards, text, subj)
}

/// src_llm(sid, kind, items, q, model, P): the smart brain's notes / briefing / answer (None: no brain)
fn src_llm(j: &SrcJob) -> Option<String> {
    let SrcJob::Run { sid, kind, q, items, model, name, syllabus, subj_on, p, .. } = j else { return None };
    let names = crate::brain::brain_names().filter(|n| !n.is_empty())?;
    let m = crate::bookpage::subject_model(sid, &names, model, *subj_on).unwrap_or_default();
    let sysmsg = format!("You are Zenko, an expert IB Diploma {name} teacher. The student sits exams in May 2027. {syllabus} Use ONLY the \
student's sources given to you; never invent facts. Use Markdown headings and bullet lists.");
    let chat = |prompt: &str, n: i64| -> Option<String> {
        let j = crate::brain::ollama_json("/api/chat", Some(json!({"model": m, "stream": false, "messages": [
            {"role": "system", "content": sysmsg}, {"role": "user", "content": prompt}],
            "options": {"temperature": 0.25, "num_predict": n, "num_ctx": 8192}, "online": true})), 600.0).ok()?;
        Some(j["message"]["content"].as_str().unwrap_or("").trim().to_string())
    };
    if kind == "ask" {
        let ctx = p.iter().enumerate().map(|(i, (nm, t))| format!("[{}] ({nm})\n{t}", i + 1)).collect::<Vec<_>>().join("\n\n");
        let ans = chat(&format!("Sources:\n{ctx}\n\nQuestion: {q}\n\nAnswer from the sources and cite them like [1] or [2][3]. If they don't \
cover it, say 'Not in your sources' and then give a short answer marked (outside your sources)."), 900)?;
        if ans.is_empty() {
            return None;
        }
        return Some(format!("{ans}\n\nSources: {}", p.iter().enumerate().map(|(i, (nm, _))| format!("[{}] {nm}", i + 1)).collect::<Vec<_>>().join("; ")));
    }
    let mut passages = src_passages(items, 5200);
    if passages.len() > 6 {
        let step = passages.len() as f64 / 6.0;
        passages = (0..6).map(|i| passages[(i as f64 * step) as usize].clone()).collect();
    }
    let guide = if kind == "brief" {
        "Write a briefing: the 6-8 most important points as bullets, then a 3-sentence summary."
    } else {
        "Write a study guide with these sections: OVERVIEW (3-4 sentences); KEY IDEAS (short headings with bullet \
points, keep every formula, date, named study or example); KEY TERMS (term - definition); PRACTISE (5 exam-style \
questions using IB command terms like define, outline, explain, evaluate); WATCH OUT (things students mix up)."
    };
    if passages.len() == 1 {
        set_msg("Writing your notes...");
        return chat(&format!("Source ({}):\n{}\n\n{guide}", passages[0].0, passages[0].1), 1600);
    }
    let mut parts = vec![];
    let n = passages.len();
    for (i, (nm, t)) in passages.iter().enumerate() {
        set_msg(&format!("Reading part {} of {n}...", i + 1));
        parts.push(chat(&format!("From this part of '{nm}', write compact study notes (headings + bullets, key terms with \
definitions, any formulas, dates or studies). Only use this text:\n\n{t}"), 700)?);
    }
    set_msg("Putting it all together...");
    chat(&format!("Here are partial notes from the student's sources:\n\n{}\n\nCombine them into one clean document. {guide}",
                  parts.join("\n\n---\n\n")), 1800)
}

/// the background half of src_add / src_run
pub fn src_job(j: &SrcJob) -> SrcRes {
    match j {
        SrcJob::Add { sid, paths, vm, ms, rnd, now } => add_job(sid, paths, vm, *ms, rnd, *now),
        SrcJob::Run { sid, kind, q, items, model, use_llm, name, cards_src, .. } => {
            if kind == "cards" {
                set_msg("Making flashcards...");
                let subj = name.clone();
                return SrcRes::Cards(sid.clone(), cards_from_text(&take(cards_src, 9000), use_llm.then_some(model.as_str()), &subj));
            }
            let mut txt = None;
            if *use_llm {
                txt = src_llm(j).filter(|t| !t.is_empty());
            }
            SrcRes::Text(sid.clone(), kind.clone(), q.clone(), Ok(txt.unwrap_or_else(|| src_local(name, kind, items, q))))
        }
    }
}

impl Companion {
    fn src_sname(&self, sid: &str, short: bool) -> String {
        crate::notes::subject_name(sid, &self.life_now(), short)
    }

    /// src_add(sid) after the file dialog
    pub fn src_add(&mut self, now: f64, sid: &str, paths: Vec<std::path::PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let vm = self.cfg.s("vision_model", "");
        let un = crate::unix_now();
        let ms = (un * 1000.0) as u64;
        let rnd = paths.iter().map(|_| self.brain.rng.randbelow(65536)).collect();
        self.say("Reading your files~", 4.0);
        self.jobs.push(crate::brainflow::Job::Src(Box::new(SrcJob::Add { sid: sid.into(), paths, vm, ms, rnd, now: un })));
        let _ = now;
    }

    /// src_remove(sid, iid)
    pub fn src_remove(&mut self, sid: &str, iid: &str) {
        let items: Vec<Value> = src_load(sid).into_iter().filter(|i| i["id"] != iid).collect();
        src_save(sid, &items);
        self.events.push(Ev::Command("hub_refresh_page:notebook".into()));
    }

    /// src_run(sid, kind, q)
    pub fn src_run(&mut self, now: f64, sid: &str, kind: &str, q: &str) {
        if let Some(j) = state().filter(|j| j.end.is_none()) {
            self.say(&format!("I'm still working on the last one~ ({})", j.msg), 5.0);
            return;
        }
        let items = src_load(sid);
        if items.is_empty() {
            self.say("Add a file to your sources first~", 5.0);
            return;
        }
        let model = match self.cfg.raw.get("llm_model") {
            Some(Value::String(s)) if !s.is_empty() => s.clone(),
            _ => "llama3.2:3b".into(),
        };
        let use_llm = self.cfg.raw.get("llm_enabled").map(crate::plan::truthy).unwrap_or(true);
        set_state(Some(SrcState { sid: sid.into(), kind: kind.into(), msg: "Reading your sources...".into(), end: None,
                                  t0: crate::unix_now() }));
        let p = if kind == "ask" { src_rank(&src_passages(&items, 900), q, 6) } else { vec![] };
        let life = self.life_now();
        let cards_src = match life["src_out"][sid]["text"].as_str() {
            Some(t) if !t.is_empty() => t.to_string(),
            _ => items.iter().map(|i| s_(&i["text"])).collect::<Vec<_>>().join("\n\n"),
        };
        let name = self.src_sname(sid, false);
        let syllabus = crate::brain::data()["SYLLABUS_2027"].get(sid).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let subj_on = self.cfg.raw.get("subject_models").map(crate::plan::truthy).unwrap_or(true);
        self.jobs.push(crate::brainflow::Job::Src(Box::new(SrcJob::Run { sid: sid.into(), kind: kind.into(), q: q.into(), items,
            model, use_llm, name, syllabus, subj_on, cards_src, p })));
        self.events.push(Ev::Command("teach_say:20:0:Fumu fumu~ reading your files...".into()));
        let _ = now;
    }

    /// src_add's / src_run's fin
    pub fn src_done(&mut self, now: f64, r: SrcRes) {
        match r {
            SrcRes::Added(sid, got, bad) => {
                let mut items = src_load(&sid);
                items.extend(got.iter().cloned());
                src_save(&sid, &items);
                let n = got.len();
                let mut msg = if n > 0 {
                    format!("Added {n} file{} to your {} sources~", if n == 1 { "" } else { "s" }, self.src_sname(&sid, true))
                } else {
                    String::new()
                };
                if !bad.is_empty() {
                    msg += &format!(" Couldn't read: {}", bad.iter().take(2).map(|(n, e)| format!("{} ({})", crate::session::clip(n, 24),
                                                                                                  crate::session::clip(e, 60))).collect::<Vec<_>>().join("; "));
                }
                self.say(msg.trim(), 9.0);
                self.events.push(Ev::Command("hub_refresh_page:notebook".into()));
            }
            SrcRes::Cards(sid, cards) => {
                let un = crate::unix_now();
                if let Ok(mut g) = STATE.lock()
                    && let Some(s) = g.as_mut() {
                    s.end = Some(un);
                }
                if cards.is_empty() {
                    set_msg("Uu~ that didn't work (no result)");
                    return;
                }
                self.nb_save_cards(now, &sid, &cards, "your sources");
                set_msg(&format!("Saved {} flashcards~", cards.len()));
                self.later(now + 0.6, crate::rewards::Later::Command("hub_refresh_page:notebook".into()));
            }
            SrcRes::Text(sid, kind, q, res) => {
                let un = crate::unix_now();
                let t0 = state().map(|s| s.t0).unwrap_or(un);
                if let Ok(mut g) = STATE.lock()
                    && let Some(s) = g.as_mut() {
                    s.end = Some(un);
                }
                match res {
                    Ok(t) if !t.is_empty() => {
                        let head = if kind == "ask" { format!("Q: {q}\n\n") } else { String::new() };
                        let text = take(&(head + &t), 30000);
                        self.life_do(|l| {
                            if !l["src_out"].is_object() {
                                l["src_out"] = json!({});
                            }
                            l["src_out"][sid.as_str()] = json!({"kind": kind, "text": text, "t": un});
                        });
                        set_msg(&format!("Done in {}s~", (un - t0) as i64));
                        let what = match kind.as_str() { "notes" => "study notes", "brief" => "briefing", _ => "answer" };
                        self.events.push(Ev::Command(format!("teach_say:4:1:Here you go~ your {what}.")));
                        self.later(now + 0.6, crate::rewards::Later::Command("hub_refresh_page:notebook".into()));
                    }
                    Ok(_) => set_msg("Uu~ that didn't work (no result)"),
                    Err(e) => set_msg(&format!("Uu~ that didn't work ({e})")),
                }
            }
        }
    }

    /// nb_save_cards(sid, cards, name)
    pub fn nb_save_cards(&mut self, now: f64, sid: &str, cards: &[(String, String)], name: &str) {
        if cards.is_empty() {
            self.fox_reply(now, &format!("Hmm, I couldn't find card-shaped facts in {name}. Notes like 'Osmosis: water moving...' work best~"));
            return;
        }
        let today = crate::today_iso();
        let life = self.life_now();
        let have: std::collections::HashSet<(String, String)> = life["cards"].as_array().into_iter().flatten()
            .map(|c| (s_(&c["q"]), s_(&c["a"]))).collect();
        let mut add = vec![];
        for (q, a) in cards {
            if have.contains(&(q.clone(), a.clone())) {
                continue;
            }
            // (zenko.py's set isn't updated inside the loop: a repeated card in one batch is added twice)
            add.push(json!({"id": format!("{:x}", crate::plan::getrandbits36(&mut self.brain.rng)), "q": take(q, 240), "a": take(a, 240),
                            "box": 0, "wrong": 0, "right": 0, "added": today, "due": today, "subject": sid,
                            "long": a.split_whitespace().count() > 5, "from": take(name, 60)}));
        }
        let n = add.len();
        self.life_do(|l| {
            if !l["cards"].is_array() {
                l["cards"] = json!([]);
            }
            l["cards"].as_array_mut().unwrap().extend(add);
        });
        let msg = format!("Kon! Made {n} flashcard{} from {name}{}~ Say 'review flashcards', or test yourself on the Notebook page.",
                          if n == 1 { "" } else { "s" }, if sid.is_empty() { String::new() } else { format!(" for {}", self.src_sname(sid, true)) });
        self.fox_reply(now, &msg);
        self.events.push(Ev::Command("hub_refresh_page:notebook".into()));
    }

    /// "Cards from these notes": nb_save_cards(sid, cards_from_text(last text, None, sid), "your notes")
    pub fn src_cards(&mut self, now: f64, sid: &str) {
        let life = self.life_now();
        let Some(t) = life["src_out"][sid]["text"].as_str().map(String::from) else { return };
        let cards = cards_from_text(&t, None, &self.src_sname(sid, false));
        self.nb_save_cards(now, sid, &cards, "your notes");
    }

    /// src_export(sid): Documents > Zenko notes > "<Bio> notes 2026-11-28 1530.md"
    pub fn src_export(&mut self, sid: &str) -> Option<std::path::PathBuf> {
        let life = self.life_now();
        let last = life["src_out"].get(sid).filter(|v| v.is_object())?.clone();
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(std::path::PathBuf::from).unwrap_or_default();
        let folder = home.join("Documents").join("Zenko notes");
        let nl = crate::plan::naive(crate::unix_now());
        let (day, s) = (nl.div_euclid(86400.0) as i64, nl.rem_euclid(86400.0) as i64);
        let kind = match last["kind"].as_str() { Some("brief") => "briefing", Some("ask") => "answer", _ => "notes" };
        let fname = format!("{} {kind} {} {:02}{:02}.md", self.src_sname(sid, true), crate::plan::iso(day), s / 3600, s / 60 % 60);
        let fp = folder.join(fname);
        let r = std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&fp, s_(&last["text"])));
        match r {
            Ok(()) => {
                self.say("Saved to Documents > Zenko notes~", 6.0);
                self.events.push(Ev::Command(format!("startfile:{}", folder.to_string_lossy())));
                Some(fp)
            }
            Err(e) => {
                self.say(&format!("Couldn't save ({e})"), 6.0);
                None
            }
        }
    }
}
