//! (Rust) "Hey Zenko": is a heard sentence meant for her, and what comes after her name. The listening is ears.rs; the
//! words come from the same offline whisper as the mic button, which writes her name in many ways.

fn dist(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let t = row[j];
            row[j] = (prev + (a[i - 1] != b[j - 1]) as usize).min(row[j] + 1).min(row[j - 1] + 1);
            prev = t;
        }
    }
    row[b.len()]
}

/// how whisper spells her: zenko, senko, zanko, zenco, "zen co", "zen go", xenko, zinko...
fn is_name(w: &str, hello: bool) -> bool {
    const KNOWN: [&str; 12] = ["zenko", "zenco", "senko", "zenkou", "xenko", "zanko", "zinko", "zenkoh", "zengo", "zenka", "zencoh", "zenkos"];
    const NOT: [&str; 12] = ["zero", "send", "sent", "tango", "bingo", "sense", "since", "seco", "second", "zone", "son", "sink"];
    if KNOWN.contains(&w) {
        return true;
    }
    hello && !NOT.contains(&w) && w.starts_with(['z', 's', 'x', 'j', 'g', 'c']) && w.chars().count() >= 4 && w.chars().count() <= 7
        && w.ends_with(['o', 'a', 'u', 'w', 'e', 'h']) && dist(w, "zenko") <= 2
}

/// (word, where it ends in the text)
fn words(heard: &str) -> Vec<(String, usize)> {
    let mut w: Vec<(String, usize)> = vec![];
    let mut cur = String::new();
    for (i, c) in heard.char_indices() {
        if c.is_alphanumeric() {
            cur.extend(c.to_lowercase());
        } else if !cur.is_empty() && c != '\'' && c != '\u{2019}' {
            w.push((std::mem::take(&mut cur), i));
        }
    }
    if !cur.is_empty() {
        w.push((cur, heard.len()));
    }
    w
}

fn after(heard: &str, at: usize) -> String {
    heard[at..].trim_start_matches(|c: char| !c.is_alphanumeric()).trim().to_string()
}

/// Some(what comes after "Hey Zenko", "" when nothing does), None when she wasn't called
pub fn called(heard: &str) -> Option<String> {
    let w = words(heard);
    for i in 0..w.len().min(5) {
        let hello = i > 0 && matches!(w[i - 1].0.as_str(), "hey" | "hi" | "hay" | "ok" | "okay" | "hello" | "yo" | "hei" | "ey" | "heya" | "a" | "kon");
        let name = if is_name(&w[i].0, hello) { Some(i) } else {
            w.get(i + 1).filter(|n| hello && n.0.len() <= 3 && is_name(&format!("{}{}", w[i].0, n.0), true)).map(|_| i + 1)
        };
        // without a hello only her name as the very first word counts
        if let Some(k) = name.filter(|_| hello || i == 0) {
            return Some(after(heard, w[k].1));
        }
    }
    None
}

/// whisper hears "Hey Manko" unless it is told the name first, and told the name it hears it in plain noise too.
/// So a call counts only when the same sound read without the hint is a sentence of about that length
pub fn sure(hinted: &str, plain: &str) -> Option<String> {
    let n = |s: &str| s.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '\u{2019}').filter(|w| !w.is_empty()).count();
    called(hinted)?;
    if let Some(r) = called(plain) {
        return Some(r);
    }
    if n(plain) * 2 < n(hinted) {
        return None;
    }
    let w = words(plain);
    let hello = |i: usize| i > 0 && matches!(w[i - 1].0.as_str(), "hey" | "hi" | "hay" | "okay" | "ok" | "hello" | "a");
    let i = (0..w.len().min(3)).find(|&i| dist(&w[i].0, "zenko") <= 2 || (hello(i) && w[i].0.len() >= 4 && dist(&w[i].0, "zenko") <= 3))?;
    Some(after(plain, w[i].1))
}

/// what whisper is told before it listens for her
pub const HINT: &str = "Hey Zenko, start a session. Hey Zenko, how are you?";

/// the microphone's 0.1 s pieces cut into sentences: a little before the first loud one up to a second of quiet
#[derive(Default)]
pub struct Cutter {
    n: u64,
    floor: f64,
    before: std::collections::VecDeque<Vec<u8>>,
    cur: Vec<u8>,
    on: bool,
    loud: u32,
    quiet: u32,
    /// it went on too long to be a request: wait for silence
    skip: bool,
}

/// pieces of a sentence kept at most (12 s)
const LONG: usize = 12 * 32000;

impl Cutter {
    pub fn feed(&mut self, data: &[u8]) -> Option<Vec<u8>> {
        let a: Vec<f64> = data.chunks_exact(2).step_by(4).map(|c| i16::from_le_bytes([c[0], c[1]]) as f64).collect();
        if a.is_empty() {
            return None;
        }
        let rms = (a.iter().map(|v| v * v).sum::<f64>() / a.len() as f64).sqrt();
        self.n += 1;
        if self.n <= 3 {
            self.floor += rms / 3.0;
            return None;
        }
        let loud = rms > (self.floor * 2.6).max(380.0);
        // steady noise (a fan, rain) becomes the new quiet within a minute
        self.floor = if loud { self.floor * 0.997 + rms.min(self.floor * 4.0 + 40.0) * 0.003 } else { self.floor * 0.97 + rms * 0.03 };
        if loud {
            (self.loud, self.quiet) = (self.loud + 1, 0);
        } else {
            self.quiet += 1;
        }
        if !self.on {
            if self.quiet >= 3 {
                self.loud = 0;
            }
            self.before.push_back(data.to_vec());
            while self.before.len() > 6 {
                self.before.pop_front();
            }
            if self.loud >= 2 {
                self.on = true;
                self.cur = self.before.drain(..).flatten().collect();
            }
            return None;
        }
        if !self.skip {
            self.cur.extend_from_slice(data);
        }
        if self.quiet >= 9 {
            let (loud, skip) = (self.loud, self.skip);
            let c = std::mem::take(&mut self.cur);
            (self.on, self.skip, self.loud) = (false, false, 0);
            return (loud >= 4 && !skip).then_some(c);
        }
        if self.cur.len() > LONG {
            // a film or a lesson: nobody asks for that long
            self.skip = true;
            self.cur.clear();
        }
        None
    }

    /// she talks, or something else has the microphone: what was heard so far is dropped
    pub fn clear(&mut self) {
        (self.on, self.skip, self.loud, self.quiet) = (false, false, 0, 0);
        self.cur.clear();
        self.before.clear();
    }
}

/// "Hey Zenko, stop listening"
pub fn stops(rest: &str) -> bool {
    let r = rest.to_lowercase();
    let r = r.trim_matches(|c: char| !c.is_alphanumeric());
    matches!(r, "stop listening" | "stop listening to me" | "don't listen" | "don't listen anymore" | "turn off listening" | "turn off hey zenko" | "turn off the microphone" | "go deaf")
}
