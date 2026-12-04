//! Quality tiers, and the governor that picks one by itself (Lily Hop's
//! scheme, with this game's knobs).
//!
//! Number Garden's scene is light (a sky, a meadow, the garden plots, the
//! players and a buddy each, a few answer bubbles), so the tiers trade:
//! - the 3D render scale and MSAA,
//! - the sun's shadow (one cascade, or none),
//! - how many wild flowers dot the meadow,
//! - the petals in a celebration burst.
//!
//! The phone starts at Low (the S21 FE renders camera-paced at ~30 fps and
//! warms quickly; the other 3D games settled there), a desktop at High.
//! Sustained frame load steps down, never up (no flicker).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    pub render_scale: f32,
    pub msaa: u8,
    pub shadows: u8,
    pub shadow_distance: f32,
    /// The share of the meadow's wild flowers drawn.
    pub flowers: f32,
    /// Petals in a celebration burst.
    pub petals: usize,
}

pub const TIERS: [Tier; 4] = [
    Tier {
        name: "high",
        render_scale: 0.0,
        msaa: 4,
        shadows: 1,
        shadow_distance: 24.0,
        flowers: 1.0,
        petals: 24,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        msaa: 2,
        shadows: 1,
        shadow_distance: 18.0,
        flowers: 0.75,
        petals: 20,
    },
    Tier {
        name: "low",
        render_scale: 0.55,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        flowers: 0.55,
        petals: 16,
    },
    Tier {
        name: "lowest",
        render_scale: 0.5,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        flowers: 0.35,
        petals: 12,
    },
];

/// The phone's first tier.
const PHONE_START: usize = 2;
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
            .unwrap_or(if phone { PHONE_START } else { 0 })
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
        let floor = match thermal {
            0 => 0,
            1 => PHONE_START,
            _ => TIERS.len() - 1,
        };
        if self.tier < floor {
            self.tier = floor;
            self.settle = SETTLE;
            self.sum = 0.0;
            self.load = 0.0;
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
            self.tier += 1;
            self.settle = SETTLE;
            return true;
        }
        false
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
    fn the_phone_starts_low_steps_down_on_load_and_never_up() {
        assert_eq!(Governor::new(true, None).tier().name, "low");
        let mut g = Governor::new(false, None);
        assert_eq!(g.tier().name, "high");
        assert!(!run(&mut g, 0.2, 20.0, 0));
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 1);
        assert!(!run(&mut g, 0.0, 60.0, 0));
        assert_eq!(g.tier, 1);
        // Heat drops at once; a pinned tier holds.
        assert!(g.frame(1.0 / 30.0, 0.0, 2));
        assert_eq!(g.tier().name, "lowest");
        let mut p = Governor::new(false, Some(0));
        assert!(!run(&mut p, 1.0, 20.0, 2));
    }

    #[test]
    fn lower_tiers_cost_less() {
        for w in TIERS.windows(2) {
            assert!(
                w[1].msaa <= w[0].msaa
                    && w[1].shadows <= w[0].shadows
                    && w[1].flowers <= w[0].flowers
                    && w[1].petals <= w[0].petals
            );
        }
    }
}
