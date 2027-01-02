//! Formulas for the study guides: a small part of LaTeX (\frac, \sqrt, \int, \sum, \lim, scripts, \bar, \vec, \abs,
//! tall brackets, \c{v}{...} for a colour letter) laid out into text and lines around a baseline.

use crate::ui::{Font, Fonts};

#[derive(Clone, Debug)]
pub enum Op {
    /// x, baseline, text, font, colour letter
    Text(f64, f64, String, Font, char),
    /// points and pen width
    Line(Vec<f64>, f64, char),
}

#[derive(Clone, Debug, Default)]
pub struct MBox {
    pub w: f64,
    pub asc: f64,
    pub desc: f64,
    pub ops: Vec<Op>,
}

impl MBox {
    fn add(&mut self, b: MBox, dx: f64, dy: f64) {
        self.asc = self.asc.max(b.asc - dy);
        self.desc = self.desc.max(b.desc + dy);
        for o in b.ops {
            self.ops.push(match o {
                Op::Text(x, y, t, f, c) => Op::Text(x + dx, y + dy, t, f, c),
                Op::Line(p, w, c) => Op::Line(p.chunks(2).flat_map(|q| [q[0] + dx, q[1] + dy]).collect(), w, c),
            });
        }
        self.w = self.w.max(dx + b.w);
    }
}

pub struct Setter<'a> {
    pub fo: &'a dyn Fonts,
    /// a point size on screen for a design size
    pub size: &'a dyn Fn(i32) -> i32,
}

struct Cur<'s> {
    s: &'s [char],
    i: usize,
}

const NAMES: [&str; 16] = ["sin", "cos", "tan", "ln", "log", "lim", "max", "min", "exp", "arcsin", "arccos", "arctan", "Var", "E", "P", "nCr"];

impl Setter<'_> {
    pub fn set(&self, src: &str, pt: i32) -> MBox {
        let s: Vec<char> = src.chars().collect();
        self.row(&mut Cur { s: &s, i: 0 }, pt, '\0', false)
    }

    fn font(&self, pt: i32, italic: bool) -> Font {
        let mut f = Font::new("Cambria", (self.size)(pt.max(6)), false);
        f.italic = italic;
        f
    }

    fn glyphs(&self, t: &str, pt: i32, italic: bool, col: char) -> MBox {
        // arrows and set signs: the symbol face has them all
        let sym = t.chars().any(|c| matches!(c, '\u{2190}'..='\u{21ff}' | '∈' | '∪' | '∩' | '∝' | '≡' | 'ℝ' | '′'));
        let mut f = self.font(pt, italic && !sym);
        if sym {
            f.family = "Segoe UI Symbol".into();
        }
        let em = self.fo.pixels(&f);
        let w = self.fo.width(&f, t) as f64;
        MBox { w, asc: em * 0.74, desc: em * 0.22, ops: vec![Op::Text(0.0, 0.0, t.into(), f, col)] }
    }

    /// the next `{group}` or single sign
    fn arg(&self, c: &mut Cur, pt: i32, col: char) -> MBox {
        while c.s.get(c.i) == Some(&' ') {
            c.i += 1;
        }
        if c.s.get(c.i) == Some(&'{') {
            c.i += 1;
            return self.row(c, pt, col, true);
        }
        self.atom(c, pt, col).map(|a| a.0).unwrap_or_default()
    }

    fn word(c: &mut Cur) -> String {
        let a = c.i;
        while c.i < c.s.len() && c.s[c.i].is_ascii_alphabetic() {
            c.i += 1;
        }
        c.s[a..c.i].iter().collect()
    }

    fn raw(c: &mut Cur) -> String {
        if c.s.get(c.i) != Some(&'{') {
            return String::new();
        }
        let a = c.i + 1;
        while c.i < c.s.len() && c.s[c.i] != '}' {
            c.i += 1;
        }
        c.i = (c.i + 1).min(c.s.len());
        c.s[a..c.i - 1].iter().collect()
    }

    /// one thing, whether its limits go above and below it
    fn atom(&self, c: &mut Cur, pt: i32, col: char) -> Option<(MBox, bool)> {
        let ch = *c.s.get(c.i)?;
        c.i += 1;
        let em = self.fo.pixels(&self.font(pt, false));
        let small = (pt * 3 / 4).max(7);
        if ch == '{' {
            return Some((self.row(c, pt, col, true), false));
        }
        if ch != '\\' {
            if ch.is_ascii_digit() || ch == '.' {
                let a = c.i - 1;
                while c.i < c.s.len() && (c.s[c.i].is_ascii_digit() || (c.s[c.i] == '.' && c.s.get(c.i + 1).is_some_and(|d| d.is_ascii_digit()))) {
                    c.i += 1;
                }
                return Some((self.glyphs(&c.s[a..c.i].iter().collect::<String>(), pt, false, col), false));
            }
            let t = if ch == '-' { '−' } else { ch };
            let mut b = self.glyphs(&t.to_string(), pt, ch.is_alphabetic() && !('Α'..='Ω').contains(&ch) && ch != 'ℝ', col);
            if ch.is_alphabetic() {
                b.w += em * 0.03;
            }
            return Some((b, false));
        }
        let name = Self::word(c);
        let out = match name.as_str() {
            "frac" => {
                let (n, d) = (self.arg(c, pt, col), self.arg(c, pt, col));
                let w = n.w.max(d.w) + em * 0.24;
                let axis = -em * 0.26;
                let mut b = MBox::default();
                let (nw, dw, nd, da) = (n.w, d.w, n.desc, d.asc);
                b.add(n, (w - nw) / 2.0, axis - em * 0.12 - nd);
                b.add(d, (w - dw) / 2.0, axis + em * 0.16 + da);
                b.ops.push(Op::Line(vec![em * 0.04, axis, w - em * 0.04, axis], 1.0, col));
                b.w = w + em * 0.06;
                b
            }
            "sqrt" => {
                let deg = if c.s.get(c.i) == Some(&'[') {
                    let a = c.i + 1;
                    while c.i < c.s.len() && c.s[c.i] != ']' {
                        c.i += 1;
                    }
                    c.i += 1;
                    Some(self.set(&c.s[a..c.i - 1].iter().collect::<String>(), 7))
                } else {
                    None
                };
                let a = self.arg(c, pt, col);
                let (asc, desc, w) = (a.asc + em * 0.12, a.desc, a.w);
                let dx = em * 0.55 + deg.as_ref().map_or(0.0, |d| (d.w - em * 0.25).max(0.0));
                let mut b = MBox::default();
                b.add(a, dx + em * 0.06, 0.0);
                b.ops.push(Op::Line(vec![dx - em * 0.55, -em * 0.2, dx - em * 0.42, -em * 0.28, dx - em * 0.22, desc, dx, -asc, dx + w + em * 0.1, -asc], 1.2, col));
                if let Some(d) = deg {
                    b.add(d, 0.0, -em * 0.42);
                }
                b.asc = b.asc.max(asc + em * 0.05);
                b.w = dx + w + em * 0.16;
                b
            }
            "int" => {
                let mut b = self.glyphs("∫", pt * 8 / 5, false, col);
                for o in &mut b.ops {
                    if let Op::Text(_, y, ..) = o {
                        *y += em * 0.18;
                    }
                }
                (b.asc, b.desc) = (em * 1.05, em * 0.5);
                b
            }
            "sum" => {
                let mut b = self.glyphs("∑", pt * 3 / 2, false, col);
                (b.asc, b.desc) = (em * 0.95, em * 0.35);
                return Some((b, true));
            }
            "lim" => return Some((self.glyphs("lim", pt, false, col), true)),
            "text" => {
                let t = Self::raw(c);
                self.glyphs(&t, pt, false, col)
            }
            "c" => {
                let k = Self::raw(c).chars().next().unwrap_or('\0');
                self.arg(c, pt, k)
            }
            "bar" | "vec" => {
                let a = self.arg(c, pt, col);
                let (y, w) = (-a.asc - em * 0.02, a.w);
                let mut b = MBox::default();
                b.add(a, 0.0, 0.0);
                b.ops.push(Op::Line(vec![em * 0.05, y, w, y], 1.0, col));
                if name == "vec" {
                    b.ops.push(Op::Line(vec![w - em * 0.15, y - em * 0.1, w, y, w - em * 0.15, y + em * 0.1], 1.0, col));
                }
                b.asc += em * 0.12;
                b
            }
            "abs" => self.fence(self.arg(c, pt, col), '|', '|', em, col),
            "br" => self.fence(self.arg(c, pt, col), '(', ')', em, col),
            "sq" => self.fence(self.arg(c, pt, col), '[', ']', em, col),
            "quad" => MBox { w: em, ..Default::default() },
            "" => {
                c.i += 1;
                MBox { w: em * 0.28, ..Default::default() }
            }
            n if NAMES.contains(&n) => {
                let mut b = self.glyphs(n, pt, false, col);
                if !matches!(c.s.get(c.i), Some('(' | '^' | '_' | '\\') | None) {
                    b.w += em * 0.14;
                }
                b
            }
            n => self.glyphs(n, small, false, 'w'),
        };
        Some((out, false))
    }

    fn fence(&self, a: MBox, l: char, r: char, em: f64, col: char) -> MBox {
        let (asc, desc, w) = (a.asc + em * 0.06, a.desc + em * 0.06, a.w);
        let k = em * 0.3;
        let side = |x: f64, d: f64, s: char| match s {
            '|' => vec![x + d * k * 0.5, -asc, x + d * k * 0.5, desc],
            '[' | ']' => vec![x + d * k * 0.8, -asc, x + d * k * 0.3, -asc, x + d * k * 0.3, desc, x + d * k * 0.8, desc],
            _ => (0..=8).flat_map(|i| {
                let t = i as f64 / 4.0 - 1.0;
                let h = (asc + desc) / 2.0;
                [x + d * k * (0.2 + 0.6 * t * t), t * h + (desc - asc) / 2.0]
            }).collect(),
        };
        let mut b = MBox::default();
        b.add(a, k, 0.0);
        b.ops.push(Op::Line(side(0.0, 1.0, l), 1.2, col));
        b.ops.push(Op::Line(side(w + 2.0 * k, -1.0, r), 1.2, col));
        (b.w, b.asc, b.desc) = (w + 2.0 * k, asc, desc);
        b
    }

    fn row(&self, c: &mut Cur, pt: i32, col: char, inner: bool) -> MBox {
        let em = self.fo.pixels(&self.font(pt, false));
        let small = (pt * 3 / 4).max(7);
        let mut b = MBox::default();
        // whether a + or - here is a sign of its own, not between two things
        let mut lead = true;
        while c.i < c.s.len() {
            let ch = c.s[c.i];
            if ch == '}' && inner {
                c.i += 1;
                break;
            }
            if ch == ' ' {
                c.i += 1;
                continue;
            }
            let rel = matches!(ch, '=' | '<' | '>' | '≤' | '≥' | '≈' | '≠' | '→' | '⇌' | '⇒' | '∝' | '∈' | '≡' | '∪' | '∩');
            let bin = matches!(ch, '+' | '-' | '−' | '×' | '±' | '·' | '÷') && !lead;
            let pad = if rel { em * 0.26 } else if bin && small < pt { em * 0.18 } else { 0.0 };
            let Some((a, limits)) = self.atom(c, pt, col) else { break };
            lead = rel || bin || matches!(ch, '(' | ',' | '[');
            let mut x = b.w + pad;
            let (mut up, mut lo) = (None, None);
            while let Some(k @ ('^' | '_')) = c.s.get(c.i).copied() {
                c.i += 1;
                let s = self.arg(c, small, col);
                if k == '^' { up = Some(s) } else { lo = Some(s) }
            }
            let (aw, aa, ad) = (a.w, a.asc, a.desc);
            if limits {
                let w = aw.max(up.as_ref().map_or(0.0, |s| s.w)).max(lo.as_ref().map_or(0.0, |s| s.w));
                b.add(a, x + (w - aw) / 2.0, 0.0);
                if let Some(s) = up {
                    let (sw, sd) = (s.w, s.desc);
                    b.add(s, x + (w - sw) / 2.0, -aa - sd - em * 0.08);
                }
                if let Some(s) = lo {
                    let (sw, sa) = (s.w, s.asc);
                    b.add(s, x + (w - sw) / 2.0, ad + sa + em * 0.04);
                }
                b.w = x + w + em * 0.12;
                continue;
            }
            b.add(a, x, 0.0);
            x += aw;
            let mut end = x;
            if let Some(s) = up {
                end = end.max(x + s.w);
                let dy = -(aa - em * 0.3).max(em * 0.34);
                b.add(s, x, dy);
            }
            if let Some(s) = lo {
                end = end.max(x + s.w);
                let dy = (ad - em * 0.08).max(em * 0.18);
                b.add(s, x - if ch == '∫' { em * 0.2 } else { 0.0 }, dy);
            }
            b.w = end + pad + if ch == ',' { em * 0.2 } else { 0.0 };
        }
        b
    }
}

/// a formula as plain signs, for the search and a flashcard's list line
pub fn flat(src: &str) -> String {
    let s: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut frac: Vec<(i32, u8)> = vec![];
    let mut depth = 0;
    while i < s.len() {
        match s[i] {
            '\\' => {
                let a = i + 1;
                i = a;
                while i < s.len() && s[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let n: String = s[a..i].iter().collect();
                match n.as_str() {
                    "frac" => frac.push((depth, 0)),
                    "sqrt" => out.push('√'),
                    "int" => out.push('∫'),
                    "sum" => out.push('Σ'),
                    "c" => {
                        while i < s.len() && s[i] != '}' {
                            i += 1;
                        }
                        i += 1;
                    }
                    "text" | "br" | "bar" | "vec" | "abs" | "sq" | "quad" => {}
                    "" => {
                        out.push(' ');
                        i += 1;
                    }
                    n => {
                        out.push_str(n);
                        out.push(' ');
                    }
                }
                continue;
            }
            '{' => {
                depth += 1;
                if frac.last().is_some_and(|f| f.0 + 1 == depth) {
                    out.push('(');
                }
            }
            '}' => {
                if let Some(f) = frac.last_mut()
                    && f.0 + 1 == depth {
                    out.push(')');
                    f.1 += 1;
                    if f.1 == 1 { out.push('/') } else { frac.pop(); }
                }
                depth -= 1;
            }
            c => out.push(c),
        }
        i += 1;
    }
    out
}
