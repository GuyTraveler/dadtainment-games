//! Quality tiers, and the governor that picks one by itself (the other 3D
//! games' governor: Skybound's, Mech City's, Lost Temple's).
//!
//! Happy Camper's cost is spread thin (Holiday Cheer's tiers): the camp
//! and the river's banks (pines, rocks), the water shader over much of the
//! picture, the foam and flames (overdraw of small blended quads). There
//! is no expensive pass (no mirror: the banks' reflections are baked into
//! the water's vertex colours), so the tiers trade:
//! - the 3D render scale and MSAA,
//! - the sun's shadow (desktop only: the phones keep real-time shadows
//!   off, the occlusion is baked into the vertex colours),
//! - real point lights (the fire's light: none on the lowest tier, where
//!   the fire's glow is emissive and blooms),
//! - how many sparks and embers fly, how far the river's far pines reach,
//!   the forest's density.
//!
//! The phone starts at Low (the S21 FE and the S10e render camera-paced at
//! ~30 fps; Low is sized for the S10e's Adreno 640), a desktop at High.
//! Sustained frame load steps down, never up (no flicker). Split screen
//! draws the scene twice, so it caps the tier at Low unless pinned.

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
    /// Real warm point lights (the fire's).
    pub lamps: usize,
    /// The share of sparks and embers that fly (0..1).
    pub flakes: f32,
    /// The river's banks show their pines this far ahead (m).
    pub glint_reach: f32,
    /// The share of the forest drawn (0..1).
    pub forest: f32,
    pub bloom: f32,
}

pub const TIERS: [Tier; 4] = [
    Tier {
        name: "high",
        render_scale: 0.0,
        msaa: 4,
        shadows: 2,
        shadow_distance: 45.0,
        lamps: 2,
        flakes: 1.0,
        glint_reach: 160.0,
        forest: 1.0,
        bloom: 0.16,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        msaa: 2,
        shadows: 0,
        shadow_distance: 0.0,
        lamps: 2,
        flakes: 0.8,
        glint_reach: 130.0,
        forest: 0.9,
        bloom: 0.15,
    },
    Tier {
        name: "low",
        render_scale: 0.55,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        lamps: 1,
        flakes: 0.6,
        glint_reach: 110.0,
        forest: 0.75,
        bloom: 0.14,
    },
    Tier {
        name: "lowest",
        render_scale: 0.5,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        lamps: 0,
        flakes: 0.4,
        glint_reach: 90.0,
        forest: 0.55,
        bloom: 0.12,
    },
];

/// The phone's starting tier.
pub const PHONE_TIER: usize = 2;
/// The best tier while the screen is split (the scene drawn twice).
pub const SPLIT_TIER: usize = 2;

/// Step down when the core's frame load (the share of frames that missed
/// its pacing deadline) averages above this over a window. Not fps: the
/// phone paces frames to its camera (~30 fps) however light the frame.
const MAX_LOAD: f32 = 0.5;
const WINDOW: f32 = 3.0;
const SETTLE: f32 = 4.0;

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
            .unwrap_or(if phone { PHONE_TIER } else { 0 })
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
        // A warm phone goes to Low at once, a hot one to Lowest.
        let floor = match thermal {
            0 => 0,
            1 => PHONE_TIER,
            _ => TIERS.len() - 1,
        };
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

    /// Split screen draws the village twice: at most Low while split (a
    /// pinned tier stays). Returns true when the tier changed. Never back
    /// up afterwards (no flicker).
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
    fn the_phone_starts_at_low_and_a_desktop_at_high() {
        assert_eq!(Governor::new(true, None).tier().name, "low");
        assert_eq!(Governor::new(false, None).tier().name, "high");
    }

    #[test]
    fn phone_tiers_keep_shadows_off_and_lamps_few() {
        for t in &TIERS[1..] {
            assert_eq!(t.shadows, 0, "{}", t.name);
            assert!(t.lamps <= 2, "{}", t.name);
        }
        assert!(TIERS[PHONE_TIER].lamps <= 1);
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
    fn warm_steps_down_at_once_and_a_pinned_tier_stays() {
        let mut g = Governor::new(false, None);
        assert!(g.frame(1.0 / 30.0, 0.0, 1));
        assert_eq!(g.tier().name, "low");
        assert!(g.frame(1.0 / 30.0, 0.0, 2));
        assert_eq!(g.tier().name, "lowest");
        let mut p = Governor::new(true, Some(0));
        assert!(!run(&mut p, 2.0, 20.0, 2));
        assert_eq!(p.tier, 0);
    }

    #[test]
    fn split_screen_caps_the_tier() {
        let mut g = Governor::new(false, None);
        assert!(g.split());
        assert_eq!(g.tier, SPLIT_TIER);
        assert!(!g.split());
    }

    #[test]
    fn lower_tiers_cost_less() {
        for w in TIERS.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            assert!(b.msaa <= a.msaa && b.shadows <= a.shadows && b.lamps <= a.lamps);
            assert!(b.flakes < a.flakes && b.glint_reach < a.glint_reach && b.forest < a.forest);
            assert!(a.render_scale == 0.0 || b.render_scale <= a.render_scale);
        }
    }
}
