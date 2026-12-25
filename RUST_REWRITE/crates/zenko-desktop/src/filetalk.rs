//! What the chat does with a whole file (zenko.py deadline_route's "summarise that file" + summarise_offline, and
//! nb_cards_from_file): a summary of the last file you dropped on her, flashcards from a notes file you pick. The
//! work runs on a background thread as brainflow `Job`s.

use crate::Companion;
use crate::brain::{self, ollama_json};
use crate::zblink::{sentences, summarise_extract};
use serde_json::json;

#[derive(Clone, Debug)]
pub struct SumJob {
    pub name: String,
    pub body: String,
    /// the chat model, or None with the smart brain off
    pub model: Option<String>,
    pub profile: String,
}

#[derive(Clone, Debug)]
pub struct CardsJob {
    pub path: std::path::PathBuf,
    /// "" = work the subject out from the file
    pub sid: String,
    pub model: Option<String>,
    pub vision: String,
    pub life: serde_json::Value,
}

/// (subject id or "", cards, file name)
pub type CardsRes = Result<(String, Vec<(String, String)>, String), String>;

/// summarise_offline(name, body): the key points without the smart brain
pub fn summarise_offline(name: &str, body: &str) -> String {
    let re = |p: &str| regex::Regex::new(p).unwrap();
    let text: String = body.chars().take(60000).collect();
    let text = re(r"[ \t]*\n[ \t]*\n\s*").replace_all(&text, ". ").into_owned();
    // "\n(?=[A-Z0-9\u{2022}\-*])" -> ". ": the line's first character is kept
    let text = re(r"\n([A-Z0-9\u{2022}\-*])").replace_all(&text, ". $1").replace('\n', " ");
    let text = re(r"\.\s*\.").replace_all(&text, ".").into_owned();
    let sents = sentences(&text);
    let k = (sents.len() / 8 + 1).max(1);
    let docs: Vec<(String, String)> = sents.chunks(k).map(|c| (name.to_string(), c.join(" "))).collect();
    let pts = summarise_extract(name, &docs, 7, 1300);
    let out: Vec<String> = sentences(&pts).iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(7).collect();
    if pts.is_empty() || out.is_empty() {
        return format!("I read \u{201c}{name}\u{201d} but couldn't find much to summarise.");
    }
    format!("Kon! The key points of \u{201c}{name}\u{201d}:\n{}", out.iter().map(|x| format!("\u{2022} {x}")).collect::<Vec<_>>().join("\n"))
}

pub fn sum_job(j: &SumJob) -> Result<String, String> {
    let names = j.model.as_ref().and_then(|_| brain::ollama_models()).unwrap_or_default();
    let Some(want) = j.model.as_ref().filter(|_| !names.is_empty()) else { return Ok(summarise_offline(&j.name, &j.body)) };
    let model = if names.contains(want) { want.clone() } else { names[0].clone() };
    let r = ollama_json("/api/chat", Some(json!({"model": model, "stream": false, "options": {"num_predict": 500}, "messages": [
        {"role": "system", "content": format!("Summarise this document in 5-8 short bullet points. {}", j.profile)},
        {"role": "user", "content": j.body.chars().take(8000).collect::<String>()}]})), 240.0);
    // (zenko.py shows the error; her own key points are more use than that)
    Ok(match r.ok().and_then(|v| v["message"]["content"].as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()) {
        Some(s) => s,
        None => summarise_offline(&j.name, &j.body),
    })
}

pub fn cards_job(j: &CardsJob) -> CardsRes {
    let name = j.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (text, _) = crate::files::read_any_file(&j.path, &j.vision)?;
    if text.trim().is_empty() {
        return Err("empty".into());
    }
    let sid = if !j.sid.is_empty() { j.sid.clone() } else {
        let probe = format!("{name} {}", text.chars().take(3000).collect::<String>());
        crate::watch::classify_subject(&probe, &j.life["subj_words"]).0.unwrap_or_default()
    };
    let subj = if sid.is_empty() { "study".to_string() } else { crate::notes::subject_name(&sid, &j.life, false) };
    Ok((sid, crate::sources::cards_from_text(&text, j.model.as_deref(), &subj), name))
}

impl Companion {
    fn chat_model(&self) -> Option<String> {
        self.cfg.b("llm_enabled", true).then(|| {
            let m = self.cfg.s("llm_model", "");
            if m.is_empty() { "llama3.2:3b".into() } else { m }
        })
    }

    /// "summarise that file" (and a dropped file with no dates in it)
    pub fn summarise_file(&mut self, now: f64) {
        let Some((name, body)) = self.last_file.clone() else {
            self.fox_reply(now, "Drop a file on me first.");
            return;
        };
        let j = SumJob { name, body, model: self.chat_model(), profile: self.user_profile_text() };
        self.jobs.push(crate::brainflow::Job::Sum(Box::new(j)));
    }

    /// nb_cards_from_file(sid) once the file is picked
    pub fn cards_from_file(&mut self, path: std::path::PathBuf, sid: &str) {
        self.say("Reading your notes~ making flashcards...", 6.0);
        let vision = self.cfg.s("vision_model", "");
        let j = CardsJob { path, sid: sid.into(), model: self.chat_model(), vision, life: self.life_now() };
        self.jobs.push(crate::brainflow::Job::Cards(Box::new(j)));
    }

    pub fn cards_file_done(&mut self, now: f64, r: CardsRes) {
        match r {
            Err(e) => self.fox_reply(now, &format!("Uu~ I couldn't read that file ({e}).")),
            Ok((sid, cards, name)) => self.nb_save_cards(now, &sid, &cards, &name),
        }
    }
}
