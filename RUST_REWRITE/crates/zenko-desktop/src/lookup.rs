//! zenko.py's internet lookups (stage 5b): web_route, wants_lookup, clean_query, the free search engines
//! (DuckDuckGo html, Bing html, Wikipedia; the optional `ddgs` pip package is never installed for the exe, so it is
//! skipped exactly as zenko.py skips it when the import fails), _page_get + _TextGrab + page_text, ddg_instant,
//! wiki_extract, research / research_text, weather_text / time_text / wiki_text / news_text, convert_text,
//! define_word, wiki_long, make_flashcards, fact_store / fact_recall.
//! Errors that zenko.py raises as WebError come back as Err(message the user sees).

use crate::web::{self, Req, http_get, http_json, q};
use crate::zblink::{summarise_extract, terms};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::OnceLock;

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).unwrap())
    }};
}

pub const PAGE_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

/// WEB[key], honouring zenko.py's FOX_WEB_BASE testing hook
pub fn web_url(key: &str) -> String {
    if let Ok(b) = std::env::var("FOX_WEB_BASE") {
        let b = b.trim_end_matches('/');
        let mut u = format!("{b}/{key}");
        if matches!(key, "wiki_sum" | "rates" | "dict") {
            u.push('/');
        }
        return u;
    }
    match key {
        "geo" => "https://geocoding-api.open-meteo.com/v1/search",
        "forecast" => "https://api.open-meteo.com/v1/forecast",
        "wiki_api" => "https://en.wikipedia.org/w/api.php",
        "wiki_sum" => "https://en.wikipedia.org/api/rest_v1/page/summary/",
        "rates" => "https://open.er-api.com/v6/latest/",
        "news" => "https://feeds.bbci.co.uk/news/rss.xml",
        "news_q" => "https://news.google.com/rss/search?hl=en&q=",
        "ddg_api" => "https://api.duckduckgo.com/",
        "ddg_html" => "https://html.duckduckgo.com/html/",
        "bing" => "https://www.bing.com/search",
        "dict" => "https://api.dictionaryapi.dev/api/v2/entries/en/",
        _ => "",
    }.to_string()
}

fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

fn ws_join(s: &str) -> String {
    s.split(py_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn plen(s: &str) -> usize {
    s.chars().count()
}

fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn truthy(v: &Value) -> bool {
    crate::plan::truthy(v)
}

/// v or "" as text (Python's `j.get(k) or ""` when the value is a string)
fn st(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// re.split(r"(?<=[.!?])\s+(?=<follow>)", text)
fn split_after_punct(text: &str, follow: &dyn Fn(char) -> bool) -> Vec<String> {
    let cs: Vec<char> = text.chars().collect();
    let mut parts = vec![];
    let (mut start, mut i) = (0usize, 0usize);
    while i < cs.len() {
        if py_space(cs[i]) && i > 0 && matches!(cs[i - 1], '.' | '!' | '?') {
            let mut j = i;
            while j < cs.len() && py_space(cs[j]) {
                j += 1;
            }
            if j < cs.len() && follow(cs[j]) {
                parts.push(cs[start..i].iter().collect::<String>());
                start = j;
            }
            i = j;
            continue;
        }
        i += 1;
    }
    parts.push(cs[start..].iter().collect::<String>());
    parts
}

/// _trim_sentences(txt, n, limit)
pub fn trim_sentences(txt: &str, n: usize, limit: usize) -> String {
    let parts = split_after_punct(txt.trim_matches(py_space), &|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    let out = parts.iter().take(n).cloned().collect::<Vec<_>>().join(" ");
    if plen(&out) <= limit {
        return out;
    }
    let cut = take(&out, limit);
    let head = match cut.rfind(' ') {
        Some(k) => cut[..k].to_string(),
        None => cut,
    };
    head + "\u{2026}"
}

// ---- what to look up -------------------------------------------------------------------------------------------
/// clean_query(text): 'hey can you search up how do volcanoes work?' -> 'how do volcanoes work'
pub fn clean_query(text: &str) -> String {
    let q0 = text.trim_matches(py_space).trim_matches(['?', '!', '.', ' ']);
    let q1 = rx!(r"(?i)^(?:(?:hey|hi|ok|okay|so|um|yo|zenko)[,!]?\s+)+").replace(q0, "").to_string();
    let q2 = rx!(r"(?i)^(?:(?:can|could|would) (?:you|u)\s+|please\s+|pls\s+|plz\s+)*(?:search(?: the web| online| the internet)?(?: for| up| about)?|look\s*(?:up|into)|google|find(?: out)?(?: about)?|tell me(?: about| more about)?|explain(?: to me)?|define|research)\s+")
        .replace(&q1, "").to_string();
    let r = q2.trim_matches([' ', '?', '!', '.']).to_string();
    if r.is_empty() { text.trim_matches(py_space).to_string() } else { r }
}

/// wiki_topic(text)
pub fn wiki_topic(text: &str) -> String {
    let qq = clean_query(text);
    let r = rx!(r"(?i)^(who|what|when|where|why|how|which)\s+(is|are|was|were|does|did|do)?\s*(a |an |the )?").replace(&qq, "")
        .trim_matches(py_space).to_string();
    if r.is_empty() { qq } else { r }
}

/// looks_like_question(text)
pub fn looks_like_question(text: &str) -> bool {
    let t = text.trim_matches(py_space);
    rx!(r"(?is)^(?:(who|what|when|where|why|how|which)\b.*|.*\?\s*$)").is_match(t) && text.split_whitespace().count() >= 2
}

/// wants_lookup(text): would a person answer this by searching?
pub fn wants_lookup(text: &str) -> bool {
    let t = text.trim_matches(py_space).to_lowercase();
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.len() < 2 || plen(&t) > 300 {
        return false;
    }
    if looks_like_question(&t) {
        return true;
    }
    if rx!(r"^(tell me|explain|define|describe|meaning of|facts? about|info(?:rmation)? (?:on|about)|who'?s|what'?s|how (?:to|do|does|did|many|much)|search|look ?up|research)\b").is_match(&t) {
        return true;
    }
    if rx!(r"^(i|im|i'm|i've|ive|my|me|you|u|ur|you're|lol|lmao|haha|ok|okay|k|yes|no|nah|yeah|yep|hmm|bruh|wow|cool|nice|sure|fine|good|bad|great|same|sorry|please|pls|lets|let's|can|could|will|would)\b").is_match(&t) {
        return false;
    }
    const CHATTY: [&str; 30] = ["i", "im", "i'm", "me", "my", "mine", "we", "us", "our", "you", "u", "ur", "your", "you're", "lol",
        "lmao", "haha", "bruh", "omg", "ugh", "pls", "plz", "rn", "tmrw", "idk", "so", "really", "very", "boring", "tired"];
    let bare: Vec<String> = words.iter().map(|w| w.trim_matches(['?', '!', '.', ',', '\'', '"']).to_string()).collect();
    let chat = bare.iter().any(|w| !w.is_empty() && CHATTY.contains(&w.as_str()));
    let short = bare.iter().any(|w| crate::chat_data::SHORTHAND.iter().any(|(k, _)| k == w));
    (3..=8).contains(&words.len()) && !chat && !short && !rx!(r"[\x{1F300}-\x{1FAFF}\x{2600}-\x{27BF}\x{2764}\x{2B50}]").is_match(&t)
}

const CURRENCY: [(&str, &str); 21] = [("dollar", "USD"), ("dollars", "USD"), ("usd", "USD"), ("euro", "EUR"), ("euros", "EUR"),
    ("pound", "GBP"), ("pounds", "GBP"), ("sterling", "GBP"), ("rupee", "INR"), ("rupees", "INR"), ("yen", "JPY"),
    ("ecd", "XCD"), ("ec", "XCD"), ("xcd", "XCD"), ("gyd", "GYD"), ("cad", "CAD"), ("aud", "AUD"), ("nzd", "NZD"),
    ("yuan", "CNY"), ("franc", "CHF"), ("francs", "CHF")];

fn currency(s: &str) -> Option<String> {
    if s.is_empty() {
        return None;
    }
    CURRENCY.iter().find(|(k, _)| *k == s).map(|(_, v)| v.to_string())
}

/// _cur_code(s)
pub fn cur_code(s: &str) -> Option<String> {
    let s = s.trim_matches(py_space).to_lowercase();
    let s = s.trim_end_matches('.');
    if let Some(c) = currency(s) {
        return Some(c);
    }
    let s2 = s.replace(' ', "");
    if s2.len() == 3 && s2.bytes().all(|b| b.is_ascii_lowercase()) {
        return Some(s2.to_uppercase());
    }
    currency(if s.is_empty() { s } else { s.split(' ').next().unwrap() })
}

/// what web_route found
#[derive(Clone, Debug, PartialEq)]
pub enum WebArg {
    Text(String),
    /// (query, question, explicit)
    Search(String, String, bool),
    Convert(f64, String, String),
}

const WEB_KEYS: [(&str, &str); 11] = [("weather", "weather"), ("forecast", "weather"), ("temperature", "weather"), ("news", "news"),
    ("headlines", "news"), ("search", "search"), ("google", "search"), ("lookup", "search"), ("wiki", "search"),
    ("wikipedia", "search"), ("convert", "convert")];
const WEB_FILLER: [&str; 35] = ["what", "whats", "what's", "how", "hows", "how's", "the", "show", "me", "tell", "check", "get",
    "current", "todays", "today's", "is", "it", "like", "please", "can", "you", "give", "my", "latest", "top", "a", "do", "i",
    "need", "want", "see", "up", "look", "now", "right"];
const WEB_LEAD: [&str; 18] = ["in", "for", "at", "of", "near", "about", "on", "is", "the", "like", "report", "me", "today",
    "tomorrow", "now", "to", "a", "an"];

/// web_route(text): (kind, arg) when the text asks for an internet lookup
pub fn web_route(text: &str) -> Option<(String, WebArg)> {
    let t = text.trim_matches(py_space);
    let low = t.to_lowercase();
    // (lower() keeps the length for the text zenko.py slices; fall back to the lowered text if it doesn't)
    let same = plen(&low) == plen(t);
    let slice = |a: usize, b: usize| -> String {
        if same { t.chars().skip(low[..a].chars().count()).take(low[a..b].chars().count()).collect() } else { low[a..b].to_string() }
    };
    if let Some(m) = rx!(r"^(?:what(?:'s|s| is)? )?(?:the )?(?:current |local )?time (?:is it )?in\s+(.+?)\s*\??$").captures(&low) {
        let g = m.get(1).unwrap();
        return Some(("time".into(), WebArg::Text(slice(g.start(), g.end()))));
    }
    if let Some(m) = rx!(r"^look\s*up\s+(.+)").captures(&low) {
        let g = m.get(1).unwrap();
        let s = slice(g.start(), low.len());
        return Some(("search".into(), WebArg::Text(s)));
    }
    if let Some(m) = rx!(r"^(?:convert\s+)?([\d,]*\.?\d+)\s*([a-z$ ]{1,22}?)\s+(?:to|in|into|=)\s+([a-z ]{2,22}?)\s*\??$").captures(&low) {
        if low.starts_with("convert") || (cur_code(&m[2]).is_some() && cur_code(&m[3]).is_some()) {
            if let Ok(a) = m[1].replace(',', "").parse::<f64>() {
                return Some(("convert".into(), WebArg::Convert(a, m[2].to_string(), m[3].to_string())));
            }
        }
    }
    let toks: Vec<&str> = t.split_whitespace().collect();
    for (i, w) in toks.iter().take(5).enumerate() {
        let fw = crate::chat::fix_word(w.trim_matches(['?', ',', '.', '!', '\'', '"']), false).to_lowercase();
        let Some((_, key)) = WEB_KEYS.iter().find(|(k, _)| *k == fw) else { continue };
        if toks[..i].iter().all(|x| WEB_FILLER.contains(&x.to_lowercase().trim_matches(['?', ',', '.', '!']))) {
            let mut rest = &toks[i + 1..];
            while !rest.is_empty() && WEB_LEAD.contains(&rest[0].to_lowercase().trim_matches(['?', ',', '.'])) {
                rest = &rest[1..];
            }
            let arg = rest.join(" ");
            let arg = arg.trim_matches([' ', '?', '.', '!']);
            let arg = rx!(r"(?i)\s+(today|tomorrow|now|right now|please)$").replace(arg, "").to_string();
            return Some((key.to_string(), WebArg::Text(arg)));
        }
    }
    None
}

// ---- reading pages ---------------------------------------------------------------------------------------------
fn decode(raw: &[u8], ctype: &str) -> String {
    let cs = rx!(r"charset=([\w-]+)").captures(ctype).map(|m| m[1].to_lowercase());
    match cs.as_deref() {
        Some("iso-8859-1" | "latin-1" | "latin1" | "l1" | "iso8859-1" | "windows-1252" | "cp1252" | "ascii" | "us-ascii") => {
            if cs.as_deref().is_some_and(|c| c.contains("1252")) {
                const CP: [u32; 32] = [0x20ac, 0xfffd, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030, 0x0160, 0x2039,
                    0x0152, 0xfffd, 0x017d, 0xfffd, 0xfffd, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x02dc, 0x2122,
                    0x0161, 0x203a, 0x0153, 0xfffd, 0x017e, 0x0178];
                raw.iter().map(|&b| if (0x80..0xa0).contains(&b) { char::from_u32(CP[(b - 0x80) as usize]).unwrap() } else { b as char }).collect()
            } else if cs.as_deref().is_some_and(|c| c.contains("ascii")) {
                raw.iter().map(|&b| if b < 0x80 { b as char } else { '\u{fffd}' }).collect()
            } else {
                raw.iter().map(|&b| b as char).collect()
            }
        }
        _ => String::from_utf8_lossy(raw).into_owned(),
    }
}

/// _page_get(url, timeout, limit, data): the page's text ("" when it isn't text)
pub fn page_get(url: &str, timeout: f64, limit: usize, data: Option<&str>) -> Result<String, String> {
    let mut headers = "Accept-Language: en;q=0.9\r\nAccept: text/html,application/xhtml+xml,*/*;q=0.8".to_string();
    if data.is_some() {
        headers.push_str("\r\nContent-Type: application/x-www-form-urlencoded");
    }
    let r = Req { url: url.into(), method: if data.is_some() { "POST".into() } else { String::new() }, ua: PAGE_UA.into(),
                  headers, body: data.map(|d| d.as_bytes().to_vec()).unwrap_or_default(), timeout_ms: (timeout * 1000.0) as i32,
                  ..Default::default() };
    let mut raw = vec![];
    let st = web::fetch(&r, &mut |b, _| {
        raw.extend_from_slice(b);
        raw.len() < limit
    })?;
    if st >= 400 {
        return Err(format!("HTTP Error {st}"));
    }
    raw.truncate(limit);
    let ct = web::content_type();
    if !ct.is_empty() && !ct.contains("html") && !ct.contains("text") {
        return Ok(String::new());
    }
    Ok(decode(&raw, &ct))
}

/// _TextGrab: the readable paragraphs of a page (menus, scripts, footers, adverts dropped) and its <title>
pub fn text_grab(html: &str) -> (String, Vec<String>) {
    const SKIP: [&str; 15] = ["script", "style", "noscript", "nav", "footer", "header", "aside", "form", "svg", "button", "select",
                              "template", "iframe", "figure", "table"];
    const BLOCK: [&str; 21] = ["p", "li", "h1", "h2", "h3", "h4", "dd", "dt", "blockquote", "div", "br", "section", "article", "td",
                               "tr", "ul", "ol", "main", "", "", ""];
    struct G {
        skip: usize,
        buf: String,
        out: Vec<String>,
        title: String,
        in_title: bool,
    }
    impl G {
        fn flush(&mut self) {
            let t = ws_join(&std::mem::take(&mut self.buf));
            let head: String = t.chars().take(160).collect();
            if plen(&t) >= 70 && t.matches(' ').count() >= 9 && !junk().is_match(&head) {
                self.out.push(t);
            }
        }
        fn start(&mut self, tag: &str) {
            if SKIP.contains(&tag) {
                self.skip += 1;
            } else if !tag.is_empty() && BLOCK.contains(&tag) {
                self.flush();
            }
            if tag == "title" {
                self.in_title = true;
            }
        }
        fn end(&mut self, tag: &str) {
            if SKIP.contains(&tag) {
                self.skip = self.skip.saturating_sub(1);
            } else if !tag.is_empty() && BLOCK.contains(&tag) {
                self.flush();
            }
            if tag == "title" {
                self.in_title = false;
            }
        }
        fn data(&mut self, d: &str) {
            if d.is_empty() {
                return;
            }
            let d = crate::bible::html_unescape(d);
            if self.in_title {
                self.title += &d;
            } else if self.skip == 0 {
                self.buf += &d;
            }
        }
    }
    let mut g = G { skip: 0, buf: String::new(), out: vec![], title: String::new(), in_title: false };
    let b = html.as_bytes();
    let (mut i, mut text_from) = (0usize, 0usize);
    let name_of = |s: &str| -> String {
        s.chars().take_while(|c| !c.is_whitespace() && *c != '/' && *c != '>').collect::<String>().to_lowercase()
    };
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &html[i..];
        let is_tag = rest.len() > 1 && (b[i + 1].is_ascii_alphabetic() || b[i + 1] == b'/' || b[i + 1] == b'!' || b[i + 1] == b'?');
        if !is_tag {
            i += 1;
            continue;
        }
        g.data(&html[text_from..i]);
        if rest.starts_with("<!--") {
            i += rest.find("-->").map(|k| k + 3).unwrap_or(rest.len());
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            i += rest.find('>').map(|k| k + 1).unwrap_or(rest.len());
        } else if let Some(r2) = rest.strip_prefix("</") {
            let nm = name_of(r2);
            g.end(&nm);
            i += rest.find('>').map(|k| k + 1).unwrap_or(rest.len());
        } else {
            // a start tag: skip its attributes (quotes may hold '>')
            let mut j = 1;
            let rb = rest.as_bytes();
            let mut quote: Option<u8> = None;
            while j < rb.len() {
                match quote {
                    Some(qc) if rb[j] == qc => quote = None,
                    Some(_) => {}
                    None if rb[j] == b'"' || rb[j] == b'\'' => quote = Some(rb[j]),
                    None if rb[j] == b'>' => break,
                    None => {}
                }
                j += 1;
            }
            let inner = &rest[1..j.min(rest.len())];
            let nm = name_of(inner);
            let selfclose = inner.trim_end().ends_with('/');
            g.start(&nm);
            if selfclose {
                g.end(&nm);
            }
            i += (j + 1).min(rest.len());
            if !selfclose && (nm == "script" || nm == "style") {
                // CDATA content until the matching end tag
                let low = html[i..].to_ascii_lowercase();
                let close = format!("</{nm}");
                let k = low.find(&close).unwrap_or(low.len());
                g.data(&html[i..i + k]);
                i += k;
            }
        }
        text_from = i;
    }
    if text_from < html.len() {
        g.data(&html[text_from..]);
    }
    (g.title, g.out)
}

fn junk() -> &'static Regex {
    rx!(r"(?i)cookie|subscribe|sign up|sign in|log in|javascript|newsletter|all rights reserved|©|click here|advertis|privacy policy|terms of (use|service)|your browser|enable js|accept all")
}

/// page_text(url, limit): (title, readable text), or ("", "") when it can't be read
pub fn page_text(url: &str, limit: usize) -> (String, String) {
    if rx!(r"(?i)\.(pdf|jpe?g|png|gif|mp4|mp3|zip|exe)(\?|$)").is_match(url)
        || rx!(r"(youtube\.com|youtu\.be|tiktok\.com|instagram\.com|facebook\.com|x\.com|twitter\.com)/").is_match(url) {
        return (String::new(), String::new());
    }
    let Ok(html) = page_get(url, 8.0, 900000, None) else { return (String::new(), String::new()) };
    let (title, out) = text_grab(&html);
    (take(&ws_join(&title), 120), take(&out.join(" "), limit))
}

fn unwrap_ddg(href: &str) -> String {
    let mut h = href.replace("&amp;", "&");
    if h.starts_with("//") {
        h = format!("https:{h}");
    }
    let (netloc, rest) = match h.split_once("://") {
        Some((_, r)) => r.split_once('/').map(|(n, p)| (n.to_string(), format!("/{p}"))).unwrap_or((r.to_string(), String::new())),
        None => (String::new(), h.clone()),
    };
    let (path, query) = rest.split_once('?').map(|(a, b)| (a.to_string(), b.split('#').next().unwrap_or("").to_string()))
        .unwrap_or((rest.split('#').next().unwrap_or("").to_string(), String::new()));
    if netloc.contains("duckduckgo.com") && path.starts_with("/l/") {
        for kv in query.split(['&', ';']) {
            if let Some((k, v)) = kv.split_once('=')
                && web::unquote_plus(k) == "uddg" && !v.is_empty() {
                return web::unquote_plus(v);
            }
        }
    }
    h
}

/// _strip_tags(s)
pub fn strip_tags(s: &str) -> String {
    ws_join(&crate::bible::html_unescape(&rx!(r"<[^>]+>").replace_all(s, " ")))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

fn search_ddg_html(qs: &str, n: usize) -> Result<Vec<Hit>, String> {
    let body = format!("q={}&kl=wt-wt", web::quote(qs, " ").replace(' ', "+"));
    let html = page_get(&web_url("ddg_html"), 8.0, 900000, Some(&body))?;
    let mut out = vec![];
    let starts: Vec<usize> = rx!(r#"<div[^>]+class="[^"]*\bresult\b"#).find_iter(&html).map(|m| m.end()).collect();
    let ends: Vec<usize> = rx!(r#"<div[^>]+class="[^"]*\bresult\b"#).find_iter(&html).map(|m| m.start()).skip(1).chain(Some(html.len())).collect();
    for (s, e) in starts.iter().zip(ends) {
        let block = &html[*s..e];
        if take(block, 200).contains("result--ad") {
            continue;
        }
        let a = rx!(r#"(?s)class="result__a"[^>]*href="([^"]+)"[^>]*>(.*?)</a>"#).captures(block)
            .or_else(|| rx!(r#"(?s)href="([^"]+)"[^>]*class="result__a"[^>]*>(.*?)</a>"#).captures(block));
        let Some(a) = a else { continue };
        let url = unwrap_ddg(&a[1]);
        if url.contains("duckduckgo.com/y.js") {
            continue;
        }
        let sn = rx!(r#"(?s)class="result__snippet"[^>]*>(.*?)</(?:a|div|td)>"#).captures(block).map(|m| m[1].to_string()).unwrap_or_default();
        out.push(Hit { title: strip_tags(&a[2]), url, snippet: strip_tags(&sn) });
        if out.len() >= n {
            break;
        }
    }
    Ok(out)
}

fn search_bing_html(qs: &str, n: usize) -> Result<Vec<Hit>, String> {
    let html = page_get(&format!("{}?q={}&setlang=en", web_url("bing"), q(qs)), 8.0, 900000, None)?;
    let mut out = vec![];
    for block in html.split("<li class=\"b_algo").skip(1) {
        let Some(a) = rx!(r#"(?s)<h2[^>]*>\s*<a[^>]+href="(https?://[^"]+)"[^>]*>(.*?)</a>"#).captures(block) else { continue };
        let sn = rx!(r"(?s)<p[^>]*>(.*?)</p>").captures(block).map(|m| m[1].to_string()).unwrap_or_default();
        out.push(Hit { title: strip_tags(&a[2]), url: a[1].replace("&amp;", "&"), snippet: strip_tags(&sn) });
        if out.len() >= n {
            break;
        }
    }
    Ok(out)
}

fn search_wiki(qs: &str, n: usize) -> Result<Vec<Hit>, String> {
    let j = http_json(&format!("{}?action=query&list=search&srsearch={}&srlimit={n}&format=json", web_url("wiki_api"), q(qs)), 8.0)?;
    Ok(j["query"]["search"].as_array().cloned().unwrap_or_default().iter().map(|h| {
        let t = st(&h["title"]);
        Hit { url: format!("https://en.wikipedia.org/wiki/{}", q(&t.replace(' ', "_"))), title: t, snippet: strip_tags(&st(&h["snippet"])) }
    }).collect())
}

/// search_results(q, n): the hits and which engine answered
pub fn search_results(qs: &str, n: usize) -> (Vec<Hit>, String) {
    type Eng = fn(&str, usize) -> Result<Vec<Hit>, String>;
    let engines: [(&str, Eng); 3] = [("DuckDuckGo", search_ddg_html), ("Bing", search_bing_html), ("Wikipedia", search_wiki)];
    for (name, f) in engines {
        let res: Vec<Hit> = f(qs, n).unwrap_or_default().into_iter().filter(|r| r.url.starts_with("http")).collect();
        if !res.is_empty() {
            return (res, name.to_string());
        }
    }
    (vec![], String::new())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub title: String,
    pub url: String,
    pub text: String,
}

/// ddg_instant(q): DuckDuckGo's instant answer, or None
pub fn ddg_instant(qs: &str) -> Option<Doc> {
    let j = http_json(&format!("{}?q={}&format=json&no_html=1&skip_disambig=1&t=zenko", web_url("ddg_api"), q(qs)), 6.0).ok()?;
    for (key, src) in [("Answer", "AbstractURL"), ("AbstractText", "AbstractURL"), ("Definition", "DefinitionURL")] {
        if let Some(txt) = j.get(key).and_then(|v| v.as_str())
            && plen(txt) > 3 {
            let title = [&j["Heading"], &j["AbstractSource"]].iter().find(|v| truthy(v)).map(|v| v.as_str().unwrap_or("").to_string())
                .unwrap_or_else(|| "DuckDuckGo".into());
            let url = if truthy(&j[src]) { st(&j[src]) } else { String::new() };
            return Some(Doc { title, url, text: txt.to_string() });
        }
    }
    None
}

/// wiki_extract(topic)
pub fn wiki_extract(topic: &str) -> Option<Doc> {
    let hits = search_wiki(topic, 1).ok()?;
    let h = hits.first()?;
    let s = http_json(&(web_url("wiki_sum") + &q(&h.title.replace(' ', "_"))), 8.0).ok()?;
    if s["type"] == "disambiguation" || !truthy(&s["extract"]) {
        return None;
    }
    let url = s["content_urls"]["desktop"]["page"].as_str().filter(|u| !u.is_empty()).map(String::from).unwrap_or_else(|| h.url.clone());
    let title = match s.get("title") {
        None => h.title.clone(),
        Some(Value::String(t)) => t.clone(),
        Some(_) => return None,
    };
    Some(Doc { title: format!("{title} (Wikipedia)"), url, text: st(&s["extract"]) })
}

fn host_of(url: &str) -> String {
    let r = url.split_once("://").map(|x| x.1).unwrap_or("");
    r.split(['/', '?', '#']).next().unwrap_or("").replace("www.", "")
}

/// research(query, question, model, style): (answer, sources)
pub fn research(query: &str, question: Option<&str>, model: Option<&str>, style: &str) -> Result<(String, Vec<(String, String)>), String> {
    let question = question.filter(|x| !x.is_empty()).unwrap_or(query).trim_matches(py_space).to_string();
    let qq = clean_query(query);
    let mut docs: Vec<Doc> = vec![];
    if let Some(i) = ddg_instant(&qq) {
        docs.push(i);
    }
    let (results, engine) = search_results(&qq, 6);
    let mut picks: Vec<&Hit> = vec![];
    let mut seen = std::collections::HashSet::new();
    for r in &results {
        if !seen.insert(host_of(&r.url)) {
            continue;
        }
        picks.push(r);
        if picks.len() >= 4 {
            break;
        }
    }
    let got: Vec<(String, String)> = std::thread::scope(|sc| {
        let hs: Vec<_> = picks.iter().map(|r| {
            let u = r.url.clone();
            sc.spawn(move || page_text(&u, 7000))
        }).collect();
        hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut pages = vec![];
    for (r, (title, text)) in picks.iter().zip(got) {
        if plen(&text) >= 300 {
            let t = if !r.title.is_empty() { r.title.clone() } else if !title.is_empty() { title } else { r.url.clone() };
            pages.push(Doc { title: t, url: r.url.clone(), text });
        }
    }
    docs.extend(pages.into_iter().take(3));
    if !docs.iter().any(|d| d.url.contains("wikipedia.org"))
        && let Some(w) = wiki_extract(&wiki_topic(&qq)) {
        let a: std::collections::HashSet<String> = terms(&take(&w.text, 400)).into_iter().collect();
        let b: std::collections::HashSet<String> = terms(&qq).into_iter().collect();
        if a.intersection(&b).next().is_some() {
            docs.push(w);
        }
    }
    let snippets: Vec<String> = results.iter().take(6).filter(|r| plen(&r.snippet) > 40)
        .map(|r| format!("{}.", r.snippet.trim_end_matches('.'))).collect();
    if !snippets.is_empty() {
        docs.push(Doc { title: format!("search results ({engine})"), url: String::new(), text: snippets.join(" ") });
    }
    if docs.is_empty() {
        return Err("I searched the web but couldn't find anything useful on that. Try different words?".into());
    }
    let mut answer = String::new();
    if let Some(m) = model {
        answer = crate::brain::summarise_llm(&question, &docs, m, style).unwrap_or_default();
    }
    if answer.is_empty() {
        let dd: Vec<(String, String)> = docs.iter().map(|d| (d.title.clone(), d.text.clone())).collect();
        answer = summarise_extract(&question, &dd, 3, 600);
        if answer.is_empty() {
            answer = trim_sentences(&docs[0].text, 3, 520);
        }
    }
    let sources = docs.iter().filter(|d| !d.url.is_empty()).take(3).map(|d| (d.title.clone(), d.url.clone())).collect();
    Ok((answer, sources))
}

/// research_text(answer, sources, intro)
pub fn research_text(answer: &str, sources: &[(String, String)], intro: &str) -> String {
    let mut out = format!("{intro}\n{answer}");
    if !sources.is_empty() {
        out += "\n\nSources:\n";
        out += &sources.iter().map(|(t, u)| format!("\u{2022} {} - {u}", crate::session::clip(t, 60))).collect::<Vec<_>>().join("\n");
    }
    out
}

/// "{:,.2f}"
fn comma2(v: f64) -> String {
    let s = format!("{:.2}", v.abs());
    let (i, f) = s.split_once('.').unwrap();
    let mut o = String::new();
    for (k, c) in i.chars().enumerate() {
        if k > 0 && (i.len() - k) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    format!("{}{o}.{f}", if v < 0.0 { "-" } else { "" })
}

/// convert_text(amount, a, b)
pub fn convert_text(amount: f64, a: &str, b: &str) -> Result<String, String> {
    let (Some(ca), Some(cb)) = (cur_code(a), cur_code(b)) else {
        return Err("I didn't recognise a currency. Use codes, e.g. 'convert 100 usd to xcd'.".into());
    };
    let j = http_json(&(web_url("rates") + &ca), 12.0)?;
    let bad = !(j.get("result").is_none() || j["result"].is_null() || j["result"] == "success")
        || !j["rates"].is_object() || j["rates"].get(&cb).is_none();
    if bad {
        return Err(format!("I couldn't get a rate for {ca} to {cb}."));
    }
    let r = match &j["rates"][&cb] {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse().map_err(|_| "Something went wrong with that lookup (could not convert string to float).".to_string())?,
        _ => return Err("Something went wrong with that lookup (float() argument must be a string or a real number).".into()),
    };
    let when = match j.get("time_last_update_utc") {
        None => String::new(),
        Some(Value::String(s)) => take(s, 16),
        Some(v) => take(&crate::squarelink::py_dumps(v).replace("null", "None").replace("true", "True").replace("false", "False"), 16),
    };
    Ok(format!("{} {ca} = {} {cb}\n(1 {ca} = {} {cb}; daily rate{}. Rates by exchangerate-api.com)",
               crate::cgmath::py_g(amount, 6), comma2(amount * r), crate::cgmath::py_g(r, 4),
               if when.is_empty() { String::new() } else { format!(", updated {when}") }))
}

// ---- places, weather, time, Wikipedia, news ------------------------------------------------------------------------
/// geocode(place)
pub fn geocode(place: &str) -> Result<Value, String> {
    let parts: Vec<&str> = place.split(',').map(|p| p.trim_matches(py_space)).filter(|p| !p.is_empty()).collect();
    let name = parts.first().copied().unwrap_or(place.trim_matches(py_space));
    let j = http_json(&format!("{}?name={}&count=10&language=en&format=json", web_url("geo"), q(name)), 12.0)?;
    let res = j["results"].as_array().cloned().unwrap_or_default();
    if res.is_empty() {
        return Err(format!("I couldn't find a place called \u{201c}{place}\u{201d}. Try 'weather in Paris, France'."));
    }
    if parts.len() > 1 {
        let want = parts[1..].join(" ").to_lowercase();
        let pys = |v: &Value| match v { Value::String(s) => s.clone(), Value::Null => "None".into(), o => o.to_string() };
        for r in &res {
            let blob = ["country", "country_code", "admin1", "admin2"].iter().map(|k| r.get(*k).map(pys).unwrap_or_default())
                .collect::<Vec<_>>().join(" ").to_lowercase();
            if blob.contains(&want) || (plen(&want) == 2 && r["country_code"].as_str().unwrap_or("").to_lowercase() == want) {
                return Ok(r.clone());
            }
        }
    }
    Ok(res[0].clone())
}

/// place_label(g)
pub fn place_label(g: &Value) -> String {
    let mut bits = vec![st(&g["name"])];
    if truthy(&g["admin1"]) && g["admin1"] != g["name"] && ["US", "CA", "AU", "IN"].contains(&g["country_code"].as_str().unwrap_or("")) {
        bits.push(st(&g["admin1"]));
    }
    if truthy(&g["country"]) {
        bits.push(st(&g["country"]));
    }
    bits.into_iter().filter(|b| !b.is_empty()).collect::<Vec<_>>().join(", ")
}

fn wmo(code: &Value) -> &'static str {
    const W: [(i64, &str); 28] = [(0, "clear sky"), (1, "mostly clear"), (2, "partly cloudy"), (3, "overcast"), (45, "fog"),
        (48, "freezing fog"), (51, "light drizzle"), (53, "drizzle"), (55, "heavy drizzle"), (56, "freezing drizzle"),
        (57, "freezing drizzle"), (61, "light rain"), (63, "rain"), (65, "heavy rain"), (66, "freezing rain"), (67, "freezing rain"),
        (71, "light snow"), (73, "snow"), (75, "heavy snow"), (77, "snow grains"), (80, "light showers"), (81, "showers"),
        (82, "violent showers"), (85, "snow showers"), (86, "heavy snow showers"), (95, "thunderstorm"),
        (96, "thunderstorm with hail"), (99, "thunderstorm with heavy hail")];
    let c = match code {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(*b as i64 as f64),
        _ => None,
    };
    c.and_then(|c| W.iter().find(|(k, _)| *k as f64 == c)).map(|(_, v)| *v).unwrap_or("")
}

/// Python round(v) for a float: half to even
fn pyround(v: f64) -> i64 {
    let r = v.round();
    if (v - v.trunc()).abs() == 0.5 { (2.0 * (v / 2.0).round()) as i64 } else { r as i64 }
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

/// weather_text(place, unit)
pub fn weather_text(place: &str, unit: &str) -> Result<String, String> {
    let g = geocode(place)?;
    let f = unit.to_uppercase() == "F";
    let url = format!("{}?latitude={}&longitude={}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,\
                       wind_speed_10m,precipitation&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max\
                       &forecast_days=3&timezone=auto&temperature_unit={}&wind_speed_unit=kmh",
                      web_url("forecast"), g["latitude"], g["longitude"],
                      if f { "fahrenheit" } else { "celsius" });
    let j = http_json(&url, 12.0)?;
    let cur = &j["current"];
    if !cur.is_object() || cur["temperature_2m"].is_null() {
        return Err("The weather service had no data for that place.".into());
    }
    let tu = if truthy(&j["current_units"]["temperature_2m"]) { st(&j["current_units"]["temperature_2m"]) }
             else if f { "\u{b0}F".into() } else { "\u{b0}C".into() };
    let t = |v: &Value| match num(v) { None => "?".to_string(), Some(x) => format!("{}{tu}", pyround(x)) };
    let desc = wmo(&cur["weather_code"]);
    let mut lines = vec![format!("{}: {} now{}.", place_label(&g), t(&cur["temperature_2m"]),
                                 if desc.is_empty() { String::new() } else { format!(", {desc}") })];
    let mut extra = vec![];
    if !cur["apparent_temperature"].is_null() {
        extra.push(format!("feels like {}", t(&cur["apparent_temperature"])));
    }
    if let Some(h) = num(&cur["relative_humidity_2m"]) {
        extra.push(format!("humidity {}%", pyround(h)));
    }
    if let Some(w) = num(&cur["wind_speed_10m"]) {
        extra.push(format!("wind {} km/h", pyround(w)));
    }
    if !extra.is_empty() {
        let e0 = extra.join(", ");
        let mut c = e0.chars();
        let first = c.next().map(|x| x.to_uppercase().collect::<String>()).unwrap_or_default();
        lines.push(format!("{first}{}.", c.as_str()));
    }
    let d = &j["daily"];
    for (i, label) in [(0usize, "Today"), (1, "Tomorrow")] {
        let (hi, lo, wc) = (&d["temperature_2m_max"][i], &d["temperature_2m_min"][i], &d["weather_code"][i]);
        if d["temperature_2m_max"].get(i).is_none() || d["temperature_2m_min"].get(i).is_none() || d["weather_code"].get(i).is_none() {
            continue;
        }
        let wcs = wmo(wc);
        let rain = &d["precipitation_probability_max"][i];
        let mut s = format!("{label}: {} to {}", t(lo), t(hi));
        if !wcs.is_empty() {
            s += &format!(", {wcs}");
        }
        if let Some(r) = num(rain) {
            s += &format!(", {}% chance of rain", pyround(r));
        }
        lines.push(s + ".");
    }
    if truthy(&cur["time"]) {
        lines.push(format!("(Local time there: {})", st(&cur["time"]).replace('T', " ")));
    }
    Ok(lines.join("\n"))
}

/// time_text(place)
pub fn time_text(place: &str) -> Result<String, String> {
    let g = geocode(place)?;
    let j = http_json(&format!("{}?latitude={}&longitude={}&current=temperature_2m&timezone=auto", web_url("forecast"),
                               g["latitude"], g["longitude"]), 12.0)?;
    let ts = st(&j["current"]["time"]);
    if ts.is_empty() {
        return Err("I couldn't get the time there.".into());
    }
    let p = take(&ts, 16);
    let ok = rx!(r"^(\d{4})-(\d{1,2})-(\d{1,2})T(\d{1,2}):(\d{1,2})$").captures(&p);
    if let Some(m) = ok {
        let (y, mo, d, h, mi): (i64, i64, i64, i64, i64) = (m[1].parse().unwrap(), m[2].parse().unwrap(), m[3].parse().unwrap(),
                                                            m[4].parse().unwrap(), m[5].parse().unwrap());
        if (1..=12).contains(&mo) && (1..=31).contains(&d) && h < 24 && mi < 60 {
            let day = crate::rewards::days_from_civil(y, mo, d);
            if crate::plan::iso(day) == format!("{y:04}-{mo:02}-{d:02}") {
                const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
                const MON: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September",
                                         "October", "November", "December"];
                let h12 = if h % 12 == 0 { 12 } else { h % 12 };
                let hm = format!("{h12:02}:{mi:02} {}", if h < 12 { "AM" } else { "PM" });
                let tz = match j.get("timezone") { None => String::new(), Some(Value::String(s)) => s.clone(), Some(v) => v.to_string() };
                return Ok(format!("It's {} on {} {d:02} {} in {} ({tz}).", hm.trim_start_matches('0'), DAYS[crate::lifechat::weekday(day)],
                                  MON[mo as usize - 1], place_label(&g)));
            }
        }
    }
    Ok(format!("Local time in {}: {ts}", place_label(&g)))
}

/// wiki_text(query)
pub fn wiki_text(query: &str) -> Result<String, String> {
    let j = http_json(&format!("{}?action=query&list=search&srsearch={}&srlimit=1&format=json", web_url("wiki_api"), q(query)), 12.0)?;
    let hits = j["query"]["search"].as_array().cloned().unwrap_or_default();
    let Some(h) = hits.first() else { return Err("I found nothing on that. Try different words.".into()) };
    let title = h.get("title").map(st).unwrap_or_else(|| query.to_string());
    let s = http_json(&(web_url("wiki_sum") + &q(&title.replace(' ', "_"))), 12.0)?;
    let ext = st(&s["extract"]);
    let url = s["content_urls"]["desktop"]["page"].as_str().filter(|u| !u.is_empty()).map(String::from)
        .unwrap_or_else(|| format!("https://en.wikipedia.org/wiki/{}", q(&title.replace(' ', "_"))));
    if s["type"] == "disambiguation" || ext.is_empty() {
        return Ok(format!("\u{201c}{title}\u{201d} could mean several things. See: {url}"));
    }
    Ok(format!("{}: {}\n(Wikipedia: {url})", s.get("title").map(st).unwrap_or(title), trim_sentences(&ext, 3, 480)))
}

/// the <title>s of an RSS feed's <item>s, or None when it isn't XML
fn rss_titles(raw: &str) -> Option<Vec<String>> {
    let t = raw.trim_start_matches('\u{feff}').trim_start();
    if !t.starts_with('<') {
        return None;
    }
    let mut out = vec![];
    for item in rx!(r"(?s)<item\b[^>]*>(.*?)</item>").captures_iter(t) {
        let it = &item[1];
        let title = rx!(r"(?s)<title\b[^>]*>(.*?)</title>").captures(it).map(|m| m[1].to_string()).unwrap_or_default();
        let title = rx!(r"(?s)<!\[CDATA\[(.*?)\]\]>").replace_all(&title, "$1").to_string();
        let title = if title.contains("<![CDATA[") { title } else { crate::bible::html_unescape(&title) };
        out.push(title.trim_matches(py_space).to_string());
    }
    Some(out)
}

/// news_text(topic)
pub fn news_text(topic: &str) -> Result<String, String> {
    let url = if topic.is_empty() { web_url("news") } else { web_url("news_q") + &q(topic) };
    let raw = http_get(&url, 12.0)?;
    let Some(titles) = rss_titles(&String::from_utf8_lossy(&raw)) else { return Err("I couldn't read the news feed. Try later.".into()) };
    let titles: Vec<String> = titles.into_iter().filter(|t| !t.is_empty()).take(5).collect();
    if titles.is_empty() {
        return Ok("No headlines found.".into());
    }
    Ok(format!("Headlines{}:\n", if topic.is_empty() { String::new() } else { format!(" on \u{201c}{topic}\u{201d}") })
       + &titles.iter().map(|t| format!("\u{2022} {t}")).collect::<Vec<_>>().join("\n"))
}

/// define_word(word)
pub fn define_word(word: &str) -> Result<String, String> {
    let w = word.trim_matches(py_space).to_lowercase();
    if let Ok(Value::Array(a)) = http_json(&(web_url("dict") + &q(&w)), 8.0)
        && let Some(e) = a.first() {
        let phon = if truthy(&e["phonetic"]) { st(&e["phonetic"]) } else {
            e["phonetics"].as_array().and_then(|p| p.iter().find(|x| truthy(&x["text"])).map(|x| st(&x["text"]))).unwrap_or_default()
        };
        let mut lines = vec![format!("{}{}", e.get("word").map(st).unwrap_or(w.clone()), if phon.is_empty() { String::new() } else { format!("  {phon}") })];
        let mut n = 0;
        'outer: for mng in e["meanings"].as_array().cloned().unwrap_or_default() {
            let pos = st(&mng["partOfSpeech"]);
            for d in mng["definitions"].as_array().cloned().unwrap_or_default().iter().take(2) {
                n += 1;
                let ex = if truthy(&d["example"]) { format!("\n     e.g. \u{201c}{}\u{201d}", st(&d["example"])) } else { String::new() };
                lines.push(format!("{n}. ({pos}) {}{ex}", st(&d["definition"])));
                if n >= 4 {
                    break 'outer;
                }
            }
        }
        let syn: Vec<String> = e["meanings"].as_array().cloned().unwrap_or_default().iter()
            .flat_map(|m| m["synonyms"].as_array().cloned().unwrap_or_default()).map(|v| st(&v)).collect();
        if !syn.is_empty() {
            lines.push(format!("Similar: {}", syn.iter().take(6).cloned().collect::<Vec<_>>().join(", ")));
        }
        return Ok(lines.join("\n") + "\n(Free Dictionary API)");
    }
    if let Some(i) = ddg_instant(&format!("define {w}")) {
        return Ok(format!("{}\n({})", i.text, i.title));
    }
    if let Some(k) = wiki_extract(&w) {
        return Ok(format!("{}\n({})", trim_sentences(&k.text, 2, 360), k.title));
    }
    Err(format!("Ne~ I couldn't find '{word}' in the dictionary. Check the spelling?"))
}

/// wiki_long(topic, chars): (title, plain text)
pub fn wiki_long(topic: &str, chars: usize) -> Result<(Option<String>, String), String> {
    let hits = search_wiki(topic, 1)?;
    let Some(h) = hits.first() else { return Ok((None, String::new())) };
    let j = http_json(&format!("{}?action=query&prop=extracts&explaintext=1&exsectionformat=plain&exchars={chars}&format=json&redirects=1&titles={}",
                               web_url("wiki_api"), q(&h.title)), 10.0)?;
    if let Some(pages) = j["query"]["pages"].as_object() {
        for p in pages.values() {
            if truthy(&p["extract"]) {
                return Ok((Some(p.get("title").map(st).unwrap_or(h.title.clone())), st(&p["extract"])));
            }
        }
    }
    Ok((Some(h.title.clone()), String::new()))
}

const QSTOP: &str = "the a an and or of to in on for with by as is are was were be been that this these those it its from at \
    which who whom whose what when where why how not but also can may such into than then their there they \
    has have had more most other some many any each one two first used use known called";

fn longest_first<'a>(v: &[&'a str]) -> &'a str {
    let mut k = v[0];
    for w in v {
        if plen(w) > plen(k) {
            k = w;
        }
    }
    k
}

/// make_flashcards(topic, text, n): fill-in-the-blank cards from plain text
pub fn make_flashcards(topic: &str, text: &str, n: usize) -> Vec<(String, String)> {
    let qstop: std::collections::HashSet<&str> = QSTOP.split_whitespace().collect();
    let sents: Vec<String> = crate::zblink::sentences(text).into_iter().filter(|s| (50..=260).contains(&plen(s))).collect();
    let tw: std::collections::HashSet<String> = rx!(r"[A-Za-z]{3,}").find_iter(topic).map(|m| m.as_str().to_lowercase()).collect();
    let mut cards = vec![];
    let mut used = std::collections::HashSet::new();
    for s in &sents {
        if cards.len() >= n {
            break;
        }
        // findall(r"(?<!^)(?<![.!?] )\b(Capitalised Name ...)"): a match the look-behinds refuse is tried again one place on
        let re = rx!(r"\b([A-Z][a-z]+(?:\s+(?:of|de|von|the)?\s*[A-Z][a-z]+)*)");
        let mut m: Vec<String> = vec![];
        let mut pos = 0usize;
        while pos <= s.len() {
            let Some(c) = re.captures_at(s, pos) else { break };
            let g = c.get(1).unwrap();
            let b0 = &s.as_bytes()[..g.start()];
            let refused = g.start() == 0 || (b0.len() >= 2 && b0[b0.len() - 1] == b' ' && matches!(b0[b0.len() - 2], b'.' | b'!' | b'?'));
            if refused {
                pos = g.start() + s[g.start()..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                continue;
            }
            m.push(g.as_str().to_string());
            pos = if g.end() > g.start() { g.end() } else { g.end() + 1 };
        }
        let m: Vec<String> = m.into_iter().map(|x| x.trim().to_string())
            .filter(|x| !tw.contains(&x.to_lowercase()) && !qstop.contains(x.split_whitespace().next().unwrap_or("").to_lowercase().as_str()) && plen(x) > 3)
            .collect();
        let nums: Vec<String> = rx!(r"\b(\d{3,4}|\d+(?:\.\d+)?\s?(?:%|percent|km|kg|million|billion|years|degrees))\b").captures_iter(s)
            .map(|c| c[1].to_string()).collect();
        let cand: Option<String> = if let Some(nm) = nums.first() {
            Some(nm.clone())
        } else if !m.is_empty() {
            let refs: Vec<&str> = m.iter().map(|x| x.as_str()).collect();
            Some(longest_first(&refs).to_string())
        } else {
            let words: Vec<&str> = rx!(r"[A-Za-z][a-z\-]{6,}").find_iter(s).map(|x| x.as_str())
                .filter(|w| !qstop.contains(w.to_lowercase().as_str()) && !tw.contains(&w.to_lowercase())).collect();
            if words.is_empty() { None } else { Some(longest_first(&words).to_string()) }
        };
        let Some(cand) = cand else { continue };
        if used.contains(&cand.to_lowercase()) {
            continue;
        }
        let qq = s.replacen(&cand, "_____", 1);
        if qq == *s {
            continue;
        }
        used.insert(cand.to_lowercase());
        cards.push((format!("Fill the blank: {qq}"), cand));
    }
    cards
}

// ---- remembering what she looked up (learned.json "facts") ---------------------------------------------------------
/// fact_store(question, answer)
pub fn fact_store(question: &str, answer: &str) {
    let mut d = crate::watch::load_learned();
    if !d["facts"].is_object() {
        d["facts"] = json!({});
    }
    let key = take(&crate::chat::norm_phrase(question), 80);
    let f = d["facts"].as_object_mut().unwrap();
    f.insert(key, json!({"q": take(question.trim_matches(py_space), 120), "a": take(answer, 1500), "t": crate::unix_now()}));
    let mut ks: Vec<(String, f64)> = f.iter().map(|(k, v)| (k.clone(), v["t"].as_f64().unwrap_or(0.0))).collect();
    ks.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let drop = ks.len().saturating_sub(60);
    for (k, _) in ks.into_iter().take(drop) {
        f.shift_remove(&k);
    }
    crate::watch::save_learned(&d);
}

/// fact_recall(question, max_age)
pub fn fact_recall(question: &str, max_age: f64) -> Option<String> {
    let d = crate::watch::load_learned();
    let f = d["facts"].get(take(&crate::chat::norm_phrase(question), 80))?;
    if crate::unix_now() - f["t"].as_f64().unwrap_or(0.0) < max_age {
        return f["a"].as_str().map(String::from);
    }
    None
}
