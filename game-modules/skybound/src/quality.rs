//! Quality tiers, and the governor that picks one by itself.
//!
//! The first phone run (Galaxy S21 FE, Adreno 660, DeX on a TV, autoplay)
//! rendered 23-26 fps at render scale 0.75 with the clouds at 0.375 and 48
//! steps, and warmed up quickly. The clouds' raymarch is most of the GPU
//! time, so the tiers mostly trade cloud cost; the rest of the scene gets
//! cheaper too (render scale, aurora, ribbons, streaks).
//!
//! Expected GPU cost per pass on Adreno 660 at a 1080p TV (estimates: per
//! pixel work times pixels, scaled by the S21 FE's first result; to be
//! confirmed on the phone):
//!
//! | pass                           | High  | Medium | Low   |
//! |--------------------------------|-------|--------|-------|
//! | 3D target (TV height x scale)  | 720p  | 648p   | 540p  |
//! | islands, sky, avatars (opaque) | 2.0   | 1.7    | 1.3   |
//! | wisps, ribbons, streaks, aurora| 1.2   | 0.8    | 0.4   |
//! | occluder view (island distance)| 0.2   | 0.1    | 0.1   |
//! | cloud raymarch                 | 9-12  | 3.0    | 1.6   |
//! | cloud history copy + composite | 0.4   | 0.3    | 0.25  |
//! | bloom, tone map, upscale/grade | 1.6   | 1.4    | 1.1   |
//! | total (ms)                     | ~16   | ~7.5   | ~5    |
//!
//! The raymarch's cost is pixels x steps x texture taps: High is 480x270
//! x 48 steps x up to ~36 taps a cloudy step; Medium 320x180 (0.25 of the
//! 3D target) x 32 steps with 2 light taps and no occlusion taps (~14);
//! Low the same at 24 steps, no detail erosion and a shorter march. The
//! history (temporal accumulation) hides the fewer steps; the lower tiers
//! lean on it more (a smaller weight for each new frame).

/// One quality tier's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    /// The 3D target's scale (of the TV).
    pub render_scale: f32,
    /// The cloud views' scale (of the 3D target), and the occluder view's.
    pub cloud_scale: f32,
    pub occluder_scale: f32,
    pub steps: f32,
    /// A new frame's weight in the accumulated clouds.
    pub history_blend: f32,
    /// The raymarch's switches: light taps, sky occlusion, detail
    /// erosion, the longest march (m).
    pub light_taps: f32,
    pub occlusion: bool,
    pub detail: bool,
    pub march: f32,
    /// Aurora curtains drawn (of 3) and their strength.
    pub aurora: usize,
    pub aurora_strength: f32,
    pub ribbon_points: usize,
    pub streaks: bool,
}

pub const TIERS: [Tier; 3] = [
    Tier {
        name: "high",
        render_scale: 0.667,
        cloud_scale: 0.375,
        occluder_scale: 0.375,
        steps: 48.0,
        history_blend: 0.18,
        light_taps: 4.0,
        occlusion: true,
        detail: true,
        march: 6000.0,
        aurora: 3,
        aurora_strength: 0.55,
        ribbon_points: 40,
        streaks: true,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        cloud_scale: 0.25,
        occluder_scale: 0.125,
        steps: 32.0,
        history_blend: 0.12,
        light_taps: 2.0,
        occlusion: false,
        detail: true,
        march: 4500.0,
        aurora: 2,
        aurora_strength: 0.5,
        ribbon_points: 28,
        streaks: true,
    },
    Tier {
        name: "low",
        render_scale: 0.5,
        cloud_scale: 0.25,
        occluder_scale: 0.125,
        steps: 24.0,
        history_blend: 0.1,
        light_taps: 2.0,
        occlusion: false,
        detail: false,
        march: 3500.0,
        aurora: 1,
        aurora_strength: 0.45,
        ribbon_points: 18,
        streaks: false,
    },
];

/// Watches the core's frame load and steps the quality down (never up: no
/// flicker between tiers). The phone starts at Low (the S21 FE missed
/// frames at Medium: 24-27 fps, load up to 0.57; at Low it held 30 fps
/// with no late frames), a desktop at High.
#[derive(Clone, Debug)]
pub struct Governor {
    pub tier: usize,
    /// Pinned by the start option quality=0..2.
    pinned: bool,
    /// Seconds to ignore after a change (shader warm-up, streaming).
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
        run(&mut g, 0.0, 20.0, 0);
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn the_phones_camera_pace_alone_does_not_step_down() {
        // A steady 28-30 fps at the camera's pace, a late frame now and
        // then (the S21 FE case), and an older core (0).
        let mut g = Governor::new(false, None);
        assert!(!run(&mut g, 0.08, 30.0, 0));
        assert!(!run(&mut g, 0.0, 30.0, 0));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn the_first_seconds_do_not_count() {
        let mut g = Governor::new(false, None);
        // Shader warm-up: slow, but within the settle time.
        assert!(!run(&mut g, 2.0, 3.0, 0));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn a_warm_phone_steps_down_at_once() {
        let mut g = Governor::new(false, None);
        assert!(g.frame(1.0 / 60.0, 0.2, 2));
        assert_eq!(g.tier, 2);
    }

    #[test]
    fn a_pinned_tier_stays() {
        let mut g = Governor::new(true, Some(0));
        assert!(!run(&mut g, 2.0, 20.0, 2));
        assert_eq!(g.tier, 0);
    }

    #[test]
    fn lower_tiers_cost_less() {
        let cost = |t: &Tier| {
            t.cloud_scale
                * t.cloud_scale
                * t.steps
                * (4.0 + t.light_taps + if t.occlusion { 2.0 } else { 0.0 })
        };
        for w in TIERS.windows(2) {
            assert!(cost(&w[1]) < cost(&w[0]) && w[1].render_scale <= w[0].render_scale);
        }
    }
}
