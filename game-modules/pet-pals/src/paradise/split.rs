//! Two players: one shared picture while they're close, and a smooth
//! split when they wander apart (Lost Temple's and Skybound's way):
//!
//! - It splits once they're further apart than [`SPLIT_AT`] for
//!   [`SPLIT_HOLD`] seconds.
//! - It joins again once they're closer than [`JOIN_AT`] for
//!   [`JOIN_HOLD`] seconds (between the two it stays as it is: no flicker).
//! - The divider slides in from the right edge to the middle (and back)
//!   over [`SLIDE_SECS`], eased.
//! - Solo is always full screen. Which player has the left half is settled
//!   as it splits (the one further left as the shared camera sees them) and
//!   kept until it joins.

pub const SPLIT_AT: f32 = 8.0;
pub const JOIN_AT: f32 = 4.5;
pub const SPLIT_HOLD: f32 = 0.6;
pub const JOIN_HOLD: f32 = 1.0;
pub const SLIDE_SECS: f32 = 0.8;

#[derive(Clone, Debug, Default)]
pub struct Split {
    /// 0 (one picture) .. 1 (two halves).
    pub u: f32,
    on: bool,
    timer: f32,
    /// The slot with the left half.
    pub left: Option<usize>,
}

impl Split {
    /// One frame: `apart` is (their distance, the slot further left) with
    /// two players, None alone.
    pub fn update(&mut self, apart: Option<(f32, usize)>, dt: f32) {
        let want = match apart {
            None => false,
            Some((d, _)) if self.on => d > JOIN_AT,
            Some((d, _)) => d > SPLIT_AT,
        };
        if want != self.on {
            self.timer += dt;
            if self.timer >= if want { SPLIT_HOLD } else { JOIN_HOLD } {
                self.on = want;
                self.timer = 0.0;
                if want {
                    self.left = apart.map(|a| a.1);
                }
            }
        } else {
            self.timer = 0.0;
        }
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

    pub fn active(&self) -> bool {
        self.u > 0.0
    }

    pub fn ease(&self) -> f32 {
        self.u * self.u * (3.0 - 2.0 * self.u)
    }

    /// The divider across the screen (fraction from the left).
    pub fn seam(&self) -> f32 {
        1.0 - 0.5 * self.ease()
    }

    /// The two views' rects (x, y, w, h as fractions; y down).
    pub fn rects(&self) -> ([f32; 4], [f32; 4]) {
        let seam = self.seam();
        ([0.0, 0.0, seam, 1.0], [seam, 0.0, 1.0 - seam, 1.0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn run(s: &mut Split, secs: f32, a: Option<(f32, usize)>) -> Vec<bool> {
        (0..(secs / DT) as usize)
            .map(|_| {
                s.update(a, DT);
                s.active()
            })
            .collect()
    }

    #[test]
    fn wandering_apart_splits_and_coming_together_joins() {
        let mut s = Split::default();
        run(&mut s, 0.3, Some((12.0, 1)));
        assert!(!s.active(), "not at once");
        run(&mut s, SPLIT_HOLD + SLIDE_SECS + 0.2, Some((12.0, 1)));
        assert!(s.u >= 1.0 && s.left == Some(1));
        assert_eq!(s.rects().0, [0.0, 0.0, 0.5, 1.0]);
        // Close again: it holds a moment, then slides back.
        run(&mut s, 0.5, Some((3.0, 1)));
        assert!(s.u >= 1.0, "a moment close doesn't join");
        run(&mut s, JOIN_HOLD + SLIDE_SECS + 0.2, Some((3.0, 1)));
        assert!(!s.active() && s.left.is_none());
        assert_eq!(s.rects().0[2], 1.0);
    }

    #[test]
    fn it_never_flickers_at_the_edge() {
        // Hovering round the split distance, crossing it briefly.
        let mut s = Split::default();
        let mut flips = 0;
        let mut was = false;
        for k in 0..900 {
            let d = SPLIT_AT - 1.0 + 1.4 * ((k as f32) * 0.8).sin();
            s.update(Some((d, 0)), DT);
            if s.active() != was {
                flips += 1;
                was = s.active();
            }
        }
        assert!(flips <= 1, "{flips} flips");
        // Split, then wobbling between JOIN_AT and SPLIT_AT stays split.
        run(&mut s, 3.0, Some((12.0, 0)));
        let wobble: Vec<bool> = (0..600)
            .map(|k| {
                s.update(
                    Some(((JOIN_AT + SPLIT_AT) * 0.5 + 1.5 * (k as f32 * 0.7).sin(), 0)),
                    DT,
                );
                s.active()
            })
            .collect();
        assert!(wobble.iter().all(|a| *a));
    }

    #[test]
    fn the_divider_slides_smoothly_and_solo_is_full_screen() {
        let mut s = Split::default();
        let mut last = s.seam();
        for _ in 0..90 {
            s.update(Some((20.0, 0)), DT);
            assert!(last - s.seam() < 0.05);
            last = s.seam();
        }
        assert!((last - 0.5).abs() < 1e-5);
        run(&mut s, SLIDE_SECS + 0.1, None);
        assert!(!s.active());
    }
}
