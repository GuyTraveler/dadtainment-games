//! Quality tiers, and the governor that picks one by itself (the same
//! governor as Mech City's quality.rs, with this game's knobs).
//!
//! The lounge is a cheap scene: two lanes and their pins, a room, a
//! table, one avatar a player. The costs are the post (bloom), MSAA, the
//! sun's shadow map, the lamps' point lights, and extra views: the pin
//! close-up is a second (or third) camera, and table tennis for two draws
//! the room twice. So the tiers trade:
//! - the 3D render scale and MSAA,
//! - the sun's shadow (High only: the phones never draw a shadow map; the
//!   avatars keep their contact blob, the pins a baked dark ring),
//! - the lamps' point lights (High only; the lamps glow by emission on
//!   every tier),
//! - how many pin close-ups may show at once (each one is a view),
//! - bloom.
//!
//! A phone starts at Medium, a desktop at High. Sustained frame load steps
//! down, never up (no flicker). Split screen draws the room twice: Medium
//! at most on a desktop, Low on a phone.

/// One quality tier's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    pub render_scale: f32,
    pub msaa: u8,
    /// The sun's shadow cascades (0: none) and how far they reach (m).
    pub shadows: u8,
    pub shadow_distance: f32,
    /// Warm point lights under the lamps (0 on the phone tiers).
    pub points: usize,
    /// Pin close-ups showing at once (each is another view of the scene).
    pub insets: usize,
    pub bloom: f32,
}

pub const TIERS: [Tier; 3] = [
    Tier {
        name: "high",
        render_scale: 0.75,
        msaa: 4,
        shadows: 1,
        shadow_distance: 30.0,
        points: 2,
        insets: 2,
        bloom: 0.22,
    },
    Tier {
        name: "medium",
        render_scale: 0.667,
        msaa: 2,
        shadows: 0,
        shadow_distance: 0.0,
        points: 0,
        insets: 1,
        bloom: 0.18,
    },
    Tier {
        name: "low",
        render_scale: 0.55,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        points: 0,
        insets: 1,
        bloom: 0.12,
    },
];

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

    /// Split screen draws the room twice: at most Medium on a desktop and
    /// Low on a phone while split (a pinned tier stays). Returns true when
    /// the tier changed. Never back up afterwards (no flicker).
    pub fn split(&mut self) -> bool {
        let cap = if self.phone { 2 } else { 1 };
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
    fn the_phone_starts_without_shadows_or_point_lights() {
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
    fn sustained_load_steps_down_and_never_up() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 0.2, 10.0, 0));
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 1);
        run(&mut g, 0.0, 30.0, 0);
        assert_eq!(g.tier, 1);
    }

    #[test]
    fn a_warm_phone_steps_down_at_once() {
        let mut g = Governor::new(false, None);
        assert!(g.frame(1.0 / 30.0, 0.1, 2));
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn lower_tiers_cost_less() {
        for w in TIERS.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            assert!(
                b.render_scale <= a.render_scale
                    && b.shadows <= a.shadows
                    && b.msaa <= a.msaa
                    && b.points <= a.points
                    && b.insets <= a.insets
            );
        }
        assert!(
            TIERS[1..]
                .iter()
                .all(|t| t.shadows == 0 && t.points == 0 && t.insets <= 1)
        );
    }
}
