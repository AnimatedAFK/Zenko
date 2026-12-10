//! Files -> deadlines, ported from zenko.py: extract_deadlines (the offline reader), _xml_text / _xlsx_text (Word,
//! PowerPoint, Excel), _ics_items (calendar files), read_any_file, llm_deadlines (DEADLINE_PROMPT) and import_files'
//! job and done (the review list on the Upcoming page). PDFs are read by a small text extractor of our own (zenko.py
//! used pypdf, whose line layout can differ a little; the dates and names come out the same for normal PDFs).
use crate::brain::{self, data, ollama_json, parse_brain};
use crate::lifechat::{find_dates, find_time, guess_kind};
use crate::plan::{iso, parse_iso};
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

fn chars(s: &str) -> usize {
    s.chars().count()
}

fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// str.splitlines()
pub fn splitlines(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\r' => {
                if it.peek() == Some(&'\n') {
                    it.next();
                }
                out.push(std::mem::take(&mut cur));
            }
            '\n' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}' => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// extract_deadlines(text, day_first, today): every line with a date becomes a deadline; the rest of the line is its name
pub fn extract_deadlines(text: &str, day_first: bool, today: i64) -> Vec<Value> {
    let mut found = vec![];
    let mut seen: Vec<(String, String)> = vec![];
    let mut prev = String::new();
    for ln in splitlines(&text.replace('\t', "  ")) {
        let ln = ln.trim().to_string();
        if ln.is_empty() {
            continue;
        }
        let ds = find_dates(&ln, today, day_first);
        if ds.is_empty() {
            if chars(&ln) < 120 {
                prev = ln;
            }
            continue;
        }
        let (t, tspan) = find_time(&ln);
        let mut title = ln.clone();
        let mut cuts: Vec<(usize, usize)> = ds.iter().map(|&(_, s, e)| (s, e)).chain(tspan).collect();
        cuts.sort();
        cuts.reverse();
        for (s, e) in cuts {
            if s <= title.len() && e <= title.len() && s <= e && title.is_char_boundary(s) && title.is_char_boundary(e) {
                title = format!("{} {}", &title[..s], &title[e..]);
            }
        }
        let title = rx!(r"(?i)\b(due|on|by|at|date|deadline|from|to|until|-|–|:|\|)\s*$").replace(title.trim(), "").into_owned();
        let title = rx!(r"\s*[|;,–\-:]+\s*").replace_all(&title, " - ").into_owned();
        let title = title.trim_matches([' ', '-', '|', ',', ';', ':', '.']).to_string();
        let mut title = rx!(r"\s{2,}").replace_all(&title, " ").into_owned();
        if chars(&title) < 3 && !prev.is_empty() {
            title = prev.clone();
        }
        if chars(&title) < 3 {
            continue;
        }
        if let Some(&(d, _, _)) = ds.first() {
            let k = (title.to_lowercase(), iso(d));
            if seen.contains(&k) {
                continue;
            }
            seen.push(k);
            found.push(json!({"title": take(&title, 90), "date": iso(d), "time": t, "kind": guess_kind(&title)}));
        }
    }
    found
}

/// _xml_text(xml, para_tag)
fn xml_text(xml: &str, para_tag: &str) -> String {
    let xml = Regex::new(&format!("</{}>", regex::escape(para_tag))).unwrap().replace_all(xml, "\n").into_owned();
    let xml = rx!(r"<w:tab/>|</w:tc>|</a:p>").replace_all(&xml, "  ").into_owned();
    let txt = rx!(r"<[^>]+>").replace_all(&xml, "").into_owned();
    crate::bible::html_unescape(&txt)
}

/// _xlsx_text(z)
fn xlsx_text(z: &[(String, Vec<u8>)]) -> String {
    let get = |n: &str| z.iter().find(|(k, _)| k == n).map(|(_, v)| String::from_utf8_lossy(v).into_owned());
    let mut shared = vec![];
    if let Some(x) = get("xl/sharedStrings.xml") {
        for si in rx!(r"(?s)<si>(.*?)</si>").captures_iter(&x) {
            let t: String = rx!(r"(?s)<t[^>]*>(.*?)</t>").captures_iter(&si[1]).map(|c| c[1].to_string()).collect();
            shared.push(crate::bible::html_unescape(&t));
        }
    }
    let mut names: Vec<&String> = z.iter().map(|(k, _)| k).filter(|n| rx!(r"^xl/worksheets/sheet\d+\.xml").is_match(n)).collect();
    names.sort();
    let mut out = vec![];
    for n in names {
        let x = get(n).unwrap_or_default();
        for row in rx!(r"(?s)<row[^>]*>(.*?)</row>").captures_iter(&x) {
            let mut cells: Vec<String> = vec![];
            for c in rx!(r"(?s)<c([^>]*)>(.*?)</c>").captures_iter(&row[1]) {
                let (attrs, body) = (&c[1], &c[2]);
                let v = rx!(r"(?s)<v>(.*?)</v>").captures(body);
                let inline = rx!(r"(?s)<t[^>]*>(.*?)</t>").captures(body);
                if attrs.contains("t=\"s\"") && v.is_some() {
                    if let Some(s) = v.unwrap()[1].trim().parse::<i64>().ok().and_then(|i| usize::try_from(i).ok()).and_then(|i| shared.get(i)) {
                        cells.push(s.clone());
                    }
                } else if let Some(t) = inline {
                    cells.push(crate::bible::html_unescape(&t[1]));
                } else if let Some(v) = v {
                    let mut val = v[1].to_string();
                    if let Ok(f) = val.trim().parse::<f64>()
                        && (40000.0..=60000.0).contains(&f) && attrs.contains("s=\"") {
                        val = iso(crate::rewards::days_from_civil(1899, 12, 30) + f as i64);
                    }
                    cells.push(val);
                }
            }
            if !cells.is_empty() {
                out.push(cells.iter().map(|c| c.trim()).filter(|c| !c.is_empty()).collect::<Vec<_>>().join("  |  "));
            }
        }
    }
    out.join("\n")
}

/// _ics_items(text)
pub fn ics_items(text: &str) -> Vec<Value> {
    let mut items = vec![];
    for ev in rx!(r"(?s)BEGIN:VEVENT(.*?)END:VEVENT").captures_iter(text) {
        let ev = rx!(r"\r?\n[ \t]").replace_all(&ev[1], "").into_owned();
        let summ = rx!(r"(?m)^SUMMARY[^:\n]*:(.*?)\r?$").captures(&ev);
        let st = rx!(r"(?m)^DTSTART[^:\n]*:(\d{8})(?:T(\d{2})(\d{2}))?").captures(&ev);
        if let (Some(summ), Some(st)) = (summ, st) {
            let d = &st[1];
            let title = summ[1].trim().replace("\\,", ",");
            items.push(json!({"title": take(&title, 90), "date": format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]),
                              "time": st.get(2).map(|h| format!("{}:{}", h.as_str(), &st[3])).unwrap_or_default(),
                              "kind": guess_kind(&title)}));
        }
    }
    items
}

/// pdf_text(path): the text of the first 60 pages' content streams (Tj / TJ / ' / " strings, a line break per line move)
pub fn pdf_text(b: &[u8]) -> Result<String, String> {
    if !b.starts_with(b"%PDF") {
        return Err("Stream has ended unexpectedly".into());
    }
    let find = |h: &[u8], n: &[u8], from: usize| h.get(from..).and_then(|s| s.windows(n.len()).position(|w| w == n)).map(|i| i + from);
    let mut out = String::new();
    let mut i = 0;
    let mut pages = 0;
    while let Some(s) = find(b, b"stream", i) {
        if s >= 3 && &b[s - 3..s] == b"end" {
            i = s + 6;
            continue;
        }
        let dict_start = b[..s].iter().rposition(|&c| c == b'<').map(|p| p.saturating_sub(400)).unwrap_or(0);
        let dict = String::from_utf8_lossy(&b[dict_start.max(s.saturating_sub(600))..s]).into_owned();
        let mut ds = s + 6;
        if b.get(ds) == Some(&b'\r') {
            ds += 1;
        }
        if b.get(ds) == Some(&b'\n') {
            ds += 1;
        }
        let Some(e) = find(b, b"endstream", ds) else { break };
        i = e + 9;
        let last = dict.rfind("obj").map(|p| &dict[p..]).unwrap_or(&dict);
        if last.contains("/Image") || last.contains("/XObject") && last.contains("/Subtype") || last.contains("/Length1")
            || last.contains("/FontFile") || last.contains("/ObjStm") || last.contains("/XRef") {
            continue;
        }
        let raw = &b[ds..e];
        let data = if last.contains("/FlateDecode") {
            match miniz_oxide::inflate::decompress_to_vec_zlib(raw) {
                Ok(d) => d,
                Err(_) => continue,
            }
        } else if last.contains("/Filter") {
            continue;
        } else {
            raw.to_vec()
        };
        let txt = content_text(&data);
        if !txt.trim().is_empty() {
            pages += 1;
            if !out.is_empty() {
                out.push('\n');
            }
            out += &txt;
            if pages >= 60 {
                break;
            }
        }
    }
    Ok(out)
}

/// the strings a page's content stream shows
fn content_text(d: &[u8]) -> String {
    let mut out = String::new();
    let mut line = String::new();
    let mut nums: Vec<f64> = vec![];
    let mut strs: Vec<String> = vec![];
    let mut i = 0;
    let flush = |out: &mut String, line: &mut String| {
        let l = line.trim_end().to_string();
        if !l.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&l);
        }
        line.clear();
    };
    while i < d.len() {
        let c = d[i];
        match c {
            b'(' => {
                let mut depth = 1;
                let mut s = vec![];
                i += 1;
                while i < d.len() && depth > 0 {
                    let ch = d[i];
                    match ch {
                        b'\\' if i + 1 < d.len() => {
                            i += 1;
                            match d[i] {
                                b'n' => s.push(b'\n'),
                                b'r' => s.push(b'\r'),
                                b't' => s.push(b'\t'),
                                b'b' => s.push(8),
                                b'f' => s.push(12),
                                b'0'..=b'7' => {
                                    let mut v = 0u32;
                                    let mut k = 0;
                                    while k < 3 && i < d.len() && (b'0'..=b'7').contains(&d[i]) {
                                        v = v * 8 + (d[i] - b'0') as u32;
                                        i += 1;
                                        k += 1;
                                    }
                                    i -= 1;
                                    s.push(v as u8);
                                }
                                b'\r' | b'\n' => {}
                                o => s.push(o),
                            }
                        }
                        b'(' => {
                            depth += 1;
                            s.push(ch);
                        }
                        b')' => {
                            depth -= 1;
                            if depth > 0 {
                                s.push(ch);
                            }
                        }
                        _ => s.push(ch),
                    }
                    i += 1;
                }
                strs.push(decode_pdf_str(&s));
                continue;
            }
            b'<' if d.get(i + 1) != Some(&b'<') => {
                let e = d[i..].iter().position(|&x| x == b'>').map(|p| p + i).unwrap_or(d.len());
                let hex: Vec<u8> = d[i + 1..e].iter().copied().filter(|c| c.is_ascii_hexdigit()).collect();
                let bytes: Vec<u8> = hex.chunks(2).map(|p| {
                    let h = std::str::from_utf8(p).unwrap_or("0");
                    u8::from_str_radix(&format!("{h:0<2}"), 16).unwrap_or(0)
                }).collect();
                strs.push(decode_pdf_str(&bytes));
                i = e + 1;
                continue;
            }
            b'[' | b']' => {
                i += 1;
                continue;
            }
            b'%' => {
                while i < d.len() && d[i] != b'\n' && d[i] != b'\r' {
                    i += 1;
                }
                continue;
            }
            _ if c.is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            _ => {}
        }
        let st = i;
        while i < d.len() && !d[i].is_ascii_whitespace() && !b"()<>[]/%".contains(&d[i]) {
            i += 1;
        }
        if i == st {
            // a name: skip it
            i += 1;
            while i < d.len() && !d[i].is_ascii_whitespace() && !b"()<>[]/%".contains(&d[i]) {
                i += 1;
            }
            continue;
        }
        let tok = std::str::from_utf8(&d[st..i]).unwrap_or("");
        if let Ok(n) = tok.parse::<f64>() {
            nums.push(n);
            continue;
        }
        match tok {
            "Tj" | "TJ" => {
                for s in strs.drain(..) {
                    line += &s;
                }
            }
            "'" | "\"" => {
                flush(&mut out, &mut line);
                for s in strs.drain(..) {
                    line += &s;
                }
            }
            "T*" | "ET" => flush(&mut out, &mut line),
            "Td" | "TD" => {
                if nums.len() >= 2 && nums[nums.len() - 1].abs() > 0.01 {
                    flush(&mut out, &mut line);
                } else if nums.len() >= 2 && nums[nums.len() - 2] > 0.5 && !line.is_empty() && !line.ends_with(' ') {
                    line.push(' ');
                }
            }
            "Tm" => {
                if !line.is_empty() {
                    flush(&mut out, &mut line);
                }
            }
            _ => {}
        }
        nums.clear();
        strs.clear();
    }
    flush(&mut out, &mut line);
    out
}

/// a PDF string: UTF-16BE with its BOM, else PDFDocEncoding (Latin-1 near enough)
fn decode_pdf_str(s: &[u8]) -> String {
    if s.starts_with(&[0xfe, 0xff]) {
        let u: Vec<u16> = s[2..].chunks(2).map(|p| u16::from_be_bytes([p[0], *p.get(1).unwrap_or(&0)])).collect();
        return String::from_utf16_lossy(&u);
    }
    s.iter().map(|&c| c as char).collect()
}

/// read_any_file(path, vision_model) -> (text, ready_items)
pub fn read_any_file(path: &std::path::Path, vision_model: &str) -> Result<(String, Option<Vec<Value>>), String> {
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    let rd = |n: usize| -> Result<Vec<u8>, String> {
        use std::io::Read;
        let mut v = vec![];
        std::fs::File::open(path).and_then(|f| f.take(n as u64).read_to_end(&mut v)).map_err(|e| e.to_string())?;
        Ok(v)
    };
    match ext.as_str() {
        ".txt" | ".md" | ".csv" | ".tsv" | ".rtf" | ".json" | ".html" | ".htm" => {
            let mut txt = String::from_utf8_lossy(&rd(2_000_000)?).into_owned();
            if matches!(ext.as_str(), ".html" | ".htm" | ".rtf") {
                txt = rx!(r"(?i)<br\s*/?>|</p>|</tr>|</li>|\\par\b").replace_all(&txt, "\n").into_owned();
                txt = rx!(r"<[^>]+>|\\[a-z]+\d*\s?|[{}]").replace_all(&txt, " ").into_owned();
            }
            if matches!(ext.as_str(), ".csv" | ".tsv") {
                txt = txt.replace(',', "  |  ").replace('\t', "  |  ");
            }
            Ok((txt, None))
        }
        ".ics" => {
            let t = String::from_utf8_lossy(&rd(usize::MAX)?).replace("\r\n", "\n").replace('\r', "\n");
            let items = ics_items(&t);
            Ok((t, Some(items)))
        }
        ".docx" | ".pptx" | ".xlsx" => {
            let z = crate::unzip::entries(&rd(usize::MAX)?)?;
            let txt = |v: &Vec<u8>| String::from_utf8_lossy(v).into_owned();
            if ext == ".docx" {
                let parts: Vec<String> = z.iter().filter(|(n, _)| rx!(r"^word/(document|header\d*|footer\d*)\.xml").is_match(n))
                    .map(|(_, v)| xml_text(&txt(v), "w:p")).collect();
                return Ok((parts.join("\n"), None));
            }
            if ext == ".pptx" {
                let mut parts: Vec<&(String, Vec<u8>)> = z.iter().filter(|(n, _)| rx!(r"^ppt/slides/slide\d+\.xml").is_match(n)).collect();
                parts.sort_by_key(|(n, _)| rx!(r"\d+").find_iter(n).last().and_then(|m| m.as_str().parse::<i64>().ok()).unwrap_or(0));
                return Ok((parts.iter().map(|(_, v)| xml_text(&txt(v), "a:p")).collect::<Vec<_>>().join("\n"), None));
            }
            Ok((xlsx_text(&z), None))
        }
        ".pdf" => Ok((pdf_text(&rd(usize::MAX)?)?, None)),
        ".png" | ".jpg" | ".jpeg" | ".bmp" | ".gif" | ".webp" => {
            let img = rd(usize::MAX)?;
            let vm = if vision_model.is_empty() { "qwen2.5vl:3b" } else { vision_model };
            match brain::ollama_vision("Transcribe all the text in this image exactly, keeping each line and every date.", &[img], vm, 240.0, None, None) {
                Ok(t) => Ok((t, None)),
                Err(e) if e == "NO_OLLAMA" => Err("To read pictures I need Ollama running with the vision model (Settings > Smart brain).".into()),
                Err(e) if e.starts_with("NO_VISION") => Err(format!("To read pictures, install my 'eyes' once:  ollama pull {vm}")),
                Err(e) => Err(e),
            }
        }
        _ => Err(format!("I can't read {ext} files yet. Try PDF, Word, Excel, PowerPoint, text, calendar (.ics) or a picture.")),
    }
}

/// llm_deadlines(text, model)
pub fn llm_deadlines(text: &str, model: &str, today: i64) -> Result<Option<Vec<Value>>, String> {
    let names = brain::ollama_models().unwrap_or_default();
    if names.is_empty() {
        return Ok(None);
    }
    let base = model.split(':').next().unwrap_or("");
    let m = if names.iter().any(|n| n == model) { model.to_string() }
            else { names.iter().find(|n| n.split(':').next() == Some(base)).unwrap_or(&names[0]).clone() };
    let prompt = deadline_prompt(today);
    let j = ollama_json("/api/chat", Some(json!({"model": m, "stream": false, "format": "json",
        "options": {"temperature": 0.0, "num_predict": 1500},
        "messages": [{"role": "system", "content": prompt}, {"role": "user", "content": take(text, 9000)}]})), 300.0)?;
    Ok(Some(llm_items(j["message"]["content"].as_str().unwrap_or(""))))
}

/// llm_deadlines' reading of the model's JSON
pub fn llm_items(raw: &str) -> Vec<Value> {
    let d = parse_brain(raw);
    let mut out = vec![];
    for it in d.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        if !it.is_object() {
            continue;
        }
        let ds = match &it["date"] { Value::String(s) => s.clone(), Value::Null => String::new(), v => v.to_string() };
        let Some(dt) = parse_iso(&take(&ds, 10)) else { continue };
        let title = match &it["title"] { Value::String(s) => s.trim().to_string(), Value::Null => String::new(), v => v.to_string() };
        let title = take(&title, 90);
        if !title.is_empty() {
            let tm = match &it["time"] { Value::String(s) => s.clone(), _ => String::new() };
            let kind = match &it["kind"] { Value::String(s) if !s.is_empty() => s.clone(), _ => guess_kind(&title) };
            out.push(json!({"title": title, "date": iso(dt), "time": if rx!(r"^\d\d:\d\d$").is_match(&tm) { tm } else { String::new() },
                            "kind": take(&kind, 14)}));
        }
    }
    out
}

/// DEADLINE_PROMPT % today
pub fn deadline_prompt(today: i64) -> String {
    data()["DEADLINE_PROMPT"].as_str().unwrap_or("").replace("%s", &iso(today))
}

/// import_files' job
#[derive(Clone, Debug)]
pub struct FilesJob {
    pub paths: Vec<std::path::PathBuf>,
    pub use_llm: bool,
    pub model: String,
    pub vm: String,
    pub day_first: bool,
    pub today: i64,
}

/// (found, notes, texts)
pub type FilesRes = (Vec<Value>, Vec<String>, Vec<(String, String)>);

pub fn files_job(j: &FilesJob) -> FilesRes {
    let (mut found, mut notes, mut texts) = (vec![], vec![], vec![]);
    for p in &j.paths {
        let name = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let (text, ready) = match read_any_file(p, &j.vm) {
            Ok(r) => r,
            Err(e) => {
                notes.push(format!("{name}: {e}"));
                continue;
            }
        };
        texts.push((name.clone(), text.clone()));
        let mut items = match ready {
            Some(r) => r,
            None => {
                let mut items = extract_deadlines(&text, j.day_first, j.today);
                if j.use_llm
                    && let Ok(Some(smart)) = llm_deadlines(&text, &j.model, j.today)
                    && !smart.is_empty() {
                    let have: Vec<Value> = smart.iter().map(|i| i["date"].clone()).collect();
                    let rest: Vec<Value> = items.into_iter().filter(|i| !have.contains(&i["date"])).collect();
                    items = smart;
                    items.extend(rest);
                }
                items
            }
        };
        for it in items.iter_mut() {
            it["source"] = json!(name);
        }
        if items.is_empty() {
            notes.push(format!("{name}: no dates found"));
        }
        found.extend(items);
    }
    (found, notes, texts)
}

impl Companion {
    /// import_files(paths): she reads them on a thread; done() fills the Upcoming page's review list
    pub fn import_files(&mut self, now: f64, paths: Vec<std::path::PathBuf>) {
        self.events.push(crate::Ev::Command("open_hub:deadlines".into()));
        let names: Vec<String> = paths.iter().map(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()).collect();
        self.dl_status = Some(format!("Reading {}...", names.join(", ")));
        self.say("Ooh, a file! Let me read it...", 6.0);
        self.set_mood(now, "focus", 8.0);
        let model = { let m = self.cfg.s("llm_model", ""); if m.is_empty() { "llama3.2:3b".to_string() } else { m } };
        let today = crate::plan::day_n(crate::plan::naive(crate::unix_now()));
        self.jobs.push(crate::brainflow::Job::Files(Box::new(FilesJob {
            paths, use_llm: self.cfg.b("llm_enabled", true), model, vm: self.cfg.s("vision_model", "qwen2.5vl:3b"),
            day_first: self.cfg.b("date_day_first", true), today })));
    }

    /// on_files_dropped(paths): files only, at most 8
    pub fn on_files_dropped(&mut self, now: f64, paths: Vec<std::path::PathBuf>) {
        let paths: Vec<_> = paths.into_iter().filter(|p| p.is_file()).take(8).collect();
        if !paths.is_empty() {
            self.import_files(now, paths);
        }
    }

    /// import_files' done(res, err)
    pub fn files_done(&mut self, now: f64, (found, notes, texts): FilesRes) {
        if let Some(t) = texts.last() {
            self.last_file = Some(t.clone());
        }
        let existing: Vec<(String, String)> = crate::plan::load_deadlines().iter()
            .map(|d| (d["title"].as_str().unwrap_or("").to_lowercase(), d["date"].as_str().unwrap_or("").to_string())).collect();
        let found: Vec<Value> = found.into_iter().filter(|f| !existing.contains(&(f["title"].as_str().unwrap_or("").to_lowercase(),
                                                                                     f["date"].as_str().unwrap_or("").to_string()))).collect();
        let n = found.len();
        let s = if n == 1 { "" } else { "s" };
        let mut msg = if n > 0 { format!("Found {n} date{s}. Tick the ones to keep, fix anything, then press Add.") }
                      else { "No new deadlines found.".into() };
        if !notes.is_empty() {
            msg += &format!("  ({})", take(&notes.join("; "), 200));
        }
        self.dl_review = Some(found);
        self.dl_status = Some(msg);
        if n > 0 {
            self.say(&format!("I found {n} date{s} in there - check the Upcoming page. (Say 'summarise that file' for a summary.)"), 8.0);
        } else {
            self.say("I read it~ no dates in there, so here's a summary!", 8.0);
        }
        if n == 0 && !texts.is_empty() {
            let r = self.deadline_route(now, "summarise that file").unwrap_or_default();
            self.fox_reply(now, &r);
        }
        self.events.push(crate::Ev::Command("dl_render".into()));
    }

    /// dl_review_card's add_sel: the ticked rows (keep, title, date, time, item) become deadlines
    pub fn dl_review_add(&mut self, now: f64, rows: &[(bool, String, String, String, Value)]) -> String {
        let mut n = 0;
        let mut items = crate::plan::load_deadlines();
        let today = crate::plan::day_n(crate::plan::naive(crate::unix_now()));
        for (keep, tv, dv, mv, it) in rows {
            if !keep {
                continue;
            }
            let d = match parse_iso(dv.trim()) {
                Some(d) => d,
                None => match find_dates(dv, today, self.cfg.b("date_day_first", true)).first() {
                    Some(x) => x.0,
                    None => continue,
                },
            };
            let t = mv.trim();
            let title = { let t = take(tv.trim(), 90); if t.is_empty() { it["title"].as_str().unwrap_or("").to_string() } else { t } };
            let kind = it["kind"].as_str().filter(|k| !k.is_empty()).map(String::from).unwrap_or_else(|| guess_kind(tv));
            items.push(json!({"id": format!("{:x}", crate::plan::getrandbits40(&mut self.brain.rng)), "title": title, "date": iso(d),
                              "time": if rx!(r"^\d\d:\d\d$").is_match(t) { t } else { "" }, "kind": kind,
                              "source": it["source"].as_str().unwrap_or(""), "done": false}));
            n += 1;
        }
        crate::plan::save_deadlines(&mut items);
        self.dl_review = None;
        let s = if n == 1 { "" } else { "s" };
        self.say(&format!("Added {n} deadline{s}. I'll remind you as they get close."), 7.0);
        self.set_mood(now, "happy", 3.0);
        self.plan_maybe();
        format!("Added {n} deadline{s}.")
    }
}
