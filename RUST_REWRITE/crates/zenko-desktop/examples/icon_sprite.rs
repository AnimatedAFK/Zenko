//! Dumps the fox used on the app icons (tails + happy sit pose, snow fur) as raw RGBA for tools/make_icons.py:
//!   cargo run --release -p zenko-desktop --example icon_sprite -- out.rgba [zoom]
//! File layout: u32 LE width, u32 LE height, then width*height RGBA bytes.
use zenko_art::palette::{Palette, rgb_hex};
use zenko_art::raster::{sprite_hd, sprite_rows};
use zenko_art::{Look, core, sit};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(1).cloned().unwrap_or("fox.rgba".into());
    let zoom: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let pose = a.get(3).cloned().unwrap_or("happy".into());
    let theme = a.get(4).cloned().unwrap_or("snow".into());
    // like icon_pixels: no sparkles / hearts (palette letters g, Y, V) on an icon
    let fur = Palette::fur(&theme);
    let mut pal = Palette::empty();
    for k in 0u8..128 {
        if let Some(c) = fur.get(k) {
            if !b"gYV".contains(&k) {
                pal.set(k, &rgb_hex(c));
            }
        }
    }
    let tails = core::build_tails(3, 0, 8, false);
    let body = sit::build_frame(&pose, 1, None, &[], 0, 0, &Look::default());
    let layers = [&tails, &body];
    let img = if zoom > 1 { sprite_hd(&layers, &pal, zoom, None) } else { sprite_rows(&layers, &pal, None) };
    let mut b = Vec::with_capacity(8 + img.px.len() * 4);
    b.extend_from_slice(&(img.w as u32).to_le_bytes());
    b.extend_from_slice(&(img.h as u32).to_le_bytes());
    for p in &img.px {
        b.extend_from_slice(p);
    }
    std::fs::write(&out, b).unwrap();
    println!("{}x{}", img.w, img.h);
}
