//! The study books' tutor brain, ported from zenko.py: command_term, ib_notes_for, simple_wiki, subject_research,
//! nb_answer (Ollama subject model, or the online brain re-checked by ib_recheck), nb_compose (no smart brain: the IB
//! notes + a web summary), and nb_ask's finish (Sources list, nb_hist, auto_cards, the book page's answer).
use crate::brain::{self, data, ollama_json, online_chat, online_name, online_ready, pick_model};
use crate::lookup::{self, Doc};
use crate::zblink::{sentences, summarise_extract, terms};
use crate::Companion;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::OnceLock;

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).unwrap())
    }};
}

fn s_(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Python "%s" % (a, b, ...) for a template with only %s and %%
fn pyfmt(t: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut it = args.iter();
    let mut cs = t.chars().peekable();
    while let Some(c) = cs.next() {
        if c == '%' {
            match cs.next() {
                Some('s') => out.push_str(it.next().copied().unwrap_or("")),
                Some('%') => out.push('%'),
                Some(o) => {
                    out.push('%');
                    out.push(o);
                }
                None => out.push('%'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// k occurs in low with no a-z right before it (and, when `after`, none right after)
fn word_at(low: &str, k: &str, after: bool) -> bool {
    if k.is_empty() {
        return true;
    }
    let mut from = 0;
    while let Some(i) = low[from..].find(k) {
        let s = from + i;
        let e = s + k.len();
        let pre = low[..s].chars().next_back().is_some_and(|c| c.is_ascii_lowercase());
        let post = after && low[e..].chars().next().is_some_and(|c| c.is_ascii_lowercase());
        if !pre && !post {
            return true;
        }
        from = s + low[s..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    false
}

/// command_term(q): the IB command term a question uses ("" when none), longest first, in its first 80 characters
pub fn command_term(q: &str) -> String {
    let low = take(&q.to_lowercase(), 80);
    for k in data()["COMMAND_TERM_ORDER"].as_array().into_iter().flatten() {
        let k = k.as_str().unwrap_or("");
        if word_at(&low, k, true) {
            return k.to_string();
        }
    }
    String::new()
}

/// COMMAND_TERMS[ct]
pub fn command_text(ct: &str) -> String {
    s_(&data()["COMMAND_TERMS"][ct])
}

/// ib_notes_for(sid, q, n): the best matching entries from Zenko's offline IB notes: [(topic, notes)]
pub fn ib_notes_for(sid: Option<&str>, q: &str, n: usize) -> Vec<(String, String)> {
    let qt: std::collections::HashSet<String> = terms(q).into_iter().collect();
    let low = q.to_lowercase();
    let common: std::collections::HashSet<String> =
        data()["NOTE_COMMON"].as_array().into_iter().flatten().map(s_).collect();
    let wgt = |k: &str| if common.contains(k) { 0.5 } else { 2.0 };
    let mut scored: Vec<(f64, String, String)> = vec![];
    for e in data()["IB_NOTES"].as_array().into_iter().flatten() {
        let (s, topic, kw, notes) = (s_(&e[0]), s_(&e[1]), s_(&e[2]), s_(&e[3]));
        if let Some(sid) = sid
            && !sid.is_empty() && s != sid {
            continue;
        }
        let mut kws: Vec<&str> = vec![];
        for k in kw.split_whitespace() {
            if chars(k) > 2 && !kws.contains(&k) {
                kws.push(k);
            }
        }
        let mut sc = 0.0;
        for k in kws {
            let w = wgt(k);
            if qt.contains(k) || (chars(k) > 4 && word_at(&low, k, false)) {
                sc += w;
            } else if chars(k) >= 7 && low.contains(&take(k, 6)) {
                sc += w * 0.75;
            }
        }
        sc += terms(&topic).iter().filter(|w| qt.contains(*w)).map(|w| wgt(w)).sum::<f64>();
        if low.contains(topic.to_lowercase().split(':').next().unwrap_or("")) {
            sc += 6.0;
        }
        if sc >= 1.5 {
            scored.push((sc, topic, notes));
        }
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let Some(top) = scored.first().map(|x| x.0) else { return vec![] };
    scored.into_iter().take(n).filter(|x| x.0 >= 1.5f64.max(top * 0.7)).map(|x| (x.1, x.2)).collect()
}

/// simple_wiki(topic): a plain-words summary from Simple English Wikipedia
pub fn simple_wiki(topic: &str) -> Option<Doc> {
    let api = lookup::web_url("wiki_api").replace("en.wikipedia.org", "simple.wikipedia.org");
    let sm = lookup::web_url("wiki_sum").replace("en.wikipedia.org", "simple.wikipedia.org");
    let j = crate::web::http_json(&format!("{api}?action=query&list=search&srsearch={}&srlimit=1&format=json", crate::web::q(topic)), 8.0).ok()?;
    let hit = j["query"]["search"].as_array()?.first()?.clone();
    let ht = hit["title"].as_str()?.to_string();
    let s = crate::web::http_json(&format!("{sm}{}", crate::web::q(&ht.replace(' ', "_"))), 8.0).ok()?;
    let ex = s.get("extract").filter(|v| crate::plan::truthy(v))?;
    if s["type"] == "disambiguation" {
        return None;
    }
    let title = match s.get("title") { Some(Value::String(t)) => t.clone(), Some(v) => v.to_string(), None => ht };
    Some(Doc { title: format!("{title} (Simple Wikipedia)"), url: s_(&s["content_urls"]["desktop"]["page"]),
               text: ex.as_str().map(String::from).unwrap_or_else(|| ex.to_string()) })
}

fn host(url: &str) -> String {
    let r = url.split_once("://").map(|x| x.1).unwrap_or("");
    let h = r.split(['/', '?', '#']).next().unwrap_or("");
    let h = h.rsplit_once('@').map(|x| x.1).unwrap_or(h);
    h.replace("www.", "")
}

/// subject_research(sid, q, n_pages): web pages for a question, searched with the subject's name, its study sites first
pub fn subject_research(sid: &str, q: &str, n_pages: usize) -> Vec<Doc> {
    let qq = lookup::clean_query(q);
    let mut docs = vec![];
    let (mut res, eng) = lookup::search_results(&format!("{} {qq}", s_(&data()["SUBJECT_QUERY"][sid])), 8);
    let sites: Vec<String> = data()["SUBJECT_SITES"][sid].as_array().into_iter().flatten().map(|s| s_(s).replace(' ', "")).collect();
    res.sort_by_key(|r| {
        let u = r.url.replace('-', "");
        if sites.iter().any(|s| s.split_whitespace().next().is_some_and(|w| u.contains(w))) { 0 } else { 1 }
    });
    let mut picks = vec![];
    let mut seen = std::collections::HashSet::new();
    for r in &res {
        let h = host(&r.url);
        if seen.contains(&h) || rx!(r"youtube|tiktok|instagram|facebook|pinterest|reddit\.com/r/.*/comments").is_match(&h) {
            continue;
        }
        seen.insert(h);
        picks.push(r.clone());
        if picks.len() >= n_pages {
            break;
        }
    }
    if !picks.is_empty() {
        let got: Vec<(String, String)> = std::thread::scope(|sc| {
            let hs: Vec<_> = picks.iter().map(|r| {
                let u = r.url.clone();
                sc.spawn(move || lookup::page_text(&u, 7000))
            }).collect();
            hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
        });
        for (r, (title, text)) in picks.iter().zip(got) {
            if chars(&text) >= 300 {
                let t = if !r.title.is_empty() { r.title.clone() } else if !title.is_empty() { title } else { r.url.clone() };
                docs.push(Doc { title: t, url: r.url.clone(), text });
            }
        }
    }
    if sid != "french" && sid != "english"
        && let Some(w) = lookup::wiki_extract(&format!("{} {}", lookup::wiki_topic(&qq), s_(&data()["SUBJECT_WIKI_HINT"][sid]))) {
        docs.push(w);
    }
    let sn: Vec<String> = res.iter().take(6).filter(|r| chars(&r.snippet) > 40)
        .map(|r| format!("{}.", r.snippet.trim_end_matches('.'))).collect();
    if !sn.is_empty() {
        docs.push(Doc { title: format!("search results ({eng})"), url: String::new(), text: sn.join(" ") });
    }
    docs
}

/// what nb_answer needs from the app, copied for the thread
#[derive(Clone, Debug, Default)]
pub struct NbJob {
    pub sid: Option<String>,
    pub q: String,
    pub mode: String,
    /// subject_name(sid, life, False) (or "your subjects")
    pub name: String,
    pub model: Option<String>,
    pub web: bool,
    pub hist: Vec<Value>,
    pub prof: String,
    pub subject_models: bool,
    pub online_check: bool,
    pub llm_model: String,
    pub web_enabled: bool,
    pub to_chat: bool,
}

pub type NbRes = Result<(String, Vec<(String, String)>), String>;

/// subject_model(sid, names, wanted)
fn subject_model(j: &NbJob, names: &[String], wanted: &str) -> Option<String> {
    crate::bookpage::subject_model(j.sid.as_deref().unwrap_or(""), names, wanted, j.subject_models)
}

/// ib_recheck(sid, q, draft, mode, model): the PC's own model rewrites an online draft in IB DP terms
pub(crate) fn ib_recheck(j: &NbJob, draft: &str, model: &str) -> (String, Option<String>) {
    if !j.online_check {
        return (draft.into(), None);
    }
    let names = brain::ollama_models().unwrap_or_default();
    if names.is_empty() {
        return (draft.into(), None);
    }
    let text_names: Vec<String> = names.into_iter()
        .filter(|n| !n.contains("cloud") && !rx!(r"vl|vision|llava|moondream|minicpm-v|embed").is_match(n)).collect();
    if text_names.is_empty() {
        return (draft.into(), None);
    }
    let sid = j.sid.clone().unwrap_or_default();
    let lm = if !sid.is_empty() {
        subject_model(j, &text_names, if !model.is_empty() { model } else { &j.llm_model })
    } else {
        pick_model(&text_names, model)
    };
    let name = if !sid.is_empty() { j.name.clone() } else { "IB DP".into() };
    let syl = data()["SYLLABUS_2027"].get(&sid).map(s_).unwrap_or_else(|| "the IB DP guide for that subject".into());
    let mut sysmsg = pyfmt(brain::text("IB_CHECK"), &[&name, &syl]);
    if j.mode == "eli12" {
        sysmsg += " Keep the simple, friendly style for a 12-year-old, but use the correct IB key terms.";
    }
    if sid == "math" {
        sysmsg += " Re-check every line of working and the final answer.";
    }
    let qd = format!("Student's question:\n{}\n\nDraft answer:\n{}", take(&j.q, 3000), take(draft, 6000));
    let out = ollama_json("/api/chat", Some(json!({"model": lm, "stream": false, "messages": [
        {"role": "system", "content": sysmsg}, {"role": "user", "content": qd}],
        "options": {"temperature": 0.2, "num_predict": 1000}})), 300.0)
        .map(|v| crate::brainflow::py_text(&v["message"]["content"]).trim().to_string()).unwrap_or_default();
    if chars(&out) > 20 { (out, lm) } else { (draft.into(), None) }
}

/// nb_compose(sid, q, mode, ct, notes, docs, had_llm): an answer without the smart brain
fn nb_compose(j: &NbJob, ct: &str, notes: &[(String, String)], docs: &[Doc], had_llm: bool) -> String {
    let mode = j.mode.as_str();
    let mut out: Vec<String> = vec![];
    let web = if docs.is_empty() { String::new() } else {
        let d: Vec<(String, String)> = docs.iter().map(|d| (d.title.clone(), d.text.clone())).collect();
        summarise_extract(&j.q, &d, if mode == "exam" { 5 } else { 4 }, 950)
    };
    if mode == "eli12" {
        if let Some(simple) = docs.iter().find(|d| d.title.contains("Simple Wikipedia")) {
            out.push(format!("In simple words~\n{}", lookup::trim_sentences(&simple.text, 4, 520)));
        } else if !web.is_empty() {
            let mut s = sentences(&web);
            s.sort_by_key(|x| chars(x));
            out.push(format!("In simple words~\n{}", s.into_iter().take(3).collect::<Vec<_>>().join(" ")));
        }
        if let Some((_, nt)) = notes.first() {
            out.push(format!("In IB words: {}", fancy_regex::Regex::new(r"(?<=\.)\s").unwrap().split(nt).next()
                .and_then(|r| r.ok()).unwrap_or("")));
        }
    } else if mode == "exam" {
        if !ct.is_empty() {
            out.push(format!("Command term - {}", command_text(ct)));
        }
        let mut pts: Vec<String> = vec![];
        for (_, nt) in notes.iter().take(1) {
            pts.extend(fancy_regex::Regex::new(r"(?<=[.;])\s+").unwrap().split(nt).filter_map(|r| r.ok())
                .map(|s| s.trim().to_string()).filter(|s| chars(s) > 25).take(4));
        }
        pts.extend(sentences(&web).into_iter().take(4));
        if !pts.is_empty() {
            out.push(format!("Mark points:\n{}", pts.iter().take(8).map(|p| format!("• {p}")).collect::<Vec<_>>().join("\n")));
        }
    } else {
        for (t, nt) in notes {
            out.push(format!("From my IB notes ({t}):\n{nt}"));
        }
        if !web.is_empty() {
            out.push(format!("From the web:\n{web}"));
        }
        out.push(format!("Exam tip: {}", if !ct.is_empty() { command_text(ct) } else {
            "use the exact IB terms, and link every point to the question.".into()
        }));
    }
    if !out.iter().any(|o| !o.starts_with("Exam tip") && !o.starts_with("Command term")) {
        return format!("Uu~ I couldn't find a good answer for that. Try fewer words, or the topic name (like 'cell respiration').{}",
                       if j.web_enabled { "" } else { " Internet lookups are off in Settings." });
    }
    if !had_llm {
        out.push("(For full tutor-style answers, turn on the free smart brain: Settings > Smart brain setup. It stays on your PC.)".into());
    }
    format!("{}{}", if mode != "exam" { "Kon! " } else { "" }, out.join("\n\n"))
}

/// nb_answer(sid, q, mode, model, web, hist, prof): runs on a thread; (answer text, [(title, url)])
pub fn nb_answer(j: &NbJob) -> NbRes {
    let q = j.q.as_str();
    let mode = j.mode.as_str();
    let sid = j.sid.clone().unwrap_or_default();
    if sid == "french"
        && let Ok(Some(m)) = fancy_regex::Regex::new(r#"(?i)conjugat\w*\s+(?:the verb\s+)?["“']?([a-zàâçéèêëîïôûùüÿœ' ]{2,30}?)["”']?\s*[?.!]*$"#).unwrap().captures(q)
        && let Some(c) = crate::study::conjugate_fr(&m[1]) {
        return Ok((c, vec![]));
    }
    if (sid == "math" || sid.is_empty())
        && let Ok(v) = crate::calc::calc_eval(q) {
        return Ok((format!("Kon! {} = {}\n(Paper 1 = no calculator, so practise the working by hand too~)",
                           q.trim_matches([' ', '=', '?']), crate::calc::fmt_num(&v)), vec![]));
    }
    let notes = if !sid.is_empty() { ib_notes_for(Some(&sid), q, 2) } else { vec![] };
    let ct = command_term(q);
    let mut docs: Vec<Doc> = vec![];
    if j.web {
        docs = if !sid.is_empty() { subject_research(&sid, q, 2) } else { vec![] };
        if sid.is_empty() {
            docs = match lookup::research(q, None, None, "") {
                Ok((ans, srcs)) => {
                    let d: Vec<Doc> = srcs.iter().take(1).map(|(t, u)| Doc { title: t.clone(), url: u.clone(), text: ans.clone() }).collect();
                    if d.is_empty() { vec![Doc { title: "web".into(), url: String::new(), text: ans }] } else { d }
                }
                Err(_) => vec![],
            };
        }
        if mode == "eli12"
            && let Some(sw) = simple_wiki(&lookup::wiki_topic(&lookup::clean_query(q))) {
            docs.insert(0, sw);
        }
    }
    let names = if j.model.is_some() { brain::brain_names() } else { None };
    let sources: Vec<(String, String)> = docs.iter().filter(|d| !d.url.is_empty()).map(|d| (d.title.clone(), d.url.clone())).take(3).collect();
    let model = j.model.clone().unwrap_or_default();
    if let Some(names) = names.as_ref().filter(|n| !n.is_empty()) {
        let m = subject_model(j, names, &model);
        let mp = data()["NB_MODE_PROMPT"].get(mode).unwrap_or(&data()["NB_MODE_PROMPT"]["explain"]);
        let mut sysmsg = format!("You are Zenko, a kind fox-girl study buddy and an expert IB Diploma Programme {0} teacher and examiner. \
                                  Stay focused on {0}: answer from that subject's point of view at IB DP level, using the current IB syllabus. \
                                  {1} {2} Be accurate; if you are not sure about a fact, say so. Format with clear Markdown (short headings, **bold** key terms, lists, a table if it helps, maths as LaTeX in $...$). \
                                  You may start with one short 'kon!' but keep the rest clear. {3}",
                                 j.name, s_(&data()["SUBJECT_STYLE"][&sid]), s_(mp), j.prof);
        if let Some(c) = data()["SYLLABUS_2027"].get(&sid) {
            sysmsg += &format!(" The student sits their exams in May 2027. Course: {}", s_(c));
        }
        if sid == "math" {
            sysmsg += " Work step by step, show every line of working, and put the final answer on its own last line.";
        }
        if !ct.is_empty() {
            sysmsg += &format!(" The question uses the IB command term '{ct}': {}", command_text(&ct));
        }
        let mut ctx: Vec<String> = vec![];
        let mut room: i64 = 4200;
        for (t, nt) in &notes {
            ctx.push(format!("[IB notes: {t}] {nt}"));
            room -= chars(nt) as i64;
        }
        for (i, d) in docs.iter().take(4).enumerate() {
            let chunk = take(&d.text, 0.max(1400.min(room)) as usize);
            if !chunk.is_empty() {
                room -= chars(&chunk) as i64;
                ctx.push(format!("[{}] {}\n{chunk}", i + 1, d.title));
            }
        }
        let mut msgs = vec![json!({"role": "system", "content": sysmsg})];
        for h in &j.hist {
            msgs.push(json!({"role": "user", "content": h["q"]}));
            msgs.push(json!({"role": "assistant", "content": take(&s_(&h["a"]), 1200)}));
        }
        let refm = if ctx.is_empty() { String::new() } else {
            format!("\n\nReference material (may be incomplete; correct it if wrong):\n{}", ctx.join("\n\n"))
        };
        msgs.push(json!({"role": "user", "content": format!("{q}{refm}")}));
        if online_ready() {
            let (draft, gsrc) = match online_chat(&msgs, false, true, 90.0, 1400, 0.3) {
                Ok(r) => r,
                Err(e) => {
                    brain::online_do(|o| o.last_err = e);
                    (String::new(), vec![])
                }
            };
            if !draft.is_empty() {
                let (fin, who) = ib_recheck(j, &draft, &model);
                let note = format!("(found online by {}{})", online_name(),
                                   who.map(|w| format!(", checked for IB DP terms by {w} on your PC")).unwrap_or_default());
                let mut s = gsrc;
                s.extend(sources);
                s.truncate(5);
                return Ok((format!("{fin}\n\n{note}"), s));
            }
        }
        let txt = ollama_json("/api/chat", Some(json!({"model": m, "stream": false, "messages": msgs,
                                                        "options": {"temperature": 0.3, "num_predict": 900}})), 300.0)
            .map(|v| crate::brainflow::py_text(&v["message"]["content"]).trim().to_string()).unwrap_or_default();
        if !txt.is_empty() {
            return Ok((txt, sources));
        }
    }
    // the brain is switched on but couldn't answer: the notes' answer says why
    let why = if j.model.is_some() { crate::ollama::why() } else { String::new() };
    if !why.is_empty() {
        let a = nb_compose(j, &ct, &notes, &docs, true);
        return Ok((format!("{a}\n\n(This is from my notes, because my smart brain couldn't answer: {why}.)"), sources));
    }
    let had = names.as_ref().is_some_and(|n| !n.is_empty()) || j.model.is_none();
    Ok((nb_compose(j, &ct, &notes, &docs, had), sources))
}

/// cards_from_text(text, None, sid): definitions ('Term: meaning', 'X is Y'), then fill-the-blanks
pub fn cards_from_text(text: &str, subject: &str) -> Vec<(String, String)> {
    cards_fill(vec![], text, subject)
}

/// cards_from_text's second half: when the brain gave under 4 cards, the notes' own definitions, then fill-the-blanks
pub fn cards_fill(mut cards: Vec<(String, String)>, text: &str, subject: &str) -> Vec<(String, String)> {
    let local = cards.len() < 4;
    let mut seen: std::collections::HashSet<String> = cards.iter().map(|c| c.0.clone()).collect();
    let re1 = fancy_regex::Regex::new(r"^([A-Za-zÀ-ÿ][\w\-' ()/]{1,50}?)\s*(?::|=| - | – | — )\s*(.{6,220})$").unwrap();
    let re2 = fancy_regex::Regex::new(r"^((?:The |An? )?[A-Za-zÀ-ÿ][\w\-' ]{2,40}?) (?:is|are|refers to|means) (?:the |an? )?(.{12,200}?)[.]?$").unwrap();
    for line in fancy_regex::Regex::new(r"[\n\r]+|(?<=[.!?])\s+").unwrap().split(text).filter(|_| local).filter_map(|r| r.ok()) {
        let line = line.trim_matches([' ', '•', '-', '*', '\t']);
        let m = re1.captures(line).ok().flatten().or_else(|| re2.captures(line).ok().flatten());
        if let Some(m) = m
            && m[1].split_whitespace().count() <= 6 {
            let g1 = m[1].trim();
            let low = g1.to_lowercase();
            let q = if !low.starts_with("the ") && !low.starts_with("a ") && !low.starts_with("an ") {
                format!("What is {}?", g1.trim_end_matches(':').to_lowercase())
            } else {
                format!("What is {low}?")
            };
            if seen.insert(q.clone()) {
                cards.push((q, m[2].trim().trim_end_matches('.').to_string()));
            }
        }
        if cards.len() >= 14 {
            break;
        }
    }
    if cards.len() < 6 {
        cards.extend(lookup::make_flashcards(subject, &text.replace('\n', " "), 8 - cards.len()));
    }
    cards.truncate(15);
    cards
}

impl Companion {
    /// nb_ask(sid, q, mode, to_chat): she starts thinking; the answer comes back through job_done (nb_finish)
    pub fn nb_ask(&mut self, now: f64, sid: Option<String>, q: &str, mode: &str, to_chat: bool) -> String {
        let q = q.trim();
        if q.is_empty() {
            return "Ask me something first~".into();
        }
        if self.stat_add("homework", 1) >= 5 {
            self.award(now, "homework");
        }
        let sid = sid.filter(|s| !s.is_empty());
        let life = self.life_now();
        let key = sid.clone().unwrap_or_else(|| "general".into());
        let h = life["nb_hist"][&key].as_array().cloned().unwrap_or_default();
        let hist = h[h.len().saturating_sub(2)..].to_vec();
        let model = { let m = self.cfg.s("llm_model", ""); if m.is_empty() { "llama3.2:3b".to_string() } else { m } };
        let job = NbJob {
            name: sid.as_deref().map(|s| crate::notes::subject_name(s, &life, false)).unwrap_or_else(|| "your subjects".into()),
            sid: sid.clone(), q: q.to_string(), mode: mode.to_string(),
            model: self.cfg.b("llm_enabled", true).then_some(model),
            web: self.cfg.b("web_enabled", true), hist, prof: { let m = self.memory_brief(q, 500); if m.is_empty() { self.user_profile_text() } else { format!("{} {m}", self.user_profile_text()) } },
            subject_models: self.cfg.b("subject_models", true), online_check: self.cfg.b("online_check", true),
            llm_model: self.cfg.s("llm_model", ""), web_enabled: self.cfg.b("web_enabled", true), to_chat,
        };
        self.jobs.push(crate::brainflow::Job::Nb(Box::new(job)));
        self.set_mood(now, "focus", 4.0);
        let nm = sid.map(|s| self.subject_full(&s)).unwrap_or_else(|| "your question".into());
        format!("Fumu fumu~ thinking about {nm}{}...", if mode == "eli12" { " (like you're 12)" } else { "" })
    }

    /// nb_ask's fin: the Sources list, nb_hist, the chat reply, auto_cards, then the book page's answer
    pub fn nb_finish(&mut self, now: f64, j: &NbJob, res: NbRes) {
        let ok = matches!(&res, Ok((t, _)) if !t.is_empty());
        let mut txt = match &res {
            Ok((t, _)) if !t.is_empty() => t.clone(),
            Ok(_) => "Uu~ I got stuck on that one (no answer). Try asking a bit differently?".into(),
            Err(e) => format!("Uu~ I got stuck on that one ({e}). Try asking a bit differently?"),
        };
        if let Ok((_, srcs)) = &res {
            let l: Vec<String> = srcs.iter().filter(|(_, u)| !u.is_empty())
                .map(|(t, u)| format!("• {} - {u}", crate::session::clip(t, 60))).collect();
            if !srcs.is_empty() {
                txt += &format!("\n\nSources:\n{}", l.join("\n"));
            }
        }
        if ok {
            let key = j.sid.clone().unwrap_or_else(|| "general".into());
            let ent = json!({"q": take(&j.q, 400), "a": take(&txt, 4000), "mode": j.mode, "t": crate::unix_now()});
            self.life_do(|l| {
                if !l["nb_hist"].is_object() {
                    l["nb_hist"] = json!({});
                }
                let h = &mut l["nb_hist"][&key];
                if !h.is_array() {
                    *h = json!([]);
                }
                let a = h.as_array_mut().unwrap();
                a.push(ent);
                let n = a.len();
                if n > 25 {
                    a.drain(..n - 25);
                }
            });
        }
        if j.to_chat {
            self.fox_reply(now, &txt);
        }
        if self.cfg.b("auto_cards", true) && ["explain", "eli12", "exam"].contains(&j.mode.as_str()) && !txt.is_empty()
            && !txt.starts_with("Uu~") {
            self.auto_cards(now, j.sid.as_deref(), &j.q, &txt);
        }
        self.nb_done.push((j.sid.clone().unwrap_or_default(), txt, j.to_chat));
    }

    /// auto_cards(sid, q, txt): two or three flashcards from a tutor answer, saved quietly to the deck
    pub fn auto_cards(&mut self, now: f64, sid: Option<&str>, q: &str, txt: &str) {
        let body = txt.split("\n\nSources:").next().unwrap_or("");
        let body = crate::mdtext::md_plain(body);
        let life = self.life_now();
        let subj = sid.map(|s| crate::notes::subject_name(s, &life, false)).unwrap_or_else(|| "notes".into());
        let cards = cards_from_text(&body, &subj);
        let mut good: Vec<(String, String)> = cards.into_iter()
            .filter(|(_, a)| (3..=160).contains(&chars(a)) && !a.contains("___")).take(3).collect();
        if good.is_empty() && chars(&body) > 80 {
            let first = fancy_regex::Regex::new(r"(?<=[.!?])\s+").unwrap().split(body.trim()).next().and_then(|r| r.ok()).unwrap_or("").to_string();
            if (20..=220).contains(&chars(&first)) {
                good = vec![(crate::session::clip(&format!("{}?", q.trim().trim_end_matches('?')), 200), first)];
            }
        }
        if good.is_empty() {
            return;
        }
        let today = crate::today_iso();
        let due = crate::plan::iso(crate::plan::parse_iso(&today).unwrap_or(0) + 1);
        let have: std::collections::HashSet<(String, String)> = life["cards"].as_array().into_iter().flatten()
            .map(|c| (s_(&c["q"]), s_(&c["a"]))).collect();
        let mut add = vec![];
        for (cq, ca) in good {
            if have.contains(&(cq.clone(), ca.clone())) {
                continue;
            }
            add.push(json!({"id": format!("{:x}", crate::plan::getrandbits36(&mut self.brain.rng)), "q": take(&cq, 240), "a": take(&ca, 240),
                            "box": 0, "wrong": 0, "right": 0, "added": today, "due": due, "subject": sid.unwrap_or(""),
                            "from": "Study book chat"}));
        }
        let n = add.len();
        if n > 0 {
            self.life_do(|l| {
                if !l["cards"].is_array() {
                    l["cards"] = json!([]);
                }
                l["cards"].as_array_mut().unwrap().extend(add);
            });
            self.say(&format!("I saved {n} flashcard{} from that answer. I'll quiz you tomorrow~", if n == 1 { "" } else { "s" }), 5.0);
        }
        let _ = now;
    }
}
