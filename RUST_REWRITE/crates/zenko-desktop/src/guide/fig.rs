//! The guides' figures: labelled drawings made of simple shapes, graphs from expressions, cycles, node maps,
//! electron boxes, the small periodic table, formulas, worked steps, marked-up passages, study cards and quick checks;
//! and each subject's own page header and paper.

use super::*;

type P2 = (f64, f64);

/// "12,30" → (12, 30)
fn pt(s: &str) -> Option<P2> {
    let (a, b) = s.split_once(',')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// "v*" → ('v', '*'): a colour letter and how it's filled ('*' full, '-' not at all, ' ' a tint)
fn ink_of(s: &str) -> (char, char) {
    let mut c = s.chars();
    (c.next().unwrap_or('k'), c.next().unwrap_or(' '))
}

/// a smooth line through the points (Catmull-Rom); `close` joins the ends
fn smooth(p: &[P2], close: bool) -> Vec<P2> {
    let n = p.len();
    if n < 3 {
        return p.to_vec();
    }
    let at = |i: i64| if close { p[i.rem_euclid(n as i64) as usize] } else { p[i.clamp(0, n as i64 - 1) as usize] };
    let mut out = vec![];
    for i in 0..if close { n } else { n - 1 } as i64 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..10 {
            let t = k as f64 / 10.0;
            let f = |a: f64, b: f64, c: f64, d: f64| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            out.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
        }
    }
    if !close {
        out.push(p[n - 1]);
    }
    out
}

fn flat(p: &[P2]) -> Vec<f64> {
    p.iter().flat_map(|q| [q.0, q.1]).collect()
}

/// y = f(x): + - * / ^, brackets, x, pi, e and sin cos tan ln log exp sqrt abs
pub fn eval(src: &str, x: f64) -> Option<f64> {
    struct E<'a> {
        s: &'a [u8],
        i: usize,
        x: f64,
    }
    impl E<'_> {
        fn sum(&mut self) -> Option<f64> {
            let mut a = self.mul()?;
            while let Some(c @ (b'+' | b'-')) = self.s.get(self.i).copied() {
                self.i += 1;
                let b = self.mul()?;
                a = if c == b'+' { a + b } else { a - b };
            }
            Some(a)
        }
        fn mul(&mut self) -> Option<f64> {
            let mut a = self.neg()?;
            while let Some(c @ (b'*' | b'/')) = self.s.get(self.i).copied() {
                self.i += 1;
                let b = self.neg()?;
                a = if c == b'*' { a * b } else { a / b };
            }
            Some(a)
        }
        fn neg(&mut self) -> Option<f64> {
            if self.s.get(self.i) == Some(&b'-') {
                self.i += 1;
                return Some(-self.neg()?);
            }
            let a = self.one()?;
            if self.s.get(self.i) == Some(&b'^') {
                self.i += 1;
                return Some(a.powf(self.neg()?));
            }
            Some(a)
        }
        fn one(&mut self) -> Option<f64> {
            let a = self.i;
            let c = *self.s.get(self.i)?;
            if c == b'(' {
                self.i += 1;
                let v = self.sum()?;
                self.i += 1;
                return Some(v);
            }
            if c.is_ascii_alphabetic() {
                while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphabetic()) {
                    self.i += 1;
                }
                let n = std::str::from_utf8(&self.s[a..self.i]).ok()?.to_string();
                return match n.as_str() {
                    "x" => Some(self.x),
                    "pi" => Some(std::f64::consts::PI),
                    "e" => Some(std::f64::consts::E),
                    _ => {
                        let v = self.one()?;
                        Some(match n.as_str() {
                            "sin" => v.sin(),
                            "cos" => v.cos(),
                            "tan" => v.tan(),
                            "ln" => v.ln(),
                            "log" => v.log10(),
                            "exp" => v.exp(),
                            "sqrt" => v.sqrt(),
                            "abs" => v.abs(),
                            _ => return None,
                        })
                    }
                };
            }
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == b'.') {
                self.i += 1;
            }
            std::str::from_utf8(&self.s[a..self.i]).ok()?.parse().ok()
        }
    }
    let t: String = src.chars().filter(|c| !c.is_whitespace()).collect();
    let mut e = E { s: t.as_bytes(), i: 0, x };
    let v = e.sum()?;
    (e.i == t.len()).then_some(v)
}

/// a number on an axis: no needless zeros
fn num(v: f64) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    (if s == "-0" { "0" } else { s }).replace('-', "\u{2212}")
}

impl Pen<'_> {
    pub(super) fn block2(&mut self, b: &Block) {
        match b.kind.as_str() {
            "list" => self.list(b),
            "fig" => self.fig(b),
            "plot" => self.plot(b),
            "cycle" => self.cycle(b),
            "net" => self.net(b),
            "orb" => self.orb(b),
            "ptab" => self.ptab(b),
            "refs" => self.refs(b),
            "chapters" => self.chapters(b),
            "math" => self.math(b),
            "work" => self.work(b),
            "venn" => self.venn(b),
            "pyramid" => self.pyramid(b),
            "annot" => self.annot(b),
            "study" => self.study(b),
            "qa" => self.qa(b),
            "keys" => self.keys(b),
            _ => {}
        }
    }

    fn title(&mut self, t: &str) {
        if !t.is_empty() {
            let (y, z, g) = (self.y, self.z, self.k.th.gold.clone());
            self.y += self.write(t, 2.0, y, self.w, 0.0, 10, true, &g) + 6.0 * z;
        }
    }

    /// `c | words`: a list with coloured marks
    fn list(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        self.title(&b.arg);
        for r in &b.rows {
            let (c, t) = match r.split_once('|') {
                Some((c, t)) if c.trim().chars().count() == 1 => (c.trim().chars().next().unwrap(), t.trim()),
                _ => ('s', r.as_str()),
            };
            let l = self.rich(t, 10, false, w - 24.0 * z);
            let (y, col) = (self.y, self.col(c));
            let m = y + l.lines.first().map_or(l.lh / 2.0, |x| x.base - l.lh * 0.27);
            self.c.poly(vec![7.0 * z, m - 4.0 * z, 11.0 * z, m, 7.0 * z, m + 4.0 * z, 3.0 * z, m]).fill(&col).outline("");
            self.put(&l, 20.0 * z, y, w, 0.0, 10, false, &th.ink);
            self.y += l.h() + 5.0 * z;
        }
        self.y += 8.0 * z;
    }

    /// a labelled drawing: 100 units wide, `@fig height title`. Each row is a shape; `lab` is a label Test me covers.
    fn fig(&mut self, b: &Block) {
        let (z, th) = (self.z, self.k.th.clone());
        let (h, title) = b.arg.split_once(' ').unwrap_or((b.arg.as_str(), ""));
        let hu: f64 = h.parse().unwrap_or(50.0);
        let iw = self.w - 28.0 * z;
        let s = (iw / 100.0).min(5.6 * z);
        let off = (iw - 100.0 * s) / 2.0;
        // the words don't shrink with a narrow page: the drawing keeps some height for them
        let sy = s.max(4.3 * z).min(s * 1.35);
        self.shell(title, hu * sy, |p, x0, y0| {
            let q = |a: P2| (x0 + off + a.0 * s, y0 + a.1 * sy);
            let mut labels = vec![];
            let mut texts: Vec<[f64; 4]> = vec![];
            for r in &b.rows {
                let (head, words) = r.split_once('|').map(|(a, b)| (a.trim(), b.trim())).unwrap_or((r, ""));
                let t: Vec<&str> = head.split_whitespace().collect();
                if t.len() < 3 {
                    continue;
                }
                let (c, fill) = ink_of(t[1]);
                let col = p.col(c);
                let f = match fill {
                    '*' => p.tint(c, 0.8),
                    '-' => String::new(),
                    '.' => p.tint(c, 0.09),
                    _ => p.tint(c, 0.24),
                };
                let pts: Vec<P2> = t[2..].iter().filter_map(|x| pt(x)).collect();
                let on: Vec<P2> = pts.iter().map(|a| q(*a)).collect();
                let nums: Vec<f64> = t[2..].iter().filter_map(|x| x.parse().ok()).collect();
                if on.is_empty() {
                    continue;
                }
                let (x, y) = on[0];
                match t[0] {
                    "line" | "dash" | "thin" | "bond" => {
                        let lines = if t[0] == "bond" { nums.first().copied().unwrap_or(1.0) as i32 } else { 1 };
                        for i in 0..lines {
                            let o = (i as f64 - (lines - 1) as f64 / 2.0) * 3.6 * z;
                            let (dx, dy) = (on[on.len() - 1].0 - x, on[on.len() - 1].1 - y);
                            let l = (dx * dx + dy * dy).sqrt().max(0.01);
                            let v: Vec<P2> = on.iter().map(|a| (a.0 - dy / l * o, a.1 + dx / l * o)).collect();
                            let it = p.c.line(flat(&v)).fill(&col).width(if t[0] == "thin" { 1.0 } else { 2.0 });
                            if t[0] == "dash" {
                                it.dash(&[5, 4]);
                            }
                        }
                    }
                    "thick" => {
                        let v = if on.len() > 2 { smooth(&on, false) } else { on.clone() };
                        let fc = p.tint(c, 0.55);
                        p.c.line(flat(&v)).fill(&fc).width(nums.first().copied().unwrap_or(2.0) * s).cap("round").join("round");
                    }
                    "arrow" | "carrow" | "curve" => {
                        let mut v = if t[0] == "arrow" { on.clone() } else { smooth(&on, false) };
                        if t[0] != "curve" && v.len() > 1 {
                            let (e, a) = (v[v.len() - 1], v[v.len() - 2]);
                            p.head(e.0, e.1, e.0 - a.0, e.1 - a.1, &col);
                            let l = ((e.0 - a.0).powi(2) + (e.1 - a.1).powi(2)).sqrt().max(0.01);
                            let n = v.len() - 1;
                            let cut = (5.0 * z).min(l * 0.9);
                            v[n] = (e.0 - (e.0 - a.0) / l * cut, e.1 - (e.1 - a.1) / l * cut);
                        }
                        p.c.line(flat(&v)).fill(&col).width(2.0);
                    }
                    "poly" => {
                        p.c.poly(flat(&on)).fill(&f).outline(&col).width(1.5);
                    }
                    "blob" => {
                        p.c.poly(flat(&smooth(&on, true))).fill(&f).outline(&col).width(1.5);
                    }
                    "circ" => {
                        let r = nums.first().copied().unwrap_or(3.0) * s;
                        p.c.oval(x - r, y - r, x + r, y + r).fill(&f).outline(&col).width(1.5);
                    }
                    "ell" if pts.len() > 1 => {
                        let (rx, ry) = (pts[1].0 * s, pts[1].1 * sy);
                        p.c.oval(x - rx, y - ry, x + rx, y + ry).fill(&f).outline(&col).width(1.5);
                    }
                    "rect" if pts.len() > 1 => {
                        let r = nums.first().copied().unwrap_or(0.0) * s;
                        let v = super::round_rect(x, y, x + pts[1].0 * s, y + pts[1].1 * sy, r);
                        p.c.poly(v).fill(&f).outline(&col).width(1.5);
                    }
                    "arc" if nums.len() > 2 => {
                        let r = nums[0] * s;
                        p.c.arc(x - r, y - r, x + r, y + r, nums[1], nums[2], "arc").outline(&col).width(2.0);
                    }
                    "dots" if pts.len() > 1 => {
                        // spread evenly but not in rows, the same every time
                        let (n, r) = (nums.first().copied().unwrap_or(10.0) as usize, nums.get(1).copied().unwrap_or(0.8) * s);
                        for i in 0..n {
                            let (u, v) = ((i as f64 * 0.754_877_67 + 0.31).fract(), (i as f64 * 0.569_840_29 + 0.17).fract());
                            let (cx, cy) = (x + u * pts[1].0 * s, y + v * pts[1].1 * sy);
                            let fc = p.tint(c, 0.8);
                            p.c.oval(cx - r, cy - r, cx + r, cy + r).fill(&fc).outline("");
                        }
                    }
                    "row" if pts.len() > 1 => {
                        let (n, r) = (nums.first().copied().unwrap_or(5.0) as usize, nums.get(1).copied().unwrap_or(1.0) * s);
                        for i in 0..n {
                            let (cx, cy) = (x + i as f64 * pts[1].0 * s, y + i as f64 * pts[1].1 * sy);
                            p.c.oval(cx - r, cy - r, cx + r, cy + r).fill(&f).outline(&col);
                        }
                    }
                    // a bilayer from (x, y), w wide: heads out, tails in
                    "layer" if pts.len() > 1 => {
                        let n = (pts[1].0 / 3.0).round().max(1.0) as usize;
                        let (st, r, th2) = (pts[1].0 * s / n as f64, 1.25 * s, pts[1].1 * sy);
                        for i in 0..n {
                            let cx = x + (i as f64 + 0.5) * st;
                            for (cy, d) in [(y + r, 1.0), (y + th2 - r, -1.0)] {
                                for o in [-0.45, 0.45] {
                                    let fc = p.tint('t', 0.7);
                                    p.c.line(vec![cx + o * s, cy, cx + o * s, cy + d * (th2 / 2.0 - r - 1.5)]).fill(&fc).width(1.3);
                                }
                                let fc = p.tint(c, 0.7);
                                p.c.oval(cx - r, cy - r, cx + r, cy + r).fill(&fc).outline("");
                            }
                        }
                    }
                    // two strands winding round each other, with rungs
                    "helix" if pts.len() > 1 => {
                        let turns = nums.first().copied().unwrap_or(2.0);
                        let (w2, h2) = (pts[1].0 * s, pts[1].1 * sy);
                        let wave = |ph: f64| (0..=60).map(|i| {
                            let u = i as f64 / 60.0;
                            (x + u * w2, y + h2 / 2.0 + (u * turns * std::f64::consts::TAU + ph).sin() * h2 / 2.0)
                        }).collect::<Vec<P2>>();
                        let (a, b2) = (wave(0.0), wave(std::f64::consts::PI));
                        for i in (2..60).step_by(4) {
                            let c2 = ['v', 'a', 'o', 'f'][i / 4 % 4];
                            let m = (a[i].1 + b2[i].1) / 2.0;
                            let fc = p.tint(c2, 0.7);
                            p.c.line(vec![a[i].0, a[i].1, a[i].0, m]).fill(&fc).width(2.0);
                            let fc = p.tint(['a', 'v', 'f', 'o'][i / 4 % 4], 0.7);
                            p.c.line(vec![a[i].0, m, b2[i].0, b2[i].1]).fill(&fc).width(2.0);
                        }
                        p.c.line(flat(&a)).fill(&col).width(3.0);
                        let fc = p.tint(c, 0.6);
                        p.c.line(flat(&b2)).fill(&fc).width(3.0);
                    }
                    // a hexagon; `ring` has the circle of an arene
                    "hex" | "ring" => {
                        let r = nums.first().copied().unwrap_or(6.0) * s;
                        let v: Vec<P2> = (0..6).map(|i| { let a = (60.0 * i as f64 + 30.0).to_radians(); (x + r * a.cos(), y + r * a.sin()) }).collect();
                        p.c.poly(flat(&v)).fill(&f).outline(&col).width(2.0);
                        if t[0] == "ring" {
                            p.c.oval(x - r * 0.58, y - r * 0.58, x + r * 0.58, y + r * 0.58).fill("").outline(&col).width(1.5);
                        }
                    }
                    "wedge" if on.len() > 1 => {
                        let (dx, dy) = (on[1].0 - x, on[1].1 - y);
                        let l = (dx * dx + dy * dy).sqrt().max(0.01);
                        let (nx, ny) = (-dy / l * 4.0 * z, dx / l * 4.0 * z);
                        if fill == '-' {
                            for i in 1..=6 {
                                let u = i as f64 / 6.0;
                                p.c.line(vec![x + dx * u - nx * u, y + dy * u - ny * u, x + dx * u + nx * u, y + dy * u + ny * u]).fill(&col).width(1.5);
                            }
                        } else {
                            p.c.poly(vec![x, y, on[1].0 + nx, on[1].1 + ny, on[1].0 - nx, on[1].1 - ny]).fill(&col).outline("");
                        }
                    }
                    "atom" | "text" | "big" | "small" => {
                        let size = match t[0] { "big" => 13, "small" => 8, "atom" => 11, _ => 9 };
                        let maxw = nums.first().copied().unwrap_or(40.0) * s;
                        let r = p.rich(words, size, t[0] != "small", maxw.max(46.0 * z));
                        let (tx, ty) = ((x - r.w / 2.0).clamp(x0, (x0 + iw - r.w).max(x0)), y - r.h() / 2.0);
                        texts.push([tx, ty, r.w, r.h()]);
                        if t[0] == "atom" {
                            let bg = p.bg.clone();
                            p.c.oval(tx - 3.0 * z, ty, tx + r.w + 3.0 * z, ty + r.h()).fill(&bg).outline("");
                        }
                        p.put(&r, tx, ty, r.w, 0.5, size, t[0] != "small", &if c == 'k' { th.ink.clone() } else { col });
                    }
                    "lab" if on.len() > 1 => labels.push((c, on[0], on[1], words.to_string(), nums.first().copied().unwrap_or(24.0))),
                    _ => {}
                }
            }
            // the labels stand over the drawing, moved apart where two would touch
            let mut boxes: Vec<[f64; 4]> = vec![];
            let mut laid = vec![];
            let (lo, hi) = (x0 - 6.0 * z, x0 + iw + 6.0 * z);
            for (c, at, to, words, mw) in labels {
                let r = p.rich(&words, 9, false, (mw * s).max(72.0 * z));
                let (bw, bh) = (r.w + 10.0 * z, r.h() + 5.0 * z);
                boxes.push([(to.0 - bw / 2.0).clamp(lo, (hi - bw).max(lo)), to.1 - bh / 2.0, bw, bh]);
                laid.push((c, at, r));
            }
            let floor = y0 + hu * sy + 6.0 * z;
            apart(&mut boxes, &texts, [lo, y0 - 4.0 * z, hi, floor], 4.0 * z);
            for ((c, at, r), [bx, by, bw, bh]) in laid.into_iter().zip(boxes) {
                let col = p.col(c);
                // the leader starts on the side of the label nearest its point
                let (ex, ey) = (at.0.clamp(bx, bx + bw), at.1.clamp(by, by + bh));
                let fc = mixhex(&p.bg, &col, 0.8);
                p.c.line(vec![ex, ey, at.0, at.1]).fill(&fc).width(1.2);
                p.c.oval(at.0 - 2.5 * z, at.1 - 2.5 * z, at.0 + 2.5 * z, at.1 + 2.5 * z).fill(&col).outline("");
                let (f, e) = (p.tint(c, 0.14), p.tint(c, 0.6));
                p.rr(bx, by, bx + bw, by + bh, 5.0 * z, &f, &e);
                if !p.cover(bx, by, bw, bh) {
                    p.put(&r, bx + 5.0 * z, by + 2.5 * z, r.w, 0.5, 9, false, &th.ink);
                }
            }
        });
    }

    /// a graph: `@plot x0 x1 y0 y1 | title | x axis | y axis`
    fn plot(&mut self, b: &Block) {
        let (z, th) = (self.z, self.k.th.clone());
        let a = cells(&b.arg);
        let r: Vec<f64> = a[0].split_whitespace().filter_map(|v| v.parse().ok()).collect();
        if r.len() < 4 {
            return;
        }
        let (vx0, vx1, vy0, vy1) = (r[0], r[1], r[2], r[3]);
        let g = |i: usize| a.get(i).cloned().unwrap_or_default();
        let iw = self.w - 28.0 * z;
        let gw = (iw - 46.0 * z).min(620.0 * z);
        let gh = (gw * 0.56).clamp(190.0 * z, 330.0 * z);
        let off = (iw - gw - 30.0 * z) / 2.0 + 30.0 * z;
        let xl = self.rich(&g(2), 9, false, gw);
        let yl = self.rich(&g(3), 9, false, gw);
        let top = if g(3).is_empty() { 6.0 * z } else { yl.h() + 8.0 * z };
        // the curves' names, under the graph
        let names: Vec<(char, String)> = b.rows.iter().filter_map(|r| {
            let (h, t) = r.split_once('|')?;
            let k: Vec<&str> = h.split_whitespace().collect();
            (matches!(k.first(), Some(&"fn" | &"curve" | &"area" | &"dfn")) && !t.trim().is_empty())
                .then(|| (k.get(1).and_then(|c| c.chars().next()).unwrap_or('k'), t.trim().to_string()))
        }).collect();
        let mut legend: Vec<(f64, f64, char, Rich)> = vec![];
        let (mut lx, mut ly) = (0.0, 0.0);
        let mut lh = 0.0f64;
        for (c, t) in &names {
            let r = self.rich(t, 9, false, iw - 26.0 * z);
            if lx > 0.0 && lx + r.w + 26.0 * z > iw {
                (lx, ly, lh) = (0.0, ly + lh + 5.0 * z, 0.0);
            }
            let (w, h) = (r.w, r.h());
            legend.push((lx, ly, *c, r));
            lh = lh.max(h);
            lx += w + 44.0 * z;
        }
        let bottom = 20.0 * z + xl.h() + if names.is_empty() { 0.0 } else { ly + lh + 10.0 * z };
        self.shell(&g(1), top + gh + bottom, |p, x0, y0| {
            let (gx, gy) = (x0 + off, y0 + top);
            let qx = |v: f64| gx + (v - vx0) / (vx1 - vx0) * gw;
            let qy = |v: f64| gy + gh - (v - vy0) / (vy1 - vy0) * gh;
            let step = |a: f64, b: f64| {
                let raw = (b - a) / 8.0;
                let m = 10f64.powf(raw.log10().floor());
                [1.0, 2.0, 5.0, 10.0].iter().map(|k| k * m).find(|s| *s >= raw * 0.999).unwrap_or(raw)
            };
            let bare = b.rows.iter().any(|r| r.trim() == "bare");
            let trig = b.rows.iter().any(|r| r.trim() == "radians");
            let grid = mixhex(&p.bg, &th.ink, 0.08);
            let fc = mixhex(&p.bg, &th.ink, 0.02);
            p.c.rect(gx, gy, gx + gw, gy + gh).fill(&fc).outline("");
            let f8 = p.font(8, false);
            // the axes stand at 0 when 0 is on the graph
            let (ax, ay) = (qx(0f64.clamp(vx0, vx1)), qy(0f64.clamp(vy0, vy1)));
            if !bare {
                let sx = if trig { std::f64::consts::FRAC_PI_2 } else { step(vx0, vx1) };
                let mut v = (vx0 / sx).ceil() * sx;
                while v <= vx1 + sx * 1e-6 {
                    p.c.line(vec![qx(v), gy, qx(v), gy + gh]).fill(&grid);
                    if v.abs() > sx * 1e-6 || vx0 == 0.0 {
                        let k = (v / sx).round() as i32;
                        let t = if !trig { num(v) } else {
                            match k { 0 => "0".into(), 1 => "π/2".into(), 2 => "π".into(), -1 => "\u{2212}π/2".into(), -2 => "\u{2212}π".into(),
                                      k if k % 2 == 0 => format!("{}π", k / 2).replace('-', "\u{2212}"), k => format!("{k}π/2").replace('-', "\u{2212}") }
                        };
                        p.c.text(qx(v), gy + gh + 9.0 * z, &t).fill(&th.grey).font(f8.clone());
                    }
                    v += sx;
                }
                let sy = step(vy0, vy1);
                let mut v = (vy0 / sy).ceil() * sy;
                while v <= vy1 + sy * 1e-6 {
                    p.c.line(vec![gx, qy(v), gx + gw, qy(v)]).fill(&grid);
                    p.c.text(gx - 5.0 * z, qy(v), &num(v)).anchor("e").fill(&th.grey).font(f8.clone());
                    v += sy;
                }
            }
            // a curve cut at the edges of the graph
            let cut = |f: &dyn Fn(f64) -> Option<f64>, a: f64, b: f64| {
                let mut runs: Vec<Vec<P2>> = vec![vec![]];
                let mut last: Option<P2> = None;
                for i in 0..=260 {
                    let x = a + (b - a) * i as f64 / 260.0;
                    let y = f(x).filter(|y| y.is_finite());
                    let inside = |y: f64| y >= vy0 && y <= vy1;
                    if let Some(y) = y {
                        if let Some(l) = last {
                            let jump = (y - l.1).abs() > (vy1 - vy0) * 3.0;
                            if inside(y) != inside(l.1) && !jump {
                                let e = if y.max(l.1) > vy1 { vy1 } else { vy0 };
                                let u = (e - l.1) / (y - l.1);
                                let m = (l.0 + (x - l.0) * u, e);
                                if !inside(l.1) {
                                    runs.push(vec![]);
                                }
                                runs.last_mut().unwrap().push(m);
                            } else if jump {
                                runs.push(vec![]);
                            }
                        }
                        if inside(y) {
                            runs.last_mut().unwrap().push((x, y));
                        }
                        last = Some((x, y));
                    } else {
                        last = None;
                        runs.push(vec![]);
                    }
                }
                runs.retain(|r| r.len() > 1);
                runs
            };
            let rows: Vec<(Vec<&str>, &str)> = b.rows.iter().map(|r| {
                let (h, t) = r.split_once('|').map(|(a, b)| (a, b.trim())).unwrap_or((r, ""));
                (h.split_whitespace().collect(), t)
            }).collect();
            for (k, _) in rows.iter().filter(|k| k.0[0] == "area" && k.0.len() >= 5) {
                // area c from to f(x) [g(x)]
                let c = ink_of(k[1]).0;
                let (Ok(a), Ok(bb)) = (k[2].parse::<f64>(), k[3].parse::<f64>()) else { continue };
                let lo = k.get(5).copied().unwrap_or("0");
                let n = 80;
                let xs: Vec<f64> = (0..=n).map(|i| a + (bb - a) * i as f64 / n as f64).collect();
                let mut v: Vec<P2> = xs.iter().map(|x| (qx(*x), qy(eval(k[4], *x).unwrap_or(0.0).clamp(vy0, vy1)))).collect();
                v.extend(xs.iter().rev().map(|x| (qx(*x), qy(eval(lo, *x).unwrap_or(0.0).clamp(vy0, vy1)))));
                let f = p.tint(c, 0.28);
                p.c.poly(flat(&v)).fill(&f).outline("");
            }
            let axis = mixhex(&p.bg, &th.ink, 0.7);
            p.arrow(gx, ay, gx + gw + 8.0 * z, ay, &axis);
            p.arrow(ax, gy + gh, ax, gy - 6.0 * z, &axis);
            let mut late = vec![];
            for (k, t) in &rows {
                let Some(c) = k.get(1).map(|c| ink_of(c).0) else { continue };
                let col = p.col(c);
                match k[0] {
                    "fn" | "dfn" => {
                        // fn c f(x) [from to]
                        let (a, bb) = (k.get(3).and_then(|v| v.parse().ok()).unwrap_or(vx0), k.get(4).and_then(|v| v.parse().ok()).unwrap_or(vx1));
                        for r in cut(&|x| eval(k[2], x), a, bb) {
                            let v: Vec<P2> = r.iter().map(|a| (qx(a.0), qy(a.1))).collect();
                            let it = p.c.line(flat(&v)).fill(&col).width(2.5);
                            if k[0] == "dfn" {
                                it.dash(&[6, 4]);
                            }
                        }
                    }
                    "curve" => {
                        let v: Vec<P2> = k[2..].iter().filter_map(|x| pt(x)).map(|a| (qx(a.0), qy(a.1))).collect();
                        let v: Vec<P2> = smooth(&v, false).into_iter().map(|a| (a.0, a.1.clamp(gy, gy + gh))).collect();
                        p.c.line(flat(&v)).fill(&col).width(2.5);
                    }
                    "seg" | "dseg" | "segarrow" => {
                        let v: Vec<P2> = k[2..].iter().filter_map(|x| pt(x)).map(|a| (qx(a.0), qy(a.1))).collect();
                        if k[0] == "segarrow" && v.len() == 2 {
                            p.arrow(v[0].0, v[0].1, v[1].0, v[1].1, &col);
                        } else {
                            let it = p.c.line(flat(&v)).fill(&col).width(2.0);
                            if k[0] == "dseg" {
                                it.dash(&[5, 4]);
                            }
                        }
                    }
                    "vline" | "hline" => {
                        let v: f64 = k.get(2).and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        let l = if k[0] == "vline" { vec![qx(v), gy, qx(v), gy + gh] } else { vec![gx, qy(v), gx + gw, qy(v)] };
                        p.c.line(l).fill(&col).width(1.5).dash(&[5, 4]);
                        let r = p.rich(t, 9, false, 150.0 * z);
                        let (tx, ty) = if k[0] == "vline" { ((qx(v) + 5.0 * z).min(gx + gw - r.w), gy + 2.0) } else { (gx + gw - r.w - 4.0 * z, qy(v) - r.h() - 1.0) };
                        p.put(&r, tx, ty, r.w, 0.0, 9, false, &col);
                    }
                    "bar" => {
                        // bar c x width height
                        let n: Vec<f64> = k[2..].iter().filter_map(|v| v.parse().ok()).collect();
                        if n.len() > 2 {
                            let f = p.tint(c, 0.4);
                            p.c.rect(qx(n[0]), qy(n[2]), qx(n[0] + n[1]), qy(0f64.max(vy0))).fill(&f).outline(&col);
                        }
                    }
                    "pt" | "note" => {
                        let Some(a) = k.get(2).and_then(|v| pt(v)) else { continue };
                        let (x, y) = (qx(a.0), qy(a.1));
                        if k[0] == "pt" {
                            p.c.oval(x - 4.0 * z, y - 4.0 * z, x + 4.0 * z, y + 4.0 * z).fill(&col).outline(&p.bg);
                        }
                        if !t.is_empty() {
                            let r = p.rich(t, 9, false, 160.0 * z);
                            // beside the point, on the side the row says (l r u d)
                            let d = k.get(3).and_then(|s| s.chars().next()).unwrap_or(if k[0] == "note" { 'c' } else { 'r' });
                            let (dx, dy) = match d {
                                'l' => (-r.w - 8.0 * z, -r.h() / 2.0),
                                'u' => (-r.w / 2.0, -r.h() - 6.0 * z),
                                'd' => (-r.w / 2.0, 6.0 * z),
                                'c' => (-r.w / 2.0, -r.h() / 2.0),
                                _ => (8.0 * z, -r.h() / 2.0),
                            };
                            let tx = (x + dx).clamp(x0 - 6.0 * z, (x0 + iw - r.w + 6.0 * z).max(x0 - 6.0 * z));
                            late.push((r, tx, (y + dy).max(y0 - 4.0 * z), col));
                        }
                    }
                    _ => {}
                }
            }
            // the words last, each on its own patch, so no line runs through them
            for (r, x, y, col) in late {
                let f = mixhex(&p.bg, &th.ink, 0.03);
                p.c.rect(x - 1.0, y + 2.0 * z, x + r.w + 1.0, y + r.h() - 1.0 * z).fill(&f).outline("");
                p.put(&r, x, y, r.w, 0.0, 9, false, &col);
            }
            p.put(&yl, (ax - 10.0 * z).clamp(x0, (x0 + iw - yl.w).max(x0)), y0 - 2.0 * z, yl.w, 0.0, 9, false, &th.grey);
            p.put(&xl, gx, gy + gh + 17.0 * z, gw, 1.0, 9, false, &th.grey);
            let ky = gy + gh + 24.0 * z + xl.h();
            for (lx, ly, c, r) in &legend {
                let col = p.col(*c);
                p.c.line(vec![x0 + lx, ky + ly + r.lh / 2.0, x0 + lx + 18.0 * z, ky + ly + r.lh / 2.0]).fill(&col).width(3.0);
                p.put(r, x0 + lx + 24.0 * z, ky + ly, r.w, 0.0, 9, false, &th.ink);
            }
        });
    }

    /// steps that go round: `@cycle centre title`, rows `c | name | text`
    fn cycle(&mut self, b: &Block) {
        let (z, th) = (self.z, self.k.th.clone());
        let iw = self.w - 28.0 * z;
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let n = rows.len().max(1);
        let g = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
        let (mid, title) = b.arg.split_once('|').map(|(a, b)| (a.trim(), b.trim())).unwrap_or((b.arg.as_str(), ""));
        let full = iw.min(700.0 * z);
        let bw = (full * if n > 5 { 0.27 } else { 0.31 }).min(180.0 * z);
        let hs: Vec<f64> = rows.iter().map(|r| self.rich(&g(r, 1), 10, true, bw - 14.0 * z).h() + self.rich(&g(r, 2), 9, false, bw - 14.0 * z).h() + 13.0 * z).collect();
        let hm = hs.iter().cloned().fold(0.0, f64::max);
        let rx = (full - bw) / 2.0;
        // tall enough that neighbours down the sides don't touch
        let ry = ((hm + 24.0 * z) * n as f64 / 4.3).max(80.0 * z);
        self.shell(title, 2.0 * ry + hm, |p, x0, y0| {
            let (cx, cy) = (x0 + iw / 2.0, y0 + ry + hm / 2.0);
            let at = |k: f64| {
                let a = (k / n as f64 * 360.0 - 90.0).to_radians();
                (cx + rx * a.cos(), cy + ry * a.sin())
            };
            let line = mixhex(&p.bg, &th.gold, 0.5);
            p.c.oval(cx - rx, cy - ry, cx + rx, cy + ry).fill("").outline(&line).width(2.5);
            for i in 0..n {
                let (a, b) = (at(i as f64 + 0.47), at(i as f64 + 0.53));
                p.head(b.0, b.1, b.0 - a.0, b.1 - a.1, &th.gold);
            }
            for (i, r) in rows.iter().enumerate() {
                let (x, y) = at(i as f64);
                let c = g(r, 0).chars().next().unwrap_or('k');
                let (col, bg) = (p.col(c), p.bg.clone());
                p.rr(x - bw / 2.0 - 3.0, y - hs[i] / 2.0 - 3.0, x + bw / 2.0 + 3.0, y + hs[i] / 2.0 + 3.0, 9.0 * z, &bg, "");
                let (f, e) = (p.tint(c, 0.17), p.tint(c, 0.8));
                p.rr(x - bw / 2.0, y - hs[i] / 2.0, x + bw / 2.0, y + hs[i] / 2.0, 8.0 * z, &f, &e);
                let k = p.write(&g(r, 1), x - bw / 2.0 + 7.0 * z, y - hs[i] / 2.0 + 5.0 * z, bw - 14.0 * z, 0.5, 10, true, &col);
                p.write(&g(r, 2), x - bw / 2.0 + 7.0 * z, y - hs[i] / 2.0 + 7.0 * z + k, bw - 14.0 * z, 0.5, 9, false, &th.ink);
            }
            let r = p.rich(mid, 12, true, (full - 2.0 * bw - 20.0 * z).max(60.0 * z));
            p.put(&r, cx - r.w / 2.0, cy - r.h() / 2.0, r.w, 0.5, 12, true, &th.gold);
        });
    }

    /// boxes anywhere, joined by arrows: `id | c | x,y | name | text` and `a > b | words | c` (also `a = b` both ways,
    /// `a - b` no head)
    fn net(&mut self, b: &Block) {
        let (z, th) = (self.z, self.k.th.clone());
        let iw = self.w - 28.0 * z;
        let (h, title) = b.arg.split_once(' ').unwrap_or((b.arg.as_str(), ""));
        let _ = h; // (the boxes themselves say how tall it is)
        let full = iw.min(760.0 * z);
        let s = full / 100.0;
        let sy = s.clamp(5.0 * z, 6.4 * z);
        struct N { id: String, c: char, x: f64, y: f64, w: f64, h: f64, t: Rich, s: Rich, sub: bool }
        let mut ns: Vec<N> = vec![];
        let mut es: Vec<(String, char, String, String, char)> = vec![];
        for r in &b.rows {
            let c = cells(r);
            let head: Vec<&str> = c[0].split_whitespace().collect();
            if head.len() == 3 {
                es.push((head[0].into(), head[1].chars().next().unwrap(), head[2].into(), c.get(1).cloned().unwrap_or_default(),
                         c.get(2).and_then(|s| s.chars().next()).unwrap_or('s')));
            } else if c.len() >= 4 && let Some((x, y)) = pt(&c[2]) {
                let mw = (21.0 * s).clamp(74.0 * z, 150.0 * z);
                let t = self.rich(&c[3], 10, true, mw);
                let sub = c.get(4).cloned().unwrap_or_default();
                let st = self.rich(&sub, 8, false, mw);
                let (w, h) = (t.w.max(if sub.is_empty() { 0.0 } else { st.w }) + 16.0 * z, t.h() + if sub.is_empty() { 0.0 } else { st.h() } + 11.0 * z);
                ns.push(N { id: c[0].clone(), c: c[1].chars().next().unwrap_or('k'), x: (x * s).clamp(w / 2.0, full - w / 2.0), y: y * sy, w, h, t, s: st, sub: !sub.is_empty() });
            }
        }
        let bottom = ns.iter().map(|n| n.y + n.h / 2.0).fold(0.0, f64::max);
        let above = ns.iter().map(|n| n.h / 2.0 - n.y).fold(0.0, f64::max);
        self.shell(title, bottom + above, |p, x0, y0| {
            let (ox, oy) = (x0 + (iw - full) / 2.0, y0 + above);
            let mut labels = vec![];
            for (a, k, b, words, c) in &es {
                let (Some(a), Some(b)) = (ns.iter().find(|n| n.id == *a), ns.iter().find(|n| n.id == *b)) else { continue };
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                // where the line leaves a box
                let out = |n: &N, dx: f64, dy: f64| {
                    let u = ((n.w / 2.0 + 3.0) / dx.abs().max(1e-6)).min((n.h / 2.0 + 3.0) / dy.abs().max(1e-6)).min(0.5);
                    (n.x + dx * u, n.y + dy * u)
                };
                let (p1, p2) = (out(a, dx, dy), out(b, -dx, -dy));
                let col = p.col(*c);
                let (x1, y1, x2, y2) = (ox + p1.0, oy + p1.1, ox + p2.0, oy + p2.1);
                if *k == '-' {
                    p.c.line(vec![x1, y1, x2, y2]).fill(&col).width(2.0);
                } else {
                    p.arrow(x1, y1, x2, y2, &col);
                    if *k == '=' {
                        p.head(x1, y1, x1 - x2, y1 - y2, &col);
                    }
                }
                if !words.is_empty() {
                    labels.push(([x1, y1, x2, y2], words.clone(), *c));
                }
            }
            // a label goes on its arrow when the arrow is long enough, else beside it
            let mut used: Vec<[f64; 4]> = ns.iter().map(|n| [ox + n.x - n.w / 2.0, oy + n.y - n.h / 2.0, n.w, n.h]).collect();
            let mut late = vec![];
            for (l, t, c) in labels {
                let [x1, y1, x2, y2] = l;
                let (dx, dy) = ((x2 - x1).abs(), (y2 - y1).abs());
                let r = p.rich(&t, 8, false, 108.0 * z);
                let (w, h) = (r.w + 4.0, r.h());
                let (x, y) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
                let mut tries = vec![];
                if dx > w + 26.0 * z || dy > h + 22.0 * z {
                    tries.push((x, y));
                }
                for k in [0.0, 12.0, 24.0, 40.0, 60.0] {
                    let k = k * z;
                    if dy >= dx {
                        tries.extend([(x + w / 2.0 + 7.0 * z + k, y), (x - w / 2.0 - 7.0 * z - k, y)]);
                    } else {
                        tries.extend([(x, y - h / 2.0 - 7.0 * z - k), (x, y + h / 2.0 + 7.0 * z + k)]);
                    }
                }
                let hit = |b: &[f64; 4]| used.iter().any(|u| b[0] < u[0] + u[2] && u[0] < b[0] + b[2] && b[1] < u[1] + u[3] && u[1] < b[1] + b[3]);
                let at = |(x, y): (f64, f64)| [(x - w / 2.0).clamp(x0, (x0 + iw - w).max(x0)), y - h / 2.0, w, h];
                let b = tries.iter().map(|t| at(*t)).find(|b| b[1] >= y0 - 6.0 * z && !hit(b)).unwrap_or(at((x, y)));
                used.push(b);
                late.push((b, r, c));
            }
            for (b, r, c) in late {
                let (bg, col) = (p.bg.clone(), p.col(c));
                p.c.rect(b[0], b[1], b[0] + b[2], b[1] + b[3]).fill(&bg).outline("");
                p.put(&r, b[0] + 2.0, b[1], r.w, 0.5, 8, false, &col);
            }
            for n in &ns {
                let (x, y) = (ox + n.x - n.w / 2.0, oy + n.y - n.h / 2.0);
                let bg = p.bg.clone();
                p.rr(x, y, x + n.w, y + n.h, 8.0 * z, &mixhex(&bg, &p.col(n.c), 0.18), &p.tint(n.c, 0.8));
                p.put(&n.t, x + 8.0 * z, y + 5.0 * z, n.w - 16.0 * z, 0.5, 10, true, &p.col(n.c));
                if n.sub {
                    p.put(&n.s, x + 8.0 * z, y + 6.0 * z + n.t.h(), n.w - 16.0 * z, 0.5, 8, false, &th.ink);
                }
            }
        });
    }

    /// electrons in boxes: each row a species, `name | 1s2 2s2 2p4`
    fn orb(&mut self, b: &Block) {
        let (z, th) = (self.z, self.k.th.clone());
        let iw = self.w - 28.0 * z;
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let nw = rows.iter().map(|r| self.rich(&r[0], 10, true, 120.0 * z).w).fold(0.0, f64::max) + 16.0 * z;
        // wide enough for the longest row, else smaller boxes
        let need = rows.iter().map(|r| r.get(1).map_or(0.0, |s| s.split_whitespace().map(|o| {
            (match o.chars().nth(1) { _ if o.starts_with('[') => 1.4, Some('p') => 3.0, Some('d') => 5.0, _ => 1.0 }) + 0.6
        }).sum::<f64>())).fold(1.0, f64::max);
        let q = ((iw - nw) / need).min(24.0 * z);
        let lh = self.fo.linespace(&self.font(8, false)) as f64;
        let rh = q + lh + 16.0 * z;
        self.shell(&b.arg, rh * rows.len() as f64, |p, x0, y0| {
            for (i, r) in rows.iter().enumerate() {
                let y = y0 + i as f64 * rh;
                let name = p.rich(&r[0], 10, true, 120.0 * z);
                p.put(&name, x0, y + (q - name.h()) / 2.0, nw, 0.0, 10, true, &th.ink);
                let (cx, cy, cw) = (x0 + nw, y - 2.0, iw - nw);
                for o in r.get(1).map(|s| s.split_whitespace().collect::<Vec<_>>()).unwrap_or_default().iter().scan(x0 + nw, |x, o| {
                    let at = *x;
                    let kind = o.chars().nth(1).unwrap_or('s');
                    let n = match kind { 'p' => 3, 'd' => 5, _ => 1 };
                    *x += (if o.starts_with('[') { 1.4 } else { n as f64 } + 0.6) * q;
                    Some((at, kind, n, o.to_string()))
                }) {
                    let (x, kind, n, o) = o;
                    if o.starts_with('[') {
                        p.write(&o, x, y + q * 0.15, 1.9 * q, 0.0, 11, true, &th.gold);
                        continue;
                    }
                    let e: usize = o[2..].parse().unwrap_or(0);
                    let c = match kind { 's' => 'm', 'p' => 'v', _ => 'a' };
                    for k in 0..n {
                        let bx = x + k as f64 * q;
                        let (f, ed) = (p.tint(c, 0.15), p.tint(c, 0.7));
                        p.c.rect(bx, y, bx + q, y + q).fill(&f).outline(&ed);
                        // Hund: one each first, then the pairs
                        if e > k {
                            p.arrow(bx + q * 0.34, y + q * 0.82, bx + q * 0.34, y + q * 0.16, &th.ink);
                        }
                        if e > n + k {
                            p.arrow(bx + q * 0.68, y + q * 0.18, bx + q * 0.68, y + q * 0.84, &th.ink);
                        }
                    }
                    let col = p.col(c);
                    p.write(&format!("{}^{{{}}}", &o[..2], e), x, y + q + 1.0, n as f64 * q, 0.5, 8, false, &col);
                }
                p.cover(cx - 2.0, cy, cw, q + lh + 6.0 * z);
            }
        });
    }

    /// the periodic table in small, by block, with the way each trend grows: rows `c | right|left|up|down | words`
    fn ptab(&mut self, b: &Block) {
        let z = self.z;
        let iw = self.w - 28.0 * z;
        let side = 26.0 * z;
        let q = ((iw - side) / 18.0).min(34.0 * z);
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let horiz: Vec<&Vec<String>> = rows.iter().filter(|r| r.len() > 2 && (r[1] == "right" || r[1] == "left")).collect();
        let vert: Vec<&Vec<String>> = rows.iter().filter(|r| r.len() > 2 && (r[1] == "up" || r[1] == "down")).collect();
        let lh = self.fo.linespace(&self.font(9, false)) as f64 + 12.0 * z;
        let vh: f64 = vert.len() as f64 * lh;
        self.shell(&b.arg, q * 9.6 + (horiz.len() as f64 * lh) + vh + 8.0 * z, |p, x0, y0| {
            let ox = x0 + side + (iw - side - 18.0 * q) / 2.0;
            let mut y = y0;
            for r in &horiz {
                let c = r[0].chars().next().unwrap_or('s');
                let col = p.col(c);
                let t = p.rich(&r[2], 9, false, iw);
                let (a, e) = (ox + t.w + 12.0 * z, ox + 18.0 * q);
                let ym = y + t.h() / 2.0;
                p.put(&t, ox, y, iw, 0.0, 9, false, &col);
                if a + 10.0 * z < e {
                    if r[1] == "right" { p.arrow(a, ym, e, ym, &col) } else { p.arrow(e, ym, a, ym, &col) }
                }
                y += lh;
            }
            for e in crate::ptable::pt() {
                let n = e.z;
                let (row, column, k) = place(n);
                let c = match k { 's' => 'm', 'p' => 'v', 'd' => 'a', _ => 'n' };
                let gap = if row > 6.5 { 0.4 } else { 0.0 };
                let (x, yy) = (ox + column * q, y + (row + gap) * q);
                let (f, ed, col) = (p.tint(c, 0.2), p.tint(c, 0.5), p.tint(c, 0.95));
                p.c.rect(x, yy, x + q - 1.5, yy + q - 1.5).fill(&f).outline(&ed);
                if q > 15.0 * z {
                    let ft = p.font(if q > 24.0 * z { 8 } else { 6 }, true);
                    p.c.text(x + q / 2.0, yy + q / 2.0, &e.sym).fill(&col).font(ft);
                }
            }
            for (i, r) in vert.iter().enumerate() {
                let col = p.col(r[0].chars().next().unwrap_or('s'));
                let x = x0 + 5.0 * z + i as f64 * 11.0 * z;
                let (a, e) = (y + q * 6.8, y + 4.0);
                if r[1] == "up" { p.arrow(x, a, x, e, &col) } else { p.arrow(x, e, x, a, &col) }
                p.write(&r[2], ox, y + q * 9.7 + i as f64 * lh, iw, 0.0, 9, false, &col);
            }
        });
    }

    /// formulas in a card: `tex | what it is`; Test me covers the formula
    fn math(&mut self, b: &Block) {
        let (z, th) = (self.z, self.k.th.clone());
        let iw = self.w - 28.0 * z;
        let laid: Vec<(MBox, Rich)> = b.rows.iter().map(|r| {
            let c = cells(r);
            let note = c.get(1).cloned().unwrap_or_default();
            let mut size = 15;
            let mut m = self.maths(&c[0], size);
            while m.w > iw - 20.0 * z && size > 8 {
                size -= 1;
                m = self.maths(&c[0], size);
            }
            (m, self.rich(&note, 9, false, iw))
        }).collect();
        // the notes beside the formulas when the widest pair fits
        let mw = laid.iter().map(|l| l.0.w).fold(0.0, f64::max) + 24.0 * z;
        let wide = iw - mw > 150.0 * z;
        let laid: Vec<(MBox, Rich, f64)> = b.rows.iter().zip(laid).map(|(r, (m, _))| {
            let note = cells(r).get(1).cloned().unwrap_or_default();
            let n = self.rich(&note, 10, false, if wide { iw - mw - 14.0 * z } else { iw - 20.0 * z });
            let mh = m.asc + m.desc + 10.0 * z;
            let h = if note.is_empty() { mh } else if wide { mh.max(n.h()) } else { mh + n.h() };
            (m, n, h + 8.0 * z)
        }).collect();
        let total = laid.iter().map(|l| l.2).sum::<f64>();
        self.shell(&b.arg, total, |p, x0, y0| {
            let mut y = y0;
            let col = mixhex(&th.ink, &th.gold, 0.25);
            for (i, (m, n, h)) in laid.iter().enumerate() {
                if i > 0 {
                    let fc = mixhex(&p.bg, &th.ink, 0.1);
                    p.c.line(vec![x0, y - 1.0, x0 + iw, y - 1.0]).fill(&fc);
                }
                let mh = m.asc + m.desc + 10.0 * z;
                let my = if wide { y + (h - mh) / 2.0 - 1.0 } else { y + 2.0 };
                let mx = if wide || n.w > 0.0 { x0 + 10.0 * z } else { x0 + (iw - m.w) / 2.0 };
                if n.w == 0.0 || !p.cover(mx - 6.0 * z, my + 1.0, m.w + 12.0 * z, mh - 2.0) {
                    p.put_math(m, mx, my + 5.0 * z + m.asc, &col);
                }
                let grey = mixhex(&th.ink, &p.bg, 0.2);
                if wide {
                    p.put(n, x0 + mw + 14.0 * z, y + (h - n.h()) / 2.0 - 1.0, iw, 0.0, 10, false, &grey);
                } else {
                    p.put(n, x0 + 10.0 * z, y + mh + 1.0, iw, 0.0, 10, false, &grey);
                }
                y += h;
            }
        });
    }

    /// a worked example: the question, then `line | why`, each covered in Test me
    fn work(&mut self, b: &Block) {
        let (z, th) = (self.z, self.k.th.clone());
        let iw = self.w - 28.0 * z;
        let tw = iw - 34.0 * z;
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let g = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
        let hs: Vec<f64> = rows.iter().enumerate().map(|(i, r)| self.rich(&g(r, 0), if i == 0 { 10 } else { 11 }, i == 0, if i == 0 { iw } else { tw }).h()
            + if g(r, 1).is_empty() { 0.0 } else { self.rich(&g(r, 1), 9, false, tw).h() } + 11.0 * z).collect();
        self.shell(&if b.arg.is_empty() { "Worked example".to_string() } else { b.arg.clone() }, hs.iter().sum(), |p, x0, y0| {
            let mut y = y0;
            let n = rows.len();
            for (i, r) in rows.iter().enumerate() {
                if i == 0 {
                    p.write(&g(r, 0), x0, y, iw, 0.0, 10, true, &th.ink);
                } else {
                    let last = i + 1 == n;
                    let c = if last { th.good.clone() } else { th.gold.clone() };
                    let (cx, cy) = (x0 + 10.0 * z, y + 10.0 * z);
                    if !last {
                        let fc = mixhex(&p.bg, &th.gold, 0.4);
                        p.c.line(vec![cx, cy, cx, y + hs[i] + 10.0 * z]).fill(&fc).width(2.0);
                    }
                    let fc = mixhex(&p.bg, &c, 0.3);
                    p.c.oval(cx - 8.5 * z, cy - 8.5 * z, cx + 8.5 * z, cy + 8.5 * z).fill(&fc).outline(&c);
                    let f = p.font(8, true);
                    p.c.text(cx, cy, &i.to_string()).fill(&th.ink).font(f);
                    let l = p.rich(&g(r, 0), 11, false, tw);
                    let ink = if last { mixhex(&th.ink, &c, 0.5) } else { th.ink.clone() };
                    if !p.cover(x0 + 28.0 * z, y, (l.w + 10.0 * z).min(tw), l.h()) {
                        p.put(&l, x0 + 32.0 * z, y, tw, 0.0, 11, false, &ink);
                    }
                    if !g(r, 1).is_empty() {
                        p.write(&g(r, 1), x0 + 32.0 * z, y + l.h() + 1.0, tw, 0.0, 9, false, &th.grey);
                    }
                }
                y += hs[i];
            }
        });
    }

    /// what two things share: `@venn A | B`, rows `l | words`, `m | words` (both), `r | words`
    fn venn(&mut self, b: &Block) {
        let (z, th) = (self.z, self.k.th.clone());
        let iw = self.w - 28.0 * z;
        let full = iw.min(720.0 * z);
        let heads = cells(&b.arg);
        let cw = full * 0.27;
        let col = |k: &str| b.rows.iter().filter_map(|r| r.split_once('|')).filter(|r| r.0.trim() == k).map(|r| r.1.trim().to_string()).collect::<Vec<_>>();
        let sides = [col("l"), col("m"), col("r")];
        let laid: Vec<Vec<Rich>> = sides.iter().map(|v| v.iter().map(|t| self.rich(t, 9, false, cw)).collect()).collect();
        let hh = laid.iter().map(|v| v.iter().map(|r| r.h() + 5.0 * z).sum::<f64>()).fold(0.0, f64::max);
        let h = (hh + 84.0 * z).max(170.0 * z);
        self.shell("", h, |p, x0, y0| {
            let ox = x0 + (iw - full) / 2.0;
            let (rx, ry) = (full * 0.335, h / 2.0);
            let cy = y0 + ry;
            for (i, c) in ['m', 'f'].iter().enumerate() {
                let cx = ox + if i == 0 { rx } else { full - rx };
                let (f, e) = (p.tint(*c, 0.16), p.col(*c));
                p.c.oval(cx - rx, y0, cx + rx, y0 + h).fill(&f).outline(&e).width(2.0);
            }
            // the part they share, between the two rims
            let a = (full / 2.0 - rx) / rx;
            let t0 = a.clamp(-1.0, 1.0).acos();
            let mut v = vec![];
            for i in 0..=24 {
                let t = -t0 + 2.0 * t0 * i as f64 / 24.0;
                v.push((ox + rx + rx * t.cos(), cy + ry * t.sin()));
            }
            for i in 0..=24 {
                let t = std::f64::consts::PI - t0 + 2.0 * t0 * i as f64 / 24.0;
                v.push((ox + full - rx + rx * t.cos(), cy + ry * t.sin()));
            }
            let (f, e) = (p.tint('n', 0.3), p.tint('n', 0.8));
            p.c.poly(flat(&v)).fill(&f).outline(&e).width(1.5);
            let xs = [ox + full * 0.165, ox + full * 0.5, ox + full * 0.835];
            let names = [heads.first().cloned().unwrap_or_default(), "Both".to_string(), heads.get(1).cloned().unwrap_or_default()];
            for i in 0..3 {
                let c = ['m', 'n', 'f'][i];
                let own = laid[i].iter().map(|r| r.h() + 5.0 * z).sum::<f64>();
                let t = p.rich(&names[i], 11, true, cw);
                let mut y = cy - (own + t.h() + 6.0 * z) / 2.0;
                p.put(&t, xs[i] - cw / 2.0, y, cw, 0.5, 11, true, &p.col(c));
                y += t.h() + 6.0 * z;
                for r in &laid[i] {
                    p.put(r, xs[i] - cw / 2.0, y, cw, 0.5, 9, false, &th.ink);
                    y += r.h() + 5.0 * z;
                }
            }
        });
    }

    /// levels from the top down: `c | name | text`
    fn pyramid(&mut self, b: &Block) {
        let (z, th) = (self.z, self.k.th.clone());
        let iw = self.w - 28.0 * z;
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let n = rows.len().max(1) as f64;
        let pw = (iw * 0.46).min(330.0 * z);
        let full = iw.min(760.0 * z);
        let tw = full - pw - 34.0 * z;
        let g = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
        let lh = rows.iter().map(|r| self.rich(&g(r, 1), 10, true, tw).h() + self.rich(&g(r, 2), 9, false, tw).h() + 10.0 * z).fold(38.0 * z, f64::max);
        self.shell(&b.arg, lh * n, |p, x0, y0| {
            let ox = x0 + (iw - full) / 2.0;
            for (i, r) in rows.iter().enumerate() {
                let (c, k) = (g(r, 0).chars().next().unwrap_or('k'), i as f64);
                let half = |v: f64| pw / 2.0 * (0.1 + 0.9 * v / n);
                let (cx, y1, y2) = (ox + pw / 2.0, y0 + k * lh, y0 + (k + 1.0) * lh - 3.0);
                let (f, e, col) = (p.tint(c, 0.4), p.col(c), p.col(c));
                p.c.poly(vec![cx - half(k), y1, cx + half(k), y1, cx + half(k + 1.0), y2, cx - half(k + 1.0), y2]).fill(&f).outline(&e);
                let ym = (y1 + y2) / 2.0;
                let tx = ox + pw + 34.0 * z;
                let fc = p.tint(c, 0.5);
                p.c.line(vec![cx + half(k + 0.5) + 4.0, ym, tx - 8.0 * z, ym]).fill(&fc).width(1.0).dash(&[3, 3]);
                let (a, b) = (p.rich(&g(r, 1), 10, true, tw), p.rich(&g(r, 2), 9, false, tw));
                let y = ym - (a.h() + b.h()) / 2.0;
                p.put(&a, tx, y, tw, 0.0, 10, true, &col);
                if !g(r, 2).is_empty() && !p.cover(tx - 2.0, y + a.h(), b.w + 6.0, b.h()) {
                    p.put(&b, tx, y + a.h(), tw, 0.0, 9, false, &th.ink);
                }
            }
        });
    }

    /// a passage on paper with its marked words, each tied to a note in the margin: `> passage` rows, then
    /// `device | what it does` for each marked piece in order
    fn annot(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        self.title(&b.arg);
        let text: Vec<&str> = b.rows.iter().filter_map(|r| r.strip_prefix('>')).map(str::trim).collect();
        let notes: Vec<Vec<String>> = b.rows.iter().filter(|r| !r.starts_with('>')).map(|r| cells(r)).collect();
        let wide = w > 520.0 * z;
        let pw = if wide { (w * 0.53).min(560.0 * z) } else { w - 1.0 };
        let gap = if wide { 44.0 * z } else { 0.0 };
        let nw = if wide { w - pw - gap - 1.0 } else { w - 1.0 };
        let cream = "#efe5cf".to_string();
        let ink = "#2a2230";
        self.serif = true;
        let paras: Vec<Rich> = text.iter().map(|t| self.rich(t, 11, false, pw - 44.0 * z)).collect();
        self.serif = false;
        let ph = paras.iter().map(|r| r.h() * 1.0 + 10.0 * z).sum::<f64>() + 34.0 * z;
        let g = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
        let laid: Vec<(Rich, Rich)> = notes.iter().map(|r| (self.rich(&g(r, 0), 10, true, nw - 40.0 * z), self.rich(&g(r, 1), 9, false, nw - 40.0 * z))).collect();
        let nh: Vec<f64> = laid.iter().map(|l| l.0.h() + l.1.h() + 11.0 * z).collect();
        let nt = nh.iter().sum::<f64>() + 7.0 * z * nh.len().saturating_sub(1) as f64;
        let top = self.y;
        let h = if wide { ph.max(nt) } else { ph };
        // the sheet, with a torn-off shadow and a margin rule
        let fc = mixhex(&self.bg, "#000000", 0.35);
        self.c.rect(4.0 * z, top + 5.0 * z, (pw + 4.0 * z).min(w - 0.5), top + h + 5.0 * z).fill(&fc).outline("");
        self.c.rect(0.0, top, pw, top + h).fill(&cream).outline("");
        self.c.line(vec![26.0 * z, top, 26.0 * z, top + h]).fill("#e0a0a0").width(1.0);
        let mut marks: Vec<(char, f64, f64)> = vec![];
        let mut y = top + 17.0 * z;
        for r in &paras {
            let bold = { self.serif = true; let f = self.font(11, true); self.serif = false; f };
            for l in &r.lines {
                for it in &l.items {
                    if let Bit::Text(t, _) = &it.b
                        && it.c != '\0' {
                        let x = 36.0 * z + it.x;
                        let tw = self.fo.width(&bold, t) as f64;
                        let col = self.col(it.c);
                        self.c.rect(x - 2.0, y + l.y + 1.0, x + tw + 2.0, y + l.y + r.lh - 1.0).fill(&mixhex(&cream, &col, 0.42)).outline("");
                        // one mark for a piece that runs over two lines
                        if marks.last().is_none_or(|m| m.0 != it.c) {
                            marks.push((it.c, x + tw, y + l.y + r.lh / 2.0));
                        }
                        self.c.text(x, y + l.y + l.base - self.fo.metrics(&bold).0 as f64, t).anchor("nw").fill(ink).font(bold.clone());
                    } else if let Bit::Text(t, _) = &it.b {
                        let mut f = bold.clone();
                        f.bold = false;
                        self.c.text(36.0 * z + it.x, y + l.y + l.base - self.fo.metrics(&f).0 as f64, t).anchor("nw").fill(ink).font(f);
                    }
                }
            }
            y += r.h() + 10.0 * z;
        }
        let (nx, mut ny) = if wide { (pw + gap, top + (h - nt).max(0.0) / 2.0) } else { (0.0, top + h + 12.0 * z) };
        let small = self.font(7, true);
        for (i, (a, e)) in laid.iter().enumerate() {
            let (c, mx, my) = marks.get(i).copied().unwrap_or(('k', 0.0, 0.0));
            let col = self.col(c);
            let ym = ny + nh[i] / 2.0;
            if wide && my > 0.0 {
                let fc = mixhex(&self.bg, &col, 0.75);
                self.c.line(vec![pw, my, pw + gap / 2.0, my, pw + gap / 2.0, ym, nx, ym]).fill(&fc).width(1.5).smooth();
            }
            if my > 0.0 {
                self.c.oval(mx - 3.0 * z, my - r_(paras.first()) * 1.2 - 6.0 * z, mx + 9.0 * z, my - r_(paras.first()) * 1.2 + 6.0 * z).fill(&mixhex(&col, "#000000", 0.35)).outline(&cream);
                self.c.text(mx + 3.0 * z, my - r_(paras.first()) * 1.2, &(i + 1).to_string()).fill("#ffffff").font(small.clone());
            }
            let (f, ed) = (self.tint(c, 0.12), self.tint(c, 0.6));
            self.rr(nx, ny, nx + nw, ny + nh[i], 6.0 * z, &f, &ed);
            self.c.oval(nx + 8.0 * z, ny + 7.0 * z, nx + 24.0 * z, ny + 23.0 * z).fill(&col).outline("");
            self.c.text(nx + 16.0 * z, ny + 15.0 * z, &(i + 1).to_string()).fill("#14141c").font(small.clone());
            self.put(a, nx + 31.0 * z, ny + 5.0 * z, nw, 0.0, 10, true, &col);
            if !self.cover(nx + 30.0 * z, ny + 5.0 * z + a.h(), nw - 38.0 * z, e.h() + 2.0) {
                self.put(e, nx + 31.0 * z, ny + 6.0 * z + a.h(), nw, 0.0, 9, false, &th.ink);
            }
            ny += nh[i] + 7.0 * z;
        }
        self.y = if wide { top + h } else { ny } + 20.0 * z;
    }

    /// a study on an index card: `@study name | in one line`, rows `Aim | ...`
    fn study(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        let a = cells(&b.arg);
        let g = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
        let lw = 84.0 * z;
        let tw = w - lw - 34.0 * z;
        let rows: Vec<Vec<String>> = b.rows.iter().map(|r| cells(r)).collect();
        let rs: Vec<Rich> = rows.iter().map(|r| self.rich(&g(r, 1), 10, false, tw)).collect();
        let (t, sub) = (self.rich(&g(&a, 0), 12, true, w - 40.0 * z), self.rich(&g(&a, 1), 9, false, w - 40.0 * z));
        let hh = t.h() + if a.len() > 1 { sub.h() } else { 0.0 } + 16.0 * z;
        let h = hh + rs.iter().map(|r| r.h() + 9.0 * z).sum::<f64>() + 10.0 * z;
        self.y += 7.0 * z;
        let y0 = self.y;
        let card = mixhex(&self.bg, &th.ink, 0.06);
        self.rr(4.0 * z, y0 + 4.0 * z, w - 1.0, y0 + h + 3.0 * z, 5.0 * z, &mixhex(&self.bg, "#000000", 0.3), "");
        self.rr(0.0, y0, w - 5.0 * z, y0 + h, 5.0 * z, &card, &mixhex(&self.bg, &th.gold, 0.45));
        // a strip of tape holds it
        let tape = mixhex(&self.bg, &th.gold, 0.55);
        let cx = w * 0.5;
        self.c.poly(vec![cx - 40.0 * z, y0 - 4.0 * z, cx + 38.0 * z, y0 - 8.0 * z, cx + 40.0 * z, y0 + 6.0 * z, cx - 38.0 * z, y0 + 10.0 * z]).fill(&tape).outline("");
        self.put(&t, 16.0 * z, y0 + 9.0 * z, w, 0.0, 12, true, &th.gold);
        if a.len() > 1 {
            self.put(&sub, 16.0 * z, y0 + 10.0 * z + t.h(), w, 0.0, 9, false, &th.grey);
        }
        let mut y = y0 + hh;
        let fc = mixhex(&self.bg, &self.col('f'), 0.6);
        self.c.line(vec![12.0 * z, y - 3.0 * z, w - 17.0 * z, y - 3.0 * z]).fill(&fc).width(1.5);
        let bg = std::mem::replace(&mut self.bg, card);
        for (r, t) in rows.iter().zip(&rs) {
            let k = g(r, 0);
            let c = match k.chars().next() { Some('A') => 'o', Some('M') => 'm', Some('R') => 'v', Some('C') | Some('S') => 's', Some('L') | Some('E') => 'e', _ => 'n' };
            let col = self.col(c);
            self.write(&k, 16.0 * z, y + 3.0 * z, lw, 0.0, 9, true, &col);
            if !self.cover(lw + 10.0 * z, y + 2.0 * z, tw, t.h() + 2.0 * z) {
                self.put(t, lw + 14.0 * z, y + 2.0 * z, tw, 0.0, 10, false, &th.ink);
            }
            y += t.h() + 9.0 * z;
            let fc = mixhex(&self.bg, &th.ink, 0.07);
            self.c.line(vec![12.0 * z, y - 2.0 * z, w - 17.0 * z, y - 2.0 * z]).fill(&fc);
        }
        self.bg = bg;
        self.y = y0 + h + 18.0 * z;
    }

    /// questions at the end of a page: the answers are covered until they're clicked
    fn qa(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        let title = if b.arg.is_empty() { "Quick check".to_string() } else { b.arg.clone() };
        self.y += 6.0 * z;
        let y = self.y;
        // a band across the page
        let t = self.rich(&title, 12, true, w);
        let bh = t.h() + 12.0 * z;
        self.rr(0.0, y, w - 1.0, y + bh, 6.0 * z, &mixhex(&self.bg, &th.gold, 0.2), &mixhex(&self.bg, &th.gold, 0.6));
        self.put(&t, 14.0 * z, y + 6.0 * z, w, 0.0, 12, true, &th.gold);
        self.y += bh + 9.0 * z;
        for (i, r) in b.rows.iter().enumerate() {
            let c = cells(r);
            let (qt, at) = (c[0].clone(), c.get(1).cloned().unwrap_or_default());
            let tw = w - 46.0 * z;
            let (q, a) = (self.rich(&qt, 10, true, tw), self.rich(&at, 10, false, tw - 10.0 * z));
            let y = self.y;
            let h = q.h() + a.h() + 22.0 * z;
            let f = mixhex(&self.bg, &th.ink, if i % 2 == 0 { 0.05 } else { 0.03 });
            self.rr(0.0, y, w - 1.0, y + h, 7.0 * z, &f, &th.line);
            let ft = self.font(12, true);
            self.c.text(18.0 * z, y + 7.0 * z + q.lh / 2.0, &(i + 1).to_string()).fill(&th.gold).font(ft);
            self.put(&q, 36.0 * z, y + 7.0 * z, tw, 0.0, 10, true, &th.ink);
            let ay = y + 13.0 * z + q.h();
            if !self.cover_if(true, 34.0 * z, ay - 2.0 * z, tw, a.h() + 5.0 * z) {
                let good = th.good.clone();
                self.c.rect(36.0 * z, ay, 38.5 * z, ay + a.h()).fill(&good).outline("");
                self.put(&a, 46.0 * z, ay, tw, 0.0, 10, false, &th.ink);
            }
            self.y += h + 7.0 * z;
        }
        self.y += 8.0 * z;
    }

    /// verses that open with a click: `John 3:16 | its words`
    fn refs(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        self.title(&b.arg);
        for r in &b.rows {
            let c = cells(r);
            let tw = w - 44.0 * z;
            let (a, t) = (self.rich(&c[0], 10, true, tw), {
                self.serif = true;
                let t = self.rich(c.get(1).map_or("", |s| s), 11, false, tw);
                self.serif = false;
                t
            });
            let (y, h) = (self.y, a.h() + t.h() + 15.0 * z);
            let (f, e) = (mixhex(&self.bg, &th.gold, 0.07), mixhex(&self.bg, &th.gold, 0.3));
            self.rr(0.0, y, w - 1.0, y + h, 9.0 * z, &f, &e);
            self.c.rect(0.0, y + 9.0 * z, 3.5 * z, y + h - 9.0 * z).fill(&th.gold).outline("");
            self.put(&a, 16.0 * z, y + 6.0 * z, tw, 0.0, 10, true, &th.gold);
            self.serif = true;
            self.put(&t, 16.0 * z, y + 9.0 * z + a.h(), tw, 0.0, 11, false, &th.ink);
            self.serif = false;
            self.arrow(w - 30.0 * z, y + h / 2.0, w - 14.0 * z, y + h / 2.0, &e);
            self.hits.push(([0.0, y, w, y + h], Hit::Go(format!("ref:{}", c[0]))));
            self.y += h + 7.0 * z;
        }
        self.y += 8.0 * z;
    }

    /// a book's chapters as numbered squares in the colours of its parts: `c | from-to | title`; a click opens one
    fn chapters(&mut self, b: &Block) {
        let (z, iw, th) = (self.z, self.w - 28.0 * self.z, self.k.th.clone());
        let (n, name) = b.arg.split_once(' ').unwrap_or((&b.arg, ""));
        let n: i64 = n.parse().unwrap_or(1);
        let name = if name == "Psalms" { "Psalm" } else { name }.to_string();
        let parts: Vec<(char, i64, i64, String, String)> = b.rows.iter().map(|r| {
            let c = cells(r);
            let (a, e) = c[1].split_once('-').unwrap_or((&c[1], &c[1]));
            let a: i64 = a.parse().unwrap_or(1);
            (c[0].chars().next().unwrap_or('k'), a, e.parse().unwrap_or(a), c[1].clone(), c.get(2).cloned().unwrap_or_default())
        }).collect();
        let gap = 5.0 * z;
        let per = ((iw + gap) / (31.0 * z + gap)).floor().max(5.0);
        let s = ((iw + gap) / per - gap).min(44.0 * z);
        let rows = (n as f64 / per).ceil();
        let gh = rows * (s + gap) + 8.0 * z;
        let key: Vec<Rich> = parts.iter().map(|p| self.rich(&format!("{{k:{}}}  {}", p.3, p.4), 10, false, iw - 24.0 * z)).collect();
        let h = gh + key.iter().map(|k| k.h() + 6.0 * z).sum::<f64>();
        self.shell(if n == 1 { "One chapter" } else { "Every chapter: click one to read it" }, h, |p, x0, y0| {
            let ft = p.font(9, true);
            for i in 0..n {
                let (x, y) = (x0 + (i as f64 % per) * (s + gap), y0 + (i as f64 / per).floor() * (s + gap));
                let c = parts.iter().find(|q| (q.1..=q.2).contains(&(i + 1))).map_or('k', |q| q.0);
                let col = colour(c, &th);
                let (f, e) = (mixhex(&p.bg, &col, 0.24), mixhex(&p.bg, &col, 0.75));
                p.rr(x, y, x + s, y + s, 6.0 * z, &f, &e);
                p.c.text(x + s / 2.0, y + s / 2.0, &(i + 1).to_string()).fill(&th.ink).font(ft.clone());
                p.hits.push(([x, y, x + s, y + s], Hit::Go(format!("ref:{name} {}", i + 1))));
            }
            let mut y = y0 + gh;
            for (k, q) in key.iter().zip(&parts) {
                let col = colour(q.0, &th);
                p.rr(x0, y + 2.0 * z, x0 + 14.0 * z, y + 16.0 * z, 4.0 * z, &mixhex(&p.bg, &col, 0.5), &col);
                p.put(k, x0 + 24.0 * z, y, iw, 0.0, 10, false, &th.ink);
                p.hits.push(([x0, y, x0 + iw, y + k.h()], Hit::Go(format!("ref:{name} {}", q.1))));
                y += k.h() + 6.0 * z;
            }
        });
    }

    /// what the colours mean: `c | word`
    fn keys(&mut self, b: &Block) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        self.title(&b.arg);
        let mut x = 0.0;
        for r in &b.rows {
            let c = cells(r);
            let k = c[0].chars().next().unwrap_or('k');
            let t = self.rich(c.get(1).map_or("", |s| s), 10, false, w - 40.0 * z);
            let bw = t.w + 38.0 * z;
            if x > 0.0 && x + bw > w {
                x = 0.0;
                self.y += t.h() + 17.0 * z;
            }
            let (y, h) = (self.y, t.h() + 10.0 * z);
            let (f, e, col) = (self.tint(k, 0.14), self.tint(k, 0.55), self.col(k));
            self.rr(x, y, x + bw, y + h, 7.0 * z, &f, &e);
            self.c.oval(x + 9.0 * z, y + h / 2.0 - 6.0 * z, x + 21.0 * z, y + h / 2.0 + 6.0 * z).fill(&col).outline("");
            self.put(&t, x + 28.0 * z, y + 5.0 * z, w, 0.0, 10, false, &th.ink);
            x += bw + 8.0 * z;
        }
        self.y += self.fo.linespace(&self.font(10, false)) as f64 + 26.0 * z;
    }

    // ---- each subject's own page -----------------------------------------------------------------------------------------

    /// the drawing at the top right of a page
    pub(super) fn motif(&mut self, book: &str) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        if w < 560.0 * z {
            return;
        }
        let (x0, y0, mw, mh) = (w - 210.0 * z, 4.0, 200.0 * z, 52.0 * z);
        let bg = self.bg.clone();
        let shade = |c: char, t: f64| mixhex(&bg, &colour(c, &th), t);
        let gold = |t: f64| mixhex(&bg, &th.gold, t);
        match book {
            "bio" => {
                // a double helix, fading in
                let wave = |i: usize, ph: f64| {
                    let u = i as f64 / 80.0;
                    (x0 + u * mw, y0 + mh / 2.0 + (u * 17.0 + ph).sin() * mh * 0.42)
                };
                for i in (2..80).step_by(4) {
                    let (a, b) = (wave(i, 0.0), wave(i, std::f64::consts::PI));
                    let c = ['v', 'a', 'o', 'f'][i / 4 % 4];
                    self.c.line(vec![a.0, a.1, b.0, b.1]).fill(&shade(c, 0.15 + 0.4 * i as f64 / 80.0)).width(2.0);
                }
                for (ph, t) in [(0.0, 0.75), (std::f64::consts::PI, 0.45)] {
                    let v: Vec<P2> = (0..=80).map(|i| wave(i, ph)).collect();
                    self.c.line(flat(&v)).fill(&gold(t)).width(2.5);
                }
            }
            "chem" => {
                // a chain of rings, with a few atoms
                let r = 17.0 * z;
                for i in 0..6 {
                    let (cx, cy) = (x0 + 30.0 * z + i as f64 * r * 1.732, y0 + mh / 2.0);
                    let v: Vec<P2> = (0..6).map(|k| { let a = (60.0 * k as f64 + 30.0).to_radians(); (cx + r * a.cos(), cy + r * a.sin()) }).collect();
                    let t = 0.2 + 0.1 * i as f64;
                    self.c.poly(flat(&v)).fill(&gold(t * 0.2)).outline(&gold(t)).width(2.0);
                    if i % 2 == 1 {
                        self.c.oval(cx - r * 0.55, cy - r * 0.55, cx + r * 0.55, cy + r * 0.55).fill("").outline(&gold(t)).width(1.5);
                    }
                    for (k, a) in v.iter().enumerate().filter(|k| (k.0 + i) % 4 == 0) {
                        let c = ['e', 'v', 'a'][(k + i) % 3];
                        self.c.oval(a.0 - 3.5 * z, a.1 - 3.5 * z, a.0 + 3.5 * z, a.1 + 3.5 * z).fill(&shade(c, 0.3 + t * 0.7)).outline("");
                    }
                }
            }
            "math" => {
                // chalk axes with two curves
                let mid = y0 + mh * 0.55;
                self.arrow(x0, mid, x0 + mw, mid, &gold(0.4));
                self.arrow(x0 + mw * 0.4, y0 + mh, x0 + mw * 0.4, y0, &gold(0.4));
                let a: Vec<P2> = (0..=60).map(|i| { let u = i as f64 / 60.0; (x0 + u * mw * 0.95, mid - (u * 12.6 - 5.0).sin() * mh * 0.4) }).collect();
                self.c.line(flat(&a)).fill(&shade('o', 0.6)).width(2.5);
                let b: Vec<P2> = (0..=40).map(|i| { let u = i as f64 / 20.0 - 1.0; (x0 + mw * 0.4 + u * mw * 0.24, y0 + mh * 0.93 - u * u * mh * 0.9) }).collect();
                self.c.line(flat(&b)).fill(&shade('e', 0.6)).width(2.5);
            }
            "psych" => {
                // neurons talking
                let n: Vec<P2> = [(0.05, 0.6), (0.2, 0.15), (0.33, 0.75), (0.48, 0.3), (0.62, 0.85), (0.72, 0.2), (0.86, 0.6), (0.97, 0.15)].iter()
                    .map(|a: &P2| (x0 + a.0 * mw, y0 + a.1 * mh)).collect();
                for (a, b) in [(0, 1), (0, 2), (1, 3), (2, 3), (2, 4), (3, 5), (3, 4), (4, 6), (5, 6), (5, 7), (6, 7)] {
                    self.c.line(vec![n[a].0, n[a].1, n[b].0, n[b].1]).fill(&gold(0.16 + 0.05 * a as f64)).width(1.5);
                }
                for (i, a) in n.iter().enumerate() {
                    let r = [4.0, 5.0, 6.5, 7.5, 4.5, 6.0, 7.0, 5.0][i] * z;
                    let c = ['n', 'o', 'f', 's', 'v', 'l', 'n', 'f'][i];
                    self.c.oval(a.0 - r * 1.7, a.1 - r * 1.7, a.0 + r * 1.7, a.1 + r * 1.7).fill(&shade(c, 0.13)).outline("");
                    self.c.oval(a.0 - r, a.1 - r, a.0 + r, a.1 + r).fill(&shade(c, 0.65)).outline("");
                }
            }
            "english" => {
                // a line of handwriting from a quill
                let v: Vec<P2> = (0..=90).map(|i| {
                    let u = i as f64 / 90.0;
                    (x0 + u * mw * 0.72 + (u * 60.0).sin() * 4.0 * z, y0 + mh * 0.72 - (u * 60.0).cos() * mh * (0.1 + 0.08 * (u * 9.0).sin()))
                }).collect();
                self.c.line(flat(&v)).fill(&gold(0.6)).width(1.5);
                let (tx, ty) = v[90];
                let q: Vec<P2> = [(0.0, 0.0), (10.0, -22.0), (26.0, -40.0), (44.0, -46.0), (40.0, -30.0), (24.0, -12.0), (6.0, -3.0)].iter().map(|a: &P2| (tx + a.0 * z, (ty + a.1 * z).max(2.0))).collect();
                self.c.poly(flat(&smooth(&q, true))).fill(&gold(0.3)).outline(&gold(0.8)).width(1.5);
                self.c.line(vec![tx, ty, tx + 36.0 * z, (ty - 40.0 * z).max(4.0)]).fill(&gold(0.8)).width(1.5);
            }
            "bible" => {
                // a leaded window: arches of coloured glass round a light
                let (cx, by) = (x0 + mw * 0.5, y0 + mh);
                for (i, c) in ['m', 'e', 's', 'v', 'n', 'o', 'a'].iter().enumerate() {
                    let u = (i as f64 - 3.0) / 3.0;
                    let (px, hw, ph) = (cx + u * mw * 0.43, mw * 0.058, mh * (0.98 - 0.38 * u.abs()));
                    let mut v = vec![(px - hw, by), (px - hw, by - ph + hw * 1.5)];
                    v.extend((1..8).map(|k| { let a = std::f64::consts::PI * (1.0 - k as f64 / 8.0); (px + hw * a.cos(), by - ph + hw * 1.5 - a.sin() * hw * 1.5) }));
                    v.extend([(px + hw, by - ph + hw * 1.5), (px + hw, by)]);
                    self.c.poly(flat(&v)).fill(&shade(*c, 0.45 - 0.12 * u.abs())).outline(&gold(0.7)).width(1.5);
                    self.c.line(vec![px - hw, by - ph * 0.45, px + hw, by - ph * 0.45]).fill(&gold(0.5)).width(1.5);
                    self.c.line(vec![px, by, px, by - ph + 2.0]).fill(&gold(0.4)).width(1.0);
                }
            }
            _ => {
                // French: a ribbon in the three colours
                for (i, c) in ["#6fa8ff", "#e9ecf5", "#ff6b7d"].iter().enumerate() {
                    let v: Vec<P2> = (0..=40).map(|k| { let u = k as f64 / 40.0; (x0 + u * mw, y0 + mh * 0.3 + i as f64 * 8.0 * z + (u * 7.0).sin() * mh * 0.2) }).collect();
                    let fc = mixhex(&self.bg, c, 0.45);
                    self.c.line(flat(&v)).fill(&fc).width(6.0 * z);
                }
            }
        }
    }

    /// the subject's paper, very faint, behind everything (it goes to the front of the list)
    pub(super) fn paper(&mut self, book: &str, h: f64) {
        let (z, w, th) = (self.z, self.w, self.k.th.clone());
        let n = self.c.items.len();
        let ink = mixhex(&self.bg, &th.gold, 0.07);
        match book {
            "math" => {
                let s = 26.0 * z;
                for i in 0..=(w / s) as i32 {
                    self.c.line(vec![i as f64 * s, 0.0, i as f64 * s, h]).fill(&ink);
                }
                for i in 0..=(h / s) as i32 {
                    self.c.line(vec![0.0, i as f64 * s, w, i as f64 * s]).fill(&ink);
                }
            }
            "chem" => {
                let r = 30.0 * z;
                let (dx, dy) = (r * 1.732, r * 1.5);
                for j in 0..=(h / dy) as i32 {
                    for i in 0..=(w / dx) as i32 {
                        let (cx, cy) = (i as f64 * dx + if j % 2 == 1 { dx / 2.0 } else { 0.0 }, j as f64 * dy);
                        // three sides each: the neighbours draw the rest
                        let v: Vec<f64> = [210.0f64, 270.0, 330.0, 30.0].iter().flat_map(|a| [(cx + r * a.to_radians().cos()).clamp(0.0, w), (cy + r * a.to_radians().sin()).clamp(0.0, h)]).collect();
                        self.c.line(v).fill(&ink);
                    }
                }
            }
            "english" => {
                let s = 25.0 * z;
                for i in 3..=(h / s) as i32 {
                    self.c.line(vec![0.0, i as f64 * s, w, i as f64 * s]).fill(&ink);
                }
            }
            "bio" | "psych" => {
                let k = (w * h / (9000.0 * z * z)) as usize;
                for i in 0..k.min(700) {
                    let (u, v) = ((i as f64 * 0.754_877_67).fract(), (i as f64 * 0.569_840_29).fract());
                    let r = (3.0 + (i * 7 % 11) as f64) * z;
                    let (x, y) = ((u * w).clamp(r, w - r), (v * h).clamp(r, h - r));
                    if book == "bio" {
                        self.c.oval(x - r, y - r, x + r, y + r).fill("").outline(&ink);
                        self.c.oval(x - r * 0.3, y - r * 0.3, x + r * 0.2, y + r * 0.2).fill(&ink).outline("");
                    } else {
                        let fc = mixhex(&self.bg, &th.gold, 0.2);
                        self.c.oval(x - 1.5 * z, y - 1.5 * z, x + 1.5 * z, y + 1.5 * z).fill(&fc).outline("");
                    }
                }
            }
            _ => {}
        }
        let k = self.c.items.len() - n;
        self.c.items.rotate_right(k);
    }
}

/// half a line up: a mark's number sits over its last word
/// push boxes `[x, y, w, h]` off each other and off `fixed` ones, staying inside `room`
pub fn apart(b: &mut [[f64; 4]], fixed: &[[f64; 4]], room: [f64; 4], gap: f64) {
    let over = |a: &[f64; 4], c: &[f64; 4]| -> Option<(f64, f64)> {
        let ox = (a[0] + a[2]).min(c[0] + c[2]) - a[0].max(c[0]) + gap;
        let oy = (a[1] + a[3]).min(c[1] + c[3]) - a[1].max(c[1]) + gap;
        (ox > 0.01 && oy > 0.01).then_some((ox, oy))
    };
    for _ in 0..80 {
        let mut moved = false;
        for i in 0..b.len() {
            for j in 0..i {
                let Some((ox, oy)) = over(&b[i], &b[j]) else { continue };
                moved = true;
                let k = if ox < oy { 0 } else { 1 };
                let d = ox.min(oy) / 2.0;
                let up = b[i][k] + b[i][k + 2] / 2.0 >= b[j][k] + b[j][k + 2] / 2.0;
                b[i][k] += if up { d } else { -d };
                b[j][k] -= if up { d } else { -d };
            }
            for f in fixed {
                let Some((ox, oy)) = over(&b[i], f) else { continue };
                moved = true;
                let k = if ox < oy { 0 } else { 1 };
                let up = b[i][k] + b[i][k + 2] / 2.0 >= f[k] + f[k + 2] / 2.0;
                b[i][k] += if up { ox.min(oy) } else { -ox.min(oy) };
            }
            for k in 0..2 {
                b[i][k] = b[i][k].min(room[k + 2] - b[i][k + 2]).max(room[k]);
            }
        }
        if !moved {
            break;
        }
    }
}

fn r_(r: Option<&Rich>) -> f64 {
    r.map_or(8.0, |r| r.lh * 0.5)
}

/// an element's place in the table: row and column from 0, and its block
fn place(z: usize) -> (f64, f64, char) {
    let (mut row, mut first) = (0, 1);
    for (i, n) in [2, 8, 8, 18, 18, 32, 32].iter().enumerate() {
        if z < first + n {
            row = i;
            break;
        }
        first += n;
    }
    let k = z - first;
    let r = row as f64;
    match row {
        0 => (r, if k == 0 { 0.0 } else { 17.0 }, 's'),
        1 | 2 => if k < 2 { (r, k as f64, 's') } else { (r, (k + 10) as f64, 'p') },
        3 | 4 => (r, k as f64, if k < 2 { 's' } else if k < 12 { 'd' } else { 'p' }),
        _ => match k {
            0 | 1 => (r, k as f64, 's'),
            // the lanthanoids and actinoids stand under the table
            2..=15 => (r + 2.0, (k + 1) as f64, 'f'),
            16..=25 => (r, (k - 14) as f64, 'd'),
            _ => (r, (k - 14) as f64, 'p'),
        },
    }
}
