//! zenko-fox: Zenko's premium painted fox (2026-12 redesign beyond zenko.py, user's call).
//! Resolution independent: shapes are signed distance fields shaded per pixel, so she stays crisp at any size.

pub mod anim;
pub mod fox;
pub mod math;
pub mod render;
pub mod sdf;

use math::*;

/// Render one pose onto a transparent canvas of `scale` pixels per stage unit.
/// `squash` = (sx, sy) squash/stretch around her feet; `flip` mirrors her to face left.
pub fn render(pose: &fox::Pose, scale: f32, squash: (f32, f32), lift: f32, flip: bool, shadow: bool) -> (render::Canvas, Option<fox::EmaRect>) {
    render_view(pose, scale, squash, lift, flip, shadow, (0.0, 0.0, fox::STAGE_W, fox::STAGE_H))
}

/// Like `render`, but only the stage rectangle `view` = (x, y, w, h) in units.
pub fn render_view(
    pose: &fox::Pose,
    scale: f32,
    squash: (f32, f32),
    lift: f32,
    flip: bool,
    shadow: bool,
    view: (f32, f32, f32, f32),
) -> (render::Canvas, Option<fox::EmaRect>) {
    let w = (view.2 * scale).round() as usize;
    let h = (view.3 * scale).round() as usize;
    let mut c = render::Canvas::new(w, h, scale);
    let vo = v(-view.0, -view.1);
    let pivot = v((pose.pelvis.x + pose.chest.x) * 0.5, fox::GROUND);
    c.xf = render::Xf { pivot, sx: squash.0, sy: squash.1, off: v(0.0, -lift) + vo, flip_w: if flip { Some(view.2) } else { None } };
    let pal = fox::palette();
    let (layers, ema) = fox::build(pose);
    if shadow {
        let len = (pose.chest.x - pose.pelvis.x).abs();
        let k = 1.0 / (1.0 + lift * 0.03);
        let save = c.xf;
        c.xf = render::Xf { off: vo, ..Default::default() };
        if flip {
            c.xf.flip_w = Some(view.2);
        }
        c.ground_shadow(v(pivot.x + 4.0, fox::GROUND + 1.0), (len * 0.75 + 14.0) * k, 6.5 * k, 0.30 * k);
        c.xf = save;
    }
    c.draw_all(&layers, &pal);
    (c, ema)
}
