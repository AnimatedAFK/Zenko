//! Her eyes, ported from zenko.py: image_dims, rgb_png, dib_to_png, a small PNG reader for the chat's thumbnails
//! (Tk's PhotoImage + subsample), chat_image (a screenshot read by the local vision model or the online brain, then
//! answered by the subject brain) and ask_screen (SCREEN_PROMPT, the JSON answer and the spot to point at).
//! The window side grabs the screen / clipboard and runs the jobs on a thread like the other brain jobs.
use crate::brain::{self, data, ollama_json, ollama_vision, online_chat, online_name, online_ready, parse_brain, pick_vision};
use crate::session::clip;
use crate::Companion;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::{Mutex, OnceLock};

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).unwrap())
    }};
}

fn be32(d: &[u8], i: usize) -> Option<u32> {
    d.get(i..i + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn be16(d: &[u8], i: usize) -> Option<u16> {
    d.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
}

fn le32(d: &[u8], i: usize) -> Option<u32> {
    d.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// image_dims(data): (w, h) of a PNG or JPEG, or None
pub fn image_dims(data: &[u8]) -> Option<(u32, u32)> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be32(data, 16)?, be32(data, 20)?));
    }
    if data.starts_with(&[0xff, 0xd8]) {
        let mut i = 2;
        while i < data.len() {
            if data[i] != 0xFF {
                i += 1;
                continue;
            }
            let mk = *data.get(i + 1)?;
            let ln = be16(data, i + 2)? as usize;
            if matches!(mk, 0xC0..=0xC2) {
                let h = be16(data, i + 5)?;
                let w = be16(data, i + 7)?;
                return Some((w as u32, h as u32));
            }
            i += 2 + ln;
        }
    }
    None
}

/// zlib.crc32
pub fn crc32(d: &[u8]) -> u32 {
    static T: OnceLock<[u32; 256]> = OnceLock::new();
    let t = T.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, e) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
            }
            *e = c;
        }
        t
    });
    let mut c = 0xFFFF_FFFFu32;
    for &b in d {
        c = t[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// rgb_png(w, h, rgb, level=3): raw RGB bytes (top row first) -> PNG bytes
pub fn rgb_png(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let stride = w as usize * 3;
    let mut raw = Vec::with_capacity((stride + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * stride..(y + 1) * stride]);
    }
    let chunk = |out: &mut Vec<u8>, t: &[u8], d: &[u8]| {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let mut td = t.to_vec();
        td.extend_from_slice(d);
        out.extend_from_slice(&td);
        out.extend_from_slice(&crc32(&td).to_be_bytes());
    };
    let mut ihdr = vec![];
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 3));
    chunk(&mut out, b"IEND", b"");
    out
}

/// dib_to_png(data): a Windows clipboard DIB (BITMAPINFOHEADER + pixels, 24 or 32 bit) -> PNG bytes
pub fn dib_to_png(data: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "unpack requires a buffer of 20 bytes".to_string();
    let hs = le32(data, 0).ok_or_else(bad)? as usize;
    let w = le32(data, 4).ok_or_else(bad)? as i32;
    let h = le32(data, 8).ok_or_else(bad)? as i32;
    let bpp = data.get(14..16).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or_else(bad)? as usize;
    let comp = le32(data, 16).ok_or_else(bad)?;
    let clr = le32(data, 32).unwrap_or(0) as usize;
    if bpp != 24 && bpp != 32 {
        return Err(format!("unsupported {bpp}-bit picture"));
    }
    let off = hs + if comp == 3 && hs == 40 { 12 } else { 0 } + clr * 4;
    let top_down = h < 0;
    let (w, h) = (w.max(0) as usize, h.unsigned_abs() as usize);
    let stride = (w * bpp).div_ceil(32) * 4;
    let step = bpp / 8;
    let mut out = vec![0u8; w * h * 3];
    for row in 0..h {
        let r = if top_down { row } else { h - 1 - row };
        let s = off + r * stride;
        for x in 0..w {
            let p = s + x * step;
            if p + 2 < data.len() {
                let d = (row * w + x) * 3;
                out[d] = data[p + 2];
                out[d + 1] = data[p + 1];
                out[d + 2] = data[p];
            }
        }
    }
    Ok(rgb_png(w as u32, h as u32, &out))
}

/// tk.PhotoImage(data=png): the PNG's pixels as RGBA (8-bit, any colour type, Adam7 too), or None
pub fn png_decode(data: &[u8]) -> Option<(usize, usize, Vec<[u8; 4]>)> {
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let (mut i, mut idat, mut pal, mut trns) = (8usize, vec![], vec![], vec![]);
    let (mut w, mut h, mut depth, mut ct, mut il) = (0usize, 0usize, 0u8, 0u8, 0u8);
    while i + 8 <= data.len() {
        let n = be32(data, i)? as usize;
        let t = data.get(i + 4..i + 8)?;
        let d = data.get(i + 8..i + 8 + n)?;
        match t {
            b"IHDR" => {
                w = be32(d, 0)? as usize;
                h = be32(d, 4)? as usize;
                depth = d[8];
                ct = d[9];
                il = d[12];
            }
            b"PLTE" => pal = d.to_vec(),
            b"tRNS" => trns = d.to_vec(),
            b"IDAT" => idat.extend_from_slice(d),
            b"IEND" => break,
            _ => {}
        }
        i += 12 + n;
    }
    if w == 0 || h == 0 || w * h > 40_000_000 {
        return None;
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).ok()?;
    let chans = match ct { 0 => 1, 2 => 3, 3 => 1, 4 => 2, 6 => 4, _ => return None };
    let bpp_bits = chans * depth as usize;
    let bpp = bpp_bits.div_ceil(8).max(1);
    let mut px = vec![[0u8, 0, 0, 255]; w * h];
    let passes: Vec<(usize, usize, usize, usize)> = if il == 1 {
        vec![(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]
    } else {
        vec![(0, 0, 1, 1)]
    };
    let mut pos = 0;
    let maxv = ((1u32 << depth.min(16)) - 1).max(1);
    for (x0, y0, dx, dy) in passes {
        if x0 >= w || y0 >= h {
            continue;
        }
        let pw = (w - x0).div_ceil(dx);
        let ph = (h - y0).div_ceil(dy);
        let rowb = (pw * bpp_bits).div_ceil(8);
        let mut prev = vec![0u8; rowb];
        for ry in 0..ph {
            let f = *raw.get(pos)?;
            let mut cur = raw.get(pos + 1..pos + 1 + rowb)?.to_vec();
            pos += 1 + rowb;
            for k in 0..rowb {
                let a = if k >= bpp { cur[k - bpp] as i32 } else { 0 };
                let b = prev[k] as i32;
                let c = if k >= bpp { prev[k - bpp] as i32 } else { 0 };
                let add = match f {
                    1 => a,
                    2 => b,
                    3 => (a + b) / 2,
                    4 => {
                        let p = a + b - c;
                        let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                        if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                    }
                    _ => 0,
                };
                cur[k] = (cur[k] as i32 + add) as u8;
            }
            let sample = |idx: usize| -> u32 {
                match depth {
                    16 => u16::from_be_bytes([cur[idx * 2], cur[idx * 2 + 1]]) as u32,
                    8 => cur[idx] as u32,
                    d => {
                        let bit = idx * d as usize;
                        ((cur[bit / 8] >> (8 - d as usize - bit % 8)) as u32) & ((1 << d) - 1)
                    }
                }
            };
            let to8 = |v: u32| (v * 255 / maxv) as u8;
            for rx in 0..pw {
                let s = rx * chans;
                let rgba = match ct {
                    0 => {
                        let g = sample(s);
                        let tr = trns.len() >= 2 && be16(&trns, 0) == Some(g as u16);
                        let g8 = to8(g);
                        [g8, g8, g8, if tr { 0 } else { 255 }]
                    }
                    2 => {
                        let (r, g, b) = (sample(s), sample(s + 1), sample(s + 2));
                        let tr = trns.len() >= 6 && be16(&trns, 0) == Some(r as u16) && be16(&trns, 2) == Some(g as u16)
                            && be16(&trns, 4) == Some(b as u16);
                        [to8(r), to8(g), to8(b), if tr { 0 } else { 255 }]
                    }
                    3 => {
                        let k = sample(s) as usize;
                        let p = pal.get(k * 3..k * 3 + 3).unwrap_or(&[0, 0, 0]);
                        [p[0], p[1], p[2], trns.get(k).copied().unwrap_or(255)]
                    }
                    4 => {
                        let g = to8(sample(s));
                        [g, g, g, to8(sample(s + 1))]
                    }
                    _ => [to8(sample(s)), to8(sample(s + 1)), to8(sample(s + 2)), to8(sample(s + 3))],
                };
                px[(y0 + ry * dy) * w + x0 + rx * dx] = rgba;
            }
            prev = cur;
        }
    }
    Some((w, h, px))
}

/// chat_thumb(data, max_side): a PNG shrunk with Tk's subsample(k, k) (JPEGs get no preview)
pub fn chat_thumb(data: &[u8], max_side: usize) -> Option<(usize, usize, Vec<[u8; 4]>)> {
    let (w, h, px) = png_decode(data)?;
    let k = (w.max(h) as f64 / max_side as f64).ceil().max(1.0) as usize;
    if k == 1 {
        return Some((w, h, px));
    }
    let (nw, nh) = (w.div_ceil(k), h.div_ceil(k));
    let mut out = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        for x in 0..nw {
            out.push(px[y * k * w + x * k]);
        }
    }
    Some((nw, nh, out))
}

/// what chat_image's job tells the status line ("Reading it with ..."), and whether it is done
static STATUS: Mutex<Option<String>> = Mutex::new(None);

fn status_set(s: &str) {
    if let Ok(mut g) = STATUS.lock() {
        *g = Some(s.to_string());
    }
}

/// chat_image's tick(): the status line text (with its 1-3 dots), or None once she has answered
pub fn status_text(t: f64) -> Option<String> {
    STATUS.lock().ok()?.clone().map(|m| format!("{m}{}", ".".repeat(1 + ((t * 2.0) as i64 % 3) as usize)))
}

fn status_done() {
    if let Ok(mut g) = STATUS.lock() {
        *g = None;
    }
}

/// chat_image's job, with what it needs from the app
#[derive(Clone, Debug)]
pub struct ShotJob {
    pub q: String,
    pub data: Vec<u8>,
    pub want: String,
    pub textm: String,
    pub prof: String,
    pub learned: Value,
    pub llm_enabled: bool,
    pub subjects: Vec<(String, String)>,
    /// an NbJob carrying the settings ib_recheck / subject_model read
    pub nb: crate::nbbrain::NbJob,
}

/// (answer, vision model, text model)
pub type ShotRes = Result<(String, Option<String>, Option<String>), String>;

fn sname(j: &ShotJob, sid: &str) -> String {
    j.subjects.iter().find(|(s, _)| s == sid).map(|(_, n)| n.clone()).unwrap_or_else(|| sid.into())
}

/// chat_image's job(): online first (it reads + solves, the PC's model checks IB terms), else the PC's eyes + subject brain
pub fn shot_answer(j: &ShotJob) -> ShotRes {
    let q = &j.q;
    let b64 = brain::b64encode(&j.data);
    if online_ready() {
        status_set(&format!("Reading it online with {}...", online_name()));
        let subs = j.subjects.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ");
        let sysmsg = format!("You are Zenko, a kind fox-girl study buddy and an expert IB Diploma tutor. The student (IB DP, exams \
May 2027, subjects: {subs}) sent a screenshot. Work out what it is, then answer their question properly: \
solve or explain problems step by step with IB command terms and mark-scheme style points; for an \
error message or website, say what it means and what to do; if it lists dates or deadlines, list \
them. Be accurate. Format with clear Markdown (short headings, **bold** key terms, lists, a table if it helps, maths as LaTeX in $...$). {}", j.prof);
        let (draft, gsrc) = match online_chat(&[json!({"role": "system", "content": sysmsg}),
                                                 json!({"role": "user", "content": format!("My question: {q}"), "images": [b64.clone()]})],
                                               false, true, 120.0, 1500, 0.3) {
            Ok(r) => r,
            Err(e) => {
                brain::online_do(|o| o.last_err = e.clone());
                (String::new(), vec![])
            }
        };
        if !draft.is_empty() {
            let sid0 = crate::watch::classify_subject(&format!("{q}\n{draft}"), &j.learned).0;
            let (mut draft, mut who) = (draft, None);
            if let Some(sid0) = sid0.filter(|_| j.llm_enabled) {
                status_set("Checking it against the IB syllabus on your PC...");
                let mut nb = j.nb.clone();
                nb.name = sname(j, &sid0);
                nb.sid = Some(sid0);
                nb.q = q.clone();
                nb.mode = "explain".into();
                (draft, who) = crate::nbbrain::ib_recheck(&nb, &draft, &j.textm);
            }
            let mut note = format!("(read online by {}{})", online_name(),
                                   who.map(|w| format!(", checked for IB DP terms by {w} on your PC")).unwrap_or_default());
            if !gsrc.is_empty() {
                note += &format!("\nSources:\n{}", gsrc.iter().map(|(t, u)| format!("• {} - {u}", clip(t, 60))).collect::<Vec<_>>().join("\n"));
            }
            return Ok((format!("{draft}\n\n{note}"), None, None));
        }
        status_set("Online brain is busy, using your PC's eyes...");
    }
    let names = brain::ollama_models().ok_or("NO_OLLAMA")?;
    let vm = pick_vision(&names, &j.want).ok_or("NO_VISION")?;
    status_set(&format!("Reading it with {vm}..."));
    let seen = ollama_vision(brain::text("SHOT_READ"), std::slice::from_ref(&j.data), &vm, 300.0, None, None)?;
    let sid = crate::watch::classify_subject(&format!("{q}\n{seen}"), &j.learned).0;
    let mut tm = None;
    if j.llm_enabled {
        let text_names: Vec<String> = names.iter().filter(|n| **n != vm && !n.contains("cloud")
            && !rx!(r"vl|vision|llava|moondream|minicpm-v|embed").is_match(n)).cloned().collect();
        if !text_names.is_empty() {
            tm = crate::bookpage::subject_model(sid.as_deref().unwrap_or(""), &text_names, &j.textm, j.nb.subject_models);
        }
    }
    if let Some(tm) = &tm {
        status_set(&format!("Thinking it through with {tm}..."));
        let name = sid.as_deref().map(|s| sname(j, s)).unwrap_or_else(|| "their studies".into());
        let sub = match &sid {
            Some(s) => format!("Subject: {name}. {}", data()["SYLLABUS_2027"].get(s).and_then(|v| v.as_str()).unwrap_or("")),
            None => String::new(),
        };
        let sysmsg = format!("You are Zenko, a kind fox-girl study buddy and an expert IB Diploma tutor. The student (IB DP, exams \
May 2027) sent a screenshot. Your eyes already read it for you (below). Work out what it is, then \
answer the question properly: solve or explain problems step by step with IB command terms and \
mark-scheme style points; for an error message or website, say what it means and what to do; if \
it lists dates or deadlines, list them and offer to add them to the planner. Be accurate, and say \
if part of the reading looks garbled. Format with clear Markdown (short headings, **bold** key terms, lists, a table if it helps, maths as LaTeX in $...$). {sub} {}", j.prof);
        let seen6: String = seen.chars().take(6000).collect();
        let jv = ollama_json("/api/chat", Some(json!({"model": tm, "stream": false, "messages": [
            {"role": "system", "content": sysmsg},
            {"role": "user", "content": format!("My question: {q}\n\nWhat the screenshot shows:\n{seen6}")}],
            "options": {"temperature": 0.3, "num_predict": 1000}})), 300.0)?;
        let ans = crate::brainflow::py_text(&jv["message"]["content"]).trim().to_string();
        if !ans.is_empty() {
            return Ok((ans, Some(vm), Some(tm.clone())));
        }
    }
    status_set("Answering...");
    let ans = ollama_vision(&format!("{}\n\nAnswer the student's question about this screenshot clearly and correctly, step by step \
if it's a problem. Question: {q}", j.prof), std::slice::from_ref(&j.data), &vm, 300.0, None, None)?;
    Ok((if ans.is_empty() { seen } else { ans }, Some(vm), None))
}

/// ask_screen's job: the screenshot (png, its size, the real screen size)
#[derive(Clone, Debug)]
pub struct ScreenJob {
    pub question: String,
    pub model: String,
    pub prof: String,
    pub png: Vec<u8>,
    pub img: (u32, u32),
    pub screen: (i32, i32),
}

/// (answer, the spot to point at: screen x, y and its label)
pub type ScreenRes = Result<(String, Option<(i32, i32, String)>), String>;

/// SCREEN_PROMPT with the profile and the screenshot's size
pub fn screen_prompt(prof: &str, iw: u32, ih: u32) -> String {
    let t = brain::text("SCREEN_PROMPT").replace("%s Answer", &format!("{} Answer", prof.replace('%', "%%")));
    let mut out = String::new();
    let mut nums = [iw, ih].into_iter();
    let mut cs = t.chars();
    while let Some(c) = cs.next() {
        if c == '%' {
            match cs.next() {
                Some('d') => out += &nums.next().map(|n| n.to_string()).unwrap_or_default(),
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

/// ask_screen's reading of the model's JSON reply
pub fn screen_parse(raw: &str, img: (u32, u32), screen: (i32, i32)) -> (String, Option<(i32, i32, String)>) {
    let d = parse_brain(raw);
    let (iw, ih) = (img.0 as f64, img.1 as f64);
    let num = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()));
    let spot = d.get("point").and_then(|p| p.as_array()).filter(|a| a.len() >= 2).and_then(|a| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        if (0.0..=iw).contains(&x) && (0.0..=ih).contains(&y) {
            // str(d.get("label") or "")
            let lab = match d.get("label") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Bool(true)) => "True".into(),
                Some(Value::Number(n)) if n.as_f64() != Some(0.0) => n.to_string(),
                _ => String::new(),
            };
            Some(((x * screen.0 as f64 / iw) as i32, (y * screen.1 as f64 / ih) as i32, lab.chars().take(30).collect()))
        } else {
            None
        }
    });
    let truthy = |v: Option<&Value>| v.filter(|v| match v { Value::String(s) => !s.is_empty(), Value::Null => false,
                                                              Value::Bool(b) => *b, _ => true }).cloned();
    let ans = match truthy(d.get("answer")).or_else(|| truthy(d.get("reply"))) {
        Some(Value::String(s)) => s,
        Some(v) => v.to_string(),
        None if !raw.is_empty() => raw.to_string(),
        None => "I looked but I'm not sure.".into(),
    };
    (ans.trim().to_string(), spot)
}

pub fn screen_answer(j: &ScreenJob) -> ScreenRes {
    let prompt = screen_prompt(&j.prof, j.img.0, j.img.1);
    let raw = ollama_vision(&j.question, std::slice::from_ref(&j.png), &j.model, 240.0, Some(&prompt), Some(json!("json")))?;
    Ok(screen_parse(&raw, j.img, j.screen))
}

impl Companion {
    /// chat_image(q, att): her reply comes back through job_done
    pub fn chat_image(&mut self, now: f64, q: &str, name: &str, data: Vec<u8>) {
        self.chat_line(now, "You", &format!("{q}   [{name}]"));
        let life = self.life_now();
        let subjects = crate::notes::subject_defs(&life).into_iter().map(|d| (d.sid, d.name)).collect();
        let textm = { let m = self.cfg.s("llm_model", ""); if m.is_empty() { "llama3.2:3b".to_string() } else { m } };
        let want = { let v = self.cfg.s("vision_model", ""); if v.is_empty() { brain::text("VISION_PULL").to_string() } else { v } };
        let nb = crate::nbbrain::NbJob {
            sid: None, q: q.into(), mode: "explain".into(), name: String::new(), model: None, web: false, hist: vec![],
            prof: self.user_profile_text(), subject_models: self.cfg.b("subject_models", true),
            online_check: self.cfg.b("online_check", true), llm_model: self.cfg.s("llm_model", ""), web_enabled: false, to_chat: true,
        };
        let job = ShotJob { q: q.into(), data, want, textm, prof: self.user_profile_text(), learned: life["subj_words"].clone(),
                            llm_enabled: self.cfg.b("llm_enabled", true), subjects, nb };
        status_set("Looking at your screenshot...");
        self.jobs.push(crate::brainflow::Job::Shot(Box::new(job)));
        self.set_mood(now, "focus", 6.0);
    }

    /// chat_image's fin
    pub fn shot_finish(&mut self, now: f64, res: ShotRes) {
        status_done();
        match res {
            Err(e) => {
                let msg = if e == "NO_OLLAMA" && !crate::ollama::why().is_empty() {
                    format!("I couldn't look at it: {}.", crate::ollama::why())
                } else if e == "NO_OLLAMA" {
                    "To read screenshots I need the free Ollama app running on your PC (Settings > Smart brain setup). \
Everything stays on your computer.".to_string()
                } else if e.starts_with("NO_VISION") {
                    format!("I need my 'eyes' first: a free vision model ({}, about 3 GB, one time). Say 'get my eyes' and I'll \
download it with a progress bar~", brain::text("VISION_PULL"))
                } else {
                    format!("I couldn't read that screenshot ({e}).")
                };
                self.fox_reply(now, &msg);
            }
            Ok((ans, vm, tm)) => {
                match vm {
                    None => self.fox_reply(now, &ans),
                    Some(vm) => self.fox_reply(now, &format!("{ans}\n\n(read with {vm}{})",
                                                             tm.map(|t| format!(", answered with {t}")).unwrap_or_default())),
                }
                self.set_mood(now, "happy", 2.0);
            }
        }
    }

    /// ask_screen(question, typed=True) once the window side has the screenshot
    pub fn ask_screen_shot(&mut self, png: Vec<u8>, img: (u32, u32), screen: (i32, i32), question: &str) {
        let model = self.cfg.s("vision_model", "qwen2.5vl:3b");
        self.jobs.push(crate::brainflow::Job::Screen(Box::new(ScreenJob {
            question: question.into(), model, prof: self.user_profile_text(), png, img, screen })));
    }

    /// ask_screen's done(): the reply, read out when Talk is set to always, and the arrow to the spot
    pub fn screen_finish(&mut self, now: f64, model: &str, res: ScreenRes) {
        self.screen_busy = false;
        match res {
            Err(e) => {
                let msg = if e == "NO_OLLAMA" && !crate::ollama::why().is_empty() {
                    format!("I couldn't look at it: {}.", crate::ollama::why())
                } else if e == "NO_OLLAMA" {
                    "To look at your screen I need the free Ollama app running (Settings > Smart brain).".to_string()
                } else if e.starts_with("NO_VISION") {
                    format!("I need my 'eyes' first. Open Command Prompt and run:  ollama pull {model}   (about 3 GB, one time).")
                } else {
                    format!("I couldn't read the screen ({e}).")
                };
                self.fox_reply(now, &msg);
            }
            Ok((ans, spot)) => {
                if self.cfg.s("speak_mode", "") == "always" {
                    self.voice_reply_until = self.voice_reply_until.max(crate::voice::mono() + 5.0);
                }
                self.fox_reply(now, &ans);
                if let Some((x, y, lab)) = spot {
                    self.events.push(crate::Ev::Command(format!("show_pointer:{x}:{y}:{lab}")));
                }
            }
        }
        self.events.push(crate::Ev::Command("screen_done".into()));
    }
}
