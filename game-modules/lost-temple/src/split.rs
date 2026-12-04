//! Split screen when two players go different ways: each half follows its
//! own player, the divider slides in and out smoothly, and hysteresis
//! keeps it from flickering at the edge.
//!
//! - It splits once the two are on different paths, or further apart than
//!   [`SPLIT_AT`], for [`SPLIT_HOLD`] seconds.
//! - It joins again once they're one party (or closer than [`JOIN_AT`]) for
//!   [`JOIN_HOLD`] seconds.
//! - The divider takes [`SLIDE_SECS`] to slide in (from the right edge to
//!   the middle) or out.
//! - Solo (or one party) is always full screen. Which player has the left
//!   half is settled as it splits (the one further left) and kept.

pub const SPLIT_AT: f32 = 4.0;
pub const JOIN_AT: f32 = 2.0;
const SPLIT_HOLD: f32 = 0.4;
const JOIN_HOLD: f32 = 0.8;
pub const SLIDE_SECS: f32 = 0.6;

#[derive(Clone, Debug, Default)]
pub struct Split {
    /// 0 (one picture) .. 1 (two halves).
    pub u: f32,
    on: bool,
    timer: f32,
    /// The slot whose party has the left half.
    pub left: Option<usize>,
}

/// The two players' situation this frame.
#[derive(Clone, Copy, Debug)]
pub struct Apart {
    /// How far apart their parties are (metres).
    pub dist: f32,
    /// On different paths (the fork's two ways, different halls).
    pub other_path: bool,
    /// The slot leading each party, and which is further left in the world.
    pub left_slot: usize,
}

impl Split {
    /// One frame: `apart` is None when there's one party.
    pub fn update(&mut self, apart: Option<Apart>, dt: f32) {
        let want = match apart {
            None => false,
            Some(a) if self.on => a.other_path || a.dist > JOIN_AT,
            Some(a) => a.other_path || a.dist > SPLIT_AT,
        };
        if want != self.on {
            self.timer += dt;
            if self.timer >= if want { SPLIT_HOLD } else { JOIN_HOLD }
                || apart.is_none() && self.u == 0.0
            {
                self.on = want;
                self.timer = 0.0;
                if want {
                    self.left = apart.map(|a| a.left_slot);
                }
            }
        } else {
            self.timer = 0.0;
        }
        // (One party again: join at once, sliding out.)
        if apart.is_none() {
            self.on = false;
        }
        let step = dt / SLIDE_SECS;
        self.u = if self.on {
            (self.u + step).min(1.0)
        } else {
            (self.u - step).max(0.0)
        };
        if self.u == 0.0 && !self.on {
            self.left = None;
        }
    }

    /// Split (even part way).
    pub fn active(&self) -> bool {
        self.u > 0.0
    }

    /// The eased slide 0..1.
    pub fn ease(&self) -> f32 {
        self.u * self.u * (3.0 - 2.0 * self.u)
    }

    /// The two cameras' rects (x, y, w, h as fractions; y down): the left
    /// half shrinks from the whole screen as the right slides in.
    pub fn rects(&self) -> ([f32; 4], [f32; 4]) {
        let e = self.ease();
        let seam = 1.0 - 0.5 * e;
        ([0.0, 0.0, seam, 1.0], [seam, 0.0, 1.0 - seam, 1.0])
    }

    /// The divider's place across the screen (fraction from the left).
    pub fn seam(&self) -> f32 {
        1.0 - 0.5 * self.ease()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn run(s: &mut Split, secs: f32, a: Option<Apart>) -> Vec<bool> {
        (0..(secs / DT) as usize)
            .map(|_| {
                s.update(a, DT);
                s.active()
            })
            .collect()
    }

    fn apart(dist: f32, other: bool) -> Option<Apart> {
        Some(Apart {
            dist,
            other_path: other,
            left_slot: 1,
        })
    }

    #[test]
    fn different_paths_split_then_meeting_joins() {
        let mut s = Split::default();
        run(&mut s, 0.3, apart(1.0, true));
        assert!(!s.active(), "not at once");
        run(&mut s, 1.2, apart(1.0, true));
        assert!(s.u >= 1.0 && s.left == Some(1));
        assert_eq!(s.rects().0, [0.0, 0.0, 0.5, 1.0]);
        // One party again: it slides back to one picture.
        run(&mut s, SLIDE_SECS + 0.1, None);
        assert!(!s.active() && s.left.is_none());
        assert_eq!(s.rects().0[2], 1.0);
    }

    /// Hovering at the edge never flickers: between JOIN_AT and SPLIT_AT
    /// it stays as it is, and short wobbles don't change it.
    #[test]
    fn it_never_flickers_at_the_edge() {
        let mut s = Split::default();
        let mut changes = 0;
        let mut was = false;
        for k in 0..600 {
            // Distance wobbling 3 +- 1.5 m, crossing SPLIT_AT briefly.
            let d = 3.0 + 1.5 * ((k as f32) * 0.9).sin();
            s.update(apart(d, false), DT);
            if s.active() != was {
                changes += 1;
                was = s.active();
            }
        }
        assert!(changes <= 1, "{changes} changes");
        // Split, then the same wobble keeps it split (above JOIN_AT).
        run(&mut s, 2.0, apart(6.0, false));
        let flips = run(&mut s, 20.0, apart(3.0, false))
            .windows(2)
            .filter(|w| w[0] != w[1])
            .count();
        assert_eq!(flips, 0);
    }

    #[test]
    fn the_divider_slides_smoothly() {
        let mut s = Split::default();
        let mut last = s.seam();
        for _ in 0..60 {
            s.update(apart(10.0, true), DT);
            let seam = s.seam();
            assert!(last - seam < 0.06, "a jump of {}", last - seam);
            last = seam;
        }
        assert!((last - 0.5).abs() < 1e-5);
    }
}
