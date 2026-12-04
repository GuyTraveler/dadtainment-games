//! Quality tiers, and the governor that picks one by itself (Lily Hop's,
//! Mech City's and Skybound's scheme, with this game's knobs).
//!
//! Sky Show's cost is the water's mirror (a second, smaller view of what
//! reflects: the sky, the far shore, the town and the fireworks), the
//! fireworks' sprites (stars, sparks and smoke, all drawn additively, twice
//! with the mirror) and the trees. So the tiers trade:
//! - the 3D render scale and MSAA,
//! - the mirror view's size (none at the lowest: the water then shows the
//!   bursts as coloured glints on its ripples, from its own shader),
//! - the stars per shell and the smoke puffs per shell,
//! - how many trees stand on the shores.
//!
//! The phone starts at Low (the S21 FE renders camera-paced at ~30 fps and
//! warms quickly; the other 3D games settled there), a desktop at High.
//! Sustained frame load steps down, never up (no flicker).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    pub render_scale: f32,
    pub msaa: u8,
    /// The mirror view's scale of the 3D target (0: no mirror view).
    pub mirror: f32,
    /// Stars and smoke puffs in each shell.
    pub stars: u32,
    pub smoke: u32,
    /// The share of the trees drawn.
    pub trees: f32,
}

pub const TIERS: [Tier; 4] = [
    Tier {
        name: "high",
        render_scale: 0.0,
        msaa: 4,
        mirror: 0.5,
        stars: 260,
        smoke: 8,
        trees: 1.0,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        msaa: 2,
        mirror: 0.4,
        stars: 200,
        smoke: 6,
        trees: 0.75,
    },
    Tier {
        name: "low",
        render_scale: 0.55,
        msaa: 1,
        mirror: 0.33,
        stars: 150,
        smoke: 4,
        trees: 0.55,
    },
    Tier {
        name: "lowest",
        render_scale: 0.5,
        msaa: 1,
        mirror: 0.0,
        stars: 110,
        smoke: 2,
        trees: 0.4,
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

    /// A new scene: give it a moment before judging its frames.
    pub fn settle(&mut self) {
        self.settle = SETTLE;
        self.sum = 0.0;
        self.load = 0.0;
    }

    /// One frame: its dt, the core's frame load (0 from an older core) and
    /// the thermal level. Returns true when the tier changed (apply it).
    pub fn frame(&mut self, dt: f32, load: f32, thermal: u8) -> bool {
        if self.pinned {
            return false;
        }
        // A warm phone goes down at once (and stays there): warm to Low,
        // hot to the lowest.
        let floor = match thermal {
            0 => 0,
            1 => PHONE_START,
            _ => TIERS.len() - 1,
        };
        if self.tier < floor {
            self.tier = floor;
            self.settle();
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
            self.settle();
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
    fn the_phone_starts_low_and_the_desktop_high() {
        assert_eq!(Governor::new(true, None).tier().name, "low");
        assert_eq!(Governor::new(false, None).tier().name, "high");
        assert_eq!(Governor::new(false, Some(3)).tier().name, "lowest");
    }

    #[test]
    fn it_steps_down_on_sustained_load_and_never_up() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 0.2, 20.0, 0));
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 1);
        assert!(!run(&mut g, 0.0, 60.0, 0));
        assert_eq!(g.tier, 1);
        // A short spike is not enough.
        assert!(!run(&mut g, 1.0, 1.0, 0));
        assert!(!run(&mut g, 0.0, 10.0, 0));
        assert_eq!(g.tier, 1);
    }

    #[test]
    fn heat_steps_down_at_once_and_a_pin_holds() {
        let mut g = Governor::new(false, None);
        assert!(g.frame(1.0 / 30.0, 0.0, 1));
        assert_eq!(g.tier().name, "low");
        assert!(g.frame(1.0 / 30.0, 0.0, 2));
        assert_eq!(g.tier().name, "lowest");
        let mut p = Governor::new(false, Some(0));
        assert!(!run(&mut p, 1.0, 20.0, 2));
        assert_eq!(p.tier, 0);
    }

    #[test]
    fn lower_tiers_cost_less() {
        for w in TIERS.windows(2) {
            assert!(
                w[1].mirror <= w[0].mirror
                    && w[1].stars <= w[0].stars
                    && w[1].smoke <= w[0].smoke
                    && w[1].trees <= w[0].trees
                    && w[1].msaa <= w[0].msaa
            );
        }
        assert_eq!(TIERS[TIERS.len() - 1].mirror, 0.0);
    }
}
