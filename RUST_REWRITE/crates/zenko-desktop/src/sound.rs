//! Which sound to play and where its .wav lives (zenko.py sound_file, beep (zenko17: her voice only),
//! varied_sound, _pool_sound_file, ui_sound). The .wav files are the same ones zenko.py makes in
//! %APPDATA%\FoxBuddy\sounds (same names, same bytes), so whichever app made a file first, the other just uses it.

use crate::{Cfg, data_dir};
use std::path::PathBuf;

pub struct SoundCfg {
    pub on: bool,
    pub ui: bool,
    pub vol: i32,
    pub clips: String,
    pub pitch: f64,
    pub vv_speaker: i64,
    /// Dec 2026: her voice switched off (the chat's mute, the window's voice button): no chirps, no speech
    pub voice_off: bool,
}

impl SoundCfg {
    pub fn from(c: &Cfg) -> SoundCfg {
        let vol = c.f("sound_volume", 2.0) as i32;
        let pitch = c.f("chirp_pitch", 1.0);
        let vv = c.f("voicevox_speaker", 8.0) as i64;
        SoundCfg {
            on: c.b("sound", true),
            ui: c.b("ui_sounds", true),
            vol: if vol == 0 { 2 } else { vol },
            clips: c.s("voice_clips", "synth"),
            pitch: if pitch == 0.0 { 1.0 } else { pitch },
            vv_speaker: if vv == 0 { 8 } else { vv },
            voice_off: c.b("voice_muted", false),
        }
    }
}

pub fn sound_dir() -> PathBuf {
    data_dir().join("sounds")
}

/// sound_file(kind): the .wav for this sound (made on first use, then kept).
pub fn sound_file(kind: &str, sc: &SoundCfg) -> Option<PathBuf> {
    let p = sound_dir().join(zenko_sound::sound_file_name(kind, sc.vol, sc.pitch));
    if !p.exists() {
        let data = zenko_sound::wav_bytes(kind, sc.vol, sc.pitch)?;
        std::fs::create_dir_all(sound_dir()).ok()?;
        let tmp = p.with_extension("wav.part");
        std::fs::write(&tmp, data).ok()?;
        std::fs::rename(&tmp, &p).ok()?;
    }
    Some(p)
}

fn pool_sound_file(key: &str, sc: &SoundCfg) -> Option<PathBuf> {
    if key.starts_with("v_") {
        if sc.clips == "off" {
            return None;
        }
        if sc.clips == "voicevox" {
            let p = sound_dir().join(format!("vv{}_{}.wav", sc.vv_speaker, key));
            if p.exists() {
                return Some(p);
            }
        }
    }
    sound_file(key, sc)
}

/// SOUND_VARIETY: never the clip that played last (or the two before it), and quiet when you click fast.
#[derive(Default)]
pub struct Variety {
    pub last: String,
    pub recent: Vec<String>,
    pub t: f64,
}

impl Variety {
    fn pick(&mut self, kind: &str, now: f64, sc: &SoundCfg, r: f64) -> Option<String> {
        if now - self.t < 2.4 {
            return None;
        }
        let grp = zenko_sound::sound_group(kind).unwrap_or("play");
        let pool = zenko_sound::sound_pool(grp);
        if sc.clips == "off" || pool.is_empty() {
            return None;
        }
        let tail: Vec<&String> = self.recent.iter().rev().take(3).collect();
        let mut fresh: Vec<&str> = pool.iter().copied().filter(|k| !tail.iter().any(|t| t.as_str() == *k)).collect();
        if fresh.is_empty() {
            fresh = pool.iter().copied().filter(|k| *k != self.last).collect();
        }
        if fresh.is_empty() {
            fresh = pool.to_vec();
        }
        let pick = fresh[((r * fresh.len() as f64) as usize).min(fresh.len() - 1)].to_string();
        self.last = pick.clone();
        self.t = now;
        self.recent.push(pick.clone());
        let k = self.recent.len().saturating_sub(6);
        self.recent.drain(..k);
        Some(pick)
    }
}

/// beep(kind): the file of her voice clip to play (0.3 s later), or None for silence.
pub fn beep_file(kind: &str, variety: bool, v: &mut Variety, now: f64, sc: &SoundCfg, r: f64) -> Option<PathBuf> {
    let pick = if variety && zenko_sound::sound_group(kind).is_some() && kind != "song" {
        v.pick(kind, now, sc, r)
    } else {
        zenko_sound::voice_for(kind).or_else(|| zenko_sound::voice_extra(kind)).map(String::from)
    };
    let pick = pick?;
    if !sc.on || sc.clips == "off" || sc.voice_off {
        return None;
    }
    pool_sound_file(&pick, sc)
}

/// ui_sound(kind): little interface sounds (Settings > General > Interface sounds).
pub fn ui_file(kind: &str, sc: &SoundCfg) -> Option<PathBuf> {
    if !sc.ui {
        return None;
    }
    sound_file(kind, sc)
}

/// Her voice's loudness, apart from the background music and interface sounds (Dec 2026, Settings > Voice and the
/// window's voice button): `voice_volume` 0-100 (default 45: she was too loud over the Japanese background music).
pub fn voice_pct(c: &Cfg) -> u32 {
    if c.b("voice_muted", false) {
        return 0;
    }
    c.f("voice_volume", 45.0).clamp(0.0, 100.0).round() as u32
}

/// the loudness now, for the sound threads (set from the config on every app frame)
pub static VOICE_PCT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(45);

pub fn sync_voice(c: &Cfg) {
    VOICE_PCT.store(voice_pct(c), std::sync::atomic::Ordering::Relaxed);
}

/// a .wav's 16-bit (or 8-bit) samples scaled by `gain` (0..1); other formats and broken files come back as they were
pub fn scaled_wav(b: &[u8], gain: f64) -> Vec<u8> {
    let mut out = b.to_vec();
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" || gain >= 0.999 {
        return out;
    }
    let (mut i, mut bits, mut fmt) = (12usize, 16u16, 1u16);
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let n = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let body = i + 8;
        if id == b"fmt " && body + 16 <= b.len() {
            fmt = u16::from_le_bytes([b[body], b[body + 1]]);
            bits = u16::from_le_bytes([b[body + 14], b[body + 15]]);
        } else if id == b"data" {
            let end = (body + n).min(b.len());
            if fmt != 1 {
                return out;
            }
            match bits {
                16 => {
                    let mut k = body;
                    while k + 1 < end {
                        let v = i16::from_le_bytes([b[k], b[k + 1]]) as f64 * gain;
                        out[k..k + 2].copy_from_slice(&(v.round().clamp(-32768.0, 32767.0) as i16).to_le_bytes());
                        k += 2;
                    }
                }
                8 => {
                    for k in body..end {
                        out[k] = (128.0 + (b[k] as f64 - 128.0) * gain).round().clamp(0.0, 255.0) as u8;
                    }
                }
                _ => {}
            }
            return out;
        }
        i = body + n + (n & 1);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn wav_gain_halves_samples() {
        let mut w = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&[1, 0, 1, 0, 0x44, 0xac, 0, 0, 0x88, 0x58, 1, 0, 2, 0, 16, 0]);
        w.extend_from_slice(b"data");
        w.extend_from_slice(&4u32.to_le_bytes());
        w.extend_from_slice(&1000i16.to_le_bytes());
        w.extend_from_slice(&(-3000i16).to_le_bytes());
        let o = super::scaled_wav(&w, 0.5);
        let n = o.len();
        assert_eq!(i16::from_le_bytes([o[n - 4], o[n - 3]]), 500);
        assert_eq!(i16::from_le_bytes([o[n - 2], o[n - 1]]), -1500);
        let c = crate::Cfg::from(serde_json::json!({"voice_muted": true}));
        assert_eq!(super::voice_pct(&c), 0);
        assert_eq!(super::voice_pct(&crate::Cfg::from(serde_json::json!({}))), 45);
    }
}
