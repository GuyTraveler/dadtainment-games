//! Quality tiers, and the governor that picks one by itself (as Skybound's).
//!
//! The first phone runs (Galaxy S21 FE on DeX to a 1080p TV) heated up fast
//! with the camera and the 3D tier: ThermalGuard reached level 1 about 70 s
//! into a session. A round is three minutes, so the game has to get
//! cheaper on its own. The tiers trade:
//!
//! | knob                       | High        | Medium        | Low          |
//! |----------------------------|-------------|---------------|--------------|
//! | 3D target (of the TV)      | 0.667 720p  | 0.6 648p      | 0.5 540p     |
//! | MSAA                       | 4x          | 2x            | off (1x)     |
//! | sun shadow cascades        | 1           | 1             | 0 (off)      |
//! | ink outline (hull tris)    | all, 11k    | buildings, 7k | none         |
//! | houses round the square    | full, 33k   | LOD, ~6k      | LOD, ~6k     |
//! | paint stamps sent          | every frame | every 2nd     | every 3rd    |
//! | spray drops per burst      | 40          | 24            | 12           |
//! | fountain water drops       | 96          | 48            | 0 (disc only)|
//!
//! The static town is ~70k triangles at High, ~43k at Medium and Low. The
//! paint stamps' CPU rasterisation happens in the core; batching them
//! (every 2nd or 3rd frame) halves or thirds its per-frame overhead and
//! dirty-rectangle uploads. Drips and the spreading colour still advance
//! every frame; only their sending is batched.

/// One quality tier's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    pub render_scale: f32,
    pub msaa: u8,
    /// Sun shadow cascades (0: no shadows).
    pub shadows: u8,
    /// Ink outline: 2 everything inked, 1 the buildings only, 0 none.
    pub outline: u8,
    /// The houses round the square as their low-detail version.
    pub houses_lod: bool,
    /// Paint stamps are sent every this many frames.
    pub paint_every: u32,
    pub spray: usize,
    pub water: usize,
}

pub const TIERS: [Tier; 3] = [
    Tier {
        name: "high",
        render_scale: 0.667,
        msaa: 4,
        shadows: 1,
        outline: 2,
        houses_lod: false,
        paint_every: 1,
        spray: 40,
        water: 96,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        msaa: 2,
        shadows: 1,
        outline: 1,
        houses_lod: true,
        paint_every: 2,
        spray: 24,
        water: 48,
    },
    Tier {
        name: "low",
        render_scale: 0.5,
        msaa: 1,
        shadows: 0,
        outline: 0,
        houses_lod: true,
        paint_every: 3,
        spray: 12,
        water: 0,
    },
];

/// Watches the core's frame load and steps the quality down (never up: no
/// flicker between tiers). The phone starts at Medium, a desktop at High;
/// the phone's thermal level sets a floor at once.
#[derive(Clone, Debug)]
pub struct Governor {
    pub tier: usize,
    /// Pinned by the start option quality=0..2.
    pinned: bool,
    /// Seconds to ignore after a change (pipeline warm-up, the AO bake).
    settle: f32,
    /// The window so far: seconds, and load x seconds.
    sum: f32,
    load: f32,
}

/// Step down when the core's frame load (`ctx.frame_load()`: the share of
/// frames that missed its pacing deadline) averages above this over a
/// window: half the frames late. Not fps: the phone paces frames to its
/// camera (~30 fps) however light the frame, so an fps floor always fired
/// there (the S21 FE went to Low 5 s into play at 27-30 fps).
const MAX_LOAD: f32 = 0.5;
const WINDOW: f32 = 3.0;
const SETTLE: f32 = 4.0;

impl Governor {
    pub fn new(phone: bool, pinned: Option<usize>) -> Governor {
        let tier = pinned
            .unwrap_or(if phone { 1 } else { 0 })
            .min(TIERS.len() - 1);
        Governor {
            tier,
            pinned: pinned.is_some(),
            settle: SETTLE,
            sum: 0.0,
            load: 0.0,
        }
    }

    /// The start option `quality=0|1|2` (0 High .. 2 Low).
    pub fn parse(arg: Option<&str>) -> Option<usize> {
        arg.and_then(|a| a.trim().parse::<usize>().ok())
            .filter(|&t| t < TIERS.len())
    }

    pub fn tier(&self) -> &'static Tier {
        &TIERS[self.tier]
    }

    /// One frame: its dt, the core's frame load (0: an older core, no
    /// signal: only heat steps down) and the thermal level. Returns true
    /// when the tier changed (apply it).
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
    fn the_phone_starts_at_medium_and_a_desktop_at_high() {
        assert_eq!(Governor::new(true, None).tier().name, "medium");
        assert_eq!(Governor::new(false, None).tier().name, "high");
    }

    #[test]
    fn sustained_load_steps_down_once_per_window_and_never_up() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 0.2, 10.0, 0));
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 1);
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 2);
        run(&mut g, 0.0, 20.0, 0);
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn the_phones_camera_pace_alone_does_not_step_down() {
        // A steady 28-30 fps at the camera's pace, a late frame now and
        // then (the S21 FE case), and an older core (0).
        let mut g = Governor::new(true, None);
        assert!(!run(&mut g, 0.08, 30.0, 0));
        assert!(!run(&mut g, 0.0, 30.0, 0));
        assert_eq!(g.tier, 1);
    }

    #[test]
    fn the_first_seconds_do_not_count() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 2.0, 3.0, 0));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn a_warm_phone_steps_down_at_once() {
        let mut g = Governor::new(true, None);
        assert!(g.frame(1.0 / 60.0, 0.2, 2));
        assert_eq!(g.tier, 2);
        // Level 1 doesn't pull a Low phone back up.
        assert!(!run(&mut g, 0.3, 10.0, 1));
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn a_pinned_tier_stays() {
        let mut g = Governor::new(true, Governor::parse(Some("0")));
        assert!(!run(&mut g, 2.0, 20.0, 2));
        assert_eq!(g.tier, 0);
        assert_eq!(Governor::parse(Some("7")), None);
        assert_eq!(Governor::parse(Some("2")), Some(2));
    }

    #[test]
    fn lower_tiers_cost_less() {
        for w in TIERS.windows(2) {
            let (a, b) = (w[0], w[1]);
            assert!(
                b.render_scale < a.render_scale
                    && b.msaa <= a.msaa
                    && b.shadows <= a.shadows
                    && b.outline <= a.outline
            );
            assert!(b.paint_every >= a.paint_every && b.spray <= a.spray && b.water <= a.water);
        }
    }
}
