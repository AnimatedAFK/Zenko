//! (Rust, new beyond zenko.py) French oral practice, the material and the feedback: the examiner's questions, model
//! answers and ten pictures (data/oral/french.txt + PNGs), the recorded French voice (data/oral/voice.bin, made by
//! tools/make_oral_voice.py, so no French Windows voice is needed), and `check`, which reads what the student said and
//! lists what's there, usual mistakes and richer phrases. The window is oralwin.rs. All of it works offline.

use crate::tkcanvas::Photo;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).unwrap())
    }};
}

const TEXT: &str = include_str!("../data/oral/french.txt");
static VOICE: &[u8] = include_bytes!("../data/oral/voice.bin");
const PICS: [(&str, &[u8]); 10] = [
    ("repas", include_bytes!("../data/oral/repas.png")), ("foot", include_bytes!("../data/oral/foot.png")),
    ("fete", include_bytes!("../data/oral/fete.png")), ("plage", include_bytes!("../data/oral/plage.png")),
    ("cafe", include_bytes!("../data/oral/cafe.png")), ("velo", include_bytes!("../data/oral/velo.png")),
    ("classe", include_bytes!("../data/oral/classe.png")), ("marche", include_bytes!("../data/oral/marche.png")),
    ("nature", include_bytes!("../data/oral/nature.png")), ("neige", include_bytes!("../data/oral/neige.png")),
];

#[derive(Clone, Debug, Default)]
pub struct Topic {
    pub id: String,
    pub kanji: String,
    pub fr: String,
    pub en: String,
}

#[derive(Clone, Debug, Default)]
pub struct Question {
    pub id: String,
    /// present | past | future | conditional: the tense it asks for
    pub tense: String,
    pub fr: String,
    pub en: String,
    pub start: String,
    pub model: String,
    pub theme: String,
    /// "" for a general question
    pub scene: String,
}

#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub id: String,
    pub theme: String,
    pub fr: String,
    pub en: String,
    pub words: Vec<(String, String)>,
    pub model: String,
}

#[derive(Debug, Default)]
pub struct Bank {
    pub says: Vec<(String, String, String)>,
    pub themes: Vec<Topic>,
    pub scenes: Vec<Scene>,
    pub qs: Vec<Question>,
}

fn parse(src: &str) -> Bank {
    let mut b = Bank::default();
    let parts = |s: &str| -> Vec<String> { s.split('|').map(|p| p.trim().to_string()).collect() };
    let (mut theme, mut scene, mut in_q) = (String::new(), String::new(), false);
    for raw in src.lines() {
        let t = raw.trim();
        if let Some(r) = t.strip_prefix("@say ") {
            let p = parts(r);
            b.says.push((p[0].clone(), p[1].clone(), p[2].clone()));
        } else if let Some(r) = t.strip_prefix("@theme ") {
            let p = parts(r);
            (theme, scene, in_q) = (p[0].clone(), String::new(), false);
            b.themes.push(Topic { id: p[0].clone(), kanji: p[1].clone(), fr: p[2].clone(), en: p[3].clone() });
        } else if let Some(r) = t.strip_prefix("@scene ") {
            let p = parts(r);
            (theme, scene, in_q) = (p[1].clone(), p[0].clone(), false);
            b.scenes.push(Scene { id: p[0].clone(), theme: p[1].clone(), fr: p[2].clone(), en: p[3].clone(), ..Default::default() });
        } else if let Some(r) = t.strip_prefix("* ") {
            let p = parts(r);
            if let Some(s) = b.scenes.last_mut() {
                s.words.push((p[0].clone(), p[1].clone()));
            }
        } else if let Some(r) = t.strip_prefix("? ") {
            let p = parts(r);
            in_q = true;
            b.qs.push(Question { id: p[0].clone(), tense: p[1].clone(), fr: p[2].clone(), en: p[3].clone(),
                                 theme: theme.clone(), scene: scene.clone(), ..Default::default() });
        } else if let Some(r) = t.strip_prefix("> ") {
            if let Some(q) = b.qs.last_mut() {
                q.start = r.trim().into();
            }
        } else if let Some(r) = t.strip_prefix("= ") {
            if in_q {
                if let Some(q) = b.qs.last_mut() {
                    q.model = r.trim().into();
                }
            } else if let Some(s) = b.scenes.last_mut() {
                s.model = r.trim().into();
            }
        }
    }
    b
}

pub fn bank() -> &'static Bank {
    static B: OnceLock<Bank> = OnceLock::new();
    B.get_or_init(|| parse(TEXT))
}

impl Bank {
    pub fn q(&self, id: &str) -> Option<&Question> {
        self.qs.iter().find(|q| q.id == id)
    }
    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }
    pub fn theme(&self, id: &str) -> Option<&Topic> {
        self.themes.iter().find(|t| t.id == id)
    }
    pub fn say(&self, id: &str) -> (&str, &str) {
        self.says.iter().find(|s| s.0 == id).map(|s| (s.1.as_str(), s.2.as_str())).unwrap_or(("", ""))
    }
}

// ---- the recorded voice ------------------------------------------------------------------------------------------

/// voice.bin's clips: id -> (milliseconds, Ogg Vorbis bytes)
fn clips() -> &'static HashMap<String, (u32, &'static [u8])> {
    static C: OnceLock<HashMap<String, (u32, &'static [u8])>> = OnceLock::new();
    C.get_or_init(|| clips_of(VOICE).unwrap_or_default())
}

fn clips_of(b: &'static [u8]) -> Option<HashMap<String, (u32, &'static [u8])>> {
    if b.get(..4)? != b"ZOV1" {
        return None;
    }
    let u32_ = |i: usize| -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) };
    let n = u16::from_le_bytes([*b.get(4)?, *b.get(5)?]) as usize;
    let mut i = 6;
    let mut out = HashMap::with_capacity(n);
    for _ in 0..n {
        let l = *b.get(i)? as usize;
        let id = String::from_utf8_lossy(b.get(i + 1..i + 1 + l)?).into_owned();
        i += 1 + l;
        let (ms, len) = (u32_(i)?, u32_(i + 4)? as usize);
        i += 8;
        out.insert(id, (ms, b.get(i..i + len)?));
        i += len;
    }
    Some(out)
}

/// how long a recording lasts, in seconds (0 when there's none)
pub fn clip_secs(id: &str) -> f64 {
    clips().get(id).map(|c| c.0 as f64 / 1000.0).unwrap_or(0.0)
}

/// a recording as a 16-bit WAV file's bytes
pub fn clip_wav(id: &str) -> Option<Vec<u8>> {
    let (_, ogg) = clips().get(id)?;
    let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(*ogg)).ok()?;
    let rate = r.ident_hdr.audio_sample_rate;
    let mut pcm: Vec<u8> = vec![];
    while let Ok(Some(p)) = r.read_dec_packet_itl() {
        pcm.extend(p.iter().flat_map(|s| s.to_le_bytes()));
    }
    let mut o = b"RIFF".to_vec();
    o.extend((36 + pcm.len() as u32).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(rate.to_le_bytes());
    o.extend((rate * 2).to_le_bytes());
    o.extend(2u16.to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend((pcm.len() as u32).to_le_bytes());
    o.extend(pcm);
    Some(o)
}

// ---- the pictures ------------------------------------------------------------------------------------------------

/// a picture `w` pixels wide (area averaged from the 912 px drawing), kept for the next time
pub fn photo(id: &str, w: usize) -> Option<Rc<Photo>> {
    thread_local! {
        static P: std::cell::RefCell<HashMap<(String, usize), Rc<Photo>>> = std::cell::RefCell::new(HashMap::new());
    }
    if let Some(p) = P.with(|p| p.borrow().get(&(id.to_string(), w)).cloned()) {
        return Some(p);
    }
    let (_, png) = PICS.iter().find(|p| p.0 == id)?;
    let (sw, sh, px) = crate::eyes::png_decode(png)?;
    let ph = Rc::new(shrink(sw, sh, &px, w.clamp(16, sw)));
    P.with(|p| p.borrow_mut().insert((id.to_string(), w), ph.clone()));
    Some(ph)
}

fn shrink(sw: usize, sh: usize, px: &[[u8; 4]], w: usize) -> Photo {
    let h = (sh * w / sw).max(1);
    let mut out = Vec::with_capacity(w * h);
    // each new pixel is the mean of the source box it covers, with the box's edges weighted
    let spans = |n: usize, s: usize| -> Vec<Vec<(usize, f32)>> {
        let k = s as f32 / n as f32;
        (0..n).map(|i| {
            let (a, b) = (i as f32 * k, (i + 1) as f32 * k);
            (a as usize..(b.ceil() as usize).min(s)).map(|j| (j, (b.min(j as f32 + 1.0) - a.max(j as f32)).max(0.0))).collect()
        }).collect()
    };
    let (xs, ys) = (spans(w, sw), spans(h, sh));
    for yy in &ys {
        for xx in &xs {
            let (mut c, mut t) = ([0f32; 3], 0f32);
            for &(y, wy) in yy {
                for &(x, wx) in xx {
                    let p = px[y * sw + x];
                    let k = wx * wy;
                    t += k;
                    for i in 0..3 {
                        c[i] += p[i] as f32 * k;
                    }
                }
            }
            let v = |i: usize| (c[i] / t.max(1e-6)).round() as u8;
            out.push([v(0), v(1), v(2), 255]);
        }
    }
    Photo { w, h, px: out }
}

// ---- the feedback ------------------------------------------------------------------------------------------------

/// one thing an examiner listens for
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub ok: bool,
    pub what: String,
    /// a phrase to add when it's missing
    pub add: String,
}

/// (what was said, what to say, why)
pub type Swap = (String, String, String);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feedback {
    pub words: usize,
    pub secs: f64,
    pub points: Vec<Point>,
    pub fixes: Vec<Swap>,
    pub richer: Vec<Swap>,
}

/// lower case, straight apostrophes, no hesitation sounds, single spaces
pub fn tidy(s: &str) -> String {
    let s = s.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'").replace(['\u{a0}', '\u{202f}'], " ");
    let s = rx!(r"\b(?:euh+|heu+|hum+|hmm+|ben|bah)\b[,.…]*").replace_all(&s, " ");
    rx!(r"\s+").replace_all(&s, " ").trim().to_string()
}

pub fn word_count(s: &str) -> usize {
    rx!(r"[\p{L}\d]+(?:['-][\p{L}\d]+)*").find_iter(s).count()
}

fn vowel(w: &str) -> bool {
    w.chars().next().is_some_and(|c| "aeiouyhàâéèêëîïôùûœ".contains(c))
}

/// a past tense: être or avoir with a participle, or the imparfait
pub fn has_past(t: &str) -> bool {
    const NOT: [&str; 12] = ["aussi", "midi", "ami", "parmi", "depuis", "lundi", "mardi", "jeudi", "samedi", "vendredi", "mercredi", "trois"];
    let pc = rx!(r"\b(?:j'ai|tu as|il a|elle a|on a|nous avons|vous avez|ils ont|elles ont|qui a|qui ont|\p{L}+ (?:a|ont))(?: (?:pas|jamais|beaucoup|bien|déjà|aussi|toujours|trop|tout|\p{L}+ment))? (\p{L}{2,}(?:é|ée|és|i|u|is|it|ert))\b");
    if pc.captures_iter(t).any(|c| !NOT.contains(&&c[1])) {
        return true;
    }
    rx!(r"\b(?:suis|es|est|sommes|êtes|sont)(?: \p{L}+ment| déjà| pas)? (?:allé|parti|venu|sorti|arrivé|resté|rentré|né|tombé|monté|entré|descendu|devenu|revenu|retourné)").is_match(t)
        || rx!(r"\b(?:c'était|j'étais|j'avais|était|étaient|étions|avait|avaient|avions|il y avait|faisait|faisaient|faisais)\b").is_match(t)
        || rx!(r"\b(?:je |j')(\p{L}{3,}ais)\b").captures_iter(t).any(|c| {
            !["sais", "vais", "fais", "connais", "plais", "reconnais", "mauvais"].contains(&&c[1]) && !rx!(r"(?:er|ir|dr|rr|vr|ur|tr)ais$").is_match(&c[1])
        })
}

pub fn has_future(t: &str) -> bool {
    rx!(r"\b(?:vais|vas|va|allons|allez|vont) (?:\p{L}+ment |aussi |me |se |nous |y )?\p{L}+(?:er|ir|re|oir)\b").is_match(t)
        || rx!(r"\b\p{L}*(?:er|ir|dr|rr|vr|aur|ser|fer)(?:ai|as|a|ons|ez|ont)\b").find_iter(t)
            .any(|m| !["sera", "fera"].contains(&m.as_str()) && rx!(r"(?:erai|irai|drai|rrai|vrai|aurai)$|(?:era|ira|aura|dra|rra)$|(?:erons|irons|aurons|drons)$|(?:eront|iront|auront|dront)$").is_match(m.as_str())
                 && !["vrai", "opéra", "caméra"].contains(&m.as_str()))
        || rx!(r"\b(?:sera|fera|seront|feront)\b").is_match(t)
}

pub fn has_conditional(t: &str) -> bool {
    rx!(r"\b(?:\p{L}+(?:er|ir|dr|rr|vr)|ir|aur|ser|fer)(?:ais|ait|ions|aient)\b").is_match(t)
}

fn tense_there(tense: &str, t: &str) -> bool {
    match tense {
        "past" => has_past(t),
        "future" => has_future(t),
        "conditional" => has_conditional(t),
        _ => true,
    }
}

const REASON: &str = r"\b(?:parce qu|par exemple|comme (?:le|la|les|des|un|une)\b|car\b|puisqu|comme ça|grâce|à cause|donc\b|c'est pourquoi|pour (?:\p{L}+(?:er|ir|re)|mieux)\b)";
const OPINION: &str = r"\b(?:je (?:pense|trouve|crois|préfère|suppose)|à mon avis|selon moi|pour moi|j'(?:aime|adore|espère)|je (?:n'aime|déteste)|on dirait|j'espère|je voudrais|préférée?s?\b|(?:très|trop) (?:content|fier|drôle|gentil|sympa|important)|c'(?:est|était) (?:très|trop|un peu)\b|c'(?:est|était) (?:\p{L}+ )?(?:super|génial|important|intéressant|magnifique|délicieux|difficile|bien|bon|utile|pratique|amusant|beau))";
const LINK: &str = r"\b(?:d'abord|ensuite|puis|enfin|après|mais|cependant|par contre|pourtant|de plus|en plus|aussi|surtout|par exemple|d'un côté|de l'autre|donc|quand|qui|par conséquent)\b";
const PLACE: &str = r"(?:à gauche|à droite|au centre|au milieu|au fond|premier plan|arrière-plan|à côté|derrière|devant|sur la photo|sur cette photo|on voit|on peut voir|la scène)";
const CULTURE: &str = r"\b(?:en france|la france|français|française|françaises|francophones?|paris|au québec|le québec|canada|belgique|suisse|sénégal|martinique|maroc|dans mon pays|chez nous|les alpes|marseille|lyon|tradition)";

/// what's in an answer to a question that asks for `tense`; `present` = the picture presentation
pub fn check(said: &str, secs: f64, tense: &str, presentation: bool) -> Feedback {
    let t = tidy(said);
    let words = word_count(&t);
    let mut points = vec![];
    let mut p = |ok: bool, what: String, add: &str| points.push(Point { ok, what, add: add.into() });
    let re = |s: &str| Regex::new(s).unwrap().is_match(&t);
    if presentation {
        p(words >= 60, format!("Length: {words} words (aim for 60 to 120)"), "Describe two people, then the place, then your opinion.");
        p(re(r"\bthème\b"), "The theme, named".into(), "Elle représente le thème de...");
        p(re(PLACE), "Where things are in the picture".into(), "Au premier plan, il y a... À l'arrière-plan, on voit...");
        p(re(r"\b(?:porte|portent|en train de|joue|jouent|parle|parlent|mange|mangent|regarde|regardent|assis|debout|marche|court|sourit|sourient|fait|font|vend|lit|tient|écrit)\b"),
          "What people do or wear".into(), "Il porte... Elle est en train de...");
        p(re(OPINION) || re(r"\b(?:je pense|peut-être|probablement|a l'air|ont l'air)"), "An opinion or a guess".into(), "Je pense qu'ils sont contents parce que...");
        p(re(CULTURE), "A link to a French-speaking country".into(), "En France, beaucoup de gens...");
    } else {
        p(words >= 20, format!("Length: {words} words (aim for 20 to 50)"), "Never stop at one sentence: answer, reason, example.");
        p(re(REASON), "A reason or an example".into(), "... parce que ça me détend. Par exemple, ...");
        p(re(OPINION), "An opinion or a feeling".into(), "À mon avis, c'est...");
        p(re(LINK), "Linking words".into(), "D'abord... Ensuite... Par contre...");
        match tense {
            "present" => p(has_past(&t) || has_future(&t) || has_conditional(&t), "Bonus: another time, past or future".into(), "Hier, j'ai... / Demain, je vais..."),
            _ => {
                let (w, a) = match tense {
                    "past" => ("The past, as the question asked", "J'ai mangé... / Je suis allé(e)... / C'était..."),
                    "future" => ("The future, as the question asked", "Je vais étudier... / Il y aura..."),
                    _ => ("The conditional, as the question asked", "Je voudrais... / J'irais... / Ce serait..."),
                };
                p(tense_there(tense, &t), w.into(), a);
            }
        }
    }
    Feedback { words, secs, points, fixes: fixes(&t), richer: richer(&t) }
}

/// (pattern, replacement, why): mistakes English speakers make; the text is already tidy()
const FIXES: &[(&str, &str, &str)] = &[
    (r"\bje suis (\d+|quinze|seize|dix-sept|dix-huit|dix-neuf|vingt) ans\b", "j'ai $1 ans", "age uses avoir"),
    (r"\bje suis (très |trop |un peu )?(froid|chaud|faim|soif|peur|sommeil)\b", "j'ai $1$2", "cold, hot, hungry, afraid: avoir"),
    (r"\bj'ai (allé|parti|venu|arrivé|resté|tombé|né|devenu)e?\b", "je suis $1(e)", "a verb of the house of être"),
    (r"\b(il|elle|on) a (allé|parti|venu|arrivé|resté|tombé|né|devenu)e?\b", "$1 est $2", "a verb of the house of être"),
    (r"\bnous avons (allé|parti|venu|arrivé|resté)e?s?\b", "nous sommes $1(e)s", "a verb of the house of être"),
    (r"\bde le (cinéma|parc|lycée|collège|restaurant|marché|matin|soir|sport|travail|problème|monde|week-end|supermarché|bus|train|village|professeur|film|livre|football|foot|tennis|basket|piano|pain|riz|climat)\b", "du $1", "de + le melt into du"),
    (r"\bà le (cinéma|parc|lycée|collège|restaurant|marché|travail|supermarché|village|professeur|football|foot|tennis|basket|café|musée|bureau)\b", "au $1", "à + le melt into au"),
    (r"\b(beaucoup|trop|assez) des (\p{L}+)", "$1 de $2", "quantity + de, never des"),
    (r"\bplus (bon|bonne|bons|bonnes)\b", "meilleur(e)", "better is meilleur, not plus bon"),
    (r"\bje suis (?:très )?excitée?\b", "j'ai hâte", "excité means something else in French"),
    (r"\bdans (le matin|le soir|l'après-midi)\b", "$1", "no word for \u{201c}in\u{201d} here"),
    (r"\bsur (lundi|mardi|mercredi|jeudi|vendredi|samedi|dimanche|le week-end)\b", "$1", "no word for \u{201c}on\u{201d} with days"),
    (r"\b(joue|jouer|joué|jouons|jouent) (?:le|du) (football|foot|tennis|basket|volley|rugby|badminton|cricket)\b", "$1 au $2", "jouer à + a sport"),
    (r"\b(joue|jouer|joué) (?:le|au) (piano|violon)\b", "$1 du $2", "jouer de + an instrument"),
    (r"\b(joue|jouer|joué) (?:la|à la) (guitare|batterie|flûte)\b", "$1 de la $2", "jouer de + an instrument"),
    (r"\b(écoute|écouter|écouté|écoutons) à (la musique|la radio|ma musique)\b", "$1 $2", "écouter already means \u{201c}listen to\u{201d}"),
    (r"\bje (aime|ai|adore|habite|étudie|écoute|utilise|apprends|espère|achète|essaie)\b", "j'$1", "drop the e before a vowel"),
    (r"\bparce que (il|elle|on|ils|elles|un|une)\b", "parce qu'$1", "que loses its e before a vowel"),
    (r"\bje veux que (aller|être|avoir|faire|\p{L}+er)\b", "je veux $1", "the second verb follows directly"),
    (r"\b(?:visiter|visité|visite) (mes|ma|mon) (grands-parents|grand-mère|grand-père|amis|amies|ami|amie|cousins|oncle|tante|famille)\b", "rendre visite à $1 $2", "visiter is for places, rendre visite à is for people"),
    (r"\bil est (très |assez )?(beau|chaud|froid|mauvais) (aujourd'hui|en été|en hiver|ici|dehors)\b", "il fait $1$2 $3", "the weather uses faire"),
    (r"\b(un|une) (rouge|bleue?|verte?|noire?|blanc|blanche|jaune) (chemise|robe|voiture|pull|pantalon|veste|maison|tee-shirt|chapeau|sac|jupe|manteau|vélo|poubelle)\b", "$1 $3 $2", "colours go after the noun"),
    (r"\bj'ai eu un bon temps\b", "je me suis bien amusé(e)", "\u{201c}to have a good time\u{201d} is s'amuser"),
    (r"\bles gens (?:est)\b", "les gens sont", "les gens is plural"),
    (r"\bles gens va\b", "les gens vont", "les gens is plural"),
    (r"\bles gens a\b", "les gens ont", "les gens is plural"),
    (r"\bles gens (?:fait)\b", "les gens font", "les gens is plural"),
    (r"\bje va\b", "je vais", "je vais, tu vas, il va"),
    (r"\bje a\b", "j'ai", "j'ai, tu as, il a"),
    (r"\bje (sais|suis|peux|veux|vais|fais|mange|joue|pense|parle|regarde) pas\b", "je ne $1 pas", "keep the ne in an exam"),
    (r"\bj'(aime|ai|habite|étudie) pas\b", "je n'$1 pas", "keep the ne in an exam"),
    (r"\bmon (famille|mère|sœur|grand-mère|maison|ville|chambre|classe|vie|matière)\b", "ma $1", "a feminine word"),
    (r"\bma (père|frère|grand-père|ami|amie|lycée|école|pays|quartier|téléphone|portable|livre|vélo)\b", "mon $1", "masculine, or starts with a vowel"),
    (r"\bun (maison|ville|voiture|école|fille|femme|table|plage|fête|photo|montagne|poubelle|bouteille|chanson|idée)\b", "une $1", "a feminine word"),
    (r"\bune (garçon|homme|livre|film|problème|parc|vélo|repas|téléphone|pays|lycée|arbre|marché|gâteau|voyage)\b", "un $1", "a masculine word"),
    (r"\bla (problème|monde|parc|lycée|téléphone|marché|pays|temps|sport|vélo|café|repas|voyage|climat)\b", "le $1", "a masculine word"),
    (r"\ble (maison|ville|plage|voiture|famille|musique|fête|photo|montagne|neige|planète|pollution|nourriture|télévision|plastiques|vie)\b", "la $1", "a feminine word"),
];

fn fixes(t: &str) -> Vec<Swap> {
    static R: OnceLock<Vec<Regex>> = OnceLock::new();
    let rs = R.get_or_init(|| FIXES.iter().map(|f| Regex::new(f.0).unwrap()).collect());
    let mut found: Vec<(usize, Swap)> = vec![];
    for (r, (_, to, why)) in rs.iter().zip(FIXES) {
        if let Some(c) = r.captures(t) {
            let m = c.get(0).unwrap();
            let mut new = String::new();
            c.expand(to, &mut new);
            // "beaucoup de amis" -> "beaucoup d'amis"
            if let Some((a, b)) = new.split_once(" de ") {
                if m.as_str().contains(" des ") && vowel(b) {
                    new = format!("{a} d'{b}");
                }
            }
            found.push((m.start(), (m.as_str().to_string(), new, why.to_string())));
        }
    }
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|f| f.1).take(6).collect()
}

/// (pattern, richer phrases, why): plain phrases worth swapping, the most useful first
const RICHER: &[(&str, &str, &str)] = &[
    (r"\bje pense que\b", "à mon avis / je trouve que", "vary how you give an opinion"),
    (r"\bc'est bien\b", "c'est génial / ça me plaît beaucoup", "bien says very little"),
    (r"\bc'est bon\b", "c'est délicieux", "for food"),
    (r"\bj'aime\b", "j'adore / ce que je préfère, c'est", "show more than j'aime"),
    (r"\bje n'aime pas\b", "je déteste / ça ne m'intéresse pas", "a stronger way to say it"),
    (r"\bparce qu(?:e|')", "car / puisque / c'est pourquoi", "a second way to give a reason"),
    (r"\bmais\b", "cependant / par contre", "a stronger contrast"),
    (r"\bbeaucoup d(?:e\b|')", "énormément de / plein de", "instead of beaucoup every time"),
    (r"\btrès\b", "vraiment / extrêmement", "instead of très every time"),
    (r"\bil y a\b", "on voit / on peut voir", "for describing a picture or a place"),
    (r"\bet (?:après|puis)\b", "ensuite / plus tard", "to order your story"),
    (r"\bimportant\b", "essentiel / indispensable", "a stronger adjective"),
    (r"\bintéressante?\b", "passionnant / fascinant", "a stronger adjective"),
    (r"\bcontente?s?\b", "ravi(e) / de bonne humeur", "a richer feeling word"),
    (r"\bles gens\b", "la plupart des gens / les jeunes", "say which people"),
    (r"\baussi\b", "de plus / en plus", "to add an idea"),
];

fn richer(t: &str) -> Vec<Swap> {
    static R: OnceLock<Vec<Regex>> = OnceLock::new();
    let rs = R.get_or_init(|| RICHER.iter().map(|f| Regex::new(f.0).unwrap()).collect());
    rs.iter().zip(RICHER).filter_map(|(r, (_, to, why))| {
        let m = r.find(t)?;
        // already using one of them: nothing to add
        let used = to.split(" / ").any(|a| t.contains(a.split('(').next().unwrap_or(a)));
        let said = if m.as_str().ends_with('\'') { m.as_str().replace("qu'", "que").replace("d'", "de") } else { m.as_str().to_string() };
        (!used).then(|| (said, to.to_string(), why.to_string()))
    }).take(3).collect()
}

impl Feedback {
    pub fn score(&self) -> (usize, usize) {
        (self.points.iter().filter(|p| p.ok).count(), self.points.len())
    }

    /// the feedback as Markdown
    pub fn md(&self, said: bool) -> String {
        let mut o = String::new();
        if !said {
            return "*Nothing written down yet. Type what you said in the box above and press Check it, or compare with the model answer.*\n".into();
        }
        let (n, of) = self.score();
        o.push_str(&format!("### {n} of {of} things an examiner listens for\n"));
        for p in &self.points {
            if p.ok {
                o.push_str(&format!("- \u{2713} {}\n", p.what));
            } else {
                o.push_str(&format!("- \u{25cb} {}. Add: **{}**\n", p.what, p.add));
            }
        }
        if !self.fixes.is_empty() {
            o.push_str("\n### Fix this\n");
            for (a, b, why) in &self.fixes {
                o.push_str(&format!("- {a} \u{2192} **{b}** ({why})\n"));
            }
        }
        if !self.richer.is_empty() {
            o.push_str("\n### Better phrases\n");
            for (a, b, why) in &self.richer {
                o.push_str(&format!("- {a} \u{2192} **{b}** ({why})\n"));
            }
        }
        if self.secs >= 5.0 && self.words >= 5 {
            let wpm = (self.words as f64 / self.secs * 60.0).round() as i64;
            let note = if wpm < 60 { "slow, with long gaps: prepare your first sentence in your head" }
                       else if wpm > 170 { "very fast: slow down so every ending is heard" } else { "a clear, natural pace" };
            o.push_str(&format!("\n*About {wpm} words a minute: {note}.*\n"));
        }
        o
    }
}

// ---- what's been practised ---------------------------------------------------------------------------------------

/// life["oral"]["q"][id] = {"n": times, "ok": points, "of": points, "day": iso}
pub fn times(life: &Value, id: &str) -> u64 {
    life["oral"]["q"][id]["n"].as_u64().unwrap_or(0)
}

/// how many of a theme's questions were practised: (done, all)
pub fn practised(life: &Value, theme: &str) -> (usize, usize) {
    let q: Vec<&Question> = bank().qs.iter().filter(|q| q.theme == theme).collect();
    (q.iter().filter(|q| times(life, &q.id) > 0).count(), q.len())
}

/// one answered turn remembered
pub fn note(life: &mut Value, id: &str, score: (usize, usize), day: &str) {
    let n = times(life, id) + 1;
    if !life["oral"].is_object() {
        life["oral"] = json!({});
    }
    if !life["oral"]["q"].is_object() {
        life["oral"]["q"] = json!({});
    }
    life["oral"]["q"][id] = json!({"n": n, "ok": score.0, "of": score.1, "day": day});
}

/// one finished mock remembered (the last 30 are kept)
pub fn note_mock(life: &mut Value, day: &str, scene: &str, secs: f64, words: usize, score: (usize, usize)) {
    if !life["oral"].is_object() {
        life["oral"] = json!({});
    }
    let mut v = life["oral"]["mocks"].as_array().cloned().unwrap_or_default();
    v.push(json!({"day": day, "scene": scene, "secs": secs.round() as i64, "words": words, "ok": score.0, "of": score.1}));
    let cut = v.len().saturating_sub(30);
    life["oral"]["mocks"] = Value::Array(v.split_off(cut));
}

/// `ids` in the order to practise them: least practised first, shuffled among equals
pub fn order(life: &Value, mut ids: Vec<String>, seed: &mut u64) -> Vec<String> {
    for i in (1..ids.len()).rev() {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        ids.swap(i, (*seed % (i as u64 + 1)) as usize);
    }
    ids.sort_by_key(|i| times(life, i));
    ids
}

/// "French mock oral in 48 days", from the next open French oral in Upcoming ("" when there's none)
pub fn coming(deadlines: &[Value], today: &str) -> String {
    let n = |s: &str| -> Option<i64> {
        let mut p = s.get(..10)?.split('-').map(|x| x.parse::<i64>().ok());
        Some(crate::rewards::days_from_civil(p.next()??, p.next()??, p.next()??))
    };
    let Some(now) = n(today) else { return String::new() };
    let next = deadlines.iter().filter(|d| d["done"].as_bool() != Some(true)).filter_map(|d| {
        let t = d["title"].as_str()?;
        let l = t.to_lowercase();
        let left = n(d["date"].as_str()?)? - now;
        (l.contains("french") && l.contains("oral") && left >= 0).then(|| (left, t.to_string()))
    }).min();
    match next {
        Some((0, t)) => format!("{t} is today. Bonne chance !"),
        Some((1, t)) => format!("{t} is tomorrow."),
        Some((d, t)) => format!("{t} in {d} days."),
        None => String::new(),
    }
}

/// what the smart brain is asked about an answer
pub fn brain_msgs(question: &str, said: &str) -> Vec<Value> {
    vec![json!({"role": "system", "content": "You are a kind IB French ab initio SL oral examiner. The student is a beginner (A2). Their answer was \
        written down by speech recognition, so ignore spelling, accents, capital letters and punctuation. Reply in simple English with Markdown, under \
        160 words: 1) '### Mistakes': up to three real grammar or word mistakes, each as: what they said -> **correct French** (why, in a few \
        words); if there are none, say so. 2) '### A better version': their own answer rewritten in correct, simple French, 2 to 4 sentences, \
        keeping their ideas. 3) one short tip. Never invent an IB mark."}),
         json!({"role": "user", "content": format!("Question: {question}\nThe student's answer: {said}")})]
}

/// Err says what to switch on
pub fn brain_check(question: &str, said: &str, model: &str) -> Result<String, String> {
    use crate::brain;
    let msgs = brain_msgs(question, said);
    let mut last = String::new();
    if brain::online_ready() {
        match brain::online_chat(&msgs, false, false, 60.0, 700, 0.2) {
            Ok((t, _)) if !t.trim().is_empty() => return Ok(t),
            Ok(_) => {}
            Err(e) => last = e,
        }
    }
    let names = brain::ollama_models().unwrap_or_default();
    if let Some(m) = brain::pick_model(&names, model) {
        let v = brain::ollama_json("/api/chat", Some(json!({"model": m, "stream": false, "messages": msgs,
                                                            "options": {"temperature": 0.2, "num_predict": 500}})), 240.0)?;
        let t = brain::strip_think(v["message"]["content"].as_str().unwrap_or("")).trim().to_string();
        if !t.is_empty() {
            return Ok(t);
        }
    }
    let why = crate::ollama::why();
    Err(if !why.is_empty() && (last.is_empty() || last == "OFFLINE") {
        format!("My smart brain couldn't answer: {why}. Everything else here works without it.")
    } else if last.is_empty() || last == "OFFLINE" {
        "This needs a smart brain: open Ollama (free, on this PC) or switch on the online brain in Settings. Everything else here works without it.".into()
    } else {
        format!("The smart brain didn't answer ({last}).")
    })
}
