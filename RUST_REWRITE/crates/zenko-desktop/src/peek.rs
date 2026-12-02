//! (Rust) Peeking from behind windows and the fullscreen ledge. Now and then, while she's idle, Zenko slips behind
//! the window you're using and sticks her head out past its top or one of its sides, watches your pointer for a
//! bit, then comes back to her spot. When a window goes fullscreen she squishes into the top strip of that screen
//! and sits on a little shelf with one foot hanging down, out of the way, until it isn't fullscreen any more.
//! The window side puts her behind the window (z-order) while `peek_behind()` says so. Off when cfg peek_windows
//! is false (and in the golden tests, which build their settings by hand).

use crate::Companion;

#[derive(Clone, Debug, PartialEq)]
pub enum PeekMode {
    /// behind the window, head out of side 'L', 'R' or 'T'
    Peek(char),
    Ledge,
}

#[derive(Clone, Debug)]
pub struct Peek {
    pub mode: PeekMode,
    pub until: f64,
    /// where her window was before (it goes back there)
    pub home: (i32, i32),
    /// the window (or monitor) she is at
    pub rect: (i32, i32, i32, i32),
}

/// grid cells of her picture that stay visible past the edge for a side peek, and above it for a top peek
const SIDE_SHOW: i32 = 30;
const TOP_SHOW: i32 = 36;

impl Companion {
    fn peek_on(&self) -> bool {
        self.cfg.b("peek_windows", false)
    }

    /// the window is behind the one you use right now (the window side drops "always on top" for it)
    pub fn peek_behind(&self) -> bool {
        matches!(self.peek.as_ref().map(|p| &p.mode), Some(PeekMode::Peek(_)))
    }

    /// clicked, dragged, a session started...: she comes straight back out
    pub fn peek_end(&mut self) {
        if let Some(p) = self.peek.take() {
            self.win_move = Some(p.home);
        }
    }

    /// her window's top-left for the picture's grid origin at (gx, gy) on screen
    fn grid_to_win(&self, gx: i32, gy: i32) -> (i32, i32) {
        (gx - self.colw, gy - self.fox_y)
    }

    /// one step: start, keep or end a peek or the ledge; moves her window through win_move
    pub fn peek_step(&mut self, now: f64, win: (i32, i32), mood: &str) {
        if !self.peek_on() || self.env.held {
            if self.peek.is_some() && !self.env.held {
                self.peek_end();
            } else if self.env.held {
                self.peek = None;
            }
            return;
        }
        let z = self.z.max(1);
        let busy = self.session.is_some() || self.brk.is_some() || self.play.is_some() || self.life.roam.is_some()
            || self.env.dragging || self.lockin_active(now);
        // fullscreen: the ledge at the top-right of that screen
        if let Some(m) = self.env.full {
            if !self.env.dragging {
                let home = match &self.peek {
                    Some(p) if p.mode == PeekMode::Ledge && p.rect == m => return,
                    Some(p) => p.home,
                    None => win,
                };
                let fw = zenko_art::core::W * z;
                let (gx, gy) = (m.2 - fw + 10 * z, m.1 + 2);
                self.life.roam = None;
                self.peek = Some(Peek { mode: PeekMode::Ledge, until: f64::INFINITY, home, rect: m });
                self.win_move = Some(self.grid_to_win(gx, gy));
                return;
            }
        }
        if let Some(p) = &self.peek {
            let over = match p.mode {
                PeekMode::Ledge => self.env.full.is_none(),
                PeekMode::Peek(_) => now >= p.until || busy || self.env.fg != Some(p.rect),
            };
            if over {
                self.peek_end();
                self.next_peek = now + self.rng.uniform(150.0, 420.0);
            }
            return;
        }
        if self.next_peek == 0.0 {
            self.next_peek = now + self.rng.uniform(60.0, 180.0);
        }
        if now < self.next_peek || busy || mood != "idle" || self.env.bubble || self.env.idle > 60.0 {
            return;
        }
        self.next_peek = now + self.rng.uniform(150.0, 420.0);
        let Some(r) = self.env.fg else { return };
        let (l, t, rr, b) = r;
        let wk = self.env.work;
        if rr - l < 420 || b - t < 300 || (l <= wk.0 && t <= wk.1 && rr >= wk.2 && b >= wk.3) {
            return;
        }
        let fw = zenko_art::core::W * z;
        let mut sides = vec![];
        if t - TOP_SHOW * z >= wk.1 {
            sides.push('T');
        }
        if l - SIDE_SHOW * z >= wk.0 {
            sides.push('L');
        }
        if rr + (78 - 42) * z <= wk.2 {
            sides.push('R');
        }
        if sides.is_empty() {
            return;
        }
        let side = sides[(self.rng.uniform(0.0, sides.len() as f64) as usize).min(sides.len() - 1)];
        let (gx, gy) = match side {
            'T' => (l + ((rr - l) as f64 * self.rng.uniform(0.25, 0.75)) as i32 - 36 * z, t - TOP_SHOW * z),
            'L' => (l - SIDE_SHOW * z, t + ((b - t) as f64 * 0.3) as i32),
            _ => (rr - 42 * z, t + ((b - t) as f64 * 0.3) as i32),
        };
        let _ = fw;
        let dur = self.rng.uniform(18.0, 35.0);
        self.peek = Some(Peek { mode: PeekMode::Peek(side), until: now + dur, home: win, rect: r });
        self.win_move = Some(self.grid_to_win(gx, gy));
        let line = ["Peekaboo~", "...hehe, you didn't see me.", "Whatcha doing~?", "*peeks*"][(self.rng.uniform(0.0, 4.0) as usize).min(3)];
        self.say(line, 3.5);
    }
}
