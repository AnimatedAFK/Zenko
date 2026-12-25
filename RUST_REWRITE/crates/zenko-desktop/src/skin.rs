//! The smooth painter (Dec 2026 restyle): the display list (ui::Draw) and a Tk canvas's own calls (TkOp) painted with
//! anti-aliasing into one 32-bit buffer, instead of GDI's aliased polygons and pens. The shapes keep the places GDI
//! gives them (a fill covers the same pixels, a 1-px pen runs through the same pixel centres), so every layout and
//! golden stays as it is; only the edges get soft. A Tk gray50 stipple becomes a 50% see-through fill, and pictures
//! are blended straight into the buffer (no round trip through a temporary bitmap).
//!
//! Text is left to a `TextPainter`: on Windows that is GDI drawing into the same buffer (ClearType, the same fonts
//! the layout measured with); the preview tool paints it with ab_glyph.

use crate::canvasdraw::{TkOp, TkPen};
use crate::ui::{Draw, Font};
use tiny_skia::{Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder,
                PixmapMut, Point, Rect, SpreadMode, Stroke, StrokeDash, Transform};

/// the website's leaf-gold metal (--metal: a 118 degree sweep of dark and bright golds); "~metal-hi" is the hover
/// sweep (the light moved along), "~metal-lo" pressed
fn metal(kind: &str) -> &'static [(f32, [u8; 3])] {
    match kind {
        "~metal-hi" => &[(0.0, [0xb4, 0x8c, 0x42]), (0.22, [0xe7, 0xcf, 0x8f]), (0.45, [0xfb, 0xf0, 0xc8]),
                         (0.62, [0xd6, 0xb8, 0x74]), (0.82, [0xf6, 0xe6, 0xb5]), (1.0, [0xc9, 0xa4, 0x5c])],
        "~metal-lo" => &[(0.0, [0x6a, 0x4f, 0x20]), (0.35, [0xa8, 0x87, 0x4a]), (0.6, [0x8a, 0x6a, 0x2f]),
                         (1.0, [0xb4, 0x8c, 0x42])],
        _ => &[(0.0, [0x7d, 0x5e, 0x27]), (0.18, [0xc9, 0xa4, 0x5c]), (0.31, [0xf6, 0xe6, 0xb5]), (0.45, [0xb4, 0x8c, 0x42]),
               (0.62, [0xe7, 0xcf, 0x8f]), (0.80, [0x8a, 0x6a, 0x2f]), (1.0, [0xd6, 0xb8, 0x74])],
    }
}

/// draws one run of text; (x, y) is the top left (baseline = false) or the left end of the baseline (true)
pub trait TextPainter {
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, buf: &mut [u8], w: usize, h: usize, x: i32, y: i32, baseline: bool, s: &str, f: &Font,
            color: [u8; 3], clip: (i32, i32, i32, i32));
    /// called before the shape painter touches the buffer again after text (GDI batches its drawing)
    fn flush(&mut self) {}
}

/// "#rrggbb" -> [r, g, b]
pub fn hex3(hex: &str) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    let v = u32::from_str_radix(h.get(..6).unwrap_or("000000"), 16).unwrap_or(0);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// a 32-bit buffer (RGBA, or BGRA for a Windows DIB) and the box drawing may touch
pub struct Surface<'a> {
    pub buf: &'a mut [u8],
    pub w: usize,
    pub h: usize,
    pub bgr: bool,
    /// the part of the buffer being painted (x, y, w, h): nothing outside it changes
    pub area: (i32, i32, i32, i32),
    mask: Option<(Mask, (i32, i32, i32, i32))>,
    text_dirty: bool,
}

fn isect(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (x0, y0) = (a.0.max(b.0), a.1.max(b.1));
    let (x1, y1) = ((a.0 + a.2).min(b.0 + b.2), (a.1 + a.3).min(b.1 + b.3));
    (x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
}

impl<'a> Surface<'a> {
    pub fn new(buf: &'a mut [u8], w: usize, h: usize, bgr: bool, area: (i32, i32, i32, i32)) -> Surface<'a> {
        let area = isect(area, (0, 0, w as i32, h as i32));
        Surface { buf, w, h, bgr, area, mask: None, text_dirty: false }
    }

    fn paint(&self, c: [u8; 3], alpha: u8) -> Paint<'static> {
        let mut p = Paint::default();
        let (r, b) = if self.bgr { (c[2], c[0]) } else { (c[0], c[2]) };
        p.set_color_rgba8(r, c[1], b, alpha);
        p.anti_alias = true;
        p
    }

    /// the mask for `clip`, only when the shape's box `bb` crosses it (most shapes sit wholly inside)
    fn mask_for(&mut self, clip: (i32, i32, i32, i32), bb: Rect) -> Option<Option<&Mask>> {
        if clip.2 <= 0 || clip.3 <= 0 {
            return None;
        }
        let (cx0, cy0, cx1, cy1) = (clip.0 as f32, clip.1 as f32, (clip.0 + clip.2) as f32, (clip.1 + clip.3) as f32);
        if bb.right() <= cx0 || bb.left() >= cx1 || bb.bottom() <= cy0 || bb.top() >= cy1 {
            return None;
        }
        if bb.left() >= cx0 && bb.top() >= cy0 && bb.right() <= cx1 && bb.bottom() <= cy1 {
            return Some(None);
        }
        if self.mask.as_ref().map(|m| m.1) != Some(clip) {
            let mut m = Mask::new(self.w as u32, self.h as u32)?;
            let r = Rect::from_xywh(clip.0 as f32, clip.1 as f32, clip.2 as f32, clip.3 as f32)?;
            m.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, false, Transform::identity());
            self.mask = Some((m, clip));
        }
        Some(self.mask.as_ref().map(|m| &m.0))
    }

    fn pre(&mut self, tp: &mut dyn TextPainter) {
        if self.text_dirty {
            tp.flush();
            self.text_dirty = false;
        }
    }

    /// a fill in a colour ("#rrggbb") or one of the painted materials ("~metal", "~metal-hi", "~metal-lo")
    pub fn fill_s(&mut self, path: &Path, col: &str, clip: (i32, i32, i32, i32), tp: &mut dyn TextPainter) {
        if col.starts_with('~') {
            let b = path.bounds();
            let stops: Vec<GradientStop> = metal(col).iter().map(|(p, c)| {
                let (r, bl) = if self.bgr { (c[2], c[0]) } else { (c[0], c[2]) };
                GradientStop::new(*p, Color::from_rgba8(r, c[1], bl, 255))
            }).collect();
            // 118 degrees: from the lower left towards the upper right, across the whole box
            let (cx, cy) = ((b.left() + b.right()) / 2.0, (b.top() + b.bottom()) / 2.0);
            let half = (b.width() + b.height()) / 2.0;
            let (dx, dy) = (0.883 * half, -0.469 * half);
            if let Some(sh) = LinearGradient::new(Point::from_xy(cx - dx, cy - dy), Point::from_xy(cx + dx, cy + dy), stops,
                                                  SpreadMode::Pad, Transform::identity()) {
                let mut paint = Paint::default();
                paint.shader = sh;
                paint.anti_alias = true;
                self.fill_paint(path, paint, clip, tp);
            }
            return;
        }
        self.fill(path, hex3(col), 255, clip, tp);
    }

    pub fn fill(&mut self, path: &Path, c: [u8; 3], alpha: u8, clip: (i32, i32, i32, i32), tp: &mut dyn TextPainter) {
        let paint = self.paint(c, alpha);
        self.fill_paint(path, paint, clip, tp);
    }

    fn fill_paint(&mut self, path: &Path, paint: Paint, clip: (i32, i32, i32, i32), tp: &mut dyn TextPainter) {
        self.pre(tp);
        let bb = path.bounds();
        let (w, h) = (self.w as u32, self.h as u32);
        let Some(mask) = self.mask_for(clip, bb) else { return };
        let mask = mask.cloned();
        // (the mask is cloned out so the buffer can be borrowed; masks are rare, so the copy is cheap overall)
        let buf: &mut [u8] = self.buf;
        if let Some(mut pm) = PixmapMut::from_bytes(buf, w, h) {
            pm.fill_path(path, &paint, FillRule::EvenOdd, Transform::identity(), mask.as_ref());
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stroke(&mut self, path: &Path, c: [u8; 3], alpha: u8, st: &Stroke, clip: (i32, i32, i32, i32),
                  tp: &mut dyn TextPainter) {
        self.pre(tp);
        let paint = self.paint(c, alpha);
        let b = path.bounds();
        let pad = st.width.max(1.0) * 2.0;
        let bb = Rect::from_ltrb(b.left() - pad, b.top() - pad, b.right() + pad, b.bottom() + pad).unwrap_or(b);
        let (w, h) = (self.w as u32, self.h as u32);
        let Some(mask) = self.mask_for(clip, bb) else { return };
        let mask = mask.cloned();
        if let Some(mut pm) = PixmapMut::from_bytes(self.buf, w, h) {
            pm.stroke_path(path, &paint, st, Transform::identity(), mask.as_ref());
        }
    }

    /// a solid rectangle on whole pixels (no path needed)
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3], clip: (i32, i32, i32, i32), tp: &mut dyn TextPainter) {
        self.pre(tp);
        let r = isect((x, y, w, h), clip);
        if r.2 <= 0 || r.3 <= 0 {
            return;
        }
        let px = if self.bgr { [c[2], c[1], c[0], 255] } else { [c[0], c[1], c[2], 255] };
        for yy in r.1..r.1 + r.3 {
            let row = yy as usize * self.w * 4;
            for xx in r.0..r.0 + r.2 {
                let i = row + xx as usize * 4;
                self.buf[i..i + 4].copy_from_slice(&px);
            }
        }
    }

    /// a picture with see-through pixels, blended the way Tk blends a photo (straight alpha over the background)
    pub fn photo(&mut self, x: i32, y: i32, pw: usize, ph: usize, px: &[[u8; 4]], clip: (i32, i32, i32, i32),
                 tp: &mut dyn TextPainter) {
        self.pre(tp);
        let r = isect((x, y, pw as i32, ph as i32), clip);
        let bgr = self.bgr;
        for yy in r.1..r.1 + r.3 {
            for xx in r.0..r.0 + r.2 {
                let s = px[(yy - y) as usize * pw + (xx - x) as usize];
                let a = s[3] as u32;
                if a == 0 {
                    continue;
                }
                let i = (yy as usize * self.w + xx as usize) * 4;
                let d = &mut self.buf[i..i + 4];
                let s3 = if bgr { [s[2], s[1], s[0]] } else { [s[0], s[1], s[2]] };
                for k in 0..3 {
                    d[k] = ((d[k] as u32 * (255 - a) + s3[k] as u32 * a) / 255) as u8;
                }
                d[3] = 255;
            }
        }
    }

    /// the painted scenery: a plain copy
    pub fn still(&mut self, x: i32, y: i32, img: &crate::stage::Still, clip: (i32, i32, i32, i32), tp: &mut dyn TextPainter) {
        self.pre(tp);
        let r = isect((x, y, img.w as i32, img.h as i32), clip);
        if r.2 <= 0 || r.3 <= 0 {
            return;
        }
        let n = r.2 as usize * 4;
        for yy in r.1..r.1 + r.3 {
            let o = (yy as usize * self.w + r.0 as usize) * 4;
            let i = ((yy - y) as usize * img.w + (r.0 - x) as usize) * 4;
            self.buf[o..o + n].copy_from_slice(&img.px[i..i + n]);
            if img.bgr != self.bgr {
                self.buf[o..o + n].chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, x: i32, y: i32, baseline: bool, s: &str, f: &Font, c: [u8; 3], clip: (i32, i32, i32, i32),
            tp: &mut dyn TextPainter) {
        if clip.2 <= 0 || clip.3 <= 0 || s.is_empty() {
            return;
        }
        tp.text(self.buf, self.w, self.h, x, y, baseline, s, f, c, clip);
        self.text_dirty = true;
    }

    /// done painting: let the text painter finish its batch
    pub fn finish(&mut self, tp: &mut dyn TextPainter) {
        self.pre(tp);
    }
}

fn poly_path(pts: &[(i32, i32)], off: f32, close: bool) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let (x0, y0) = *pts.first()?;
    pb.move_to(x0 as f32 + off, y0 as f32 + off);
    for &(x, y) in &pts[1..] {
        pb.line_to(x as f32 + off, y as f32 + off);
    }
    if close {
        pb.close();
    }
    pb.finish()
}

fn oval_path(x0: f32, y0: f32, x1: f32, y1: f32) -> Option<Path> {
    Rect::from_ltrb(x0, y0, x1.max(x0 + 0.01), y1.max(y0 + 0.01)).and_then(PathBuilder::from_oval)
}

/// a piece of an ellipse's rim (start/extent in Tk's 64ths of a degree, counter-clockwise from 3 o'clock); `centre`
/// closes it as a pie slice, otherwise as a chord (when `close`)
fn arc_path(cx: f32, cy: f32, rx: f32, ry: f32, start: i32, extent: i32, close: bool, centre: bool) -> Option<Path> {
    let k = std::f32::consts::PI / (180.0 * 64.0);
    let (mut a0, mut e) = (start as f32 * k, extent as f32 * k);
    if e < 0.0 {
        a0 += e;
        e = -e;
    }
    let n = ((e.abs() * rx.max(ry)) / 2.0).ceil().clamp(4.0, 360.0) as usize;
    let mut pb = PathBuilder::new();
    if centre {
        pb.move_to(cx, cy);
    }
    for i in 0..=n {
        let a = a0 + e * i as f32 / n as f32;
        let (px, py) = (cx + a.cos() * rx, cy - a.sin() * ry);
        if i == 0 && !centre {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    if close {
        pb.close();
    }
    pb.finish()
}

fn tk_stroke(pen: &TkPen) -> Stroke {
    let w = pen.width.max(1) as f32;
    let mut st = Stroke { width: w, ..Stroke::default() };
    st.line_cap = match pen.cap {
        "round" => LineCap::Round,
        "projecting" => LineCap::Square,
        _ => LineCap::Butt,
    };
    st.line_join = match pen.join {
        "round" => LineJoin::Round,
        "bevel" => LineJoin::Bevel,
        _ => LineJoin::Miter,
    };
    st.dash = match pen.style {
        1 => StrokeDash::new(vec![6.0 * w, 2.0 * w], 0.0),
        2 => StrokeDash::new(vec![w, w], 0.0),
        3 => StrokeDash::new(vec![6.0 * w, 2.0 * w, w, 2.0 * w], 0.0),
        4 => StrokeDash::new(vec![6.0 * w, 2.0 * w, w, 2.0 * w, w, 2.0 * w], 0.0),
        _ => None,
    };
    st
}

fn off_of(width: i32) -> f32 {
    if width.max(1) % 2 == 1 { 0.5 } else { 0.0 }
}

/// a Tk canvas's calls, its origin at (ox, oy), drawn inside `clip`
pub fn paint_tk(s: &mut Surface, ops: &[TkOp], ox: i32, oy: i32, clip: (i32, i32, i32, i32), tp: &mut dyn TextPainter) {
    let mut stack: Vec<(i32, i32, i32, i32)> = vec![];
    let mut cl = clip;
    let tr = |p: &[(i32, i32)]| -> Vec<(i32, i32)> { p.iter().map(|&(x, y)| (x + ox, y + oy)).collect() };
    for op in ops {
        match op {
            TkOp::FillRect { x, y, w, h, color } => s.rect(x + ox, y + oy, *w, *h, hex3(color), cl, tp),
            TkOp::FillStipple { x, y, w, h, color } => {
                if let Some(r) = Rect::from_xywh((x + ox) as f32, (y + oy) as f32, *w as f32, *h as f32) {
                    s.fill(&PathBuilder::from_rect(r), hex3(color), 128, cl, tp);
                }
            }
            TkOp::DrawRect { x, y, w, h, pen } => {
                let o = off_of(pen.width);
                let (x0, y0) = ((x + ox) as f32 + o, (y + oy) as f32 + o);
                if let Some(r) = Rect::from_xywh(x0, y0, (*w as f32).max(0.01), (*h as f32).max(0.01)) {
                    let mut st = tk_stroke(pen);
                    st.line_cap = LineCap::Butt;
                    s.stroke(&PathBuilder::from_rect(r), hex3(&pen.color), 255, &st, cl, tp);
                }
            }
            TkOp::FillArc { x, y, w, h, color } => {
                let (x0, y0) = ((x + ox) as f32, (y + oy) as f32);
                if let Some(p) = oval_path(x0, y0, x0 + *w as f32 + 1.0, y0 + *h as f32 + 1.0) {
                    s.fill(&p, hex3(color), 255, cl, tp);
                }
            }
            TkOp::DrawArc { x, y, w, h, pen } => {
                let o = off_of(pen.width);
                let (x0, y0) = ((x + ox) as f32 + o, (y + oy) as f32 + o);
                if let Some(p) = oval_path(x0, y0, x0 + *w as f32, y0 + *h as f32) {
                    s.stroke(&p, hex3(&pen.color), 255, &tk_stroke(pen), cl, tp);
                }
            }
            TkOp::DrawArcPart { x, y, w, h, start, extent, pen } => {
                let o = off_of(pen.width);
                let (cx, cy) = ((x + ox) as f32 + o + *w as f32 / 2.0, (y + oy) as f32 + o + *h as f32 / 2.0);
                if let Some(p) = arc_path(cx, cy, *w as f32 / 2.0, *h as f32 / 2.0, *start, *extent, false, false) {
                    s.stroke(&p, hex3(&pen.color), 255, &tk_stroke(pen), cl, tp);
                }
            }
            TkOp::FillArcPart { x, y, w, h, start, extent, chord, color } => {
                let (cx, cy) = ((x + ox) as f32 + (*w as f32 + 1.0) / 2.0, (y + oy) as f32 + (*h as f32 + 1.0) / 2.0);
                let (rx, ry) = ((*w as f32 + 1.0) / 2.0, (*h as f32 + 1.0) / 2.0);
                if let Some(p) = arc_path(cx, cy, rx, ry, *start, *extent, true, !chord) {
                    s.fill(&p, hex3(color), 255, cl, tp);
                }
            }
            TkOp::FillPoly { pts, color } => {
                if pts.len() >= 3
                    && let Some(p) = poly_path(&tr(pts), 0.0, true) {
                    s.fill_s(&p, color, cl, tp);
                }
            }
            TkOp::DrawLines { pts, pen } => {
                if pts.len() >= 2 {
                    let n = pts.len();
                    let closed = n > 2 && pts[0] == pts[n - 1];
                    let p2 = if closed { &pts[..n - 1] } else { &pts[..] };
                    if let Some(p) = poly_path(&tr(p2), off_of(pen.width), closed) {
                        s.stroke(&p, hex3(&pen.color), 255, &tk_stroke(pen), cl, tp);
                    }
                }
            }
            TkOp::Text { runs, font, color } => {
                let c = hex3(color);
                for (x, y, t) in runs {
                    s.text(x + ox, y + oy, true, t, font, c, cl, tp);
                }
            }
            TkOp::Clip(Some([x, y, w, h])) => {
                stack.push(cl);
                cl = isect(cl, (x + ox, y + oy, *w, *h));
            }
            TkOp::Clip(None) => cl = stack.pop().unwrap_or(clip),
            TkOp::Photo { x, y, img } => s.photo(x + ox, y + oy, img.w, img.h, &img.px, cl, tp),
        }
    }
}

/// the display list (a window's widgets, then each canvas's own calls in order), painted inside the surface's area
pub fn paint_list(s: &mut Surface, d: &[Draw], tp: &mut dyn TextPainter) {
    let area = s.area;
    let mut cl = area;
    for item in d {
        match item {
            Draw::Rect { x, y, w, h, color } => s.rect(*x, *y, *w, *h, hex3(color), cl, tp),
            Draw::Poly { pts, fill, outline } => {
                if pts.len() >= 2 {
                    if let Some(f) = fill
                        && let Some(p) = poly_path(pts, 0.0, true) {
                        s.fill_s(&p, f, cl, tp);
                    }
                    if let Some(o) = outline
                        && let Some(p) = poly_path(pts, 0.5, true) {
                        s.stroke(&p, hex3(o), 255, &Stroke { width: 1.0, ..Stroke::default() }, cl, tp);
                    }
                }
            }
            Draw::Line { pts, color } => {
                if let Some(p) = poly_path(pts, 0.5, false) {
                    s.stroke(&p, hex3(color), 255, &Stroke { width: 1.0, ..Stroke::default() }, cl, tp);
                }
            }
            Draw::Oval { x1, y1, x2, y2, fill } => {
                if let Some(p) = oval_path(*x1 as f32, *y1 as f32, *x2 as f32 + 1.0, *y2 as f32 + 1.0) {
                    s.fill(&p, hex3(fill), 255, cl, tp);
                }
            }
            Draw::Text { x, y, text, font, color } => {
                let c = hex3(color);
                // (a label's text may hold newlines: one run per line, each a line space lower; the host's
                // painter measures the line space)
                s.text(*x, *y, false, text, font, c, cl, tp);
            }
            Draw::Clip(c) => cl = c.map(|c| isect(area, c)).unwrap_or(area),
            Draw::Scene { x, y, img } => s.still(*x, *y, img, cl, tp),
            Draw::Tk { x, y, ops } => paint_tk(s, ops, *x, *y, cl, tp),
        }
    }
    s.finish(tp);
}
