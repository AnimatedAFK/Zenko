//! The study guides (new in the Rust app): the first tab of every subject's study book. Every page is a section of a
//! text file in data/french or data/guides, made of small blocks (flowcharts, timelines, graphs, labelled figures,
//! cycles, mind maps, tables...) that this file lays out and draws on one tall canvas, in the subject's own look.
//!
//! The text format: `# id | kanji | Title | Group | subtitle` starts a page, `@kind argument` starts a block, the
//! lines under it are its rows. `{m:le}` colours a word (m blue, f pink, v green ... `{w:}` is a mistake, struck
//! through); `$\\frac{a}{b}$` is a formula (guide/maths.rs); in a verb form `parl-ons` the part after the hyphen is
//! the ending. The blocks for figures, graphs and formulas are in guide/fig.rs.

mod fig;
mod maths;

use crate::theme::Theme;
use crate::tkcanvas::Canvas;
use crate::ui::{Font, Fonts};
use maths::{MBox, Op, Setter};
use std::collections::HashSet;
use std::sync::OnceLock;
use zenko_art::palette::mixhex;

const SRC: [(&str, &str); 11] = [
    ("french", include_str!("../data/french/1_basics.txt")), ("french", include_str!("../data/french/2_verbs.txt")),
    ("french", include_str!("../data/french/3_sentences.txt")), ("french", include_str!("../data/french/4_words.txt")),
    ("french", include_str!("../data/french/5_exam.txt")),
    ("bio", include_str!("../data/guides/bio.txt")), ("chem", include_str!("../data/guides/chem.txt")),
    ("math", include_str!("../data/guides/math.txt")), ("psych", include_str!("../data/guides/psych.txt")),
    ("english", include_str!("../data/guides/english.txt")), ("bible", include_str!("../data/guides/bible.txt"))];

/// a subject's look: its name on the tab, its accent, how round its boxes are and what Zenko says beside the pages
pub struct Style {
    pub book: &'static str,
    pub name: &'static str,
    accent: &'static str,
    round: f64,
    pub hello: &'static str,
    pub note: &'static str,
    pub try_: &'static str,
}

const NOTE: &str = "Test me covers answers, labels and formulas: click one to check it. Quick checks are always covered.";

pub const STYLES: [Style; 7] = [
    Style { book: "french", name: "French", accent: "", round: 1.0,
            hello: "Bonjour~ Pick a page below. Read it, press Test me, then say it out loud with me!",
            note: "Same colours on every page. Click a loudspeaker to hear it. Test me covers the answers: click one to check it.",
            try_: "Try one French or English word, like \u{201c}negative\u{201d}, \u{201c}weather\u{201d} or \u{201c}aller\u{201d}." },
    Style { book: "bio", name: "Biology", accent: "#8fdc9a", round: 1.7,
            hello: "Kon! My field notebook is open. Pick a page, then press Test me and label the drawings from memory!",
            note: NOTE, try_: "Try one word, like \u{201c}enzyme\u{201d}, \u{201c}mitosis\u{201d} or \u{201c}ATP\u{201d}." },
    Style { book: "chem", name: "Chemistry", accent: "#76c8ff", round: -1.0,
            hello: "Goggles on~ Every page has a map or a graph. Learn the picture first, the words follow!",
            note: NOTE, try_: "Try one word, like \u{201c}entropy\u{201d}, \u{201c}buffer\u{201d} or \u{201c}alkene\u{201d}." },
    Style { book: "math", name: "Maths", accent: "#f2cf6b", round: 0.25,
            hello: "Chalk ready! Look at the graph, cover the formula with Test me, then try the worked steps yourself.",
            note: NOTE, try_: "Try one word, like \u{201c}derivative\u{201d}, \u{201c}normal\u{201d} or \u{201c}sequence\u{201d}." },
    Style { book: "psych", name: "Psychology", accent: "#c9a4ff", round: 2.2,
            hello: "Kon~ Studies are cards here: name one, say what they did and found, then open it to check!",
            note: NOTE, try_: "Try one word, like \u{201c}memory\u{201d}, \u{201c}Asch\u{201d} or \u{201c}bias\u{201d}." },
    Style { book: "english", name: "English", accent: "#ffa27a", round: 0.0,
            hello: "Quill out! Read the marked-up passages first: that is what your own page should look like.",
            note: NOTE, try_: "Try one word, like \u{201c}tone\u{201d}, \u{201c}advert\u{201d} or \u{201c}thesis\u{201d}." },
    Style { book: "bible", name: "Bible", accent: "#e9c274", round: 1.4,
            hello: "Peace be with you. Pick a picture page, or open the page of the book you are reading.",
            note: "Test me covers the answers: click one to check it. Click a verse or a chapter to open it.",
            try_: "Try one word, like \u{201c}covenant\u{201d}, \u{201c}Paul\u{201d} or \u{201c}Passover\u{201d}." },
];

pub fn style(book: &str) -> &'static Style {
    STYLES.iter().find(|s| s.book == book).unwrap_or(&STYLES[0])
}

pub fn has(book: &str) -> bool {
    STYLES.iter().any(|s| s.book == book)
}

#[derive(Debug, Clone)]
pub struct Block {
    pub kind: String,
    pub arg: String,
    pub rows: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Page {
    pub book: &'static str,
    pub id: String,
    pub kanji: String,
    pub title: String,
    pub group: String,
    pub sub: String,
    pub blocks: Vec<Block>,
}

pub const KINDS: [&str; 41] = ["h", "p", "tip", "warn", "table", "steps", "tiles", "swap", "tree", "timeline", "mind", "cards",
                               "conj", "boot", "house", "clocks", "scale", "pos", "sheet", "vocab", "ex", "stim", "bars", "verbs",
                               // guide/fig.rs
                               "list", "fig", "plot", "cycle", "net", "orb", "ptab", "math", "work", "venn", "pyramid", "annot", "study",
                               "qa", "keys", "refs", "chapters"];

/// TeX names the pages may use, as the letters they stand for
fn tex(s: &str) -> String {
    const T: [(&str, &str); 46] = [
        ("times", "×"), ("div", "÷"), ("cdot", "·"), ("pm", "±"), ("mp", "∓"), ("left", ""), ("right", ""), ("approx", "≈"), ("neq", "≠"),
        ("leq", "≤"), ("geq", "≥"), ("le", "≤"), ("ge", "≥"), ("to", "→"), ("infty", "∞"), ("degree", "°"), ("circ", "°"), ("in", "∈"),
        ("cup", "∪"), ("cap", "∩"), ("therefore", "∴"), ("rightarrow", "→"), ("implies", "⇒"), ("alpha", "α"), ("beta", "β"), ("gamma", "γ"),
        ("delta", "δ"), ("Delta", "Δ"), ("theta", "θ"), ("lambda", "λ"), ("mu", "μ"), ("pi", "π"), ("rho", "ρ"), ("sigma", "σ"), ("Sigma", "Σ"),
        ("phi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("Psi", "Ψ"), ("omega", "ω"), ("rightleftharpoons", "⇌"), ("epsilon", "ε"), ("propto", "∝"), ("prime", "′"), ("mid", " ǀ "), ("qquad", "\\quad\\quad ")];
    let mut out = String::new();
    let s = s.replace("\\left(", "\\br{").replace("\\right)", "}");
    let mut it = s.split('\\');
    out.push_str(it.next().unwrap_or(""));
    for part in it {
        let n = part.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(part.len());
        match T.iter().find(|t| t.0 == &part[..n]) {
            Some(t) => {
                out.push_str(t.1);
                out.push_str(part[n..].strip_prefix(' ').unwrap_or(&part[n..]));
            }
            None => {
                out.push('\\');
                out.push_str(part);
            }
        }
    }
    out
}

fn parse(book: &'static str, src: &str, out: &mut Vec<Page>) {
    for line in src.lines() {
        let l = line.trim_end();
        if let Some(h) = l.strip_prefix("# ") {
            let p = cells(h);
            let g = |i: usize| p.get(i).cloned().unwrap_or_default();
            out.push(Page { book, id: g(0), kanji: g(1), title: g(2), group: g(3), sub: g(4), blocks: vec![] });
        } else if let Some(b) = l.strip_prefix('@') {
            let (k, a) = b.split_once(' ').unwrap_or((b, ""));
            if let Some(p) = out.last_mut() {
                p.blocks.push(Block { kind: k.into(), arg: a.trim().into(), rows: vec![] });
            }
        } else if !l.trim().is_empty()
            && let Some(b) = out.last_mut().and_then(|p| p.blocks.last_mut()) {
            let mut r = l.trim().to_string();
            // (every worked line of the maths book is maths)
            if r.contains(['\\', '^']) || (book == "math" && b.kind == "work") {
                // a worked line that is all maths needs no dollar signs
                let (a, note) = r.split_once('|').map(|(a, n)| (a.trim(), format!(" | {}", n.trim()))).unwrap_or((r.as_str(), String::new()));
                if b.kind == "work" && !b.rows.is_empty() && !a.contains('$') && (book == "math" || a.contains(['\\', '^'])) {
                    r = format!("${a}${note}");
                }
                r = tex(&r);
            }
            b.rows.push(r);
        }
    }
}

/// data/guides/bible_books.txt, one short entry for each of the 66 books, written out as pages: `= code | kanji |
/// theme`, then `w who | when`, `c` the chapters (`letter from-to title ; ...`), `i` ideas (`letter Idea, detail ; ...`),
/// `v` verses (`1:1 text ;; ...`), `b` its place in the whole story, `q question | answer`
fn bible_books(src: &str) -> String {
    let mut out = String::new();
    let mut qs = String::new();
    let (mut name, mut n) = ("", 0);
    // `c text ; c text`: its letter, and the rest
    let parts = |s: &'static str| s.split(" ; ").filter_map(|x| x.trim().split_once(' ')).collect::<Vec<_>>();
    let src: &'static str = Box::leak(src.to_string().into_boxed_str());
    for l in src.lines().chain(["="]) {
        let (k, v) = l.split_once(' ').unwrap_or((l, ""));
        match k {
            "=" => {
                if !qs.is_empty() {
                    out += &format!("@qa\n{}", std::mem::take(&mut qs));
                }
                let c = cells(v);
                if let Some(i) = (0..crate::bible::n_books()).find(|&i| crate::bible::book(i).0 == c[0]) {
                    let b = crate::bible::book(i);
                    (name, n) = (b.1, b.2);
                    out += &format!("# b_{} | {} | {} | {} | {}\n", b.0, c[1], b.1, b.4, c[2]);
                }
            }
            "w" => {
                let c = cells(v);
                out += &format!("@cards 2\ns | Written by | {}\na | When | {}\n", c[0], c[1]);
            }
            "c" => {
                out += &format!("@chapters {n} {name}\n");
                for (c, x) in parts(v) {
                    let (r, title) = x.split_once(' ').unwrap_or((x, ""));
                    out += &format!("{c} | {r} | {title}\n");
                }
            }
            "i" => {
                out += &format!("@mind {name}\n");
                for (c, x) in parts(v) {
                    let (a, b) = x.split_once(", ").unwrap_or((x, ""));
                    out += &format!("{c} | {a} | {b}\n");
                }
            }
            "v" => {
                out += "@refs Verses to know: click one to open it\n";
                for x in v.split(" ;; ") {
                    let (r, t) = x.split_once(' ').unwrap_or((x, ""));
                    out += &format!("{} {r} | {t}\n", if name == "Psalms" { "Psalm" } else { name });
                }
            }
            "b" => out += &format!("@tip In the whole story\n{v}\n"),
            "q" => qs += &format!("{v}\n"),
            _ => {}
        }
    }
    out
}

pub fn pages() -> &'static Vec<Page> {
    static P: OnceLock<Vec<Page>> = OnceLock::new();
    P.get_or_init(|| {
        let mut v = vec![];
        for (book, s) in SRC {
            parse(book, s, &mut v);
        }
        parse("bible", &bible_books(include_str!("../data/guides/bible_books.txt")), &mut v);
        v
    })
}

/// one book's pages, in order
pub fn of(book: &str) -> Vec<&'static Page> {
    pages().iter().filter(|p| p.book == book).collect()
}

/// a page of `book`; its first page when there's no such id
pub fn page(book: &str, id: &str) -> &'static Page {
    pages().iter().find(|p| p.book == book && p.id == id).or_else(|| pages().iter().find(|p| p.book == book)).unwrap_or(&pages()[0])
}

/// the page before / after, going round at the ends
pub fn step(book: &str, id: &str, by: i32) -> &'static str {
    let ps = of(book);
    let i = ps.iter().position(|p| p.id == id).unwrap_or(0) as i32;
    &ps[(i + by).rem_euclid(ps.len() as i32) as usize].id
}

fn cells(s: &str) -> Vec<String> {
    s.split('|').map(|c| c.trim().to_string()).collect()
}

/// the colour letters, their colour and what they stand for: the same on every page
pub const COLOURS: [(char, &str, &str); 12] = [
    ('m', "#6fa8ff", "masculine"),
    ('f', "#ff86bd", "feminine"),
    ('l', "#b9b4ff", "plural"),
    ('s', "#f0c96a", "subject (who)"),
    ('v', "#5fd39a", "verb"),
    ('a', "#ff9a4d", "helper verb"),
    ('e', "#ff6b7d", "ending that changes"),
    ('n', "#c77bff", "negative"),
    ('o', "#4fd8ea", "object / pronoun"),
    ('p', "#c3e06a", "preposition / link"),
    ('t', "#d9b38c", "time word"),
    ('k', "", "key word"),
];

fn colour(c: char, th: &Theme) -> String {
    match c {
        'w' => th.bad.clone(),
        'g' => th.grey.clone(),
        _ => COLOURS.iter().find(|x| x.0 == c).filter(|x| !x.1.is_empty()).map(|x| x.1.to_string()).unwrap_or_else(|| th.ink.clone()),
    }
}

/// the colour a letter stands for on every page
pub fn ink(c: char, th: &Theme) -> String {
    colour(c, th)
}

/// a run of text in one colour ('\0' = the plain ink)
type Seg = (String, char);

fn segs(s: &str) -> Vec<Seg> {
    let mut out: Vec<Seg> = vec![];
    let ch: Vec<char> = s.chars().collect();
    // (a formula's or a script's own braces don't end the colour)
    let (mut i, mut cur, mut plain, mut deep) = (0, '\0', String::new(), 0);
    while i < ch.len() {
        if cur == '\0' && ch[i] == '{' && i + 2 < ch.len() && ch[i + 1].is_ascii_lowercase() && ch[i + 2] == ':' {
            if !plain.is_empty() {
                out.push((std::mem::take(&mut plain), '\0'));
            }
            cur = ch[i + 1];
            i += 3;
            continue;
        }
        if cur != '\0' && ch[i] == '{' {
            deep += 1;
        } else if cur != '\0' && ch[i] == '}' && deep > 0 {
            deep -= 1;
        } else if cur != '\0' && ch[i] == '}' {
            out.push((std::mem::take(&mut plain), cur));
            cur = '\0';
            i += 1;
            continue;
        }
        plain.push(ch[i]);
        i += 1;
    }
    if !plain.is_empty() {
        out.push((plain, cur));
    }
    out
}

/// the words alone, without the colour marks (for the search, the voice and the flashcards)
pub fn plain(s: &str) -> String {
    let t = coded(s);
    if !t.contains(['$', '^', '_']) {
        return t;
    }
    t.split('$').enumerate().map(|(i, x)| if i % 2 == 1 { maths::flat(x) } else { x.replace("^{", "^").replace("_{", "").replace('}', "") }).collect()
}

/// without the colour marks, but with the formulas as they are written
fn coded(s: &str) -> String {
    segs(s).into_iter().map(|x| x.0).collect()
}

/// lower case without accents: "ete" finds "été"
pub fn fold(s: &str) -> String {
    s.to_lowercase().chars().flat_map(|c| match c {
        'à' | 'â' | 'ä' => vec!['a'],
        'é' | 'è' | 'ê' | 'ë' => vec!['e'],
        'î' | 'ï' => vec!['i'],
        'ô' | 'ö' => vec!['o'],
        'ù' | 'û' | 'ü' => vec!['u'],
        'ç' => vec!['c'],
        'œ' => vec!['o', 'e'],
        '’' => vec!['\''],
        c => vec![c],
    }).collect()
}

/// the pages with every word of `q`, best first (title, then how often), with the line that matched
pub fn search(book: &str, q: &str) -> Vec<(&'static Page, String)> {
    let words: Vec<String> = fold(q).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return vec![];
    }
    let mut hits = vec![];
    for (i, p) in of(book).into_iter().enumerate() {
        let title = fold(&format!("{} {}", p.title, p.sub));
        let mut line = String::new();
        let (mut score, mut all, mut exact) = (0i32, title.clone(), false);
        for b in &p.blocks {
            for r in std::iter::once(&b.arg).chain(&b.rows) {
                let f = fold(&plain(r));
                if words.iter().all(|w| f.contains(w.as_str())) {
                    // a whole word counts for more: "ete" is "été" before it is "acheter"
                    let whole = words.iter().all(|w| f.split(|c: char| !c.is_alphanumeric()).any(|x| x == w) || w.contains(['\'', '-']));
                    score += if whole { 10 } else { 1 };
                    if line.is_empty() || (whole && !exact) {
                        exact = whole;
                        // without the drawing marks: a verb's stem-ending, a timeline's "!80"
                        let t = plain(r);
                        let t = if t.starts_with('!') { t.split_once(' ').map_or("", |x| x.1).to_string() } else { t };
                        let t = words_of(&b.kind, std::ptr::eq(r, &b.arg), &t);
                        let t = if matches!(b.kind.as_str(), "conj" | "boot") { t.replace('-', "") } else { t };
                        line = t.split('|').map(str::trim).filter(|c| c.chars().count() > 1).collect::<Vec<_>>().join("  \u{b7}  ");
                    }
                }
                all.push(' ');
                all.push_str(&f);
            }
        }
        if words.iter().all(|w| title.contains(w.as_str())) {
            score += 100;
        }
        if words.iter().all(|w| all.contains(w.as_str())) {
            hits.push((-score, i, p, if line.is_empty() { p.sub.clone() } else { line }));
        }
    }
    hits.sort_by_key(|h| (h.0, h.1));
    // when some pages have the word itself, the ones that only contain its letters are noise
    if hits.first().is_some_and(|h| h.0 <= -10) {
        hits.retain(|h| h.0 <= -10);
    }
    hits.into_iter().map(|h| (h.2, h.3)).collect()
}

/// a line for a search result: without a drawing's places, sizes, shapes and colours ("lab o 40,41 24,56 memory")
fn words_of(kind: &str, arg: bool, t: &str) -> String {
    let place = |w: &str| w.contains(',') && w.split(',').all(|n| n.parse::<f64>().is_ok());
    let num = |w: &str| w.parse::<f64>().is_ok();
    let mut ws: Vec<&str> = t.split_whitespace().collect();
    if kind == "fig" && !arg {
        ws.remove(0);
        if ws.first().is_some_and(|w| w.len() <= 2) {
            ws.remove(0);
        }
        while ws.first().is_some_and(|w| place(w) || num(w)) {
            ws.remove(0);
        }
    }
    ws.retain(|w| !place(w));
    if ws.first() == Some(&">") || (arg && ws.len() > 1 && num(ws[0])) {
        ws.remove(0);
    }
    ws.join(" ")
}

/// the page's flashcards: (English side, French side) of its vocabulary and example sentences
pub fn cards(p: &Page) -> Vec<(String, String)> {
    let mut out = vec![];
    for b in &p.blocks {
        for r in &b.rows {
            let c = cells(r);
            match b.kind.as_str() {
                "vocab" if c.len() >= 3 => out.push((format!("French for: {}", plain(&c[2])), plain(&c[1]))),
                "ex" if c.len() >= 2 => out.push((format!("Say in French: {}", plain(&c[1])), plain(&c[0]))),
                "qa" if c.len() >= 2 => out.push((coded(&c[0]), coded(&c[1]))),
                "math" if c.len() >= 2 && !c[1].is_empty() => out.push((format!("Formula: {}", coded(&c[1])), format!("${}$", c[0].trim_start_matches('?')))),
                _ => {}
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    /// a covered answer (Test me)
    Reveal(u32),
    /// read this French aloud
    Say(String),
    /// open a page; "ref:John 3:16" opens that verse in the Bible window
    Go(String),
    /// show this verb in the verb explorer
    Verb(String),
}

/// what the page shows besides its text
#[derive(Clone, Debug, Default)]
pub struct State {
    pub test: bool,
    pub shown: HashSet<u32>,
    pub verb: String,
    /// a search instead of a page
    pub query: String,
    /// the letters' size against the app's (0: the usual)
    pub size: f64,
}

impl State {
    pub fn scale(&self) -> f64 {
        if self.size > 0.0 { self.size } else { 1.2 }
    }
}

pub struct Look<'a> {
    pub th: &'a Theme,
    pub ui: &'a str,
    pub serif: &'a str,
    pub jp: &'a str,
    pub zk_f: f64,
}

struct Pen<'a> {
    c: &'a mut Canvas,
    fo: &'a dyn Fonts,
    k: &'a Look<'a>,
    st: &'a State,
    /// the page's colour, width, the pen's height on it and the scale of gaps
    bg: String,
    w: f64,
    y: f64,
    z: f64,
    hits: Vec<([f64; 4], Hit)>,
    n: u32,
    /// how round the subject's boxes are (below 0: cut corners), and whether the words are in the serif face
    round: f64,
    serif: bool,
    /// only the French pages can be heard
    loud: bool,
}

/// a piece of a line: text in the main face (alt 0), in a face with Greek (1) or symbols (2), raised (3) or lowered
/// (4), or a formula
enum Bit {
    Text(String, u8),
    Math(MBox),
}

struct Item {
    x: f64,
    c: char,
    b: Bit,
}

/// a line: its width, its pieces, its top and its baseline below that
struct Line {
    w: f64,
    items: Vec<Item>,
    y: f64,
    base: f64,
}

/// words laid out on lines, the widest line and a plain line's height
struct Rich {
    lines: Vec<Line>,
    w: f64,
    lh: f64,
    h: f64,
}

impl Rich {
    fn h(&self) -> f64 {
        self.h
    }
}

/// which face a sign needs (the app's own has no Greek and few symbols), and the sign as it's drawn there
fn face_of(c: char) -> (u8, char) {
    const UP: &str = "\u{2070}\u{b9}\u{b2}\u{b3}\u{2074}\u{2075}\u{2076}\u{2077}\u{2078}\u{2079}\u{207a}\u{207b}\u{207f}";
    const LO: &str = "\u{2080}\u{2081}\u{2082}\u{2083}\u{2084}\u{2085}\u{2086}\u{2087}\u{2088}\u{2089}\u{208a}\u{208b}\u{2099}";
    const PLAIN: &str = "0123456789+\u{2212}n";
    let at = |t: &str| t.chars().position(|x| x == c).and_then(|i| PLAIN.chars().nth(i));
    if let Some(p) = at(UP) {
        return (3, p);
    }
    if let Some(p) = at(LO) {
        return (4, p);
    }
    match c {
        '\u{394}' | '\u{3c0}' | '\u{3bc}' | '\u{3a9}' => (0, c),
        '\u{370}'..='\u{3ff}' => (1, c),
        '\u{221a}' | '\u{221e}' | '\u{222b}' | '\u{2248}' | '\u{2260}' | '\u{2264}' | '\u{2265}' | '\u{2211}' | '\u{2212}' | '\u{2202}' => (0, c),
        '\u{2190}'..='\u{23ff}' | '\u{25a0}'..='\u{27ff}' | '\u{2032}' | '\u{211d}' => (2, c),
        _ => (0, c),
    }
}

/// a word in runs of one face; `^{..}` and `_{..}` are raised and lowered
fn runs(t: &str) -> Vec<(String, u8)> {
    let mut out: Vec<(String, u8)> = vec![];
    let ch: Vec<char> = t.chars().collect();
    let (mut i, mut over) = (0, 0u8);
    while i < ch.len() {
        if over == 0 && matches!(ch[i], '^' | '_') && ch.get(i + 1) == Some(&'{') {
            over = if ch[i] == '^' { 3 } else { 4 };
            i += 2;
            continue;
        }
        if over > 0 && ch[i] == '}' {
            over = 0;
            i += 1;
            continue;
        }
        let (a, c) = face_of(ch[i]);
        let a = if over > 0 { over } else { a };
        match out.last_mut() {
            Some(l) if l.1 == a => l.0.push(c),
            _ => out.push((c.to_string(), a)),
        }
        i += 1;
    }
    out
}

fn round_rect(x1: f64, y1: f64, x2: f64, y2: f64, r: f64) -> Vec<f64> {
    if r < 0.0 {
        // cut corners
        let r = (-r).min((x2 - x1) / 2.0).min((y2 - y1) / 2.0);
        return vec![x1 + r, y1, x2 - r, y1, x2, y1 + r, x2, y2 - r, x2 - r, y2, x1 + r, y2, x1, y2 - r, x1, y1 + r];
    }
    let r = r.min((x2 - x1) / 2.0).min((y2 - y1) / 2.0).max(0.0);
    let mut p = vec![];
    for (cx, cy, a0) in [(x2 - r, y1 + r, -90.0f64), (x2 - r, y2 - r, 0.0), (x1 + r, y2 - r, 90.0), (x1 + r, y1 + r, 180.0)] {
        for i in 0..=5 {
            let a = (a0 + 18.0 * i as f64).to_radians();
            p.extend([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    p
}

impl Pen<'_> {
    fn font(&self, size: i32, bold: bool) -> Font {
        Font::new(if self.serif { self.k.serif } else { self.k.ui }, crate::hubside::zk_size(self.k.zk_f, size), bold)
    }

    fn col(&self, c: char) -> String {
        colour(c, self.k.th)
    }

    fn tint(&self, c: char, t: f64) -> String {
        mixhex(&self.bg, &self.col(c), t)
    }

    /// the main face at a size, or one of the faces beside it (see `Bit`)
    fn face(&self, main: &Font, alt: u8) -> Font {
        let mut f = main.clone();
        match alt {
            1 => f.family = "Segoe UI".into(),
            2 => f.family = "Segoe UI Symbol".into(),
            3 | 4 => f.size = ((f.size as f64 * 0.74).round() as i32).max(6),
            _ => {}
        }
        f
    }

    fn maths(&self, tex: &str, size: i32) -> MBox {
        let f = self.k.zk_f;
        Setter { fo: self.fo, size: &|n| crate::hubside::zk_size(f, n) }.set(tex, size)
    }

    /// `s` wrapped to `maxw`, coloured words bold; a coloured ending stays glued to its stem
    fn rich(&self, s: &str, size: i32, bold: bool, maxw: f64) -> Rich {
        let (fr, fb) = (self.font(size, bold), self.font(size, true));
        let wt = |t: &str, c: char, a: u8| self.fo.width(&self.face(if c == '\0' { &fr } else { &fb }, a), t) as f64;
        let wb = |b: &Bit, c: char| match b {
            Bit::Text(t, a) => wt(t, c, *a),
            Bit::Math(m) => m.w,
        };
        let sp = wt(" ", '\0', 0);
        let lh = self.fo.linespace(&fb) as f64 + 1.0;
        let asc = self.fo.metrics(&fb).0 as f64;
        let mut lines: Vec<Line> = vec![];
        let (mut wmax, mut top) = (0.0f64, 0.0f64);
        let mut push = |w: f64, items: Vec<Item>| {
            let (mut a, mut d) = (asc, lh - asc);
            for i in &items {
                if let Bit::Math(m) = &i.b {
                    a = a.max(m.asc + 2.0);
                    d = d.max(m.desc + 2.0);
                }
            }
            wmax = wmax.max(w);
            lines.push(Line { w, items, y: top, base: a });
            top += a + d;
        };
        for para in s.split("//") {
            // the words, each a few glued pieces
            let mut words: Vec<Vec<(Bit, char)>> = vec![vec![]];
            for (k, chunk) in para.trim().split('$').enumerate() {
                if k % 2 == 1 {
                    words.last_mut().unwrap().push((Bit::Math(self.maths(chunk, size + 1)), '\0'));
                    continue;
                }
                for (t, c) in segs(chunk) {
                    for (i, part) in t.split(' ').enumerate() {
                        let mut part = part.to_string();
                        if i > 0 && !words.last().unwrap().is_empty() {
                            // French puts a space inside \u{ab} \u{bb}, and before ? ! : ; but a line never breaks there
                            let last = words.last().unwrap();
                            if part.starts_with(['?', '!', ':', ';', '\u{bb}'])
                                || last.last().is_some_and(|l| matches!(&l.0, Bit::Text(t, _) if t.ends_with('\u{ab}'))) {
                                part.insert(0, ' ');
                            } else {
                                words.push(vec![]);
                            }
                        }
                        for (r, a) in runs(&part) {
                            words.last_mut().unwrap().push((Bit::Text(r, a), c));
                        }
                    }
                }
            }
            words.retain(|w| !w.is_empty());
            let mut line: Vec<Item> = vec![];
            let mut x = 0.0;
            for w in words {
                let ww: f64 = w.iter().map(|(b, c)| wb(b, *c)).sum();
                if !line.is_empty() && x + sp + ww > maxw {
                    push(x, std::mem::take(&mut line));
                    x = 0.0;
                }
                let mut gap = !line.is_empty();
                for (b, c) in w {
                    if let Bit::Text(t, a) = &b
                        && let Some(Item { x: lx, c: lc, b: Bit::Text(lt, la) }) = line.last_mut()
                        && *lc == c && la == a && (!gap || *a == 0) {
                        // the same colour goes on: one text item, so its spacing is the font's own
                        if gap {
                            lt.push(' ');
                        }
                        lt.push_str(t);
                        x = *lx + wt(lt, c, *a);
                    } else {
                        if gap {
                            x += sp;
                        }
                        let at = x;
                        x += wb(&b, c);
                        line.push(Item { x: at, c, b });
                    }
                    gap = false;
                }
            }
            push(x, line);
        }
        Rich { lines, w: wmax, lh, h: top }
    }

    /// a formula with its baseline at y
    fn put_math(&mut self, m: &MBox, x: f64, y: f64, ink: &str) {
        for o in &m.ops {
            match o {
                Op::Text(dx, dy, t, f, c) => {
                    let col = if *c == '\0' { ink.to_string() } else { self.col(*c) };
                    let a = self.fo.metrics(f).0 as f64;
                    self.c.text(x + dx, y + dy - a, t).anchor("nw").fill(&col).font(f.clone());
                }
                Op::Line(p, w, c) => {
                    let col = if *c == '\0' { ink.to_string() } else { self.col(*c) };
                    self.c.line(p.chunks(2).flat_map(|q| [x + q[0], y + q[1]]).collect()).fill(&col).width(*w);
                }
            }
        }
    }

    /// draw laid out text; `al` 0 left, 0.5 centred, 1 right in the width `w`
    fn put(&mut self, r: &Rich, x: f64, y: f64, w: f64, al: f64, size: i32, bold: bool, ink: &str) {
        let (fr, fb) = (self.font(size, bold), self.font(size, true));
        let asc = self.fo.metrics(&fb).0 as f64;
        for l in &r.lines {
            let x0 = x + ((w - l.w) * al).max(0.0);
            let (ly, base) = (y + l.y, y + l.y + l.base);
            for it in &l.items {
                let col = if it.c == '\0' { ink.to_string() } else { self.col(it.c) };
                match &it.b {
                    Bit::Math(m) => self.put_math(m, x0 + it.x, base, &col),
                    Bit::Text(t, alt) => {
                        let f = self.face(if it.c == '\0' { &fr } else { &fb }, *alt);
                        // every face stands on the line's baseline; the raised and lowered ones off it
                        let ty = match alt {
                            0 => base - asc,
                            3 => base - self.fo.metrics(&f).0 as f64 - asc * 0.3,
                            4 => base - self.fo.metrics(&f).0 as f64 + asc * 0.16,
                            _ => base - self.fo.metrics(&f).0 as f64,
                        };
                        self.c.text(x0 + it.x, ty, t).anchor("nw").fill(&col).font(f.clone());
                        if it.c == 'w' {
                            let tw = self.fo.width(&f, t) as f64;
                            self.c.line(vec![x0 + it.x, ly + r.lh * 0.55, x0 + it.x + tw, ly + r.lh * 0.55]).fill(&col).width(1.0);
                        }
                    }
                }
            }
        }
    }

    fn write(&mut self, s: &str, x: f64, y: f64, w: f64, al: f64, size: i32, bold: bool, ink: &str) -> f64 {
        let r = self.rich(s, size, bold, w);
        self.put(&r, x, y, w, al, size, bold, ink);
        r.h()
    }

    fn rr(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, r: f64, fill: &str, edge: &str) {
        self.c.poly(round_rect(x1, y1, x2, y2, r * self.round)).fill(fill).outline(edge);
    }

    /// an arrow head at (x, y) pointing along (dx, dy)
    fn head(&mut self, x: f64, y: f64, dx: f64, dy: f64, col: &str) {
        let l = (dx * dx + dy * dy).sqrt().max(0.001);
        let (ux, uy, a) = (dx / l, dy / l, 8.0 * self.z);
        let (bx, by) = (x - ux * a, y - uy * a);
        self.c.poly(vec![x, y, bx - uy * a * 0.55, by + ux * a * 0.55, bx + uy * a * 0.55, by - ux * a * 0.55]).fill(col).outline("");
    }

    fn arrow(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, col: &str) {
        let (dx, dy) = (x2 - x1, y2 - y1);
        let l = (dx * dx + dy * dy).sqrt().max(0.001);
        let cut = 5.0 * self.z / l;
        self.c.line(vec![x1, y1, x2 - dx * cut, y2 - dy * cut]).fill(col).width(2.0);
        self.head(x2, y2, dx, dy, col);
    }

    /// a soft S curve from left to right (or the other way), with a head when asked
    fn curve(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, col: &str, head: bool) {
        let mx = (x1 + x2) / 2.0;
        let e = if head { 5.0 * self.z * (x2 - x1).signum() } else { 0.0 };
        self.c.line(vec![x1, y1, mx, y1, mx, y2, x2 - e, y2]).fill(col).width(2.0).smooth();
        if head {
            self.head(x2, y2, x2 - x1, 0.0, col);
        }
    }

    /// Test me: is the next answer still covered? Draws the cover over it when it is.
    fn cover(&mut self, x: f64, y: f64, w: f64, h: f64) -> bool {
        let on = self.st.test;
        self.cover_if(on, x, y, w, h)
    }

    /// the same, covered when `on` (a quick check always is)
    fn cover_if(&mut self, on: bool, x: f64, y: f64, w: f64, h: f64) -> bool {
        self.n += 1;
        if !on || self.st.shown.contains(&self.n) {
            return false;
        }
        let n = self.n;
        let (f, e) = (mixhex(&self.bg, &self.k.th.gold, 0.22), mixhex(&self.bg, &self.k.th.gold, 0.55));
        self.rr(x, y, x + w, y + h, 4.0, &f, &e);
        if w > 14.0 {
            let q = self.k.th.gold.clone();
            let ft = self.font(8, true);
            self.c.text(x + w / 2.0, y + h / 2.0, "?").fill(&q).font(ft);
        }
        self.hits.push(([x, y, x + w, y + h], Hit::Reveal(n)));
        true
    }

    /// the little loudspeaker: a click reads `say` aloud
    fn speaker(&mut self, x: f64, y: f64, say: &str) {
        if !self.loud {
            return;
        }
        let (z, g) = (self.z, self.k.th.gold.clone());
        self.c.poly(vec![x, y - 2.5 * z, x + 3.0 * z, y - 2.5 * z, x + 7.0 * z, y - 6.0 * z, x + 7.0 * z, y + 6.0 * z, x + 3.0 * z, y + 2.5 * z, x, y + 2.5 * z])
            .fill(&g).outline("");
        self.c.arc(x + 4.0 * z, y - 5.0 * z, x + 13.0 * z, y + 5.0 * z, -55.0, 110.0, "arc").outline(&g).width(1.5);
        self.hits.push(([x - 5.0 * z, y - 9.0 * z, x + 17.0 * z, y + 9.0 * z], Hit::Say(plain(say))));
    }

    fn shell(&mut self, title: &str, h: f64, body: impl FnOnce(&mut Self, f64, f64)) {
        // the figure's card is drawn first, then what stands on it
        let z = self.z;
        let (y0, w, th) = (self.y, self.w, self.k.th.clone());
        let tr = if title.is_empty() { None } else { Some(self.rich(title, 10, true, w - 28.0 * z)) };
        let hh = tr.as_ref().map(|t| t.h() + 8.0 * z).unwrap_or(0.0);
        let fill = mixhex(&self.bg, &th.ink, 0.035);
        let y2 = y0 + hh + h + 24.0 * z;
        self.rr(0.0, y0, w - 1.0, y2, 10.0 * z, &fill, &th.line);
        if let Some(t) = tr {
            self.put(&t, 14.0 * z, y0 + 11.0 * z, w - 28.0 * z, 0.0, 10, true, &th.gold);
        }
        let bg = std::mem::replace(&mut self.bg, fill);
        body(self, 14.0 * z, y0 + 12.0 * z + hh);
        self.bg = bg;
        self.y = y2 + 14.0 * z;
    }

    fn block(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        let iw = w - 28.0 * z;
        match b.kind.as_str() {
            "h" => {
                self.y += 8.0 * z;
                let r = self.rich(&b.arg, 13, true, w - 16.0 * z);
                let y = self.y;
                self.c.rect(0.0, y + 2.0, 4.0 * z, y + r.h() - 2.0).fill(&th.gold).outline("");
                self.put(&r, 13.0 * z, y, w, 0.0, 13, true, &th.ink);
                self.y += r.h() + 8.0 * z;
            }
            "p" => {
                for r in &b.rows {
                    let y = self.y;
                    self.y += self.write(r, 0.0, y, w, 0.0, 10, false, &mixhex(&th.ink, &self.bg, 0.1)) + 5.0 * z;
                }
                self.y += 6.0 * z;
            }
            "tip" | "warn" => {
                let c = if b.kind == "tip" { th.good.clone() } else { th.bad.clone() };
                let lab = if !b.arg.is_empty() { b.arg.as_str() } else if b.kind == "tip" { "Remember" } else { "Careful" };
                let rs: Vec<Rich> = b.rows.iter().map(|r| self.rich(r, 10, false, w - 32.0 * z)).collect();
                let lh = self.fo.linespace(&self.font(9, true)) as f64;
                let h = lh + rs.iter().map(|r| r.h() + 4.0 * z).sum::<f64>() + 18.0 * z;
                let (y, fill) = (self.y, mixhex(&self.bg, &c, 0.10));
                self.rr(0.0, y, w - 1.0, y + h, 8.0 * z, &fill, &mixhex(&self.bg, &c, 0.4));
                self.c.rect(0.0, y + 8.0 * z, 4.0 * z, y + h - 8.0 * z).fill(&c).outline("");
                self.write(lab, 16.0 * z, y + 8.0 * z, w, 0.0, 9, true, &c);
                let mut yy = y + 11.0 * z + lh;
                for r in &rs {
                    self.put(r, 16.0 * z, yy, w, 0.0, 10, false, &th.ink);
                    yy += r.h() + 4.0 * z;
                }
                self.y += h + 14.0 * z;
            }
            "table" => self.table(b),
            "steps" => self.steps(b),
            "tiles" => self.tiles(b),
            "swap" => self.swap(b),
            "tree" => self.tree(b),
            "timeline" => self.timeline(b),
            "mind" => self.mind(b),
            "cards" => self.cards(b),
            "conj" | "boot" => {
                let boot = b.kind == "boot";
                let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
                self.conj_grid(&b.arg, &rows, boot);
            }
            "house" => self.house(b),
            "clocks" => self.clocks(b),
            "scale" => self.scale(b),
            "pos" => self.pos(b),
            "sheet" => self.sheet(b),
            "vocab" => self.vocab(b),
            "ex" => self.examples(b),
            "stim" => self.stim(b, iw),
            "bars" => self.bars(b, iw),
            "verbs" => self.verbs(b),
            _ => self.block2(b),
        }
    }

    /// the way on, at the end of a page
    fn next(&mut self, to: &Page) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        let t = self.rich(&format!("Next: {}", to.title), 11, true, w * 0.8);
        let (bw, bh, y) = (t.w + 58.0 * z, t.h() + 14.0 * z, self.y + 4.0 * z);
        let (x, f, e) = (w - bw - 1.0, mixhex(&self.bg, &th.gold, 0.14), mixhex(&self.bg, &th.gold, 0.6));
        self.rr(x, y, x + bw, y + bh, 9.0 * z, &f, &e);
        self.put(&t, x + 16.0 * z, y + 7.0 * z, bw, 0.0, 11, true, &th.gold);
        self.arrow(x + bw - 32.0 * z, y + bh / 2.0, x + bw - 13.0 * z, y + bh / 2.0, &th.gold);
        self.hits.push(([x, y, x + bw, y + bh], Hit::Go(to.id.clone())));
        self.y = y + bh + 6.0 * z;
    }

    fn table(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        if !b.arg.is_empty() {
            let y = self.y;
            self.y += self.write(&b.arg, 2.0, y, w, 0.0, 10, true, &th.gold) + 5.0 * z;
        }
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let Some(headr) = rows.first() else { return };
        let n = headr.len();
        // a head cell: "?" hides its column in Test me, "m:" gives it a colour
        let head: Vec<(bool, char, String)> = headr.iter().map(|h| {
            let q = h.contains('?') && (h.starts_with('?') || h[1..].starts_with(":?"));
            let h = &h.replacen('?', "", q as usize);
            let mut c = h.chars();
            match (c.next(), c.next()) {
                (Some(k), Some(':')) => (q, k, h[2..].trim().to_string()),
                _ => (q, '\0', h.to_string()),
            }
        }).collect();
        let pad = 9.0 * z;
        // each column its longest cell, squeezed towards its longest word when they don't fit
        let mut nat = vec![0.0f64; n];
        let mut min = vec![0.0f64; n];
        for (ri, r) in rows.iter().enumerate() {
            for (i, cell) in r.iter().enumerate().take(n) {
                let t = if ri == 0 { &head[i].2 } else { cell };
                nat[i] = nat[i].max(self.rich(t, 10, ri == 0, 1e9).w + 2.0 * pad + 2.0);
                for wd in plain(t).split_whitespace() {
                    min[i] = min[i].max(self.fo.width(&self.font(10, true), wd) as f64 + 2.0 * pad + 2.0);
                }
            }
        }
        let (sn, sm) = (nat.iter().sum::<f64>(), min.iter().sum::<f64>());
        let cw: Vec<f64> = if sn <= w {
            nat.iter().map(|v| v + (w - sn) / n as f64).collect()
        } else if sm < w {
            let slack: f64 = nat.iter().zip(&min).map(|(a, b)| a - b).sum::<f64>().max(1.0);
            nat.iter().zip(&min).map(|(a, b)| b + (a - b) * (w - sm) / slack).collect()
        } else {
            min.iter().map(|v| v * w / sm).collect()
        };
        let top = self.y;
        let mut y = top;
        for (ri, r) in rows.iter().enumerate() {
            let rs: Vec<Rich> = (0..n).map(|i| {
                let t = if ri == 0 { &head[i].2 } else { r.get(i).unwrap_or(&r[0]) };
                self.rich(t, 10, ri == 0, cw[i] - 2.0 * pad)
            }).collect();
            let h = rs.iter().map(|x| x.h()).fold(0.0, f64::max) + 11.0 * z;
            let mut x = 0.0;
            for i in 0..n {
                let c = head[i].1;
                let base = if c == '\0' { th.ink.clone() } else { self.col(c) };
                let t = if ri == 0 { if c == '\0' { 0.14 } else { 0.32 } } else if c != '\0' { 0.09 } else if ri % 2 == 0 { 0.055 } else { 0.02 };
                let f = mixhex(&self.bg, &base, t);
                self.c.rect(x, y, x + cw[i], y + h).fill(&f).outline("");
                if i < r.len() && !(ri > 0 && head[i].0 && !r[i].is_empty() && self.cover(x + pad - 3.0, y + 4.0 * z, cw[i] - 2.0 * pad + 6.0, h - 8.0 * z)) {
                    self.put(&rs[i], x + pad, y + 5.5 * z, cw[i], 0.0, 10, ri == 0, &th.ink);
                }
                x += cw[i];
            }
            y += h;
            self.c.line(vec![0.0, y, w - 1.0, y]).fill(&th.line);
        }
        self.c.rect(0.0, top, w - 1.0, y).fill("").outline(&th.line);
        self.y = y + 16.0 * z;
    }

    /// boxes joined by arrows, going on in the next row when the page is narrow
    fn steps(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let n = rows.len().max(1);
        let gap = 30.0 * z;
        let mut per = n.min((((iw + gap) / (150.0 * z + gap)) as usize).max(1));
        if n > per {
            per = per.min(n.div_ceil(n.div_ceil(per)));
        }
        let bw = (iw - gap * (per - 1) as f64) / per as f64;
        let get = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
        let hs: Vec<f64> = rows.iter().map(|r| self.rich(&get(r, 1), 10, true, bw - 18.0 * z).h()
            + self.rich(&get(r, 2), 9, false, bw - 18.0 * z).h() + 22.0 * z).collect();
        let lines: Vec<f64> = hs.chunks(per).map(|c| c.iter().cloned().fold(0.0, f64::max)).collect();
        let total = lines.iter().sum::<f64>() + 26.0 * z * (lines.len() - 1) as f64;
        self.shell(&b.arg, total, |p, x0, y0| {
            let mut y = y0;
            for (li, chunk) in rows.chunks(per).enumerate() {
                let h = lines[li];
                for (i, r) in chunk.iter().enumerate() {
                    let x = x0 + i as f64 * (bw + gap);
                    let c = get(r, 0).chars().next().unwrap_or('k');
                    let (f, e) = (p.tint(c, 0.16), p.tint(c, 0.75));
                    p.rr(x, y, x + bw, y + h, 8.0 * z, &f, &e);
                    let col = p.col(c);
                    let k = p.write(&get(r, 1), x + 9.0 * z, y + 8.0 * z, bw - 18.0 * z, 0.5, 10, true, &col);
                    p.write(&get(r, 2), x + 9.0 * z, y + 12.0 * z + k, bw - 18.0 * z, 0.5, 9, false, &th.ink);
                    if i + 1 < chunk.len() {
                        p.arrow(x + bw + 4.0 * z, y + h / 2.0, x + bw + gap - 4.0 * z, y + h / 2.0, &th.gold);
                    }
                }
                if li + 1 < lines.len() {
                    // back to the start of the next row
                    let (xa, xb) = (x0 + (chunk.len() - 1) as f64 * (bw + gap) + bw / 2.0, x0 + bw / 2.0);
                    let ym = y + h + 13.0 * z;
                    p.c.line(vec![xa, y + h, xa, ym, xb, ym, xb, ym + 6.0 * z]).fill(&th.gold).width(2.0);
                    p.head(xb, y + h + 25.0 * z, 0.0, 1.0, &th.gold);
                }
                y += h + 26.0 * z;
            }
        });
    }

    /// one row of coloured tiles from `s|Je|who ; v|mange|verb`; draws at (x, y) (or only measures), returns each
    /// tile's box and the row's height
    fn tile_row(&mut self, row: &str, x0: f64, y0: f64, w: f64, draw: bool) -> (Vec<(String, [f64; 4])>, f64) {
        let z = self.z;
        let (mut x, mut y, mut lh) = (x0, y0, 0.0f64);
        let mut out = vec![];
        for t in row.split(';') {
            let mut c = cells(t);
            let mut mark = String::new();
            if let Some((a, m)) = c.get(1).and_then(|s| s.rsplit_once('*')).map(|(a, m)| (a.to_string(), m.to_string())) {
                c[1] = a;
                mark = m;
            }
            let k = c[0].chars().next().unwrap_or('k');
            let mut word = c.get(1).cloned().unwrap_or_default();
            if k == 'w' {
                word = format!("{{w:{word}}}");
            }
            let cap = c.get(2).cloned().unwrap_or_default();
            let r = self.rich(&word, 12, true, w - 20.0 * z);
            let rc = self.rich(&cap, 8, false, (r.w + 20.0 * z).max(92.0 * z));
            let tw = (r.w + 20.0 * z).max(if cap.is_empty() { 0.0 } else { rc.w + 4.0 * z });
            let bh = r.h() + 10.0 * z;
            if x > x0 && x + tw > x0 + w {
                (x, y, lh) = (x0, y + lh + 8.0 * z, 0.0);
            }
            if draw {
                let (f, e) = (self.tint(k, 0.24), self.tint(k, 0.8));
                self.rr(x, y, x + tw, y + bh, 7.0 * z, &f, &e);
                let col = self.col(k);
                self.put(&r, x, y + 5.0 * z, tw, 0.5, 12, true, &col);
                if !cap.is_empty() {
                    let g = self.k.th.grey.clone();
                    self.put(&rc, x, y + bh + 3.0 * z, tw, 0.5, 8, false, &g);
                }
            }
            out.push((mark, [x, y, x + tw, y + bh]));
            lh = lh.max(bh + if cap.is_empty() { 0.0 } else { rc.h() + 3.0 * z });
            x += tw + 7.0 * z;
        }
        (out, y + lh - y0)
    }

    fn row_plain(row: &str) -> String {
        row.split(';').filter_map(|t| cells(t).get(1).map(|s| plain(s.rsplit_once('*').map(|x| x.0).unwrap_or(s)))).collect::<Vec<_>>().join(" ")
            .replace("' ", "'").replace("’ ", "’").replace(" - ", "-")
    }

    fn tiles(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let run = |p: &mut Self, x: f64, y: f64, draw: bool| {
            let mut yy = y;
            for r in &b.rows {
                if let Some(t) = r.strip_prefix('=') {
                    let rt = p.rich(t, 9, false, iw);
                    if draw {
                        p.put(&rt, x, yy, iw, 0.0, 9, false, &th.grey);
                    }
                    yy += rt.h() + 11.0 * z;
                } else {
                    let (_, h) = p.tile_row(r, x + 22.0 * z, yy, iw - 22.0 * z, draw);
                    if draw {
                        p.speaker(x + 1.0, yy + 20.0 * z, &Self::row_plain(r));
                    }
                    yy += h + 5.0 * z;
                }
            }
            yy - y
        };
        let h = run(self, 0.0, 0.0, false);
        self.shell(&b.arg, h - 5.0 * z, |p, x, y| {
            run(p, x, y, true);
        });
    }

    /// two tile rows, with arrows from each marked tile (`*1`) to its new place below
    fn swap(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let mid = 40.0 * z;
        let run = |p: &mut Self, x: f64, y: f64, draw: bool| {
            let mut yy = y;
            let mut i = 0;
            while i < b.rows.len() {
                if let Some(t) = b.rows[i].strip_prefix('=') {
                    let rt = p.rich(t, 9, false, iw);
                    if draw {
                        p.put(&rt, x, yy, iw, 0.0, 9, false, &th.grey);
                    }
                    yy += rt.h() + 14.0 * z;
                    i += 1;
                    continue;
                }
                let (a, ha) = p.tile_row(&b.rows[i], x, yy, iw, draw);
                yy += ha;
                let Some(next) = b.rows.get(i + 1).filter(|r| !r.starts_with('=')) else {
                    yy += 8.0 * z;
                    i += 1;
                    continue;
                };
                let (bt, hb) = p.tile_row(next, x, yy + mid, iw, draw);
                if draw {
                    for (m, r) in a.iter().filter(|t| !t.0.is_empty()) {
                        if let Some((_, s)) = bt.iter().find(|t| t.0 == *m) {
                            let (x1, y1, x2, y2) = ((r[0] + r[2]) / 2.0, yy + 3.0, (s[0] + s[2]) / 2.0, s[1] - 2.0);
                            let ym = (y1 + y2) / 2.0;
                            let col = p.col('o');
                            p.c.line(vec![x1, y1, x1, ym, x2, ym, x2, y2 - 5.0 * z]).fill(&col).width(2.0).smooth();
                            p.head(x2, y2, 0.0, 1.0, &col);
                        }
                    }
                }
                yy += mid + hb + 8.0 * z;
                i += 2;
            }
            yy - y
        };
        let h = run(self, 0.0, 0.0, false);
        self.shell(&b.arg, h - 8.0 * z, |p, x, y| {
            run(p, x, y, true);
        });
    }

    /// a flowchart from left to right: questions, labelled arrows, coloured answers
    fn tree(&mut self, b: &Block) {
        struct Node {
            depth: usize,
            edge: String,
            text: String,
            c: char,
            kids: Vec<usize>,
            y: f64,
            h: f64,
        }
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let mut ns: Vec<Node> = vec![];
        for r in &b.rows {
            let depth = r.chars().take_while(|c| *c == '>').count();
            let body = r[depth..].trim();
            let (edge, rest) = if depth > 0 { body.split_once("::").unwrap_or(("", body)) } else { ("", body) };
            let (text, c) = match rest.rsplit_once('|') {
                Some((t, c)) => (t.trim(), c.trim().chars().next().unwrap_or('v')),
                None => (rest.trim(), 'v'),
            };
            let i = ns.len();
            if depth > 0
                && let Some(p) = ns.iter().rposition(|n| n.depth + 1 == depth) {
                ns[p].kids.push(i);
            }
            ns.push(Node { depth, edge: edge.trim().into(), text: text.into(), c, kids: vec![], y: 0.0, h: 0.0 });
        }
        if ns.is_empty() {
            return;
        }
        let cols = ns.iter().map(|n| n.depth).max().unwrap() + 1;
        let lab = |p: &Self, s: &str| p.rich(s, 8, true, 104.0 * z);
        // the arrows' room before each column: its longest label
        let gaps: Vec<f64> = (0..cols).map(|d| if d == 0 { 0.0 } else {
            ns.iter().filter(|n| n.depth == d).map(|n| lab(self, &n.edge).w).fold(0.0, f64::max) + 46.0 * z
        }).collect();
        // questions share the width; the answers' last column gets a bit more, and an early answer all that's left
        let last = 1.35;
        let bw = ((iw - gaps.iter().sum::<f64>()) / (cols as f64 - 1.0 + last)).max(60.0);
        if bw < 84.0 * z {
            // too narrow for columns: the same tree as an indented list, each answer under its question
            let x_of = |n: &Node| n.depth as f64 * 26.0 * z;
            let chip = |p: &Self, n: &Node| if n.edge.is_empty() { 0.0 } else { lab(p, &n.edge).w + 26.0 * z };
            let mut h = 0.0;
            for i in 0..ns.len() {
                let q = !ns[i].kids.is_empty();
                let nw = iw - x_of(&ns[i]) - chip(self, &ns[i]);
                ns[i].h = (self.rich(&ns[i].text, if q { 10 } else { 9 }, q, nw - 20.0 * z).h() + 13.0 * z).max(lab(self, &ns[i].edge).h() + 8.0 * z);
                ns[i].y = h;
                h += ns[i].h + 9.0 * z;
            }
            self.shell(&b.arg, h - 9.0 * z, |p, x0, y0| {
                let edge_col = |n: &Node| match fold(&n.edge).as_str() {
                    "yes" => th.good.clone(),
                    "no" => th.bad.clone(),
                    _ => th.gold.clone(),
                };
                for n in &ns {
                    // from under the question, down to the last answer first, so the first one's colour is on top
                    for &k in n.kids.iter().rev() {
                        let (m, col) = (&ns[k], edge_col(&ns[k]));
                        let (xa, ym) = (x0 + x_of(n) + 12.0 * z, y0 + m.y + m.h / 2.0);
                        let xb = x0 + x_of(m) + chip(p, m);
                        p.c.line(vec![xa, y0 + n.y + n.h, xa, ym, xb - 6.0 * z, ym]).fill(&col).width(2.0);
                        p.head(xb - 1.0, ym, 1.0, 0.0, &col);
                    }
                }
                for n in &ns {
                    let (x, y, cw) = (x0 + x_of(n), y0 + n.y, chip(p, n));
                    if cw > 0.0 {
                        let (l, col) = (lab(p, &n.edge), edge_col(n));
                        let (f, ym) = (mixhex(&p.bg, &col, 0.25), y + n.h / 2.0);
                        p.rr(x, ym - l.h() / 2.0 - 3.0, x + l.w + 10.0 * z, ym + l.h() / 2.0 + 3.0, 7.0 * z, &f, &col);
                        p.put(&l, x + 5.0 * z, ym - l.h() / 2.0, l.w, 0.5, 8, true, &th.ink);
                    }
                    let (q, x, w) = (!n.kids.is_empty(), x + cw, iw - x_of(n) - cw);
                    let (f, e) = if q { (mixhex(&p.bg, &th.gold, 0.13), mixhex(&p.bg, &th.gold, 0.7)) } else { (p.tint(n.c, 0.17), p.tint(n.c, 0.7)) };
                    p.rr(x, y, x + w, y + n.h, 8.0 * z, &f, &e);
                    let sz = if q { 10 } else { 9 };
                    let r = p.rich(&n.text, sz, q, w - 20.0 * z);
                    p.put(&r, x + 10.0 * z, y + (n.h - r.h()) / 2.0, w - 20.0 * z, 0.0, sz, q, &th.ink);
                }
            });
            return;
        }
        let xs: Vec<f64> = (0..cols).map(|d| d as f64 * bw + gaps[..=d].iter().sum::<f64>()).collect();
        let wide = |n: &Node| if n.kids.is_empty() { (iw - xs[n.depth]).min(330.0 * z) } else { bw };
        for i in 0..ns.len() {
            let q = !ns[i].kids.is_empty();
            let el = lab(self, &ns[i].edge).h() + 8.0 * z;
            let nw = wide(&ns[i]);
            ns[i].h = (self.rich(&ns[i].text, if q { 10 } else { 9 }, q, nw - 20.0 * z).h() + 15.0 * z).max(if ns[i].depth > 0 { el } else { 0.0 });
        }
        fn place(ns: &mut Vec<Node>, i: usize, top: f64, gap: f64) -> f64 {
            let kids = ns[i].kids.clone();
            if kids.is_empty() {
                ns[i].y = top;
                return top + ns[i].h;
            }
            let mut y = top;
            for (j, k) in kids.iter().enumerate() {
                if j > 0 {
                    y += gap;
                }
                y = place(ns, *k, y, gap);
            }
            let (a, z) = (&ns[kids[0]], &ns[*kids.last().unwrap()]);
            let mid = (a.y + a.h / 2.0 + z.y + z.h / 2.0) / 2.0;
            ns[i].y = mid - ns[i].h / 2.0;
            if ns[i].y < top {
                // the question is taller than its answers: they move down
                let d = top - ns[i].y;
                fn shift(ns: &mut Vec<Node>, i: usize, d: f64) {
                    ns[i].y += d;
                    for k in ns[i].kids.clone() {
                        shift(ns, k, d);
                    }
                }
                shift(ns, i, d);
                y += d;
            }
            y.max(ns[i].y + ns[i].h)
        }
        let mut h = 0.0;
        for i in 0..ns.len() {
            if ns[i].depth == 0 {
                h = place(&mut ns, i, if h > 0.0 { h + 18.0 * z } else { 0.0 }, 11.0 * z);
            }
        }
        self.shell(&b.arg, h, |p, x0, y0| {
            for i in 0..ns.len() {
                let (x1, ym) = (x0 + xs[ns[i].depth] + bw, y0 + ns[i].y + ns[i].h / 2.0);
                for &k in &ns[i].kids {
                    let n = &ns[k];
                    let col = match fold(&n.edge).as_str() {
                        "yes" => th.good.clone(),
                        "no" => th.bad.clone(),
                        _ => th.gold.clone(),
                    };
                    let (x2, y2) = (x0 + xs[n.depth], y0 + n.y + n.h / 2.0);
                    let l = lab(p, &n.edge);
                    let turn = x1 + 14.0 * z;
                    p.c.line(vec![x1, ym, turn, ym, turn, y2, x2 - 6.0 * z, y2]).fill(&col).width(2.0);
                    p.head(x2 - 1.0, y2, 1.0, 0.0, &col);
                    if !n.edge.is_empty() {
                        let lx = turn + 7.0 * z;
                        let f = mixhex(&p.bg, &col, 0.25);
                        p.rr(lx, y2 - l.h() / 2.0 - 3.0, lx + l.w + 10.0 * z, y2 + l.h() / 2.0 + 3.0, 7.0 * z, &f, &col);
                        p.put(&l, lx + 5.0 * z, y2 - l.h() / 2.0, l.w, 0.5, 8, true, &th.ink);
                    }
                }
            }
            for n in &ns {
                let q = !n.kids.is_empty();
                let (x, y, bw) = (x0 + xs[n.depth], y0 + n.y, wide(n));
                if q {
                    let (f, e) = (mixhex(&p.bg, &th.gold, 0.13), mixhex(&p.bg, &th.gold, 0.7));
                    let k = 9.0 * z;
                    p.c.poly(vec![x + k, y, x + bw - k, y, x + bw, y + n.h / 2.0, x + bw - k, y + n.h, x + k, y + n.h, x, y + n.h / 2.0]).fill(&f).outline(&e);
                } else {
                    let (f, e) = (p.tint(n.c, 0.17), p.tint(n.c, 0.7));
                    p.rr(x, y, x + bw, y + n.h, 8.0 * z, &f, &e);
                }
                let sz = if q { 10 } else { 9 };
                let r = p.rich(&n.text, sz, q, bw - 20.0 * z);
                p.put(&r, x + 10.0 * z, y + (n.h - r.h()) / 2.0, bw - 20.0 * z, 0.5, sz, q, &th.ink);
            }
        });
    }

    /// past - now - future: points above the line, stretches of time under it
    fn timeline(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        // `!12 title`: now stands at 12%; `!- title`: no past and future at all (a year, a story)
        let (now, title) = match b.arg.strip_prefix('!').map(|a| a.split_once(' ').unwrap_or((a, ""))) {
            Some((n, t)) => (n.parse::<f64>().ok().map(|v| v / 100.0), t),
            None => (Some(0.5), b.arg.as_str()),
        };
        let at = |s: &str| s.trim().parse::<f64>().unwrap_or(50.0) / 100.0 * iw;
        // (x1, x2, colour, text, wanted level)
        let mut up: Vec<(f64, f64, char, Rich, Rich, usize)> = vec![];
        let mut dn: Vec<(f64, f64, char, Rich, Rich, usize)> = vec![];
        for r in &rows {
            let g = |i: usize| r.get(i).cloned().unwrap_or_default();
            let c = g(1).chars().next().unwrap_or('v');
            let bwid = 170.0 * z;
            let (a, s) = (self.rich(&g(2), 9, true, bwid), self.rich(&g(3), 9, false, bwid));
            let (span, x1, x2) = match g(0).split_once('-') {
                Some((x, y)) => (true, at(x), at(y)),
                None => (false, at(&g(0)), at(&g(0))),
            };
            let v = if span { &mut dn } else { &mut up };
            let lv = v.len();
            v.push((x1, x2, c, a, s, lv));
        }
        let boxw = |r: &(f64, f64, char, Rich, Rich, usize)| r.3.w.max(r.4.w) + 16.0 * z;
        let left = |r: &(f64, f64, char, Rich, Rich, usize)| ((r.0 + r.1) / 2.0 - boxw(r) / 2.0).clamp(0.0, (iw - boxw(r)).max(0.0));
        // the lowest level where a label's box is free
        let levels = |v: &mut Vec<(f64, f64, char, Rich, Rich, usize)>| {
            let mut used: Vec<Vec<(f64, f64)>> = vec![];
            for r in v.iter_mut() {
                let (a, b) = (left(r).min(r.0) - 5.0, (left(r) + boxw(r)).max(r.1) + 5.0);
                let l = (0..).find(|&l| used.get(l).is_none_or(|u: &Vec<(f64, f64)>| u.iter().all(|s| b < s.0 || a > s.1))).unwrap();
                if l == used.len() {
                    used.push(vec![]);
                }
                used[l].push((a, b));
                r.5 = l;
            }
            used.len()
        };
        let (nu, nd) = (levels(&mut up), levels(&mut dn));
        let rowh = |v: &Vec<(f64, f64, char, Rich, Rich, usize)>| v.iter().map(|r| r.3.h() + if r.4.w > 0.0 { r.4.h() } else { 0.0 } + 12.0 * z).fold(0.0, f64::max);
        let (hu, hd) = (rowh(&up) + 8.0 * z, rowh(&dn) + 16.0 * z);
        let (top, bot) = (nu as f64 * hu + 8.0 * z, nd as f64 * hd + 10.0 * z);
        let ax = 26.0 * z;
        self.shell(title, top + ax + bot, |p, x0, y0| {
            let y = y0 + top + ax / 2.0;
            let g = th.grey.clone();
            p.c.line(vec![x0, y, x0 + iw - 6.0, y]).fill(&th.ink).width(3.0);
            p.head(x0 + iw, y, 1.0, 0.0, &th.ink);
            if let Some(nx) = now {
                if nx > 0.2 {
                    p.write("PAST", x0 + 6.0 * z, y + 4.0 * z, 60.0 * z, 0.0, 7, true, &g);
                }
                p.write("FUTURE", x0, y + 4.0 * z, iw - 12.0 * z, 1.0, 7, true, &g);
                p.c.line(vec![x0 + iw * nx, y - 9.0 * z, x0 + iw * nx, y + 9.0 * z]).fill(&th.gold).width(3.0);
                p.write("NOW", x0 + iw * nx + 5.0 * z, y + 4.0 * z, 60.0 * z, 0.0, 7, true, &th.gold);
            }
            // the stems first, so no line crosses a label
            for r in &up {
                let (x, by) = (x0 + r.0, y0 + top - 6.0 * z - r.5 as f64 * hu);
                let (e, st) = (p.col(r.2), p.tint(r.2, 0.7));
                p.c.line(vec![x, by, x, y]).fill(&st).width(1.5);
                p.c.oval(x - 5.0 * z, y - 5.0 * z, x + 5.0 * z, y + 5.0 * z).fill(&e).outline("");
            }
            let put = |p: &mut Self, r: &(f64, f64, char, Rich, Rich, usize), bx: f64, by: f64| {
                let bh = r.3.h() + if r.4.w > 0.0 { r.4.h() } else { 0.0 } + 8.0 * z;
                let bw = boxw(r);
                let (f, e, c) = (p.tint(r.2, 0.18), p.tint(r.2, 0.7), p.col(r.2));
                p.rr(bx, by, bx + bw, by + bh, 7.0 * z, &f, &e);
                p.put(&r.3, bx, by + 4.0 * z, bw, 0.5, 9, true, &c);
                p.put(&r.4, bx, by + 4.0 * z + r.3.h(), bw, 0.5, 9, false, &th.ink);
            };
            for r in &up {
                let bh = r.3.h() + if r.4.w > 0.0 { r.4.h() } else { 0.0 } + 8.0 * z;
                put(p, r, x0 + left(r), y0 + top - 6.0 * z - r.5 as f64 * hu - bh);
            }
            for r in &dn {
                let by = y + ax / 2.0 + 6.0 * z + r.5 as f64 * hd;
                let c = p.col(r.2);
                p.rr(x0 + r.0, by, x0 + r.1, by + 7.0 * z, 3.5 * z, &c, "");
                put(p, r, x0 + left(r), by + 11.0 * z);
            }
        });
    }

    /// a mind map: the topic in the middle, coloured branches both sides
    fn mind(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let c0 = self.rich(&b.arg, 11, true, 118.0 * z);
        let cw = c0.w + 26.0 * z;
        let gap = 34.0 * z;
        let sw = (iw - cw) / 2.0 - gap;
        let g = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
        let hs: Vec<f64> = rows.iter().map(|r| self.rich(&g(r, 1), 10, true, sw - 18.0 * z).h() + self.rich(&g(r, 2), 9, false, sw - 18.0 * z).h() + 15.0 * z).collect();
        let vg = 10.0 * z;
        let sum = |k: usize| hs.iter().skip(k).step_by(2).sum::<f64>() + vg * (hs.iter().skip(k).step_by(2).count().max(1) - 1) as f64;
        let h = sum(0).max(sum(1)).max(c0.h() + 30.0 * z);
        self.shell("", h, |p, x0, y0| {
            let (cx, cy) = (x0 + iw / 2.0, y0 + h / 2.0);
            for side in 0..2 {
                let mut y = y0 + (h - sum(side)) / 2.0;
                for i in (side..rows.len()).step_by(2) {
                    let r = &rows[i];
                    let c = g(r, 0).chars().next().unwrap_or('k');
                    let col = p.col(c);
                    let x = if side == 0 { x0 + iw - sw } else { x0 };
                    let (xa, xb) = if side == 0 { (cx + cw / 2.0 - 4.0, x) } else { (cx - cw / 2.0 + 4.0, x + sw) };
                    p.curve(xa, cy, xb, y + hs[i] / 2.0, &col, false);
                    let (f, e) = (p.tint(c, 0.13), p.tint(c, 0.7));
                    p.rr(x, y, x + sw, y + hs[i], 8.0 * z, &f, &e);
                    let k = p.write(&g(r, 1), x + 9.0 * z, y + 6.0 * z, sw - 18.0 * z, 0.0, 10, true, &col);
                    p.write(&g(r, 2), x + 9.0 * z, y + 8.0 * z + k, sw - 18.0 * z, 0.0, 9, false, &th.ink);
                    y += hs[i] + vg;
                }
            }
            let ch = c0.h() + 24.0 * z;
            let f = mixhex(&p.bg, &th.gold, 0.3);
            p.rr(cx - cw / 2.0, cy - ch / 2.0, cx + cw / 2.0, cy + ch / 2.0, 16.0 * z, &f, &th.gold);
            p.put(&c0, cx - cw / 2.0, cy - c0.h() / 2.0, cw, 0.5, 11, true, &th.ink);
        });
    }

    /// side by side cards: `c|title|line;;line`
    fn cards(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        let (n, title) = match b.arg.split_once(' ') {
            Some((a, t)) if a.parse::<usize>().is_ok() => (a.parse::<usize>().unwrap(), t.to_string()),
            _ => (b.arg.parse::<usize>().unwrap_or(2), if b.arg.parse::<usize>().is_ok() { String::new() } else { b.arg.clone() }),
        };
        if !title.is_empty() {
            let y = self.y;
            self.y += self.write(&title, 2.0, y, w, 0.0, 10, true, &th.gold) + 6.0 * z;
        }
        let gap = 10.0 * z;
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        // (two rows of two, not three and one)
        let per = n.min(((w + gap) / (170.0 * z + gap)) as usize).max(1);
        let per = rows.len().max(1).div_ceil(rows.len().max(1).div_ceil(per));
        let cw = (w - 1.0 - gap * (per - 1) as f64) / per as f64;
        for chunk in rows.chunks(per) {
            let laid: Vec<(char, Rich, Vec<Rich>)> = chunk.iter().map(|r| {
                (r[0].chars().next().unwrap_or('k'), self.rich(r.get(1).map(|s| s.as_str()).unwrap_or(""), 11, true, cw - 22.0 * z),
                 r.get(2).map(|s| s.as_str()).unwrap_or("").split(";;").map(|l| self.rich(l, 9, false, cw - 22.0 * z)).collect())
            }).collect();
            let h = laid.iter().map(|l| l.1.h() + l.2.iter().map(|r| r.h() + 3.0 * z).sum::<f64>() + 25.0 * z).fold(0.0, f64::max);
            for (i, (c, t, ls)) in laid.iter().enumerate() {
                let (x, y) = (i as f64 * (cw + gap), self.y);
                let (f, e, col) = (self.tint(*c, 0.1), self.tint(*c, 0.55), self.col(*c));
                self.rr(x, y, x + cw, y + h, 9.0 * z, &f, &e);
                self.c.rect(x + 9.0 * z, y + 1.0, x + cw - 9.0 * z, y + 4.0).fill(&col).outline("");
                self.put(t, x + 11.0 * z, y + 10.0 * z, cw, 0.0, 11, true, &col);
                let mut yy = y + 15.0 * z + t.h();
                for l in ls {
                    self.put(l, x + 11.0 * z, yy, cw, 0.0, 9, false, &th.ink);
                    yy += l.h() + 3.0 * z;
                }
            }
            self.y += h + gap;
        }
        self.y += 6.0 * z;
    }

    /// verb cards: `parler | to speak | parl-e, parl-es, parl-e, parl-ons, parl-ez, parl-ent`; with `boot`, the four
    /// forms that share a changed stem stand inside a boot outline
    fn conj_grid(&mut self, title: &str, rows: &[Vec<String>], boot: bool) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        if !title.is_empty() {
            let y = self.y;
            self.y += self.write(title, 2.0, y, w, 0.0, 10, true, &th.gold) + 6.0 * z;
        }
        let gap = 12.0 * z;
        let lh = self.fo.linespace(&self.font(10, true)) as f64 + 8.0 * z;
        // wide enough for the longest pair of forms
        let widths = |size: i32| {
            let (mut na, mut nb) = (90.0 * z, 110.0 * z);
            for r in rows {
                for (i, f) in conj_forms(r).iter().enumerate() {
                    let fw = self.rich(f, size, false, 1e9).w;
                    if i < 3 { na = na.max(fw) } else { nb = nb.max(fw) }
                }
            }
            (na, nb, na + nb + 52.0 * z)
        };
        // (smaller letters when a narrow page can't hold the pair)
        let sz = if widths(10).2 > w { 8 } else { 10 };
        let (na, nb, need) = widths(sz);
        let per = (((w + gap) / (need + gap)) as usize).clamp(1, 3).min(rows.len().max(1));
        let cw = (w - 1.0 - gap * (per - 1) as f64) / per as f64;
        for chunk in rows.chunks(per) {
            let hd = chunk.iter().map(|r| self.rich(&conj_title(r), 11, true, cw - 24.0 * z).h()).fold(0.0, f64::max);
            let h = hd + 3.0 * lh + 24.0 * z;
            for (ci, r) in chunk.iter().enumerate() {
                let (x, y) = (ci as f64 * (cw + gap), self.y);
                let (f, e) = (self.tint('v', 0.07), self.tint('v', 0.4));
                self.rr(x, y, x + cw, y + h, 9.0 * z, &f, &e);
                self.write(&conj_title(r), x + 12.0 * z, y + 8.0 * z, cw - 24.0 * z, 0.0, 11, true, &th.ink);
                let fs = conj_forms(r);
                let (gx, gy, gw) = (x + 10.0 * z, y + 14.0 * z + hd, cw - 20.0 * z);
                // the first column's width: its words and half of what's spare
                let half = na + (gw - na - nb) / 2.0;
                if boot {
                    let (bf, be) = (self.tint('a', 0.22), self.col('a'));
                    self.c.poly(vec![gx, gy, gx + half - 5.0, gy, gx + half - 5.0, gy + 2.0 * lh, gx + gw, gy + 2.0 * lh, gx + gw,
                                     gy + 3.0 * lh, gx, gy + 3.0 * lh]).fill(&bf).outline(&be).width(2.0);
                }
                for (i, fm) in fs.iter().enumerate().take(6) {
                    let (fx, fy) = (gx + (i / 3) as f64 * half + 8.0 * z, gy + (i % 3) as f64 * lh + 4.0 * z);
                    let r = self.rich(fm, sz, false, 1e9);
                    // Test me covers the verb, not who does it
                    let sub = r.lines[0].items.iter().find(|s| s.c != 's').map(|s| s.x).unwrap_or(0.0);
                    self.put(&r, fx, fy, gw, 0.0, sz, false, &self.col('v'));
                    if self.st.test && !self.st.shown.contains(&(self.n + 1)) {
                        let bg = if boot && (i < 3 || i == 5) { self.tint('a', 0.22) } else { f.clone() };
                        self.c.rect(fx + sub - 1.0, fy - 1.0, fx + r.w + 2.0, fy + r.lh).fill(&bg).outline("");
                    }
                    self.cover(fx + sub - 1.0, fy, r.w - sub + 3.0, r.lh);
                }
                self.speaker(x + cw - 24.0 * z, y + 17.0 * z, &fs.iter().map(|s| plain(s)).collect::<Vec<_>>().join(", "));
            }
            self.y += h + gap;
        }
        self.y += 4.0 * z;
    }

    /// the house of être: verbs of coming, going and changing, with their arrows
    fn house(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        // a narrow page: a taller house, with the labels on more lines
        let small = iw < 440.0 * z;
        let h = if small { 560.0 } else { 400.0 } * z;
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        self.shell(&b.arg, h, |p, x0, y0| {
            let q = |fx: f64, fy: f64| (x0 + fx * iw, y0 + fy * h);
            let wall = mixhex(&p.bg, &th.ink, 0.09);
            let (l, t) = q(0.29, 0.30);
            let (r, bt) = q(0.71, 0.93);
            let (ax, ay) = q(0.5, 0.05);
            p.c.poly(vec![l - 24.0 * z, t, ax, ay, r + 24.0 * z, t]).fill(&mixhex(&p.bg, &th.bad, 0.28)).outline(&th.bad);
            p.c.rect(l, t, r, bt).fill(&wall).outline(&th.edge);
            p.c.line(vec![x0, bt, x0 + iw, bt]).fill(&th.edge).width(2.0);
            // the stairs in the middle
            let (sx, n) = (l + (r - l) * 0.34, 6);
            let (sw, sh) = ((r - l) * 0.32 / n as f64, (bt - t) * 0.62 / n as f64);
            let mut st = vec![sx, bt];
            for i in 0..n {
                let (a, b) = (sx + i as f64 * sw, bt - (i + 1) as f64 * sh);
                st.extend([a, b, a + sw, b]);
            }
            st.extend([sx + n as f64 * sw, bt]);
            p.c.poly(st).fill(&mixhex(&p.bg, &th.gold, 0.25)).outline(&th.gold);
            for r in &rows {
                let g = |i: usize| r.get(i).cloned().unwrap_or_default();
                let nums: Vec<f64> = g(0).split_whitespace().filter_map(|v| v.parse().ok()).collect();
                if nums.len() < 2 {
                    continue;
                }
                let c = g(1).chars().next().unwrap_or('a');
                let (cx, cy) = q(nums[0], nums[1]);
                let (a, e) = (p.rich(&g(2), 10, true, 1e9), p.rich(&g(3), 8, false, if small { 74.0 } else { 130.0 } * z));
                let (bw, bh) = (a.w.max(e.w) + 14.0 * z, a.h() + e.h() + 6.0 * z);
                let bx = (cx - bw / 2.0).clamp(x0, x0 + iw - bw);
                if nums.len() >= 6 {
                    let (xa, ya) = q(nums[2], nums[3]);
                    let (xb, yb) = q(nums[4], nums[5]);
                    let col = p.col(c);
                    p.arrow(xa, ya, xb, yb, &col);
                }
                let (f, ed, col) = (p.tint(c, 0.2), p.tint(c, 0.8), p.col(c));
                p.rr(bx, cy - bh / 2.0, bx + bw, cy + bh / 2.0, 7.0 * z, &f, &ed);
                p.put(&a, bx, cy - bh / 2.0 + 3.0 * z, bw, 0.5, 10, true, &col);
                p.put(&e, bx, cy - bh / 2.0 + 3.0 * z + a.h(), bw, 0.5, 8, false, &th.ink);
            }
        });
    }

    fn clocks(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let per = ((iw / (128.0 * z)) as usize).max(1).min(b.rows.len().max(1));
        let (cw, r) = (iw / per as f64, 34.0 * z);
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let hs: Vec<f64> = rows.chunks(per).map(|ch| ch.iter().map(|r| r[1..].iter().enumerate().map(|(i, t)| self.rich(t, 9, i == 0, cw - 10.0 * z).h()).sum::<f64>())
            .fold(0.0, f64::max) + 86.0 * z).collect();
        self.shell(&b.arg, hs.iter().sum(), |p, x0, y0| {
            let mut y = y0;
            for (li, ch) in rows.chunks(per).enumerate() {
                for (i, row) in ch.iter().enumerate() {
                    let (hh, mm) = row[0].split_once(':').map(|(a, b)| (a.parse::<f64>().unwrap_or(0.0), b.parse::<f64>().unwrap_or(0.0))).unwrap_or((0.0, 0.0));
                    let (cx, cy) = (x0 + (i as f64 + 0.5) * cw, y + r + 3.0);
                    p.c.oval(cx - r, cy - r, cx + r, cy + r).fill(&mixhex(&p.bg, &th.ink, 0.08)).outline(&th.gold).width(2.0);
                    // et (first half) is green, moins (second half) is red
                    if mm > 0.0 {
                        let (c, ex) = if mm <= 30.0 { (th.good.clone(), -mm * 6.0) } else { (th.bad.clone(), (60.0 - mm) * 6.0) };
                        let q = r - 4.0 * z;
                        let steps = 16;
                        let mut pts = vec![cx, cy];
                        for s in 0..=steps {
                            let a = (90.0 + ex * s as f64 / steps as f64).to_radians();
                            pts.extend([cx + q * a.cos(), cy - q * a.sin()]);
                        }
                        p.c.poly(pts).fill(&mixhex(&p.bg, &c, 0.35)).outline("");
                    }
                    for k in 0..12 {
                        let a = (k as f64 * 30.0).to_radians();
                        p.c.line(vec![cx + (r - 6.0 * z) * a.sin(), cy - (r - 6.0 * z) * a.cos(), cx + (r - 2.0) * a.sin(), cy - (r - 2.0) * a.cos()]).fill(&th.grey);
                    }
                    let (ah, am) = (((hh + mm / 60.0) * 30.0).to_radians(), (mm * 6.0).to_radians());
                    p.c.line(vec![cx, cy, cx + r * 0.5 * ah.sin(), cy - r * 0.5 * ah.cos()]).fill(&th.ink).width(4.0).cap("round");
                    p.c.line(vec![cx, cy, cx + r * 0.78 * am.sin(), cy - r * 0.78 * am.cos()]).fill(&th.gold).width(2.0).cap("round");
                    let mut yy = y + 2.0 * r + 10.0 * z;
                    for (j, t) in row[1..].iter().enumerate() {
                        let ink = if j == 0 { th.ink.clone() } else { th.grey.clone() };
                        yy += p.write(t, x0 + i as f64 * cw + 5.0 * z, yy, cw - 10.0 * z, 0.5, 9, j == 0, &ink);
                    }
                }
                y += hs[li];
            }
        });
    }

    /// words along a line from one end to the other (jamais ... toujours)
    fn scale(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let n = rows.len().max(1);
        let cw = iw / n as f64;
        let h = rows.iter().map(|r| r.iter().enumerate().map(|(i, t)| self.rich(t, 9, i == 0, cw - 8.0 * z).h()).sum::<f64>()).fold(0.0, f64::max);
        self.shell(&b.arg, h + 34.0 * z, |p, x0, y0| {
            let y = y0 + 11.0 * z;
            let mix = |t: f64| if t < 0.5 { mixhex(&th.bad, &th.gold, t * 2.0) } else { mixhex(&th.gold, &th.good, t * 2.0 - 1.0) };
            let seg = 40;
            for i in 0..seg {
                let (a, b) = (i as f64 / seg as f64, (i + 1) as f64 / seg as f64);
                p.c.rect(x0 + a * iw, y - 4.0 * z, x0 + b * iw + 1.0, y + 4.0 * z).fill(&mix(a)).outline("");
            }
            for (i, r) in rows.iter().enumerate() {
                let cx = x0 + (i as f64 + 0.5) * cw;
                let col = mix(i as f64 / (n - 1).max(1) as f64);
                p.c.oval(cx - 8.0 * z, y - 8.0 * z, cx + 8.0 * z, y + 8.0 * z).fill(&col).outline(&p.bg.clone()).width(2.0);
                let mut yy = y + 15.0 * z;
                for (j, t) in r.iter().enumerate() {
                    let ink = if j == 0 { col.clone() } else { th.ink.clone() };
                    yy += p.write(t, cx - cw / 2.0 + 4.0 * z, yy, cw - 8.0 * z, 0.5, 9, j == 0, &ink);
                }
            }
        });
    }

    /// where things are: a ball and a box for each preposition of place
    fn pos(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let per = ((iw / (112.0 * z)) as usize).max(1);
        let cw = iw / per as f64;
        let lh = self.fo.linespace(&self.font(9, true)) as f64;
        let ch = 74.0 * z + 2.0 * lh + 12.0 * z;
        self.shell(&b.arg, rows.len().div_ceil(per) as f64 * ch, |p, x0, y0| {
            for (i, r) in rows.iter().enumerate() {
                let (cx, cy) = (x0 + ((i % per) as f64 + 0.5) * cw, y0 + (i / per) as f64 * ch + 40.0 * z);
                let (s, br) = (17.0 * z, 7.0 * z);
                let (bf, be) = (mixhex(&p.bg, &th.gold, 0.3), th.gold.clone());
                let sq = |p: &mut Self, x: f64| {
                    p.c.rect(x - s, cy - s, x + s, cy + s).fill(&bf).outline(&be).width(2.0);
                };
                let mut balls = vec![];
                let far = 21.0 * z;
                match r[0].as_str() {
                    "on" => { sq(p, cx); balls.push((cx, cy - s - br)) }
                    "under" => { sq(p, cx); balls.push((cx, cy + s + br)) }
                    "in" => { sq(p, cx); balls.push((cx, cy)) }
                    "front" => { sq(p, cx - 5.0 * z); balls.push((cx + 7.0 * z, cy + 12.0 * z)) }
                    "behind" => {
                        let c = p.col('o');
                        p.c.oval(cx + s - br, cy - s - br, cx + s + br, cy - s + br).fill(&c).outline("");
                        sq(p, cx);
                    }
                    "beside" => { sq(p, cx - 10.0 * z); balls.push((cx - 10.0 * z + s + br + 2.0, cy + s - br)) }
                    "between" => { sq(p, cx - far - 5.0 * z); sq(p, cx + far + 5.0 * z); balls.push((cx, cy)) }
                    "left" => { sq(p, cx + 12.0 * z); balls.push((cx - far - 3.0 * z, cy)); let c = p.col('o'); p.arrow(cx - 8.0 * z, cy - 26.0 * z, cx - 34.0 * z, cy - 26.0 * z, &c) }
                    "right" => { sq(p, cx - 12.0 * z); balls.push((cx + far + 3.0 * z, cy)); let c = p.col('o'); p.arrow(cx + 8.0 * z, cy - 26.0 * z, cx + 34.0 * z, cy - 26.0 * z, &c) }
                    "far" => { sq(p, cx - 26.0 * z); balls.push((cx + 38.0 * z, cy)); let c = th.grey.clone(); p.c.line(vec![cx - 5.0 * z, cy, cx + 28.0 * z, cy]).fill(&c).dash(&[3, 3]) ; }
                    "near" => { sq(p, cx - 8.0 * z); balls.push((cx + 22.0 * z, cy)) }
                    "opposite" => { sq(p, cx - 22.0 * z); balls.push((cx + 30.0 * z, cy)); let c = p.col('o'); p.arrow(cx + 20.0 * z, cy, cx + 1.0 * z, cy, &c) }
                    "above" => { sq(p, cx); balls.push((cx, cy - s - 14.0 * z)) }
                    _ => {
                        // around / at someone's
                        sq(p, cx);
                        for a in 0..8 {
                            let a = (a as f64 * 45.0).to_radians();
                            balls.push((cx + 30.0 * z * a.cos(), cy + 28.0 * z * a.sin()));
                        }
                    }
                }
                let c = p.col('o');
                let k = if balls.len() > 1 { 3.5 * z } else { br };
                for (x, y) in balls {
                    p.c.oval(x - k, y - k, x + k, y + k).fill(&c).outline("");
                }
                let ty = cy + 34.0 * z;
                p.write(r.get(1).map(|s| s.as_str()).unwrap_or(""), cx - cw / 2.0, ty, cw, 0.5, 9, true, &th.ink);
                if !p.cover(cx - cw / 2.0 + 14.0 * z, ty + lh + 2.0, cw - 28.0 * z, lh) {
                    p.write(r.get(2).map(|s| s.as_str()).unwrap_or(""), cx - cw / 2.0, ty + lh + 1.0, cw, 0.5, 8, false, &th.grey);
                }
            }
        });
    }

    /// a text type as a sheet of paper, each part labelled in the margin
    fn sheet(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let g = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
        let lw = (iw * 0.27).min(170.0 * z);
        let pw = iw - lw - 22.0 * z;
        let hs: Vec<f64> = rows.iter().map(|r| self.rich(&g(r, 2), 10, false, pw - 28.0 * z).h().max(self.rich(&g(r, 1), 9, true, lw - 12.0 * z).h()) + 13.0 * z).collect();
        let h = hs.iter().sum::<f64>() + 16.0 * z;
        self.shell(&b.arg, h, |p, x0, y0| {
            let px = x0 + lw + 22.0 * z;
            let paper = mixhex(&p.bg, &th.ink, 0.10);
            p.rr(px, y0, px + pw, y0 + h, 4.0 * z, &paper, &th.edge);
            let mut y = y0 + 8.0 * z;
            for (r, h) in rows.iter().zip(&hs) {
                let c = g(r, 0).chars().next().unwrap_or('k');
                let (col, f) = (p.col(c), p.tint(c, 0.16));
                let l = p.rich(&g(r, 1), 9, true, lw - 12.0 * z);
                let my = y + h / 2.0;
                p.rr(x0, my - l.h() / 2.0 - 4.0 * z, x0 + lw, my + l.h() / 2.0 + 4.0 * z, 6.0 * z, &f, &col);
                p.put(&l, x0 + 6.0 * z, my - l.h() / 2.0, lw - 12.0 * z, 0.5, 9, true, &col);
                p.arrow(x0 + lw + 2.0, my, px - 1.0, my, &col);
                p.c.rect(px + 5.0 * z, y + 4.0 * z, px + 8.0 * z, y + h - 4.0 * z).fill(&col).outline("");
                p.write(&g(r, 2), px + 16.0 * z, y + 6.0 * z, pw - 28.0 * z, 0.0, 10, false, &th.ink);
                y += h;
            }
        });
    }

    /// word cards in columns, each with its gender's colour
    fn vocab(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        if !b.arg.is_empty() {
            let y = self.y;
            self.y += self.write(&b.arg, 2.0, y, w, 0.0, 10, true, &th.gold) + 6.0 * z;
        }
        let gap = 7.0 * z;
        let per = (((w + gap) / (195.0 * z + gap)) as usize).clamp(1, 4);
        let cw = (w - 1.0 - gap * (per - 1) as f64) / per as f64;
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        for chunk in rows.chunks(per) {
            let tw = cw - 36.0 * z;
            let laid: Vec<(Rich, Rich)> = chunk.iter().map(|r| (self.rich(r.get(1).map(|s| s.as_str()).unwrap_or(""), 10, true, tw),
                                                                self.rich(r.get(2).map(|s| s.as_str()).unwrap_or(""), 9, false, tw))).collect();
            let h = laid.iter().map(|l| l.0.h() + l.1.h() + 9.0 * z).fold(0.0, f64::max);
            for (i, (a, e)) in laid.iter().enumerate() {
                let (x, y) = (i as f64 * (cw + gap), self.y);
                let c = chunk[i][0].chars().next().unwrap_or('k');
                let (f, ed, col) = (self.tint(c, 0.1), self.tint(c, 0.32), self.col(c));
                self.rr(x, y, x + cw, y + h, 6.0 * z, &f, &ed);
                self.c.rect(x + 1.0, y + 5.0 * z, x + 4.0 * z, y + h - 5.0 * z).fill(&col).outline("");
                self.put(a, x + 11.0 * z, y + 4.0 * z, tw, 0.0, 10, true, &col);
                if !self.cover(x + 10.0 * z, y + 5.0 * z + a.h(), tw - 4.0 * z, e.h()) {
                    self.put(e, x + 11.0 * z, y + 4.0 * z + a.h(), tw, 0.0, 9, false, &th.ink);
                }
                self.speaker(x + cw - 20.0 * z, y + h / 2.0, &chunk[i][1].clone());
            }
            self.y += h + gap;
        }
        self.y += 9.0 * z;
    }

    fn examples(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        if !b.arg.is_empty() {
            let y = self.y;
            self.y += self.write(&b.arg, 2.0, y, w, 0.0, 10, true, &th.gold) + 6.0 * z;
        }
        for r in &b.rows {
            let c = cells(r);
            let half = (w - 40.0 * z) / 2.0;
            let (a, e) = (self.rich(&c[0], 10, false, half), self.rich(c.get(1).map(|s| s.as_str()).unwrap_or(""), 9, false, half - 10.0 * z));
            let h = a.h().max(e.h()) + 9.0 * z;
            let y = self.y;
            self.speaker(2.0, y + 4.0 * z + a.lh / 2.0, &c[0]);
            self.put(&a, 24.0 * z, y + 4.0 * z, half, 0.0, 10, false, &th.ink);
            if !self.cover(40.0 * z + half, y + 3.0 * z, half - 6.0 * z, h - 6.0 * z) {
                self.put(&e, 40.0 * z + half, y + 5.0 * z, half, 0.0, 9, false, &th.grey);
            }
            self.c.line(vec![0.0, y + h, w - 1.0, y + h]).fill(&mixhex(&self.bg, &th.ink, 0.08));
            self.y += h + 1.0;
        }
        self.y += 13.0 * z;
    }

    /// the oral's picture, cut into the zones you describe
    fn stim(&mut self, b: &Block, iw: f64) {
        let z = self.z;
        let th = self.k.th.clone();
        let h = 270.0 * z;
        self.shell(&b.arg, h, |p, x0, y0| {
            let zones = [(0.0, 0.0, 1.0, 0.24, 't', "À l'arrière-plan // in the background"),
                         (0.0, 0.24, 0.31, 0.72, 'm', "À gauche // on the left"),
                         (0.31, 0.24, 0.69, 0.72, 'v', "Au centre / au milieu // in the middle"),
                         (0.69, 0.24, 1.0, 0.72, 'f', "À droite // on the right"),
                         (0.0, 0.72, 1.0, 1.0, 'a', "Au premier plan // in the foreground")];
            for (a, t, c, d, k, s) in zones {
                let (x1, y1, x2, y2) = (x0 + a * iw + 2.0, y0 + t * h + 2.0, x0 + c * iw - 2.0, y0 + d * h - 2.0);
                let (f, e, col) = (p.tint(k, 0.16), p.tint(k, 0.7), p.col(k));
                p.rr(x1, y1, x2, y2, 6.0 * z, &f, &e);
                let r = p.rich(s, 11, true, x2 - x1 - 12.0 * z);
                p.put(&r, x1, (y1 + y2 - r.h()) / 2.0, x2 - x1, 0.5, 11, true, &col);
            }
            let _ = &th;
        });
    }

    /// one bar cut into coloured shares: `c|label|value|note`
    fn bars(&mut self, b: &Block, iw: f64) {
        let (z, th) = (self.z, self.k.th.clone());
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let val = |r: &Vec<String>| r.get(2).and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
        let total: f64 = rows.iter().map(val).sum::<f64>().max(1.0);
        let lw = |r: &Vec<String>| iw * val(r) / total;
        // a part too thin for its name: the names go in a list under the bar
        if rows.iter().any(|r| lw(r) < 74.0 * z) {
            let words: Vec<String> = rows.iter().map(|r| format!("{{{}:{}}}: {}", r[0], r[1], [r[2].as_str(), r.get(3).map(|s| s.as_str()).unwrap_or("")].join(", ").trim_end_matches(", "))).collect();
            let h: f64 = words.iter().map(|t| self.rich(t, 10, false, iw).h() + 3.0 * z).sum();
            self.shell(&b.arg, h + 38.0 * z, |p, x0, y0| {
                let (mut x, mut y) = (x0, y0 + 36.0 * z);
                for (r, t) in rows.iter().zip(&words) {
                    let c = r[0].chars().next().unwrap_or('k');
                    let (f, e) = (p.tint(c, 0.45), p.col(c));
                    p.c.rect(x + 1.0, y0, x + lw(r) - 1.0, y0 + 28.0 * z).fill(&f).outline(&e);
                    if lw(r) > 26.0 * z {
                        p.write(&r[2], x, y0 + 5.0 * z, lw(r), 0.5, 11, true, &th.ink);
                    }
                    x += lw(r);
                    y += p.write(t, x0, y, iw, 0.0, 10, false, &th.ink) + 3.0 * z;
                }
            });
            return;
        }
        let h = rows.iter().map(|r| self.rich(&r[1], 9, true, lw(r) - 8.0 * z).h() + self.rich(r.get(3).map(|s| s.as_str()).unwrap_or(""), 8, false, lw(r) - 8.0 * z).h())
            .fold(0.0, f64::max);
        self.shell(&b.arg, h + 38.0 * z, |p, x0, y0| {
            let mut x = x0;
            for r in &rows {
                let w = lw(r);
                let c = r[0].chars().next().unwrap_or('k');
                let (f, e, col) = (p.tint(c, 0.45), p.col(c), p.col(c));
                p.c.rect(x + 1.0, y0, x + w - 1.0, y0 + 28.0 * z).fill(&f).outline(&e);
                p.write(&r[2], x, y0 + 5.0 * z, w, 0.5, 11, true, &th.ink);
                let k = p.write(&r[1], x + 4.0 * z, y0 + 34.0 * z, w - 8.0 * z, 0.5, 9, true, &col);
                p.write(r.get(3).map(|s| s.as_str()).unwrap_or(""), x + 4.0 * z, y0 + 34.0 * z + k, w - 8.0 * z, 0.5, 8, false, &th.grey);
                x += w;
            }
        });
    }

    /// the verb explorer: pick a verb, see its tenses with every ending coloured
    fn verbs(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        let list: Vec<(String, String)> = b.rows.iter().map(|r| cells(r)).map(|c| (c[0].clone(), c.get(1).cloned().unwrap_or_default())).collect();
        let cur = if list.iter().any(|v| v.0 == self.st.verb) { self.st.verb.clone() } else { list[0].0.clone() };
        let (mut x, fb) = (0.0, self.font(9, true));
        let lh = self.fo.linespace(&fb) as f64 + 7.0 * z;
        for (v, _) in &list {
            let tw = self.fo.width(&fb, v) as f64 + 16.0 * z;
            if x > 0.0 && x + tw > w - 1.0 {
                x = 0.0;
                self.y += lh + 5.0 * z;
            }
            let on = *v == cur;
            let (f, e) = (self.tint('v', if on { 0.5 } else { 0.08 }), self.tint('v', if on { 1.0 } else { 0.35 }));
            let y = self.y;
            self.rr(x, y, x + tw, y + lh, 8.0 * z, &f, &e);
            self.c.text(x + tw / 2.0, y + lh / 2.0, v).fill(&th.ink).font(fb.clone());
            self.hits.push(([x, y, x + tw, y + lh], Hit::Verb(v.clone())));
            x += tw + 5.0 * z;
        }
        self.y += lh + 14.0 * z;
        let gloss = list.iter().find(|v| v.0 == cur).map(|v| v.1.clone()).unwrap_or_default();
        let y = self.y;
        self.y += self.write(&format!("{{v:{cur}}}  {gloss}"), 2.0, y, w, 0.0, 14, false, &th.grey) + 8.0 * z;
        let rows = tenses(&cur);
        self.conj_grid("", &rows, false);
    }
}

fn conj_title(r: &[String]) -> String {
    let g = |i: usize| r.get(i).map(|s| s.as_str()).unwrap_or("");
    if g(1).is_empty() { g(0).to_string() } else { format!("{}  {{g:{}}}", g(0), g(1)) }
}

/// the six forms with their pronouns and coloured parts: "parl-ons" becomes nous parl + ons
fn conj_forms(r: &[String]) -> Vec<String> {
    let pron = ["je", "tu", "il / elle", "nous", "vous", "ils / elles"];
    r.get(2).map(|s| s.as_str()).unwrap_or("").split(',').enumerate().map(|(i, f)| {
        let f = f.trim();
        let (st, en) = f.rsplit_once('-').unwrap_or((f, ""));
        let first = fold(f).chars().next().unwrap_or('x');
        let p = pron.get(i).copied().unwrap_or("");
        // je becomes j' before a vowel (and before the silent h of habiter)
        let p = if i == 0 && ("aeiouy".contains(first) || f.starts_with("hab")) { "j'".to_string() } else { format!("{p} ") };
        let en = if en.is_empty() { String::new() } else { format!("{{e:{en}}}") };
        let st = match st.split_once('+') {
            Some((a, v)) => format!("{{a:{}}} {{v:{}}}", a.trim(), v.trim()),
            None if st.is_empty() => String::new(),
            None => format!("{{v:{st}}}"),
        };
        format!("{{s:{}}}{}{st}{en}", p.trim_end(), if p.ends_with(' ') { " " } else { "" })
    }).collect()
}

/// a verb's tenses as conj rows, from the same tables as "conjugate aller" in chat (study.rs)
pub fn tenses(verb: &str) -> Vec<Vec<String>> {
    let Some(v) = crate::study::verb_parts(verb) else { return vec![] };
    let fold_n = |a: &str, b: &str| a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    // the present: what its six forms share is the stem
    let share = v.pres.iter().skip(1).fold(v.pres[0].chars().count(), |n, f| n.min(fold_n(&v.pres[0], f)));
    let cut = |f: &str| {
        let ends = ["issons", "issez", "issent", "ons", "ez", "ent", "es", "is", "it", "s", "t", "x", "d", "e"];
        let e = ends.iter().find(|e| f.ends_with(**e) && f.chars().count() > e.chars().count() + 1).copied().unwrap_or("");
        let n = f.len() - e.len();
        if share == 0 || e.is_empty() { f.to_string() } else { format!("{}-{e}", &f[..n]) }
    };
    let row = |n: &str, g: &str, f: Vec<String>| vec![n.to_string(), g.to_string(), f.join(",")];
    let fixed = |st: &str, e: [&str; 6]| e.iter().map(|x| format!("{st}-{x}")).collect::<Vec<_>>();
    let ais = ["ais", "ais", "ait", "ions", "iez", "aient"];
    // before -ions / -iez the soft g and c need no help: nous mangions, nous commencions
    let imp: Vec<String> = ais.iter().map(|e| {
        let st = if e.starts_with('i') && v.imp.ends_with("ge") && verb.ends_with("ger") { v.imp[..v.imp.len() - 1].to_string() }
            else if e.starts_with('i') && v.imp.ends_with('ç') { format!("{}c", v.imp.trim_end_matches('ç')) } else { v.imp.clone() };
        format!("{st}-{e}")
    }).collect();
    let agree = if v.etre { ["(e)", "(e)", "(e)", "(e)s", "(e)(s)", "(e)s"] } else { [""; 6] };
    let pc = v.aux.iter().zip(agree).map(|(a, g)| if g.is_empty() { format!("{a}+{}", v.pp) } else { format!("{a}+{}-{g}", v.pp) }).collect();
    let vais = ["vais", "vas", "va", "allons", "allez", "vont"].iter().map(|a| format!("{a}+{verb}")).collect();
    vec![row("Présent", "I do / am doing", v.pres.iter().map(|f| cut(f)).collect()),
         row("Passé composé", if v.etre { "I did, with être" } else { "I did, with avoir" }, pc),
         row("Imparfait", "I was doing / used to", imp),
         row("Futur proche", "I'm going to do", vais),
         row("Futur simple", "I will do", fixed(&v.fut, ["ai", "as", "a", "ons", "ez", "ont"])),
         row("Conditionnel", "I would do", fixed(&v.fut, ais))]
}

/// what was drawn: the page's height and what a click on it does (in canvas pixels, the last match wins)
#[derive(Default, Clone)]
pub struct Drawn {
    pub h: i32,
    pub hits: Vec<([f64; 4], Hit)>,
}

impl Drawn {
    pub fn at(&self, x: f64, y: f64) -> Option<&Hit> {
        self.hits.iter().rev().find(|(r, _)| x >= r[0] && x < r[2] && y >= r[1] && y < r[3]).map(|h| &h.1)
    }
}

/// draw a page (or the search for `st.query`) on the canvas, `w` pixels wide
pub fn draw(c: &mut Canvas, fo: &dyn Fonts, look: &Look, bg: &str, book: &str, id: &str, st: &State, w: i32) -> Drawn {
    *c = Canvas::default();
    let zk = look.zk_f * st.scale();
    let z = crate::hubside::zk_size(zk, 10) as f64 / 10.0;
    // on a wide screen the page keeps a readable width, in the middle
    let full = w as f64;
    let w = full.min(1080.0 * z);
    let sty = style(book);
    let mut th = look.th.clone();
    if !sty.accent.is_empty() {
        th.gold = sty.accent.into();
    }
    let look = &Look { th: &th, ui: look.ui, serif: look.serif, jp: look.jp, zk_f: zk };
    let mut p = Pen { c, fo, k: look, st, bg: bg.into(), w, y: 4.0, z, hits: vec![], n: 0, round: sty.round, serif: false, loud: book == "french" };
    if !st.query.is_empty() {
        let hits = search(book, &st.query);
        let n = hits.len();
        let y = p.y;
        p.y += p.write(&format!("{n} page{} with \u{201c}{}\u{201d}", if n == 1 { "" } else { "s" }, st.query.replace(['{', '}'], "")), 0.0, y, w, 0.0, 13, true, &th.ink) + 12.0 * z;
        if n == 0 {
            let y = p.y;
            p.y += p.write(sty.try_, 0.0, y, w, 0.0, 10, false, &th.grey);
        }
        for (pg, line) in hits {
            let r = p.rich(&crate::mdtext::clip(&line, 150).replace(['{', '}'], ""), 9, false, w - 28.0 * z);
            let t = p.rich(&pg.title, 11, true, w - 28.0 * z);
            let (y, h) = (p.y, r.h() + t.h() + 16.0 * z);
            let f = mixhex(bg, &th.gold, 0.08);
            p.rr(0.0, y, w - 1.0, y + h, 8.0 * z, &f, &th.line);
            p.put(&t, 14.0 * z, y + 7.0 * z, w, 0.0, 11, true, &th.gold);
            p.put(&r, 14.0 * z, y + 9.0 * z + t.h(), w, 0.0, 9, false, &th.ink);
            p.hits.push(([0.0, y, w, y + h], Hit::Go(pg.id.clone())));
            p.y += h + 8.0 * z;
        }
    } else {
        let pg = page(book, id);
        p.motif(book);
        let kf = Font::new(look.jp, crate::hubside::zk_size(look.zk_f, 26), false);
        let kw = fo.width(&kf, &pg.kanji) as f64;
        let y = p.y;
        p.c.text(0.0, y, &pg.kanji).anchor("nw").fill(&mixhex(&th.gold, bg, 0.15)).font(kf.clone());
        let tx = kw + 16.0 * z;
        let tf = Font::new(look.serif, crate::hubside::zk_size(look.zk_f, 17), false);
        p.c.text(tx, y, &pg.title).anchor("nw").fill(&th.ink).font(tf.clone());
        let th_ = fo.linespace(&tf) as f64;
        let sh = p.write(&pg.sub, tx, y + th_ + 1.0, w - tx, 0.0, 9, false, &th.grey);
        p.y += (th_ + sh).max(fo.linespace(&kf) as f64) + 14.0 * z;
        for b in &pg.blocks {
            p.block(b);
        }
        p.next(page(book, step(book, id, 1)));
    }
    let h = p.y + 20.0 * z;
    if full > w {
        let dx = ((full - w) / 2.0).floor();
        for it in &mut p.c.items {
            for (i, v) in it.coords.iter_mut().enumerate() {
                if i % 2 == 0 {
                    *v += dx;
                }
            }
        }
        for r in &mut p.hits {
            (r.0[0], r.0[2]) = (r.0[0] + dx, r.0[2] + dx);
        }
        p.w = full;
    }
    p.paper(book, h);
    Drawn { h: h as i32, hits: p.hits }
}
