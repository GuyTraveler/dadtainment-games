//! Quality tiers, and the governor that picks one by itself (Mech City's,
//! Skybound's and Lily Hop's scheme, with this game's knobs).
//!
//! Zombie Party's cost is the wet street's reflection (a second, smaller
//! view of what shines in it: the sky, the façades' windows, the lamps and
//! string lights, the zombies, the fireworks), the moon's shadow, the party
//! lights and the ground mist. So the tiers trade:
//! - the 3D render scale and MSAA,
//! - the moon's shadow (one cascade, or none),
//! - the reflection view's size, and whether the zombies are in it (none
//!   at the lowest: the puddles then reflect the sky's colours from their
//!   shader),
//! - how many party lights are real point lights,
//! - the drifting ground mist.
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
    /// The reflection view's scale of the 3D target (0: no reflection
    /// view).
    pub mirror: f32,
    /// The zombies are drawn in the reflection too.
    pub mirror_zombies: bool,
    /// Party point lights per spot (the bulbs glow either way).
    pub lights: usize,
    /// The street lamps, party and focus lights as real point lights;
    /// otherwise the lit materials draw them themselves (world.rs `Glow`,
    /// the same light model, up to 8 a material and 3 a zombie). Bevy's
    /// clustered point lights cost the S10e ~29% of its GPU frame
    /// (measured on the phone), so the phone tiers draw Glows.
    pub real_lights: bool,
    /// Ground mist sprites round the camera.
    pub mist: u32,
    /// Without real lights: how many Glows a lit material (and a figure)
    /// draws, the strongest first (each a full light per pixel: the
    /// S10e's frame, measured 2026-11-24).
    pub glows: usize,
    pub figure_glows: usize,
}

pub const TIERS: [Tier; 4] = [
    Tier {
        name: "high",
        render_scale: 0.0,
        msaa: 4,
        shadows: 1,
        shadow_distance: 28.0,
        mirror: 0.5,
        mirror_zombies: true,
        lights: 4,
        real_lights: true,
        mist: 40,
        glows: 8,
        figure_glows: 3,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        msaa: 2,
        shadows: 1,
        shadow_distance: 20.0,
        mirror: 0.4,
        mirror_zombies: true,
        lights: 3,
        real_lights: true,
        mist: 28,
        glows: 8,
        figure_glows: 3,
    },
    Tier {
        name: "low",
        render_scale: 0.43,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        mirror: 0.33,
        mirror_zombies: false,
        lights: 2,
        real_lights: false,
        mist: 12,
        glows: 2,
        figure_glows: 1,
    },
    Tier {
        name: "lowest",
        render_scale: 0.38,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        mirror: 0.0,
        mirror_zombies: false,
        lights: 1,
        real_lights: false,
        mist: 6,
        glows: 1,
        figure_glows: 1,
    },
];

/// The phone's first tier.
pub const PHONE_START: usize = 2;
/// Step down when the core's frame load (the share of frames that missed
/// its pacing deadline) averages above this over a window. Not fps: the
/// phone paces frames to its camera (~30 fps) however light the frame.
const MAX_LOAD: f32 = 0.5;
const WINDOW: f32 = 3.0;
/// On a phone, an average under this over a window steps down too.
const MIN_PHONE_FPS: f32 = 27.0;
const SETTLE: f32 = 4.0;

#[derive(Clone, Debug)]
pub struct Governor {
    pub tier: usize,
    pinned: bool,
    /// A phone: its frame rate counts too (its frames are paced to its
    /// camera, ~30 a second; the core's frame load can read near 0 while
    /// a throttled GPU delivers 25: measured on the S10e, 2026-11-24).
    phone: bool,
    frames: u32,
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
            phone,
            frames: 0,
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
        self.frames = 0;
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
        self.frames += 1;
        self.load += load.max(0.0) * dt;
        if self.sum < WINDOW {
            return false;
        }
        let mean = self.load / self.sum;
        let fps = self.frames as f32 / self.sum;
        self.sum = 0.0;
        self.load = 0.0;
        self.frames = 0;
        let slow = self.phone && fps < MIN_PHONE_FPS;
        if (mean > MAX_LOAD || slow) && self.tier + 1 < TIERS.len() {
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

    /// A throttled phone at 25 fps with the core's frame load near 0 (the
    /// S10e, 2026-11-24) steps down; at its paced 30 it stays; a desktop
    /// at 25 (screenshots, say) is left alone; a pin is a pin.
    #[test]
    fn a_slow_phone_steps_down_by_its_frame_rate() {
        let at = |g: &mut Governor, fps: f32, secs: f32| {
            (0..(secs * fps) as usize).fold(false, |c, _| c | g.frame(1.0 / fps, 0.0, 0))
        };
        let mut g = Governor::new(true, None);
        assert!(!at(&mut g, 30.0, 12.0));
        assert_eq!(g.tier().name, "low");
        assert!(at(&mut g, 25.0, 12.0));
        assert_eq!(g.tier().name, "lowest");
        let mut d = Governor::new(false, None);
        assert!(!at(&mut d, 25.0, 12.0));
        let mut p = Governor::new(true, Some(2));
        assert!(!at(&mut p, 20.0, 12.0));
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
                    && w[1].lights <= w[0].lights
                    && w[1].mist <= w[0].mist
                    && w[1].msaa <= w[0].msaa
            );
            assert!(w[1].shadows <= w[0].shadows && (w[0].mirror_zombies || !w[1].mirror_zombies));
            assert!(w[0].real_lights || !w[1].real_lights);
        }
        // The phone's tiers draw the lights in the materials (Glows).
        assert!(!TIERS[PHONE_START].real_lights);
        assert_eq!(TIERS[TIERS.len() - 1].mirror, 0.0);
    }
}
