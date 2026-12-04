//! From a body to wings: what each flyer's arms and torso say.
//!
//! - **Glide:** arms spread wide (wrists more than about two torso lengths
//!   apart) shows open wings, and gives the arms' tilt full steering.
//! - **Bank:** tip the arms (the wrist on the side to turn to goes lower)
//!   and/or lean the torso that way. Both add up, past a small dead zone.
//! - **Dive:** arms down by the sides (the camera has no depth, so "swept
//!   back" and "down" look the same: both tuck the wings). Arms out again,
//!   and the flock's pull brings the flyer back up to the path.
//! - **Climb:** big flaps. A fast downstroke gives lift that fades over
//!   about half a second, so a steady rhythm keeps climbing.
//!
//! Each player's neutral is calibrated from their first seconds of flight
//! (and drifts slowly while they fly level), so someone who stands a
//! little crooked, or holds one arm lower, flies straight. If the body is
//! lost, the wings ease back to level (and the flock eases them back to
//! the path).
//!
//! Everything is measured in the player's own torso lengths, so a small
//! child far from the camera flies like a grown-up close to it. The
//! controls are smoothed (the keypoints jitter; nothing follows them raw).
//! Which wrist is which comes from where it is on screen, not its label,
//! so a mirrored or unmirrored camera steers the same way.
//!
//! In autoplay a bot pilot flies instead: it banks toward the next ring or
//! wisp, flaps when low and dives now and then, through the same smoothing.

use dadtainment_sdk::{Body, Vec2, landmark};

/// Wrists this far apart (torso lengths) start to open the wings...
const SPREAD_CLOSED: f32 = 1.3;
/// ...and this far apart, they're fully open.
const SPREAD_OPEN: f32 = 2.3;
/// Bank: the wrist line's tilt and the lean's weights, and the dead zone.
const TILT_GAIN: f32 = 1.8;
const LEAN_GAIN: f32 = 1.7;
const DEAD_ZONE: f32 = 0.12;
/// Arms by the sides: their tilt counts this much (it's mostly noise).
const TILT_CLOSED: f32 = 0.3;
/// Wrists this far below the shoulders (torso lengths) start a tuck.
const TUCK_FROM: f32 = 0.45;
const TUCK_FULL: f32 = 0.85;
/// A downstroke this fast (torso lengths per second) starts lift; this
/// fast is a full flap.
const FLAP_FROM: f32 = 0.8;
const FLAP_FULL: f32 = 2.6;
/// How long a flap's lift lasts (seconds, e-folding).
const FLAP_FADE: f32 = 0.55;
/// The controls' smoothing (seconds).
const SMOOTH: f32 = 0.3;
/// Lost body: the wings ease back to level over this long (seconds).
const LOST_EASE: f32 = 0.5;
/// Calibration: the neutral is the average over the first this-many
/// seconds seen, then drifts (this slowly, seconds) while they fly near it.
const CALIBRATE: f32 = 2.5;
const DRIFT: f32 = 30.0;
/// The neutral never takes more than this much bank away.
const NEUTRAL_MAX: f32 = 0.45;
/// Frames further than this from the neutral are steering, not posture.
const POSTURE: f32 = 0.5;
const DRIFT_NEAR: f32 = 0.2;

/// What a flyer asks of their wings this frame.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Controls {
    /// 0..1: wings open.
    pub glide: f32,
    /// -1..1: positive turns right.
    pub bank: f32,
    /// 0..1: diving.
    pub dive: f32,
    /// 0..1: flapping lift.
    pub flap: f32,
}

impl Controls {
    /// Banking, flapping or diving: the flyer is steering (the flock's
    /// pull back to the path lets go).
    pub fn steering(&self) -> f32 {
        let b = ((self.bank.abs() - 0.08) / 0.2).clamp(0.0, 1.0);
        b.max((self.flap / 0.3).min(1.0))
            .max((self.dive / 0.3).min(1.0))
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The joints a pilot needs, in the 2D world's units (y up).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub shoulders: [Vec2; 2],
    pub hips: [Vec2; 2],
    pub wrists: [Vec2; 2],
}

impl Frame {
    pub fn from_body(b: &Body) -> Option<Frame> {
        let j = |i| b.joint(i);
        Some(Frame {
            shoulders: [j(landmark::LEFT_SHOULDER)?, j(landmark::RIGHT_SHOULDER)?],
            hips: [j(landmark::LEFT_HIP)?, j(landmark::RIGHT_HIP)?],
            wrists: [j(landmark::LEFT_WRIST)?, j(landmark::RIGHT_WRIST)?],
        })
    }

    /// A standing body: torso leaning `lean` rad (positive: shoulders to
    /// screen right), arms at `left`/`right` rad above horizontal (screen
    /// left and right arms). For tests and the bot pilot.
    pub fn pose(lean: f32, left: f32, right: f32) -> Frame {
        let hip = Vec2::new(0.0, -100.0);
        let up = Vec2::new(lean.sin(), lean.cos());
        let side = Vec2::new(lean.cos(), -lean.sin());
        let sm = hip + up * 250.0;
        let arm = |s: Vec2, out: Vec2, a: f32| s + (out * a.cos() + up * a.sin()) * 250.0;
        let ls = sm - side * 90.0;
        let rs = sm + side * 90.0;
        Frame {
            shoulders: [ls, rs],
            hips: [hip - Vec2::X * 55.0, hip + Vec2::X * 55.0],
            wrists: [arm(ls, -side, left), arm(rs, side, right)],
        }
    }
}

/// One flyer's reading of their body (one per seat).
#[derive(Clone, Copy, Default, Debug)]
pub struct Pilot {
    prev_wy: Option<f32>,
    flap: f32,
    /// Seconds of body seen so far (for the calibration), and the neutral:
    /// the raw bank their rest posture reads as.
    seen: f32,
    neutral: f32,
    pub c: Controls,
}

impl Pilot {
    /// Reads a frame of the body (None: not seen this frame: the wings
    /// ease back to level, the flap fades).
    pub fn read(&mut self, f: Option<Frame>, dt: f32) -> Controls {
        let dt = dt.max(1e-3);
        self.flap *= (-dt / FLAP_FADE).exp();
        let Some(f) = f else {
            self.prev_wy = None;
            let k = 1.0 - (-dt / LOST_EASE).exp();
            self.c.bank -= self.c.bank * k;
            self.c.dive -= self.c.dive * k;
            self.c.flap = self.flap;
            return self.c;
        };
        let sm = (f.shoulders[0] + f.shoulders[1]) * 0.5;
        let hm = (f.hips[0] + f.hips[1]) * 0.5;
        let torso = sm.distance(hm).max(20.0);
        // Screen left and right wrists, whatever their labels.
        let (wl, wr) = if f.wrists[0].x <= f.wrists[1].x {
            (f.wrists[0], f.wrists[1])
        } else {
            (f.wrists[1], f.wrists[0])
        };
        let span = (wr.x - wl.x).abs();
        let glide = smoothstep(SPREAD_CLOSED, SPREAD_OPEN, span / torso);
        // The right wrist lower than the left: a right turn. Arms by the
        // sides tilt mostly by accident: they count for less.
        let tilt = (wl.y - wr.y) / span.max(0.4 * torso);
        let lean = (sm.x - hm.x) / torso;
        let raw = (tilt * TILT_GAIN * (TILT_CLOSED + (1.0 - TILT_CLOSED) * glide)
            + lean * LEAN_GAIN)
            .clamp(-1.0, 1.0);
        // Their neutral: the average of the first seconds, then a slow
        // drift while they fly near it.
        if self.seen < CALIBRATE {
            if (raw - self.neutral).abs() < POSTURE || self.seen == 0.0 {
                let w = dt / (self.seen + dt);
                self.neutral += (raw - self.neutral) * w;
            }
            self.seen += dt;
        } else if (raw - self.neutral).abs() < DRIFT_NEAR {
            self.neutral += (raw - self.neutral) * (dt / DRIFT);
        }
        self.neutral = self.neutral.clamp(-NEUTRAL_MAX, NEUTRAL_MAX);
        let mut bank = (raw - self.neutral).clamp(-1.0, 1.0);
        bank = bank.signum() * ((bank.abs() - DEAD_ZONE).max(0.0) / (1.0 - DEAD_ZONE));
        // Wrists below the shoulders, in torso lengths: the tuck.
        let wy = (sm.y - (wl.y + wr.y) * 0.5) / torso;
        let dive = smoothstep(TUCK_FROM, TUCK_FULL, wy) * (1.0 - glide);
        // Flaps: a fast downstroke of open arms.
        let down_speed = self.prev_wy.map_or(0.0, |w| (wy - w) / dt);
        self.prev_wy = Some(wy);
        if (-1.2..0.7).contains(&wy) && span > torso {
            self.flap = self.flap.max(smoothstep(FLAP_FROM, FLAP_FULL, down_speed));
        }
        let k = 1.0 - (-dt / SMOOTH).exp();
        self.c.glide += (glide - self.c.glide) * k;
        self.c.bank += (bank - self.c.bank) * k;
        self.c.dive += (dive - self.c.dive) * k;
        self.c.flap = self.flap;
        self.c
    }
}

/// The autoplay pilot: where it wants to be (lateral, height offsets in
/// metres from the course line), and how it holds its arms to get there.
#[derive(Clone, Copy, Default, Debug)]
pub struct Bot {
    phase: f32,
    pub pilot: Pilot,
}

impl Bot {
    pub fn new(seed: usize) -> Bot {
        Bot {
            phase: seed as f32 * 1.7,
            pilot: Pilot::default(),
        }
    }

    /// The bot's arms this frame, flying from (x, y) toward (tx, ty).
    pub fn fly(&mut self, x: f32, y: f32, tx: f32, ty: f32, dt: f32) -> Controls {
        self.phase += dt;
        let turn = ((tx - x) * 0.12).clamp(-0.9, 0.9);
        let climb = ty - y;
        let (lean, mut left, mut right) = (turn * 0.25, 0.08 + turn * 0.4, 0.08 - turn * 0.4);
        if climb > 3.0 {
            // Flap: big strokes round the shoulder line.
            let s = (self.phase * std::f32::consts::TAU / 0.95).sin() * 0.85 + 0.3;
            left = s + turn * 0.3;
            right = s - turn * 0.3;
        } else if climb < -6.0 {
            left = -1.25;
            right = -1.25;
        }
        self.pilot.read(Some(Frame::pose(lean, left, right)), dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pilot who has stood level through the calibration.
    fn calibrated() -> Pilot {
        let mut p = Pilot::default();
        settle(&mut p, Frame::pose(0.0, 0.05, 0.05));
        p
    }

    fn settle(p: &mut Pilot, f: Frame) -> Controls {
        let mut c = Controls::default();
        for _ in 0..90 {
            c = p.read(Some(f), 1.0 / 30.0);
        }
        c
    }

    #[test]
    fn arms_out_glides_level() {
        let c = settle(&mut Pilot::default(), Frame::pose(0.0, 0.05, 0.05));
        assert!(c.glide > 0.95, "{c:?}");
        assert!(c.bank.abs() < 0.02, "{c:?}");
        assert!(c.dive < 0.05 && c.flap < 0.05, "{c:?}");
    }

    #[test]
    fn right_wrist_low_banks_right_and_left_low_banks_left() {
        let right = settle(&mut calibrated(), Frame::pose(0.0, 0.3, -0.25));
        let left = settle(&mut calibrated(), Frame::pose(0.0, -0.25, 0.3));
        assert!(right.bank > 0.2, "{right:?}");
        assert!(left.bank < -0.2, "{left:?}");
    }

    #[test]
    fn leaning_alone_banks() {
        let c = settle(&mut calibrated(), Frame::pose(0.15, 0.05, 0.05));
        assert!(c.bank > 0.2, "{c:?}");
    }

    #[test]
    fn mirrored_labels_steer_the_same() {
        let mut f = Frame::pose(0.0, 0.3, -0.25);
        let a = settle(&mut calibrated(), f);
        f.wrists.swap(0, 1);
        f.shoulders.swap(0, 1);
        let b = settle(&mut calibrated(), f);
        assert!((a.bank - b.bank).abs() < 1e-4);
    }

    #[test]
    fn arms_down_dives() {
        let c = settle(&mut calibrated(), Frame::pose(0.0, -1.3, -1.3));
        assert!(c.dive > 0.9 && c.glide < 0.1, "{c:?}");
        // One arm hanging a little lower than the other is not a turn.
        let c = settle(&mut calibrated(), Frame::pose(0.0, -1.2, -1.4));
        assert!(c.bank.abs() < 0.05, "{c:?}");
        // Arms up (cheering) is not a dive.
        let c = settle(&mut calibrated(), Frame::pose(0.0, 0.9, 0.9));
        assert!(c.dive < 0.05, "{c:?}");
    }

    #[test]
    fn a_crooked_stance_is_calibrated_out() {
        // Leaning a little and one arm lower, from the start: flies level.
        let mut p = Pilot::default();
        let c = settle(&mut p, Frame::pose(0.08, 0.2, -0.05));
        assert!(c.bank.abs() < 0.05, "{c:?}");
        // ...and a real turn from there still turns.
        let c = settle(&mut p, Frame::pose(0.08, 0.55, -0.4));
        assert!(c.bank > 0.3, "{c:?}");
    }

    #[test]
    fn flapping_lifts_and_the_lift_fades() {
        let mut p = Pilot::default();
        let mut peak: f32 = 0.0;
        for i in 0..60 {
            let a = (i as f32 / 30.0 * std::f32::consts::TAU / 0.95).sin() * 0.85 + 0.3;
            peak = peak.max(p.read(Some(Frame::pose(0.0, a, a)), 1.0 / 30.0).flap);
        }
        assert!(peak > 0.8, "{peak}");
        let held = settle(&mut p, Frame::pose(0.0, 0.05, 0.05));
        assert!(held.flap < 0.05, "{held:?}");
    }

    #[test]
    fn slow_arm_moves_are_not_flaps() {
        let mut p = Pilot::default();
        for i in 0..90 {
            let a = 0.6 - i as f32 / 90.0 * 0.8;
            let c = p.read(Some(Frame::pose(0.0, a, a)), 1.0 / 30.0);
            assert!(c.flap < 0.2, "{c:?}");
        }
    }

    #[test]
    fn jitter_does_not_steer() {
        // The phone's poses (a Lost Temple trace on the S21 FE, 25-30 Hz)
        // wobble a standing player's joints by up to ~4% of a torso frame
        // to frame (10 units on this 250-unit torso), on top of small arm
        // wobbles of a few degrees.
        let mut p = Pilot::default();
        let mut seed = 7u32;
        let mut worst: f32 = 0.0;
        for i in 0..400 {
            let wobble = (i as f32 * 0.37).sin() * 0.04;
            let mut f = Frame::pose(0.0, 0.05 + wobble, 0.05 - wobble);
            for w in f.wrists.iter_mut().chain(f.shoulders.iter_mut()) {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *w += Vec2::new(
                    (seed >> 20) as f32 / 4096.0 - 0.5,
                    (seed >> 8 & 0xfff) as f32 / 4096.0 - 0.5,
                ) * 20.0;
            }
            worst = worst.max(p.read(Some(f), 1.0 / 25.0).bank.abs());
        }
        assert!(worst < 0.03, "{worst}");
    }

    #[test]
    fn a_turn_builds_up_gently() {
        // From level to a firm tilt: no snap in the first frame.
        let mut p = calibrated();
        settle(&mut p, Frame::pose(0.0, 0.05, 0.05));
        let first = p.read(Some(Frame::pose(0.0, 0.4, -0.3)), 1.0 / 30.0).bank;
        assert!(first < 0.06, "{first}");
        let later = settle(&mut p, Frame::pose(0.0, 0.4, -0.3)).bank;
        assert!(later > 0.3, "{later}");
    }

    #[test]
    fn a_lost_body_eases_back_to_level() {
        let mut p = calibrated();
        settle(&mut p, Frame::pose(0.0, 0.3, -0.25));
        let first = p.read(None, 1.0 / 30.0);
        assert!(first.bank > 0.2, "{first:?}");
        let mut c = first;
        for _ in 0..60 {
            c = p.read(None, 1.0 / 30.0);
        }
        assert!(c.bank.abs() < 0.05 && c.dive < 0.05, "{c:?}");
    }

    #[test]
    fn the_bot_steers_toward_its_target() {
        let mut b = Bot::new(0);
        let mut c = Controls::default();
        for _ in 0..60 {
            c = b.fly(0.0, 0.0, 15.0, 0.0, 1.0 / 30.0);
        }
        assert!(c.bank > 0.3, "{c:?}");
        let mut b = Bot::new(1);
        let mut lift: f32 = 0.0;
        for _ in 0..60 {
            lift = lift.max(b.fly(0.0, 0.0, 0.0, 12.0, 1.0 / 30.0).flap);
        }
        assert!(lift > 0.5, "{lift}");
    }
}
