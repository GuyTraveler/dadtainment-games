//! Quality tiers, and the governor that picks one by itself (Skybound's
//! rules, kept as a copy: the phone starts at Low, a desktop at High; it
//! steps down when the core's frame load stays high, at once on a warm
//! phone, and never steps back up, so nothing flickers).
//!
//! The cost of this game is the animals' fur: each furry part is drawn
//! once per shell, alpha-tested, close to the camera (the animal fills
//! most of the screen). The shells are built once at the start (`SHELLS`
//! of them, `Tier::shells` on a phone) and a tier draws its share; the
//! rest collapse to nothing in the vertex shader.
//!
//! Estimated per frame on the S21 FE (Adreno 660) at a 1080p TV, one
//! animal filling ~60% of the screen (two: the same pixels, each smaller):
//!
//! | pass                          | High  | Medium | Low   |
//! |-------------------------------|-------|--------|-------|
//! | 3D target                     | 720p  | 648p   | 540p  |
//! | the set (opaque, few tris)    | 0.5   | 0.4    | 0.3   |
//! | fur skin + shells (overdraw)  | 6.5   | 3.8    | 2.2   |
//! | eyes, noses, effects          | 0.4   | 0.3    | 0.3   |
//! | bloom, tone map, upscale      | 1.6   | 1.4    | 1.1   |
//! | total (ms)                    | ~9    | ~6     | ~4    |
//!
//! The Cosy look (cosy.rs) has no fur, lights or bloom: each animal is
//! one opaque toon pass (~6-12k triangles) plus its outline's hull (the
//! same again, unlit, mostly hidden by depth), each set three merged
//! meshes. It spends part of the saving on a sharper target and 2x MSAA
//! so the outlines stay smooth and steady (estimates, to be measured):
//!
//! | pass                          | High  | Medium | Low   |
//! |-------------------------------|-------|--------|-------|
//! | 3D target, MSAA               | 720p 4x | 720p 2x | 648p 2x |
//! | the set (flat, toon)          | 0.3   | 0.3    | 0.25  |
//! | animals + hulls               | 0.6   | 0.5    | 0.45  |
//! | tone map (none), upscale      | 1.0   | 0.9    | 0.8   |
//! | total (ms)                    | ~2.5  | ~2     | ~1.6  |

/// One quality tier's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    /// The 3D target's scale (of the TV).
    pub render_scale: f32,
    pub msaa: u8,
    /// Fur shells drawn (over the skin).
    pub shells: u32,
    pub bloom: f32,
    /// The Cosy look's 3D scale and MSAA: no fur, no bloom, no lights, so
    /// it affords a sharper target and smooth outlines (steady edges).
    pub cosy_scale: f32,
    pub cosy_msaa: u8,
}

pub const TIERS: [Tier; 3] = [
    Tier {
        name: "high",
        render_scale: 0.75,
        msaa: 4,
        shells: 12,
        bloom: 0.06,
        cosy_scale: 0.75,
        cosy_msaa: 4,
    },
    Tier {
        name: "medium",
        render_scale: 0.667,
        msaa: 1,
        shells: 7,
        bloom: 0.05,
        cosy_scale: 0.667,
        cosy_msaa: 2,
    },
    Tier {
        name: "low",
        render_scale: 0.5,
        msaa: 1,
        shells: 4,
        bloom: 0.0,
        cosy_scale: 0.6,
        cosy_msaa: 2,
    },
];

/// The shells built into the meshes: all a desktop draws; a phone builds
/// only what its Medium tier draws (it never goes up).
pub fn shells_built(phone: bool) -> u32 {
    if phone {
        TIERS[1].shells
    } else {
        TIERS[0].shells
    }
}

/// Step down when the core's frame load averages above this over a
/// window (half the frames late).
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

    /// One frame: its dt, the core's frame load and the thermal level.
    /// True when the tier changed (apply it).
    pub fn frame(&mut self, dt: f32, load: f32, thermal: u8) -> bool {
        if self.pinned {
            return false;
        }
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

    /// Ignore the next seconds (a new scene: shader warm-up).
    pub fn settle(&mut self) {
        self.settle = SETTLE;
        self.sum = 0.0;
        self.load = 0.0;
    }

    fn step_to(&mut self, tier: usize) {
        self.tier = tier;
        self.settle();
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
    fn sustained_load_steps_down_and_never_up() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 0.2, 10.0, 0));
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier, 1);
        run(&mut g, 0.0, 20.0, 0);
        assert_eq!(g.tier, 1);
    }

    #[test]
    fn a_warm_phone_steps_down_at_once() {
        let mut g = Governor::new(false, None);
        assert!(g.frame(1.0 / 60.0, 0.2, 2));
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn lower_tiers_cost_less_and_the_phone_builds_enough() {
        for w in TIERS.windows(2) {
            assert!(w[1].shells < w[0].shells && w[1].render_scale <= w[0].render_scale);
        }
        assert!(shells_built(true) >= TIERS[1].shells && shells_built(false) >= TIERS[0].shells);
    }
}
