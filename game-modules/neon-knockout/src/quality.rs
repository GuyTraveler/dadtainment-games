//! Quality tiers, and the governor that picks one by itself (the same
//! governor as Skybound's quality.rs).
//!
//! Phone tests (Galaxy S21 FE, DeX on a 1080p TV) showed the camera plus
//! a 3D scene warming the phone to thermal level 1 in about 70 s, and the
//! 3D games visibly lagged there. The stage is cheap to begin with (no
//! mirror pass, no particles, no shadows, about a dozen draws plus the
//! anchors); the tiers trade what is left:
//! - the 3D target's size and its MSAA;
//! - the two coloured rim lights behind the players (per-pixel lights;
//!   off at Low, the key light and ambient stay);
//! - the equaliser bars on the back wall (fewer at Low);
//! - bloom.
//!
//! The phone starts at Low (the S21 FE held its camera's pace there in
//! Skybound; everything is built up front), a desktop at High. The tier
//! steps down only: after a settle time, whenever the core's frame load
//! (the share of frames that missed their pacing deadline) averages over a
//! half across a 3-second window, and at once to the floor the phone's
//! thermal level sets (warm: Medium, hot: Low). Never back up, so the look
//! doesn't flicker between tiers. (Not fps: the phone paces frames to its
//! camera, ~30 fps, however light the frame.) The start option
//! quality=0|1|2 pins a tier (0 High).

/// One quality tier's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    /// The 3D target's scale (of the TV).
    pub render_scale: f32,
    pub msaa: u8,
    /// The coloured rim lights behind the players.
    pub rims: bool,
    /// Equaliser bars shown (of `stage::EQ_BARS`).
    pub eq_bars: usize,
    /// Bloom intensity, as a share of the stage's own.
    pub bloom: f32,
    /// The show's light beams and crowd silhouettes shown (show.rs).
    pub beams: usize,
    pub crowd: usize,
}

pub const TIERS: [Tier; 3] = [
    Tier {
        name: "high",
        render_scale: 0.667,
        msaa: 4,
        rims: true,
        eq_bars: 32,
        bloom: 1.0,
        beams: 6,
        crowd: 30,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        msaa: 4,
        rims: true,
        eq_bars: 24,
        bloom: 0.85,
        beams: 6,
        crowd: 24,
    },
    Tier {
        name: "low",
        render_scale: 0.5,
        msaa: 2,
        rims: false,
        eq_bars: 16,
        bloom: 0.65,
        beams: 4,
        crowd: 20,
    },
];

/// Watches the core's frame load and steps the quality down (never up).
#[derive(Clone, Debug)]
pub struct Governor {
    pub tier: usize,
    /// Pinned by the start option quality=0..2.
    pinned: bool,
    /// Seconds to ignore after a change (shader warm-up).
    settle: f32,
    /// The window so far: seconds, and load x seconds.
    sum: f32,
    load: f32,
}

/// Step down when the frame load averages above this over a window.
const MAX_LOAD: f32 = 0.5;
const WINDOW: f32 = 3.0;
const SETTLE: f32 = 4.0;

impl Governor {
    pub fn new(phone: bool, pinned: Option<usize>) -> Governor {
        let tier = pinned
            .unwrap_or(if phone { TIERS.len() - 1 } else { 0 })
            .min(TIERS.len() - 1);
        Governor {
            tier,
            pinned: pinned.is_some(),
            settle: SETTLE,
            sum: 0.0,
            load: 0.0,
        }
    }

    pub fn tier(&self) -> &'static Tier {
        &TIERS[self.tier]
    }

    /// One frame: its dt, the core's frame load (0 from an older core: then
    /// only heat steps down) and the thermal level. Returns true when the
    /// tier changed (apply it).
    pub fn frame(&mut self, dt: f32, load: f32, thermal: u8) -> bool {
        if self.pinned {
            return false;
        }
        // A warm phone goes down at once (and stays there).
        let floor = (thermal as usize).min(TIERS.len() - 1);
        if self.tier < floor {
            self.step_to(floor);
            return true;
        }
        if self.settle > 0.0 {
            self.settle -= dt;
            return false;
        }
        self.sum += dt;
        self.load += load.max(0.0) * dt;
        if self.sum < WINDOW {
            return false;
        }
        let mean = self.load / self.sum;
        self.sum = 0.0;
        self.load = 0.0;
        if mean > MAX_LOAD && self.tier + 1 < TIERS.len() {
            self.step_to(self.tier + 1);
            return true;
        }
        false
    }

    fn step_to(&mut self, tier: usize) {
        self.tier = tier;
        self.settle = SETTLE;
        self.sum = 0.0;
        self.load = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `secs` at the phone's camera pace (30 fps) with this frame load.
    fn run(g: &mut Governor, load: f32, secs: f32, thermal: u8) -> bool {
        let mut changed = false;
        for _ in 0..(secs * 30.0) as usize {
            changed |= g.frame(1.0 / 30.0, load, thermal);
        }
        changed
    }

    #[test]
    fn the_phone_starts_at_low_and_a_desktop_at_high() {
        assert_eq!(Governor::new(true, None).tier().name, "low");
        assert_eq!(Governor::new(false, None).tier().name, "high");
    }

    #[test]
    fn a_heavy_load_steps_down_once_per_window_and_never_up() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 0.1, 10.0, 0));
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 1);
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 2);
        run(&mut g, 0.0, 20.0, 0);
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn the_first_seconds_do_not_count() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 1.0, 3.0, 0));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn a_warm_phone_steps_down_at_once() {
        let mut g = Governor::new(false, None);
        assert!(g.frame(1.0 / 30.0, 0.0, 1));
        assert_eq!(g.tier, 1);
        assert!(g.frame(1.0 / 30.0, 0.0, 2));
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn a_pinned_tier_stays() {
        let mut g = Governor::new(true, Some(0));
        assert!(!run(&mut g, 1.0, 20.0, 2));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn lower_tiers_cost_less() {
        for w in TIERS.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            assert!(b.render_scale < a.render_scale && b.msaa <= a.msaa);
            assert!(b.eq_bars < a.eq_bars && b.rims <= a.rims);
            assert!(b.bloom < a.bloom);
            assert!(b.beams <= a.beams && b.crowd <= a.crowd);
        }
    }
}
