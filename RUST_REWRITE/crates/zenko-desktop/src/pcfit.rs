//! (Rust) The brain that fits this PC: what the PC has (memory, graphics card, free disk), the newest model it can run
//! comfortably, its download, a speed test afterwards and a smaller or bigger one when the test says so.
use crate::Companion;
use serde_json::{Value, json};
use std::sync::RwLock;

const GB: f64 = 1_073_741_824.0;

/// what the PC has, in bytes
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pc {
    pub ram: f64,
    pub free: f64,
    pub cores: usize,
    /// the best graphics card with memory of its own
    pub gpu: Option<(String, f64)>,
    /// free space on the disk the models go on
    pub disk: f64,
}

pub struct Model {
    pub name: &'static str,
    /// the download, in GB (also what it takes on the disk)
    pub gb: f64,
    /// memory it uses while it answers
    pub mem: f64,
    pub about: &'static str,
}

/// smallest to biggest; they all read text and pictures
pub const MODELS: [Model; 4] = [
    Model { name: "qwen3.5:0.8b", gb: 1.0, mem: 2.0, about: "tiny and quick, for a PC with little memory" },
    Model { name: "qwen3.5:2b", gb: 2.7, mem: 3.5, about: "small, for 8 GB of memory" },
    Model { name: "qwen3.5:4b", gb: 3.4, mem: 5.0, about: "smart and still comfortable on a laptop" },
    Model { name: "qwen3.5:9b", gb: 6.6, mem: 8.5, about: "the smartest one, for a graphics card with 8 GB" },
];
/// finds passages by what they mean
pub const EMBED: &str = "qwen3-embedding:0.6b";
pub const EMBED_GB: f64 = 0.64;
/// what stays free on the disk
const SPARE_GB: f64 = 3.0;

pub fn model(name: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.name == name)
}

/// a download resumes and the files are shared, so a model that is already here costs nothing
pub fn has(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n == name || n.strip_suffix(":latest") == Some(name))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub model: &'static str,
    /// one or two sentences: why this one
    pub why: String,
    /// something to do first ("" when it's all fine)
    pub warn: String,
}

pub fn gb(b: f64) -> f64 {
    b / GB
}

/// the model for this PC; None when not even the smallest fits on the disk
pub fn choose(pc: &Pc) -> Option<Choice> {
    let (ram, disk) = (gb(pc.ram), gb(pc.disk));
    let card = pc.gpu.as_ref().filter(|g| gb(g.1) >= 7.4);
    let small_card = pc.gpu.as_ref().filter(|g| gb(g.1) >= 3.6);
    let (mut i, mut why) = if card.is_some() && ram >= 11.0 {
        (3, format!("your {} has {:.0} GB of its own memory, so the smartest one runs fast", card.unwrap().0, gb(card.unwrap().1)))
    } else if ram >= 11.0 {
        (2, match small_card {
            Some(g) => format!("it fits your {:.0} GB of memory and your {} helps it along", ram.round(), g.0),
            None => format!("it fits your {:.0} GB of memory and leaves room for your other programs", ram.round()),
        })
    } else if ram >= 6.5 {
        (1, format!("it fits your {:.0} GB of memory", ram.round()))
    } else {
        (0, format!("your PC has {:.0} GB of memory, so a small one is best", ram.round().max(1.0)))
    };
    if i == 2 && pc.cores > 0 && pc.cores < 4 && small_card.is_none() {
        (i, why) = (1, "your processor is small, and this one still answers quickly on it".into());
    }
    let fits = |k: usize| disk >= MODELS[k].gb + EMBED_GB + SPARE_GB;
    if !fits(i) {
        let want = i;
        while !fits(i) {
            if i == 0 {
                return None;
            }
            i -= 1;
        }
        why = format!("there is only {disk:.0} GB free on your disk. With {:.0} GB free I'd take the bigger {}",
                      (MODELS[want].gb + EMBED_GB + SPARE_GB).ceil(), MODELS[want].name);
    }
    let warn = if i < 3 && pc.free > 0.0 && gb(pc.free) < MODELS[i].mem {
        format!("Only {:.1} GB of memory is free right now. Close a few big programs (browser tabs, games) before you ask me things.", gb(pc.free))
    } else { String::new() };
    Some(Choice { model: MODELS[i].name, why, warn })
}

/// "16 GB memory (9.2 free), 8 cores, no graphics card with its own memory, 212 GB free on the disk"
pub fn pc_text(pc: &Pc) -> String {
    let g = match &pc.gpu {
        Some((n, v)) => format!("{n} with {:.0} GB", gb(*v)),
        None => "no separate graphics card".into(),
    };
    format!("{:.0} GB memory ({:.1} GB free now) \u{b7} {} processor threads \u{b7} {g} \u{b7} {:.0} GB free on the disk",
            gb(pc.ram).round(), gb(pc.free), pc.cores, gb(pc.disk))
}

/// graphics that borrow the PC's own memory say they have some, but it isn't extra
pub fn is_integrated(name: &str) -> bool {
    let n = name.to_lowercase();
    if n.contains("nvidia") || n.contains("geforce") || n.contains("quadro") || n.contains("rtx") || n.contains(" rx ") {
        return false;
    }
    n.contains("uhd") || n.contains("iris") || n.contains("hd graphics") || n.contains("intel(r) graphics") || n.contains("basic")
        || n.contains("adreno") || n.contains("virtual") || n.contains("remote") || n.contains("parsec")
        || (n.contains("arc") && !regex::Regex::new(r"\b[ab]\d{3}").unwrap().is_match(&n))
        || (n.contains("radeon") && (n.contains("graphics") || n.contains("vega")))
}

/// the best card among (name, bytes of its own memory)
pub fn best_gpu(cards: &[(String, f64)]) -> Option<(String, f64)> {
    cards.iter().filter(|c| !is_integrated(&c.0) && c.1 >= 2.0 * GB).max_by(|a, b| a.1.total_cmp(&b.1)).cloned()
}

// ---- asked from the window side ------------------------------------------------------------------------------------
static READ: RwLock<Option<fn() -> Pc>> = RwLock::new(None);

/// the app gives the function that looks at the real PC
pub fn set_reader(f: fn() -> Pc) {
    *READ.write().unwrap() = Some(f);
}

pub fn read() -> Option<Pc> {
    let f = *READ.read().unwrap();
    f.map(|f| f())
}

/// tokens per second of a short answer (the model stays loaded after it)
pub fn speed(model: &str) -> Result<f64, String> {
    let p = json!({"model": model, "stream": false, "keep_alive": "15m",
                   "messages": [{"role": "user", "content": "In three sentences, explain to a student how an enzyme speeds up a reaction."}],
                   "options": {"temperature": 0.2, "num_predict": 90}});
    let j = crate::ollama::chat(p, 300.0)?;
    let (n, d) = (j["eval_count"].as_f64().unwrap_or(0.0), j["eval_duration"].as_f64().unwrap_or(0.0));
    if n < 1.0 || d <= 0.0 { Err("it gave no answer".into()) } else { Ok(n / (d / 1e9)) }
}

/// what the speed means: (words, a better model for this PC)
pub fn verdict(name: &str, tps: f64, pc: Option<&Pc>) -> (String, Option<&'static str>) {
    let i = MODELS.iter().position(|m| m.name == name);
    let words = format!("about {} words a second", (tps * 0.75).round().max(1.0));
    let roomy = |k: usize| pc.is_some_and(|p| gb(p.ram) >= if k == 3 { 15.0 } else { 7.0 } && gb(p.disk) >= MODELS[k].gb + SPARE_GB);
    match i {
        Some(i) if tps < 3.5 && i > 0 => (format!("{words}, which is slow"), Some(MODELS[i - 1].name)),
        Some(i) if tps > 22.0 && i < 3 && roomy(i + 1) => (format!("{words}, which is fast"), Some(MODELS[i + 1].name)),
        _ => (words, None),
    }
}

/// the one-click setup's state
#[derive(Clone, Debug, Default)]
pub struct Setup {
    /// still to download, first to last
    pub queue: Vec<String>,
    /// the chat model it is for
    pub want: String,
    /// what the window says
    pub note: String,
    pub testing: bool,
    /// a model that would suit better, offered after the speed test
    pub offer: Option<String>,
}

impl Companion {
    pub fn brain_model(&self) -> String {
        let m = self.cfg.s("llm_model", "");
        if m.is_empty() { "llama3.2:3b".into() } else { m }
    }

    /// one click: downloads what isn't here yet (the chat model, then the one that searches by meaning)
    pub fn brain_setup(&mut self, now: f64, name: &str, have: &[String]) {
        if crate::pull::get().is_some_and(|p| p.end.is_none()) {
            let s = format!("I'm already downloading: {}", crate::pull::pull_text(crate::unix_now()));
            self.smart.setup.note = s.clone();
            self.say(&s, 6.0);
            return;
        }
        let mut q: Vec<String> = [name, EMBED].iter().filter(|n| !has(have, n)).map(|n| n.to_string()).collect();
        self.smart.setup = Setup { want: name.into(), ..Default::default() };
        if has(have, name) {
            self.brain_use(name);
        }
        if q.is_empty() {
            self.smart.setup.note = "Everything is here already. Testing how fast it is on this PC...".into();
            self.brain_speed(name);
            return;
        }
        let first = q.remove(0);
        self.smart.setup.queue = q;
        self.brain_pull(now, &first);
    }

    /// the model for chat and for pictures
    pub fn brain_use(&mut self, name: &str) {
        let eyes = model(name).is_some();
        crate::update_config(&mut self.cfg, |v| {
            v["llm_model"] = json!(name);
            if eyes {
                v["vision_model"] = json!(name);
            }
        });
    }

    pub fn brain_speed(&mut self, name: &str) {
        if !self.smart.setup.testing {
            self.smart.setup.testing = true;
            self.jobs.push(crate::brainflow::Job::Smart(Box::new(crate::smart::SmartJob::Speed(name.into()))));
        }
    }

    /// a download of the setup ended: the next one, or the speed test. True when the setup has said what there is to say
    pub fn setup_pulled(&mut self, now: f64, name: &str, err: Option<&str>) -> bool {
        if self.smart.setup.want.is_empty() {
            return false;
        }
        let want = self.smart.setup.want.clone();
        if let Some(e) = err {
            if name == want {
                self.smart.setup.queue.clear();
                self.smart.setup.note = format!("The download stopped: {e}. Press the button again and it carries on from where it was.");
                self.smart.setup.want.clear();
                return false;
            }
            self.smart.setup.note = format!("{want} is ready. The small one that searches by meaning didn't download ({e}), so searching uses words for now.");
        } else if name == want {
            self.brain_use(&want);
        }
        if let Some(n) = (!self.smart.setup.queue.is_empty()).then(|| self.smart.setup.queue.remove(0)) {
            self.brain_pull(now, &n);
            return true;
        }
        self.smart.setup.want.clear();
        if name == EMBED && err.is_none() {
            self.recall_refresh(true);
        }
        self.brain_speed(&want);
        true
    }

    pub(crate) fn speed_done(&mut self, name: &str, r: Result<f64, String>) {
        self.smart.setup.testing = false;
        let (note, offer) = match r {
            Ok(t) => {
                let (w, other) = verdict(name, t, read().as_ref());
                self.smart.tps = t;
                let more = match other {
                    Some(o) if model(o).is_some_and(|m| m.gb < model(name).map_or(0.0, |x| x.gb)) => format!(" The smaller {o} would answer quicker."),
                    Some(o) => format!(" Your PC could run the smarter {o} too."),
                    None => String::new(),
                };
                (format!("{name} works! It writes {w} on this PC.{more}"), other.map(String::from))
            }
            Err(e) => (format!("{name} is here but couldn't answer: {e}"), None),
        };
        self.smart.setup.note = note.clone();
        self.smart.setup.offer = offer;
        self.say(&format!("Kon! {note}"), 12.0);
    }
}

/// what Ollama says it has for the window's list: (name, GB)
pub fn installed(tags: &Value) -> Vec<(String, f64)> {
    tags["models"].as_array().into_iter().flatten()
        .filter_map(|m| Some((m["name"].as_str()?.to_string(), m["size"].as_f64().unwrap_or(0.0) / 1e9))).collect()
}
