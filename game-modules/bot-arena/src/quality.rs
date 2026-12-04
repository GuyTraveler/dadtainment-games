//! Quality tiers, and the governor that picks one by itself (Mech City's,
//! quality.rs there, with this game's knobs).
//!
//! The pit is small; the cost is the post (bloom), MSAA, the crowd, the
//! additive haze shafts (overdraw) and, while split, drawing everything
//! twice. So the tiers trade (high, medium, low, lowest):
//! - the 3D render scale and MSAA,
//! - the sun's shadow (High only: the phones never draw a shadow map; the
//!   robots get a soft blob shadow instead),
//! - the rig's real spot lights (High only; below it the floor's baked
//!   light pools carry the rig's light),
//! - how many fans fill the stands and how many light beams sweep,
//! - the effect pools' caps (bolts, panels, sparks, steam).
//!
//! A phone starts at Medium (no shadows, no point lights), a desktop at
//! High. Sustained frame load steps down, never up (no flicker). Split
//! screen draws the arena twice: Medium at most on a desktop, Low on a
//! phone. A phone's Low and Lowest also drop the bloom (`phone_bloom`), and a
//! phone draws the ground slab as a ring round the floor (pit::build), so
//! the S10e holds ~30 fps two-up (24.3 before, 2026-11-30).

/// One quality tier's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    pub render_scale: f32,
    pub msaa: u8,
    /// The sun's shadow cascades (0: none) and how far they reach (m).
    pub shadows: u8,
    pub shadow_distance: f32,
    /// Coloured point lights over the arena (0 on the phone tiers).
    pub points: usize,
    /// Fans in the stands and sweeping light beams.
    pub crowd: usize,
    pub beams: usize,
    /// Live effect pieces at most: bolts, panels (per robot), sparks, steam.
    pub bolts: usize,
    pub panels: usize,
    pub sparks: usize,
    pub steam: usize,
    pub bloom: f32,
    /// The bloom on a phone: as `bloom`, except none at Low and Lowest,
    /// where a phone plays split (the S10e, two players at Lowest: 27.1-27.4
    /// fps with bloom, 30.2 without, its small passes per view being the
    /// largest cost left; at Low it held 26.3 and the governor stayed).
    pub phone_bloom: f32,
}

pub const TIERS: [Tier; 4] = [
    Tier {
        name: "high",
        render_scale: 0.667,
        msaa: 4,
        shadows: 1,
        shadow_distance: 22.0,
        points: 1,
        crowd: 168,
        beams: 16,
        bolts: 48,
        panels: 12,
        sparks: 64,
        steam: 24,
        bloom: 0.22,
        phone_bloom: 0.22,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        msaa: 2,
        shadows: 0,
        shadow_distance: 0.0,
        points: 0,
        crowd: 126,
        beams: 8,
        bolts: 32,
        panels: 8,
        sparks: 40,
        steam: 16,
        bloom: 0.2,
        phone_bloom: 0.2,
    },
    Tier {
        name: "low",
        render_scale: 0.5,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        points: 0,
        crowd: 84,
        beams: 4,
        bolts: 24,
        panels: 6,
        sparks: 28,
        steam: 10,
        bloom: 0.16,
        phone_bloom: 0.0,
    },
    Tier {
        name: "lowest",
        render_scale: 0.5,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        points: 0,
        crowd: 60,
        beams: 2,
        bolts: 16,
        panels: 4,
        sparks: 20,
        steam: 8,
        bloom: 0.12,
        phone_bloom: 0.0,
    },
];

/// The pools and groups are built at these sizes on the title screen;
/// lower tiers use fewer slots.
pub const MAX_CROWD: usize = 168;
pub const MAX_BEAMS: usize = 16;
pub const MAX_BOLTS: usize = 48;
pub const MAX_PANELS: usize = 12;
pub const MAX_SPARKS: usize = 64;
pub const MAX_STEAM: usize = 24;

/// Step down when the core's frame load (the share of frames that missed
/// its pacing deadline) averages above this over a window. Not fps: the
/// phone paces frames to its camera (~30 fps) however light the frame.
const MAX_LOAD: f32 = 0.5;
const WINDOW: f32 = 3.0;
const SETTLE: f32 = 4.0;

#[derive(Clone, Debug)]
pub struct Governor {
    pub tier: usize,
    phone: bool,
    pinned: bool,
    settle: f32,
    sum: f32,
    load: f32,
}

impl Governor {
    pub fn new(phone: bool, pinned: Option<usize>) -> Governor {
        let tier = pinned
            .unwrap_or(if phone { 1 } else { 0 })
            .min(TIERS.len() - 1);
        Governor {
            tier,
            phone,
            pinned: pinned.is_some(),
            settle: SETTLE,
            sum: 0.0,
            load: 0.0,
        }
    }

    pub fn tier(&self) -> &'static Tier {
        &TIERS[self.tier]
    }

    /// One frame: its dt, the core's frame load (0 from an older core) and
    /// the thermal level. Returns true when the tier changed (apply it).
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

    /// The best tier while split (two views of the arena).
    pub fn split_tier(&self) -> usize {
        if self.phone { 2 } else { 1 }
    }

    /// Split screen draws the arena twice: at most Medium on a desktop and
    /// Low on a phone while split (a pinned tier stays). Returns true when
    /// the tier changed. Never back up afterwards (no flicker).
    pub fn split(&mut self) -> bool {
        let cap = self.split_tier();
        if self.pinned || self.tier >= cap {
            return false;
        }
        self.step_to(cap);
        true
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

    fn run(g: &mut Governor, load: f32, secs: f32, thermal: u8) -> bool {
        let mut changed = false;
        for _ in 0..(secs * 30.0) as usize {
            changed |= g.frame(1.0 / 30.0, load, thermal);
        }
        changed
    }

    #[test]
    fn the_phone_starts_without_shadows_and_a_desktop_at_high() {
        let phone = Governor::new(true, None);
        assert_eq!(phone.tier().name, "medium");
        assert_eq!(phone.tier().shadows, 0);
        assert_eq!(phone.tier().points, 0);
        assert_eq!(Governor::new(false, None).tier().name, "high");
    }

    #[test]
    fn split_screen_caps_the_tier_by_device() {
        let mut d = Governor::new(false, None);
        assert!(d.split());
        assert_eq!(d.tier().name, "medium");
        let mut p = Governor::new(true, None);
        assert!(p.split());
        assert_eq!(p.tier().name, "low");
        assert!(!p.split());
        let mut pinned = Governor::new(true, Some(0));
        assert!(!pinned.split());
        assert_eq!(pinned.tier().name, "high");
    }

    #[test]
    fn sustained_load_steps_down_once_per_window_and_never_up() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 0.2, 10.0, 0));
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 1);
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 2);
        run(&mut g, 0.0, 30.0, 0);
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn warm_up_and_the_camera_pace_do_not_step_down() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 2.0, 3.0, 0));
        assert!(!run(&mut g, 0.08, 30.0, 0));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn a_warm_phone_steps_down_at_once() {
        let mut g = Governor::new(false, None);
        assert!(g.frame(1.0 / 30.0, 0.1, 1));
        assert_eq!(g.tier, 1);
        assert!(g.frame(1.0 / 30.0, 0.1, 2));
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn lower_tiers_cost_less_and_fit_the_pools() {
        for w in TIERS.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            assert!(
                b.render_scale <= a.render_scale
                    && b.shadows <= a.shadows
                    && b.msaa <= a.msaa
                    && b.points <= a.points
            );
            assert!(
                b.crowd < a.crowd
                    && b.beams < a.beams
                    && b.sparks < a.sparks
                    && b.bolts < a.bolts
                    && b.steam < a.steam
            );
        }
        assert!(TIERS.iter().all(|t| t.crowd <= MAX_CROWD
            && t.beams <= MAX_BEAMS
            && t.bolts <= MAX_BOLTS
            && t.panels <= MAX_PANELS
            && t.sparks <= MAX_SPARKS
            && t.steam <= MAX_STEAM));
        // The phone tiers draw no shadow map and no point light.
        assert!(TIERS[1..].iter().all(|t| t.shadows == 0 && t.points == 0));
    }
}
