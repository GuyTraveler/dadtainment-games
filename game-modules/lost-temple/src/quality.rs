//! Quality tiers, and the governor that picks one by itself (the same
//! scheme as Skybound's).
//!
//! The run's cost is mostly triangles (plants, stone, crowns) and
//! fill-rate (the 3D target's size and its anti-aliasing), so a tier sets
//! the render scale, MSAA and how far out the detailed art reaches. The
//! phone starts at Low. The governor steps down at once on the core's
//! frame load or the phone's heat, and back up only slowly (2026-11-15):
//!
//! - **Warm** (ThermalGuard level 1) steps one tier below the phone's
//!   start (Lowest), not to it: the start tier is where the phone already
//!   is, so "warm to Low" changed nothing, and the S21 FE climbed on from
//!   level 1 to the "cooling down" pause.
//! - **Back up:** one tier after UP_AFTER of a cool phone (level 0) and no
//!   late frames, never above the start; each step down that follows a
//!   step up doubles that wait (up to UP_MAX), so a phone on the edge
//!   settles on the lower tier instead of flipping. Before, one moment of
//!   load (a split screen, a shader warming up) kept the lowest tier for
//!   the rest of the session (the S10e: 3.5 minutes in).

/// One quality tier's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    /// The 3D target's scale of the TV (0: the core's default).
    pub render_scale: f32,
    pub msaa: u8,
    /// The level-of-detail distances' scale (world.rs).
    pub lod: f32,
    /// Torches lit in the temple at once (temple3d.rs).
    pub torches: usize,
    /// The sun's shadow map (world.rs). The phone tiers draw none: the
    /// scenery's contact shadows are baked into the ground instead, the
    /// avatars keep their contact shadows, the moving set pieces have soft
    /// blobs (props.rs). (11-18: the S10e's GPU at 99-100%, sun shadows the
    /// biggest single cost left on the phone tiers.)
    pub shadows: bool,
}

pub const TIERS: [Tier; 4] = [
    Tier {
        name: "high",
        render_scale: 0.0,
        msaa: 4,
        lod: 1.0,
        torches: 6,
        shadows: true,
    },
    Tier {
        name: "medium",
        render_scale: 0.75,
        msaa: 4,
        lod: 0.9,
        torches: 5,
        shadows: true,
    },
    Tier {
        name: "low",
        render_scale: 0.62,
        msaa: 2,
        lod: 0.8,
        torches: 4,
        shadows: false,
    },
    Tier {
        name: "lowest",
        render_scale: 0.5,
        msaa: 1,
        lod: 0.65,
        torches: 3,
        shadows: false,
    },
];

/// The phone's starting tier.
const PHONE_START: usize = 2;

/// Watches the core's frame load and the phone's heat and steps the
/// quality down.
#[derive(Clone, Debug)]
pub struct Governor {
    pub tier: usize,
    /// The device's starting tier: never stepped above.
    start: usize,
    /// Pinned by the start option quality=0..3.
    pinned: bool,
    /// Seconds to ignore after a change (shader warm-up, a new scene).
    settle: f32,
    /// The window so far: seconds, and load x seconds.
    sum: f32,
    load: f32,
    /// Seconds cool and on time in a row (stepping back up), the wait for
    /// the next step up, and whether the last change was a step up.
    cool_for: f32,
    up_wait: f32,
    stepped_up: bool,
}

/// Step down when the core's frame load (`ctx.frame_load()`: the share of
/// frames that missed its pacing deadline) averages above this over a
/// window: half the frames late. Not fps: the phone paces frames to its
/// camera (~30 fps) however light the frame.
const MAX_LOAD: f32 = 0.5;
const WINDOW: f32 = 3.0;
const SETTLE: f32 = 4.0;
/// Back up one tier after this long cool (ThermalGuard level 0) with a
/// window's load at most UP_LOAD; each step down after a step up doubles
/// the wait, up to UP_MAX.
const UP_AFTER: f32 = 300.0;
const UP_MAX: f32 = 1800.0;
const UP_LOAD: f32 = 0.05;

impl Governor {
    pub fn new(phone: bool, pinned: Option<usize>) -> Governor {
        let start = if phone { PHONE_START } else { 0 };
        let tier = pinned.unwrap_or(start).min(TIERS.len() - 1);
        Governor {
            tier,
            start,
            pinned: pinned.is_some(),
            settle: SETTLE,
            sum: 0.0,
            load: 0.0,
            cool_for: 0.0,
            up_wait: UP_AFTER,
            stepped_up: false,
        }
    }

    pub fn tier(&self) -> Tier {
        TIERS[self.tier]
    }

    /// A new scene (the temple's inside, a new region): the first seconds
    /// don't count (shaders warm up).
    pub fn settle(&mut self) {
        self.settle = SETTLE;
        self.sum = 0.0;
        self.load = 0.0;
    }

    /// One frame: its dt, the core's frame load (0: an older core, no
    /// signal: only heat steps down) and the thermal level (0 normal, 1
    /// warm, 2 hot). True when the tier changed (apply it).
    pub fn frame(&mut self, dt: f32, load: f32, thermal: u8) -> bool {
        if self.pinned {
            return false;
        }
        // A warm phone goes down at once: one tier below its start (the
        // start is where it already is), hot to Lowest.
        let last = TIERS.len() - 1;
        let floor = match thermal {
            0 => 0,
            1 => (self.start + 1).max(PHONE_START).min(last),
            _ => last,
        };
        if thermal > 0 {
            self.cool_for = 0.0;
        }
        if self.tier < floor {
            self.step_down(floor);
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
        let window = self.sum;
        self.sum = 0.0;
        self.load = 0.0;
        if mean > MAX_LOAD && self.tier < last {
            self.step_down(self.tier + 1);
            return true;
        }
        // Cool and on time: back up, slowly.
        if thermal == 0 && mean <= UP_LOAD {
            self.cool_for += window;
        } else {
            self.cool_for = 0.0;
        }
        if self.tier > self.start && self.cool_for >= self.up_wait {
            self.tier -= 1;
            self.stepped_up = true;
            self.cool_for = 0.0;
            self.settle();
            return true;
        }
        false
    }

    fn step_down(&mut self, tier: usize) {
        if self.stepped_up {
            self.up_wait = (self.up_wait * 2.0).min(UP_MAX);
            self.stepped_up = false;
        }
        self.cool_for = 0.0;
        self.tier = tier;
        self.settle();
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
    fn sustained_load_steps_down_once_per_window_and_not_straight_back_up() {
        let mut g = Governor::new(true, None);
        assert!(!run(&mut g, 0.2, 10.0, 0));
        assert!(run(&mut g, 0.8, 8.0, 0));
        assert_eq!(g.tier().name, "lowest");
        run(&mut g, 0.0, 20.0, 0);
        assert_eq!(g.tier().name, "lowest");
        // There's no lower: it stays.
        assert!(!run(&mut g, 0.9, 20.0, 0));
    }

    #[test]
    fn a_cool_phone_on_time_steps_back_up_slowly_and_never_above_its_start() {
        let mut g = Governor::new(true, None);
        run(&mut g, 0.9, 8.0, 0);
        assert_eq!(g.tier().name, "lowest");
        // Five minutes cool and on time: back to Low, and no higher.
        run(&mut g, 0.0, 290.0, 0);
        assert_eq!(g.tier().name, "lowest");
        assert!(run(&mut g, 0.0, 20.0, 0));
        assert_eq!(g.tier().name, "low");
        run(&mut g, 0.0, 900.0, 0);
        assert_eq!(g.tier().name, "low");
        // Late again: down, and the next step up waits twice as long.
        run(&mut g, 0.9, 8.0, 0);
        assert_eq!(g.tier().name, "lowest");
        run(&mut g, 0.0, 400.0, 0);
        assert_eq!(g.tier().name, "lowest", "the wait doubled to 10 minutes");
        run(&mut g, 0.0, 230.0, 0);
        assert_eq!(g.tier().name, "low");
    }

    #[test]
    fn warm_or_late_moments_restart_the_wait() {
        let mut g = Governor::new(true, None);
        run(&mut g, 0.9, 8.0, 0);
        run(&mut g, 0.0, 200.0, 0);
        // A warm spell and a few late frames: the five minutes start again.
        run(&mut g, 0.0, 10.0, 1);
        run(&mut g, 0.0, 200.0, 0);
        run(&mut g, 0.3, 3.0, 0);
        run(&mut g, 0.0, 200.0, 0);
        assert_eq!(g.tier().name, "lowest");
        run(&mut g, 0.0, 120.0, 0);
        assert_eq!(g.tier().name, "low");
    }

    #[test]
    fn the_phones_camera_pace_alone_does_not_step_down() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 0.08, 30.0, 0));
        assert!(!run(&mut g, 0.0, 30.0, 0));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn the_first_seconds_of_a_new_scene_do_not_count() {
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 2.0, 3.0, 0));
        g.settle();
        assert!(!run(&mut g, 2.0, 3.0, 0));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn a_warm_phone_steps_down_at_once() {
        let mut g = Governor::new(false, None);
        assert!(g.frame(1.0 / 60.0, 0.2, 1));
        assert_eq!(g.tier().name, "low");
        assert!(g.frame(1.0 / 60.0, 0.2, 2));
        assert_eq!(g.tier().name, "lowest");
        // A phone already starts at Low: warm takes it one lower, so warm
        // changes something before the "cooling down" pause.
        let mut p = Governor::new(true, None);
        assert!(p.frame(1.0 / 30.0, 0.0, 1));
        assert_eq!(p.tier().name, "lowest");
    }

    #[test]
    fn a_pinned_tier_stays() {
        let mut g = Governor::new(true, Some(0));
        assert!(!run(&mut g, 2.0, 20.0, 2));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn lower_tiers_cost_less() {
        for w in TIERS.windows(2) {
            let scale = |t: &Tier| {
                if t.render_scale == 0.0 {
                    1.0
                } else {
                    t.render_scale
                }
            };
            assert!(
                scale(&w[1]) < scale(&w[0])
                    && w[1].msaa <= w[0].msaa
                    && w[1].lod < w[0].lod
                    && w[1].torches <= w[0].torches
            );
        }
    }

    /// The phone starts on a tier with no shadow map, and every tier the
    /// governor can step a phone to draws none either.
    #[test]
    fn the_phone_tiers_draw_no_shadow_map() {
        let phone = Governor::new(true, None);
        assert!(!phone.tier().shadows);
        assert!(TIERS[PHONE_START..].iter().all(|t| !t.shadows));
        assert!(
            Governor::new(false, None).tier().shadows,
            "the desktop keeps its sun shadows"
        );
    }
}
