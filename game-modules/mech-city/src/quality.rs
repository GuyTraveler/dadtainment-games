//! Quality tiers, and the governor that picks one by itself (Skybound's,
//! quality.rs there, with this game's knobs).
//!
//! Mech City's cost is the city, not one expensive pass: building floors
//! (one draw each near the camera, a whole-building stand-in far away), the
//! debris and dust pools (one instanced draw each, overdraw from dust), and
//! the sun's shadow. So the tiers trade:
//! - the 3D render scale,
//! - the sun's shadow (one cascade, or none),
//! - how far buildings keep their per-floor detail (beyond: a stand-in),
//! - how many debris pieces and dust puffs can be live at once.
//!
//! The phone starts at Low (the S21 FE renders camera-paced at ~30 fps and
//! warms quickly; Skybound and Lost Temple both settled there), a desktop
//! at High. Sustained frame load steps down, never up (no flicker).

/// One quality tier's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    /// The 3D target's scale (of the TV).
    pub render_scale: f32,
    pub msaa: u8,
    /// The sun's shadow cascades (0: none) and how far they reach (m).
    pub shadows: u8,
    pub shadow_distance: f32,
    /// Buildings within this distance of the camera's focus are drawn
    /// floor by floor; beyond, one stand-in mesh each (a single draw).
    pub detail_distance: f32,
    /// Live debris pieces and dust puffs at most (the pools' caps).
    pub debris: usize,
    pub dust: usize,
    /// Debris pieces thrown by one hit (scaled by the hit's strength).
    pub burst: usize,
}

pub const TIERS: [Tier; 3] = [
    Tier {
        name: "high",
        render_scale: 0.667,
        msaa: 4,
        shadows: 1,
        shadow_distance: 140.0,
        detail_distance: 150.0,
        debris: 160,
        dust: 48,
        burst: 14,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        msaa: 2,
        shadows: 1,
        shadow_distance: 100.0,
        detail_distance: 110.0,
        debris: 110,
        dust: 32,
        burst: 10,
    },
    Tier {
        name: "low",
        render_scale: 0.5,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        detail_distance: 80.0,
        debris: 64,
        dust: 20,
        burst: 7,
    },
];

/// The largest caps (the pools are built at these sizes on the title
/// screen; lower tiers just use fewer slots).
pub const MAX_DEBRIS: usize = 160;
pub const MAX_DUST: usize = 48;

/// Step down when the core's frame load (the share of frames that missed
/// its pacing deadline) averages above this over a window. Not fps: the
/// phone paces frames to its camera (~30 fps) however light the frame.
const MAX_LOAD: f32 = 0.5;
const WINDOW: f32 = 3.0;
const SETTLE: f32 = 4.0;
/// The best tier while the screen is split (two views of the city).
pub const SPLIT_TIER: usize = 1;

#[derive(Clone, Debug)]
pub struct Governor {
    pub tier: usize,
    pinned: bool,
    settle: f32,
    sum: f32,
    load: f32,
}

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

    /// Split screen draws the city twice: at most Medium while split (a
    /// pinned tier stays). Returns true when the tier changed (apply it).
    /// Never back up afterwards (no flicker).
    pub fn split(&mut self) -> bool {
        if self.pinned || self.tier >= SPLIT_TIER {
            return false;
        }
        self.step_to(SPLIT_TIER);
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
    fn split_screen_caps_the_tier_at_medium_unless_pinned() {
        let mut g = Governor::new(false, None);
        assert!(g.split());
        assert_eq!(g.tier().name, "medium");
        assert!(!g.split());
        // The phone is already lower; a pinned tier stays.
        let mut low = Governor::new(true, None);
        assert!(!low.split());
        assert_eq!(low.tier().name, "low");
        let mut pinned = Governor::new(false, Some(0));
        assert!(!pinned.split());
        assert_eq!(pinned.tier().name, "high");
    }

    #[test]
    fn the_phone_starts_at_low_and_a_desktop_at_high() {
        assert_eq!(Governor::new(true, None).tier().name, "low");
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
        run(&mut g, 0.0, 30.0, 0);
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn the_camera_pace_alone_does_not_step_down() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 0.08, 30.0, 0));
        assert!(!run(&mut g, 0.0, 30.0, 0));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn warm_up_seconds_do_not_count() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 2.0, 3.0, 0));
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
    fn a_pinned_tier_stays() {
        let mut g = Governor::new(true, Some(0));
        assert!(!run(&mut g, 2.0, 20.0, 2));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn lower_tiers_cost_less_and_fit_the_pools() {
        for w in TIERS.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            assert!(
                b.render_scale <= a.render_scale
                    && b.shadows <= a.shadows
                    && b.detail_distance < a.detail_distance
            );
            assert!(b.debris < a.debris && b.dust < a.dust && b.msaa <= a.msaa);
        }
        assert!(
            TIERS
                .iter()
                .all(|t| t.debris <= MAX_DEBRIS && t.dust <= MAX_DUST)
        );
    }
}
