//! The study booklets (new in the Rust app, not in zenko.py): an IB Chemistry data booklet and a Mathematics:
//! analysis and approaches formula booklet, each in its own searchable window opened from the subject's book,
//! the Ctrl+K palette or chat ("data booklet", "formula booklet"). They are Zenko's own study copies, typed from
//! standard reference values and laid out like the IB booklets for the 2027 exams; the official IB booklet is the
//! one that counts in the exam room, so each window says so.

use crate::theme::Theme;
use crate::toolwin::{Tool, ToolFonts, entry_text, lab_w, set_text};
use crate::ui::{Anchor, Fill, Font, Fonts, Pack, Side, Ui};

pub const SIZE: (i32, i32) = (860, 720);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Book {
    Chem,
    Math,
}

impl Book {
    pub fn of(c: &str) -> Option<Book> {
        match c {
            "open_chem_booklet" | "chem_booklet" | "data_booklet" => Some(Book::Chem),
            "open_math_booklet" | "math_booklet" | "formula_booklet" => Some(Book::Math),
            _ => None,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Book::Chem => "Chemistry data booklet",
            Book::Math => "Math AA formula booklet",
        }
    }
    fn kanji(self) -> &'static str {
        match self {
            Book::Chem => "\u{5316}\u{5b66}",
            Book::Math => "\u{6570}\u{5b66}",
        }
    }
    fn sub(self) -> &'static str {
        match self {
            Book::Chem => "IB Chemistry data booklet (SL and HL, exams from 2025, so it covers May 2027). Zenko's study copy.",
            Book::Math => "IB Mathematics: analysis and approaches SL formula booklet (May 2027 exams). Zenko's study copy.",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Book::Chem => CHEM,
            Book::Math => MATH,
        }
    }
}

const NOTE: &str = "Study copy typed from standard reference values. In the exam you get the official IB booklet: if a value ever differs, the official one wins.";

/// the booklet's sections: (heading, body lines)
pub fn sections(src: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = vec![];
    for line in src.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            out.push((h.trim().to_string(), vec![]));
        } else if let Some(s) = out.last_mut() {
            if !(s.1.is_empty() && line.trim().is_empty()) {
                s.1.push(line.to_string());
            }
        }
    }
    for s in out.iter_mut() {
        while s.1.last().is_some_and(|l| l.trim().is_empty()) {
            s.1.pop();
        }
    }
    out
}

/// a section's chip: the heading up to its bracket or colon, cut at a word to 20 letters
fn chip_label(h: &str) -> String {
    let base = h.split(['(', ':']).next().unwrap_or(h).trim();
    let mut out = String::new();
    for w in base.split_whitespace() {
        if !out.is_empty() && out.chars().count() + 1 + w.chars().count() > 20 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// plain words of a line, for matching ("$\frac{a}{b}$" still finds "frac", "ΔH" finds "dh" too)
fn norm(s: &str) -> String {
    s.to_lowercase().replace('\u{394}', "d").replace('\u{2013}', "-").replace('\u{2212}', "-")
}

/// search: every section whose heading matches whole, plus the matching lines (and the table head above them) of
/// the others. Returns markdown and the number of hits.
pub fn search(src: &str, q: &str) -> (String, usize) {
    let words: Vec<String> = norm(q).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return (src.to_string(), 0);
    }
    let has = |s: &str| {
        let n = norm(s);
        words.iter().all(|w| n.contains(w.as_str()))
    };
    let mut md = String::new();
    let mut hits = 0;
    for (h, body) in sections(src) {
        if has(&h) {
            hits += 1;
            md.push_str(&format!("## {h}\n{}\n\n", body.join("\n")));
            continue;
        }
        let mut lines: Vec<String> = vec![];
        let mut head: Option<String> = None;
        for l in &body {
            let t = l.trim_start();
            if t.starts_with("**") && t.ends_with("**") {
                head = Some(l.clone());
                continue;
            }
            if !t.is_empty() && has(l) {
                if let Some(hd) = head.take() {
                    lines.push(hd);
                }
                lines.push(l.clone());
                hits += 1;
            }
        }
        if !lines.is_empty() {
            md.push_str(&format!("## {h}\n{}\n\n", lines.join("\n")));
        }
    }
    (md.trim_end().to_string(), hits)
}

pub struct BookletWin {
    pub t: Tool,
    pub book: Book,
    pub q: usize,
    pub status: usize,
    pub out: usize,
    /// the section chips: (label id, section index)
    pub chips: Vec<(usize, usize)>,
    pub last: String,
}

impl BookletWin {
    pub fn build(ui: &mut Ui, th: &Theme, f: &ToolFonts, book: Book) -> BookletWin {
        let t = Tool::new(th, f);
        let win = 0;
        ui.ws[win].bg = th.paper.clone();
        t.header(ui, win, book.kanji(), book.title(), book.sub());
        let bg = th.paper.clone();
        let top = ui.frame(win, &bg);
        ui.pack(top, Pack::default().fill(Fill::X).padx(16, 16).pady(12, 4));
        let faces = crate::pagekit::Faces { ui: f.ui.clone(), title: String::new() };
        let q = crate::pagekit::tt_entry(ui, top, "", 34, th, &faces);
        ui.pack(q, Pack::default().side(Side::Left).fill(Fill::X).expand());
        ui.focus = Some(q);
        let b = t.btn(ui, top, "Search", "bk_find", true, 9);
        ui.pack(b, Pack::default().side(Side::Left).padx(8, 0));
        let b = t.btn(ui, top, "All", "bk_all", false, 9);
        ui.pack(b, Pack::default().side(Side::Left).padx(6, 0));
        // the section chips, in rows of up to 7
        let mut chips = vec![];
        let secs = sections(book.text());
        let mut row = 0;
        for (i, (h, _)) in secs.iter().enumerate() {
            if i % 7 == 0 {
                row = ui.frame(win, &bg);
                ui.pack(row, Pack::default().fill(Fill::X).padx(16, 16).pady(if i == 0 { 4 } else { 0 }, 2));
            }
            let short = chip_label(h);
            let l = ui.label(row, &short, &th.field, &th.ink, Font::new(&f.ui, 8, false));
            ui.ws[l].padx = 7;
            ui.ws[l].pady = 2;
            ui.ws[l].hand = true;
            ui.pack(l, Pack::default().side(Side::Left).padx(0, 4).pady(1, 1));
            chips.push((l, i));
        }
        let status = lab_w(ui, win, NOTE, &bg, &th.grey, Font::new(&f.ui, 8, false), Anchor::W, false, 0);
        ui.pack(status, Pack::default().fill(Fill::X).padx(16, 16).pady(4, 0));
        let mut bw = BookletWin { t, book, q, status, out: 0, chips, last: String::new() };
        bw.out = bw.t.text_box(ui, win, 14, 10);
        ui.pack(bw.out, Pack::default().fill(Fill::Both).expand().padx(16, 16).pady(4, 12));
        let out = bw.out;
        bw.t.show_md(ui, out, book.text(), 10);
        bw
    }

    /// search for what's in the box (only when it changed, unless `force`)
    pub fn find(&mut self, ui: &mut Ui, force: bool) {
        let q = entry_text(ui, self.q).trim().to_string();
        if q == self.last && !force {
            return;
        }
        self.last = q.clone();
        let src = self.book.text();
        let out = self.out;
        if q.is_empty() {
            self.t.show_md(ui, out, src, 10);
            set_text(ui, self.status, NOTE);
            return;
        }
        let (md, n) = search(src, &q);
        if n == 0 {
            self.t.show_md(ui, out, &format!("Nothing in the booklet matches **{q}**. Try one word, like *enthalpy*, *pKa*, *sine* or *binomial*."), 10);
            set_text(ui, self.status, "No matches.");
        } else {
            self.t.show_md(ui, out, &md, 10);
            set_text(ui, self.status, &format!("{n} match{} for \u{201c}{q}\u{201d}.", if n == 1 { "" } else { "es" }));
        }
    }

    pub fn show_all(&mut self, ui: &mut Ui) {
        crate::toolwin::set_entry(ui, self.q, "");
        self.find(ui, true);
    }

    /// a section chip, clicked: show that section alone
    pub fn click(&mut self, ui: &mut Ui, id: usize) -> bool {
        let Some(&(_, i)) = self.chips.iter().find(|(l, _)| *l == id) else { return false };
        let secs = sections(self.book.text());
        let (h, body) = &secs[i];
        let out = self.out;
        self.t.show_md(ui, out, &format!("## {h}\n{}", body.join("\n")), 10);
        set_text(ui, self.status, NOTE);
        true
    }

    pub fn fit(&mut self, ui: &mut Ui, fonts: &dyn Fonts, w: i32, h: i32) {
        ui.layout_at(fonts, w, h);
        self.t.paint_bars(ui, fonts);
    }
}

pub const CHEM: &str = r#"## Equations
- Amount: $n = \frac{m}{M}$, and for solutions $n = cV$
- Ideal gas: $PV = nRT$
- Heat: $Q = mc\Delta T$, and $\Delta H = -\frac{Q}{n}$
- Bond enthalpies: $\Delta H = \sum(\text{bonds broken}) - \sum(\text{bonds formed})$
- Gibbs energy (HL): $\Delta G^\circ = \Delta H^\circ - T\Delta S^\circ$
- Gibbs and equilibrium (HL): $\Delta G^\circ = -RT\ln K$
- Gibbs and cells (HL): $\Delta G^\circ = -nFE^\circ_{cell}$
- Arrhenius (HL): $k = Ae^{-E_a/RT}$, $\ln k = -\frac{E_a}{RT} + \ln A$
- Two temperatures (HL): $\ln\frac{k_1}{k_2} = \frac{E_a}{R}\left(\frac{1}{T_2} - \frac{1}{T_1}\right)$
- Light: $E = h\nu$ and $c = \nu\lambda$
- pH: $pH = -\log[H^+]$, $pOH = -\log[OH^-]$, $pH + pOH = 14$ at 298 K
- Water (HL): $K_w = [H^+][OH^-] = K_a \times K_b$, $pK_a + pK_b = pK_w$
- Percentage yield $= \frac{\text{experimental yield}}{\text{theoretical yield}} \times 100$
- Atom economy $= \frac{M \text{ of desired product}}{M \text{ of all reactants}} \times 100$
- Percentage uncertainty $= \frac{\text{absolute uncertainty}}{\text{measured value}} \times 100$

## Physical constants and unit conversions
- Avogadro constant $N_A = 6.02 \times 10^{23}\ mol^{-1}$
- Gas constant $R = 8.31\ J\ K^{-1}\ mol^{-1}$
- Molar volume of an ideal gas at STP (273 K, 100 kPa) $= 22.7\ dm^3\ mol^{-1}$
- Molar volume at SATP (298 K, 100 kPa) $= 24.8\ dm^3\ mol^{-1}$
- Specific heat capacity of water $= 4.18\ J\ g^{-1}\ K^{-1}$
- Ionic product of water $K_w = 1.00 \times 10^{-14}$ at 298 K
- Planck constant $h = 6.63 \times 10^{-34}\ J\ s$
- Speed of light $c = 3.00 \times 10^{8}\ m\ s^{-1}$
- Faraday constant $F = 96\,500\ C\ mol^{-1}$
- Elementary charge $e = 1.60 \times 10^{-19}\ C$
- $1\ dm^3 = 1\ L = 10^{-3}\ m^3 = 10^3\ cm^3$
- $0\ ^\circ C = 273\ K$ (add 273 to convert)
- $100\ kPa = 1\ bar = 1.00 \times 10^5\ Pa$

## SI prefixes
- tera T $10^{12}$, giga G $10^{9}$, mega M $10^{6}$, kilo k $10^{3}$
- deci d $10^{-1}$, centi c $10^{-2}$, milli m $10^{-3}$, micro μ $10^{-6}$, nano n $10^{-9}$, pico p $10^{-12}$

## Electromagnetic spectrum
- Order of increasing energy: radio, microwave, infrared, visible, ultraviolet, X-ray, gamma
- Visible light: about 400 nm (violet) to 700 nm (red)
- Higher frequency means shorter wavelength and more energy per photon ($E = h\nu$)

## Electronegativity (Pauling)
- H 2.2
- Li 1.0, Be 1.6, B 2.0, C 2.6, N 3.0, O 3.4, F 4.0
- Na 0.9, Mg 1.3, Al 1.6, Si 1.9, P 2.2, S 2.6, Cl 3.2
- K 0.8, Ca 1.0, Br 3.0, I 2.7

## Average bond enthalpies at 298 K (kJ/mol)
- H–H 436, C–H 414, N–H 391, O–H 463
- C–C 346, C=C 614, C≡C 839
- C–O 358, C=O 804, C–N 305, C≡N 890
- O=O 498, N≡N 945
- H–F 567, H–Cl 431, H–Br 366, H–I 299
- F–F 159, Cl–Cl 242, Br–Br 193, I–I 151
- C–F 492, C–Cl 324, C–Br 285

## Acid–base indicators
**Indicator: pKa, pH range, colour change (acid to base)**
- Methyl orange: 3.7, 3.1–4.4, red to yellow
- Bromophenol blue: 4.2, 3.0–4.6, yellow to blue
- Bromocresol green: 4.7, 3.8–5.4, yellow to blue
- Methyl red: 5.1, 4.4–6.2, red to yellow
- Bromothymol blue: 7.0, 6.0–7.6, yellow to blue
- Phenol red: 7.9, 6.8–8.4, yellow to red
- Phenolphthalein: 9.6, 8.3–10.0, colourless to pink

## Standard electrode potentials at 298 K (V)
**Half-equation, E°**
- Li⁺ + e⁻ ⇌ Li: −3.04
- K⁺ + e⁻ ⇌ K: −2.93
- Ca²⁺ + 2e⁻ ⇌ Ca: −2.87
- Na⁺ + e⁻ ⇌ Na: −2.71
- Mg²⁺ + 2e⁻ ⇌ Mg: −2.37
- Al³⁺ + 3e⁻ ⇌ Al: −1.66
- Mn²⁺ + 2e⁻ ⇌ Mn: −1.18
- 2H₂O + 2e⁻ ⇌ H₂ + 2OH⁻: −0.83
- Zn²⁺ + 2e⁻ ⇌ Zn: −0.76
- Fe²⁺ + 2e⁻ ⇌ Fe: −0.45
- Ni²⁺ + 2e⁻ ⇌ Ni: −0.26
- Sn²⁺ + 2e⁻ ⇌ Sn: −0.14
- Pb²⁺ + 2e⁻ ⇌ Pb: −0.13
- 2H⁺ + 2e⁻ ⇌ H₂: 0.00
- Cu²⁺ + e⁻ ⇌ Cu⁺: +0.15
- Cu²⁺ + 2e⁻ ⇌ Cu: +0.34
- ½O₂ + H₂O + 2e⁻ ⇌ 2OH⁻: +0.40
- Cu⁺ + e⁻ ⇌ Cu: +0.52
- I₂ + 2e⁻ ⇌ 2I⁻: +0.54
- Fe³⁺ + e⁻ ⇌ Fe²⁺: +0.77
- Ag⁺ + e⁻ ⇌ Ag: +0.80
- Br₂ + 2e⁻ ⇌ 2Br⁻: +1.09
- ½O₂ + 2H⁺ + 2e⁻ ⇌ H₂O: +1.23
- Cr₂O₇²⁻ + 14H⁺ + 6e⁻ ⇌ 2Cr³⁺ + 7H₂O: +1.36
- Cl₂ + 2e⁻ ⇌ 2Cl⁻: +1.36
- MnO₄⁻ + 8H⁺ + 5e⁻ ⇌ Mn²⁺ + 4H₂O: +1.51
- F₂ + 2e⁻ ⇌ 2F⁻: +2.87

## Infrared data
**Bond, wavenumber (cm⁻¹), intensity**
- C–I: 490–620, strong
- C–Br: 500–600, strong
- C–Cl: 600–800, strong
- C–F: 1000–1400, strong
- C–O: 1050–1410, strong
- C=C: 1620–1680, medium to weak
- C=O: 1700–1750, strong
- C≡C: 2100–2260, variable
- O–H (hydrogen bonded, in carboxylic acids): 2500–3000, strong, very broad
- C–H (alkanes, alkenes, arenes): 2850–3090, strong
- O–H (hydrogen bonded, in alcohols and phenols): 3200–3600, strong, broad
- N–H (primary amines): 3300–3500, medium, two bands

## 1H NMR data
**Type of proton, chemical shift (ppm)**
- TMS, Si(CH₃)₄: 0
- R–CH₃: 0.9–1.0
- R–CH₂–R: 1.3–1.4
- R₃CH: 1.5
- CH₃ next to C=O in esters, ketones, aldehydes, acids: 2.0–2.5
- R–CO–CH₂R: 2.2–2.7
- CH on a benzene ring’s side chain (Ar–CH): 2.5–3.5
- R–C≡C–H: 1.8–3.1
- R–CH₂–Hal: 3.5–4.4
- R–O–CH₂–R (ethers): 3.3–3.7
- R–CO–O–CH₂R (esters, O side): 3.7–4.8
- R–O–H (alcohols): 1.0–6.0
- R–CH=CH₂ (alkenes): 4.5–6.0
- Ar–OH (phenols): 4.0–12.0
- Ar–H (on a benzene ring): 6.9–9.0
- R–CHO (aldehydes): 9.4–10.0
- R–COOH (carboxylic acids): 9.0–13.0

## Mass spectral fragments lost
**Mass lost, fragment**
- 15: CH₃
- 17: OH
- 18: H₂O
- 28: CH₂=CH₂ or C=O
- 29: CH₃CH₂ or CHO
- 31: CH₃O
- 45: COOH

## Organic functional groups (names)
- Alkane –ane, alkene –ene, alkyne –yne
- Halogenoalkane (fluoro-, chloro-, bromo-, iodo-)
- Alcohol –ol (hydroxyl, –OH), ether (alkoxy, R–O–R)
- Aldehyde –al (–CHO), ketone –one (C=O)
- Carboxylic acid –oic acid (–COOH), ester –oate (–COO–)
- Amine –amine (–NH₂), amide –amide (–CONH₂), nitrile –nitrile (–C≡N)
- Arene (phenyl, C₆H₅–)"#;

pub const MATH: &str = r#"## Prior learning
- Area of a parallelogram $A = bh$
- Area of a triangle $A = \frac{1}{2}bh$
- Area of a trapezoid $A = \frac{1}{2}(a + b)h$
- Area of a circle $A = \pi r^2$, circumference $C = 2\pi r$
- Volume of a cuboid $V = lwh$, of a cylinder $V = \pi r^2 h$, of a prism $V = Ah$
- Curved surface area of a cylinder $A = 2\pi rh$
- Distance between two points $d = \sqrt{(x_1 - x_2)^2 + (y_1 - y_2)^2}$
- Midpoint $\left(\frac{x_1 + x_2}{2}, \frac{y_1 + y_2}{2}\right)$

## Topic 1: Number and algebra
- Arithmetic sequence: $u_n = u_1 + (n - 1)d$
- Arithmetic series: $S_n = \frac{n}{2}(2u_1 + (n - 1)d) = \frac{n}{2}(u_1 + u_n)$
- Geometric sequence: $u_n = u_1 r^{n-1}$
- Geometric series: $S_n = \frac{u_1(r^n - 1)}{r - 1} = \frac{u_1(1 - r^n)}{1 - r}$, $r \neq 1$
- Infinite geometric series: $S_\infty = \frac{u_1}{1 - r}$, $|r| < 1$
- Compound interest: $FV = PV \times \left(1 + \frac{r}{100k}\right)^{kn}$ (FV future value, PV present value, n years, k compounding periods a year, r% nominal annual rate)
- Exponents and logarithms: $a^x = b$ exactly when $x = \log_a b$, with $a > 0$, $b > 0$, $a \neq 1$
- $a^x = e^{x\ln a}$
- $\log_a a^x = x = a^{\log_a x}$
- Change of base: $\log_b a = \frac{\log_c a}{\log_c b}$
- Laws of logarithms: $\log_a xy = \log_a x + \log_a y$, $\log_a \frac{x}{y} = \log_a x - \log_a y$, $\log_a x^m = m\log_a x$
- Binomial theorem ($n$ a positive whole number): $(a + b)^n = a^n + {}^nC_1 a^{n-1}b + ... + {}^nC_r a^{n-r}b^r + ... + b^n$
- ${}^nC_r = \frac{n!}{r!(n - r)!}$
- Percentage error $\varepsilon = \left|\frac{v_A - v_E}{v_E}\right| \times 100\%$ ($v_E$ exact value, $v_A$ approximate value)

## Topic 2: Functions
- Equations of a straight line: $y = mx + c$, $ax + by + d = 0$, $y - y_1 = m(x - x_1)$
- Gradient: $m = \frac{y_2 - y_1}{x_2 - x_1}$
- Axis of symmetry of $f(x) = ax^2 + bx + c$: $x = -\frac{b}{2a}$
- Solutions of $ax^2 + bx + c = 0$: $x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}$, $a \neq 0$
- Discriminant: $\Delta = b^2 - 4ac$ (two roots if $\Delta > 0$, one if $\Delta = 0$, none real if $\Delta < 0$)
- Exponential and logarithmic functions: $a^x = e^{x\ln a}$, $\log_a a^x = x = a^{\log_a x}$

## Topic 3: Geometry and trigonometry
- Distance in 3D: $d = \sqrt{(x_1 - x_2)^2 + (y_1 - y_2)^2 + (z_1 - z_2)^2}$
- Midpoint in 3D: $\left(\frac{x_1 + x_2}{2}, \frac{y_1 + y_2}{2}, \frac{z_1 + z_2}{2}\right)$
- Volume of a right pyramid $V = \frac{1}{3}Ah$, of a right cone $V = \frac{1}{3}\pi r^2 h$, of a sphere $V = \frac{4}{3}\pi r^3$
- Curved surface area of a cone $A = \pi rl$ (l slant height), surface area of a sphere $A = 4\pi r^2$
- Sine rule: $\frac{a}{\sin A} = \frac{b}{\sin B} = \frac{c}{\sin C}$
- Cosine rule: $c^2 = a^2 + b^2 - 2ab\cos C$, $\cos C = \frac{a^2 + b^2 - c^2}{2ab}$
- Area of a triangle: $A = \frac{1}{2}ab\sin C$
- Length of an arc: $l = r\theta$ ($\theta$ in radians)
- Area of a sector: $A = \frac{1}{2}r^2\theta$ ($\theta$ in radians)
- Identities: $\tan\theta = \frac{\sin\theta}{\cos\theta}$, $\cos^2\theta + \sin^2\theta = 1$
- Double angle: $\sin 2\theta = 2\sin\theta\cos\theta$
- $\cos 2\theta = \cos^2\theta - \sin^2\theta = 2\cos^2\theta - 1 = 1 - 2\sin^2\theta$

## Topic 4: Statistics and probability
- Interquartile range: $IQR = Q_3 - Q_1$
- Mean of a set of data: $\bar{x} = \frac{\sum_{i=1}^{k} f_i x_i}{n}$, $n = \sum f_i$
- Outliers: below $Q_1 - 1.5 \times IQR$ or above $Q_3 + 1.5 \times IQR$
- Probability of an event A: $P(A) = \frac{n(A)}{n(U)}$
- Complementary events: $P(A) + P(A') = 1$
- Combined events: $P(A \cup B) = P(A) + P(B) - P(A \cap B)$
- Mutually exclusive events: $P(A \cup B) = P(A) + P(B)$
- Conditional probability: $P(A|B) = \frac{P(A \cap B)}{P(B)}$
- Independent events: $P(A \cap B) = P(A)P(B)$
- Expected value of a discrete random variable: $E(X) = \sum x P(X = x)$
- Binomial distribution $X \sim B(n, p)$: mean $E(X) = np$, variance $Var(X) = np(1 - p)$
- Standardized normal variable: $z = \frac{x - \mu}{\sigma}$
- Regression: the line of $x$ on $y$ is used to predict $x$ from $y$; $r$ (Pearson) measures linear correlation

## Topic 5: Calculus
- Derivative from first principles: $f'(x) = \lim_{h \to 0}\left(\frac{f(x + h) - f(x)}{h}\right)$
- Derivative of $x^n$: $f(x) = x^n$ gives $f'(x) = nx^{n-1}$
- Derivative of $\sin x$ is $\cos x$, of $\cos x$ is $-\sin x$
- Derivative of $e^x$ is $e^x$, of $\ln x$ is $\frac{1}{x}$
- Chain rule: $y = g(u)$, $u = f(x)$ gives $\frac{dy}{dx} = \frac{dy}{du} \times \frac{du}{dx}$
- Product rule: $y = uv$ gives $\frac{dy}{dx} = u\frac{dv}{dx} + v\frac{du}{dx}$
- Quotient rule: $y = \frac{u}{v}$ gives $\frac{dy}{dx} = \frac{v\frac{du}{dx} - u\frac{dv}{dx}}{v^2}$
- Integral of $x^n$: $\int x^n\,dx = \frac{x^{n+1}}{n + 1} + C$, $n \neq -1$
- Standard integrals: $\int \frac{1}{x}\,dx = \ln|x| + C$, $\int \sin x\,dx = -\cos x + C$, $\int \cos x\,dx = \sin x + C$, $\int e^x\,dx = e^x + C$
- Area between a curve and the x-axis: $A = \int_a^b |y|\,dx$
- Kinematics: total distance travelled from $t_1$ to $t_2$ is $\int_{t_1}^{t_2} |v(t)|\,dt$
- Kinematics: displacement from $t_1$ to $t_2$ is $\int_{t_1}^{t_2} v(t)\,dt$
- Acceleration $a = \frac{dv}{dt} = \frac{d^2s}{dt^2}$, velocity $v = \frac{ds}{dt}$"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_and_search() {
        let s = sections(CHEM);
        assert!(s.len() >= 10);
        assert_eq!(s[0].0, "Equations");
        let (md, n) = search(CHEM, "phenolphthalein");
        assert_eq!(n, 1);
        assert!(md.contains("Indicator: pKa"), "{md}");
        assert!(md.contains("8.3"));
        let (md, n) = search(MATH, "cosine rule");
        assert_eq!(n, 1, "{md}");
        let (_, n) = search(MATH, "Topic 5");
        assert_eq!(n, 1);
        let (_, n) = search(CHEM, "zzzz");
        assert_eq!(n, 0);
        assert_eq!(chip_label("Average bond enthalpies at 298 K (kJ/mol)"), "Average bond");
        assert_eq!(chip_label("Topic 1: Number and algebra"), "Topic 1");
        assert_eq!(Book::of("open_chem_booklet"), Some(Book::Chem));
        assert_eq!(Book::of("formula_booklet"), Some(Book::Math));
    }
}
