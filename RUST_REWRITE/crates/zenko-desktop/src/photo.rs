//! (Rust) A phone photo made ready for the brain's eyes: JPEG, PNG or BMP, turned the right way up, and small enough
//! that a laptop reads it in under a minute.
use crate::eyes::{png_decode, rgb_png};

/// the longest side a page is read at
pub const SIDE: usize = 1400;

/// EXIF orientation 1..8 of a JPEG
pub fn orientation(b: &[u8]) -> u16 {
    let mut i = 2;
    while i + 4 <= b.len() && b[i] == 0xff {
        let n = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if b[i + 1] == 0xda || n < 2 {
            break;
        }
        let Some(s) = b.get(i + 4..i + 2 + n) else { break };
        if b[i + 1] == 0xe1 && s.starts_with(b"Exif\0\0") {
            return tiff(&s[6..]).unwrap_or(1);
        }
        i += 2 + n;
    }
    1
}

fn tiff(t: &[u8]) -> Option<u16> {
    let le = t.starts_with(b"II");
    let u16_ = |i: usize| t.get(i..i + 2).map(|b| if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) });
    let u32_ = |i: usize| t.get(i..i + 4).map(|b| { let a = [b[0], b[1], b[2], b[3]]; if le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) } });
    let d = u32_(4)? as usize;
    for k in 0..u16_(d)? as usize {
        let e = d.checked_add(2 + k * 12)?;
        if u16_(e)? == 0x112 {
            return u16_(e + 8).filter(|o| (1..=8).contains(o));
        }
    }
    None
}

type Rgb = (usize, usize, Vec<u8>);

fn jpeg(b: &[u8]) -> Result<Rgb, String> {
    use jpeg_decoder::{Decoder, PixelFormat};
    let mut d = Decoder::new(b);
    // a 50-megapixel photo is read at a fraction of its size straight away
    d.read_info().map_err(|e| e.to_string())?;
    let _ = d.scale(SIDE as u16 * 2, SIDE as u16 * 2);
    let px = d.decode().map_err(|e| e.to_string())?;
    let i = d.info().ok_or("an empty picture")?;
    let rgb = match i.pixel_format {
        PixelFormat::RGB24 => px,
        PixelFormat::L8 => px.iter().flat_map(|v| [*v; 3]).collect(),
        PixelFormat::L16 => px.chunks_exact(2).flat_map(|v| [v[0]; 3]).collect(),
        PixelFormat::CMYK32 => px.chunks_exact(4).flat_map(|c| { let k = c[3] as u32; [c[0], c[1], c[2]].map(|v| (v as u32 * k / 255) as u8) }).collect(),
    };
    Ok((i.width as usize, i.height as usize, rgb))
}

fn turn((w, h, p): Rgb, o: u16) -> Rgb {
    if o <= 1 {
        return (w, h, p);
    }
    let (nw, nh) = if o >= 5 { (h, w) } else { (w, h) };
    let mut out = vec![0u8; p.len()];
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match o {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            let (a, b) = ((y * nw + x) * 3, (sy * w + sx) * 3);
            out[a..a + 3].copy_from_slice(&p[b..b + 3]);
        }
    }
    (nw, nh, out)
}

/// smaller by averaging (thin pen strokes stay visible)
pub fn shrink((w, h, p): Rgb, side: usize) -> Rgb {
    let m = w.max(h);
    if m <= side || w == 0 || h == 0 {
        return (w, h, p);
    }
    let (nw, nh) = ((w * side / m).max(1), (h * side / m).max(1));
    let mut out = Vec::with_capacity(nw * nh * 3);
    for y in 0..nh {
        let (y0, y1) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1));
        for x in 0..nw {
            let (x0, x1) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1));
            let mut s = [0u32; 3];
            for yy in y0..y1 {
                for c in p[(yy * w + x0) * 3..(yy * w + x1) * 3].chunks_exact(3) {
                    for k in 0..3 {
                        s[k] += c[k] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(s.map(|v| (v / n) as u8));
        }
    }
    (nw, nh, out)
}

/// any photo as a PNG of at most `side` pixels
pub fn ready(b: &[u8], side: usize) -> Result<Vec<u8>, String> {
    let img = if b.starts_with(&[0xff, 0xd8]) {
        let o = orientation(b);
        turn(jpeg(b).map_err(|e| format!("I couldn't open that photo ({e})"))?, o)
    } else if b.starts_with(b"\x89PNG") {
        let (w, h, p) = png_decode(b).ok_or("I couldn't open that picture")?;
        // see-through parts are paper
        (w, h, p.iter().flat_map(|c| { let a = c[3] as u32; [c[0], c[1], c[2]].map(|v| ((v as u32 * a + 255 * (255 - a)) / 255) as u8) }).collect())
    } else if b.starts_with(b"BM") && b.len() > 60 {
        let p = crate::eyes::dib_to_png(&b[14..])?;
        return ready(&p, side);
    } else if b.get(4..8) == Some(b"ftyp") {
        return Err("That photo is a HEIC file, which I can't open. Save it as JPG (or take a screenshot of it) and add that".into());
    } else {
        return Err("I can read JPG, PNG and BMP photos".into());
    };
    if img.0 < 8 || img.1 < 8 {
        return Err("That picture is too small to read".into());
    }
    let (w, h, p) = shrink(img, side);
    Ok(rgb_png(w as u32, h as u32, &p))
}
