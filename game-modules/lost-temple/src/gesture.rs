//! Reading the run from a pose: run in place, jump, duck, lean, both arms
//! up and arm-over-arm climbing, from 2D joints only.
//!
//! Feet are often out of the picture, kids are small, and from the sofa a
//! torso is only ~60 camera pixels tall (the phone's 640x360 ultra-wide),
//! so a pixel of keypoint jitter is ~2 % of it. Nothing here needs ankles,
//! every threshold is in torso lengths (shoulders to hips, always in view),
//! and the run is read as a *rhythm*, not a size. Joints are in the play
//! field's world units (y up), mirrored like a mirror: a player leaning to
//! their right leans to the screen's right.
//!
//! - **Run in place** (a jog, a march, a gentle trot all count): several
//!   signals are band-passed to the stepping band (about 0.5-4 Hz, which
//!   leaves out slow drifting and most of the jitter) and their strength
//!   measured:
//!   - the hips and shoulders bobbing up and down,
//!   - the knees lifting in turn (when they're in view),
//!   - the arms pumping in turn (one wrist up as the other goes down),
//!   - the shoulders swaying side to side with each step.
//!
//!   Any one of them is enough. Once someone is moving they get a
//!   comfortable pace straight away (never a sprint to get going); moving
//!   harder adds a little more. It stops after a moment of standing still.
//! - **Jump**: the hips rise well above where they were running.
//! - **Duck**: the shoulders drop well below where they were, the hips not.
//! - **Lean**: the shoulders' centre to one side of the hips', in shoulder
//!   widths, with a dead zone.
//! - **Arms up**: both wrists above the nose (a V: never one arm alone).
//! - **Climb**: both wrists above the shoulders, moving up and down in turn
//!   (hand over hand), read the same rhythmic way.
//! - **Torch**: either hand above the head lifts the torch (the raised
//!   hand is the one holding it). Both arms up counts too.
//! - **Paddle**: the hands sweeping from side to side or stroking in turn
//!   at chest height (the raft), read in the stepping band too.
//! - **Poses** to copy from a carving (`Pose`): arms up in a V, arms out
//!   wide, or crouching low. Never one arm alone (no salute-like pose).

use dadtainment_sdk::{Body, Vec2, landmark as lm};

/// A pose to copy from a wall carving. Every one uses both arms (or none):
/// never a single arm raised.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pose {
    /// Both arms up in a V.
    ArmsUp,
    /// Both arms out wide to the sides, at shoulder height.
    Wide,
    /// Crouching low.
    Crouch,
}

impl Pose {
    /// What to do, said to the player.
    pub fn words(self) -> &'static str {
        match self {
            Pose::ArmsUp => "both arms up high",
            Pose::Wide => "arms out wide",
            Pose::Crouch => "crouch down low",
        }
    }
}

/// A joint this close to the ears is the head's (BlazePose).
const LEFT_EAR: usize = 7;
const RIGHT_EAR: usize = 8;

/// Jump: hips this many torso lengths above the running baseline.
pub const JUMP_RISE: f32 = 0.2;
/// Duck: shoulders this many torso lengths below their baseline.
pub const DUCK_DROP: f32 = 0.3;
/// Lean: the dead zone and the lean that counts as full (shoulder widths).
const LEAN_DEAD: f32 = 0.12;
const LEAN_FULL: f32 = 0.35;
/// A step aside: the dead zone and a full step (shoulder widths), and how
/// slowly the spot they stand on follows them.
const STEP_DEAD: f32 = 0.2;
const STEP_FULL: f32 = 0.6;
const HOME_SECS: f32 = 3.0;
/// Each stepping signal's strength (band RMS, torso lengths) at a gentle
/// jog or march: a score of 1.
///
/// A recorded phone session (S21 FE, 640x360 ultra-wide, torso ~190 units,
/// trace=1) measured, as the reader's combined score: standing still
/// 0.02-0.09; an easy jog 0.65-1.3 (mostly arms and bob: knees only
/// ~0.15 TL apart peak to peak); marching 1.4-2.1 (knees ~0.9 TL apart).
const BOB_REF: f32 = 0.03;
const KNEES_REF: f32 = 0.08;
const ARMS_REF: f32 = 0.1;
const SWAY_REF: f32 = 0.03;
/// Moving starts above this score (held a moment) and stops below the
/// lower one held for STILL_SECS: no flicker at the edge. Set from that
/// recording: well above standing (~0.1 at most), well below the easiest
/// jog (~0.65).
const START: f32 = 0.4;
const START_SECS: f32 = 0.25;
const STOP: f32 = 0.22;
const STILL_SECS: f32 = 1.0;
/// The pace while moving: comfortable from the first steps, a little more
/// for running harder (scores 1..2.5).
pub const COMFORT: f32 = 0.8;
const EXTRA: f32 = 0.3;
/// Climbing hand over hand: the wrists' band strength that counts as full.
const CLIMB_REF: f32 = 0.1;
/// Paddling: the hands' side-to-side sweep (band strength, torso lengths)
/// that counts as full, and the alternating strokes' (the arms band).
const SWEEP_REF: f32 = 0.12;
/// Arms out wide: the wrists this far beyond the shoulders (torso lengths)
/// and within this much of the shoulders' height.
const WIDE_OUT: f32 = 0.45;
const WIDE_LEVEL: f32 = 0.5;

/// Exponential smoothing towards `target` with time constant `tau`.
pub fn ema(cur: f32, target: f32, dt: f32, tau: f32) -> f32 {
    cur + (target - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mid(a: Vec2, b: Vec2) -> Vec2 {
    (a + b) * 0.5
}

/// One signal's strength in the stepping band: a light low-pass against
/// jitter (~4 Hz), minus slow averages against drift (~0.6 Hz), and the
/// RMS of what's left over the last second or so.
#[derive(Clone, Debug, Default)]
pub struct Band {
    started: bool,
    fast: f32,
    slow: f32,
    slow2: f32,
    power: f32,
}

impl Band {
    pub fn feed(&mut self, x: f32, dt: f32) -> f32 {
        if !self.started {
            self.started = true;
            self.fast = x;
            self.slow = x;
            self.slow2 = 0.0;
        }
        self.fast = ema(self.fast, x, dt, 0.04);
        // Two high-pass stages: a slow sway or lean (a quarter hertz) is
        // cut well below a step's rhythm.
        self.slow = ema(self.slow, self.fast, dt, 0.25);
        let h = self.fast - self.slow;
        self.slow2 = ema(self.slow2, h, dt, 0.25);
        let b = h - self.slow2;
        self.power = ema(self.power, b * b, dt, 0.7);
        self.power.sqrt()
    }

    /// The signal is out of view: its strength fades, and it starts afresh
    /// when it's back (no jump from the old value).
    pub fn fade(&mut self, dt: f32) -> f32 {
        self.started = false;
        self.power = ema(self.power, 0.0, dt, 0.5);
        self.power.sqrt()
    }

    pub fn rms(&self) -> f32 {
        self.power.sqrt()
    }
}

/// One player's reading, updated every frame.
#[derive(Clone, Debug, Default)]
pub struct Reader {
    started: bool,
    torso: f32,
    base_hip: f32,
    base_sh: f32,
    lean_raw: f32,
    bob: Band,
    knees: Band,
    arms: Band,
    sway: Band,
    hands: Band,
    /// Seconds the score has been over START (not moving yet) or under
    /// STOP (moving).
    edge: f32,
    pub moving: bool,
    /// The stepping score (1: a gentle jog), for the trace.
    pub score: f32,
    /// 0 (standing) .. COMFORT (any steady stepping) .. ~1.1 (running hard).
    pub drive: f32,
    pub jump: bool,
    pub duck: bool,
    /// -1 (left) .. 1 (right), 0 inside the dead zone.
    pub lean: f32,
    /// A step aside or a lean, whichever is bigger: -1 .. 1.
    pub side: f32,
    home_set: bool,
    home_x: f32,
    step: f32,
    pub arms_up: bool,
    /// 0 .. 1: how hard they're climbing hand over hand.
    pub climb: f32,
    sweep: Band,
    /// A hand above the head: the torch lifted.
    pub torch: bool,
    /// The torch's hand: the right one (the player's own right).
    pub torch_right: bool,
    /// 0 .. 1: how hard they're paddling.
    pub paddle: f32,
    /// Both arms out wide at shoulder height.
    pub wide: bool,
}

impl Reader {
    /// The four stepping signals' scores (bob, knees, arms, sway), for the
    /// trace.
    pub fn scores(&self) -> [f32; 4] {
        [
            self.bob.rms() / BOB_REF,
            self.knees.rms() / KNEES_REF,
            self.arms.rms() / ARMS_REF,
            self.sway.rms() / SWAY_REF,
        ]
    }

    /// Reads one frame. Missing hips or shoulders: the run eases off
    /// (someone stepped out of view).
    pub fn update(&mut self, b: &Body, dt: f32) {
        let (Some(lh), Some(rh), Some(ls), Some(rs)) = (
            b.joint(lm::LEFT_HIP),
            b.joint(lm::RIGHT_HIP),
            b.joint(lm::LEFT_SHOULDER),
            b.joint(lm::RIGHT_SHOULDER),
        ) else {
            self.drive = ema(self.drive, 0.0, dt, 0.6);
            self.moving = self.drive > 0.2;
            self.jump = false;
            self.duck = false;
            self.arms_up = false;
            self.torch = false;
            self.wide = false;
            self.paddle = ema(self.paddle, 0.0, dt, 0.5);
            return;
        };
        let hip = mid(lh, rh);
        let sh = mid(ls, rs);
        let torso_now = (sh.y - hip.y).max(1.0);
        if !self.started {
            self.started = true;
            self.torso = torso_now;
            self.base_hip = hip.y;
            self.base_sh = sh.y;
        }
        let t = self.torso;
        let rise = (hip.y - self.base_hip) / t;
        let drop = (self.base_sh - sh.y) / t;
        self.jump = rise > JUMP_RISE;
        self.duck = drop > DUCK_DROP && rise < 0.1;
        if !self.jump && !self.duck {
            // The baselines follow slow changes (stepping closer, a tired
            // run sinking lower) but not a jump or a duck.
            self.base_hip = ema(self.base_hip, hip.y, dt, 0.8);
            self.base_sh = ema(self.base_sh, sh.y, dt, 0.8);
            self.torso = ema(self.torso, torso_now, dt, 1.5);
        }

        // The stepping signals, in torso lengths.
        let (lw, rw) = (b.joint(lm::LEFT_WRIST), b.joint(lm::RIGHT_WRIST));
        if !self.jump && !self.duck {
            self.bob.feed((hip.y + sh.y) * 0.5 / t, dt);
            self.sway.feed(sh.x / t, dt);
            match (b.joint(lm::LEFT_KNEE), b.joint(lm::RIGHT_KNEE)) {
                (Some(l), Some(r)) => self.knees.feed((l.y - r.y) / t, dt),
                _ => self.knees.fade(dt),
            };
        }
        // Arms pumping: below the head (arms up for a vine is not running).
        match (lw, rw) {
            (Some(l), Some(r)) if l.y < sh.y + t * 0.3 && r.y < sh.y + t * 0.3 => {
                self.arms.feed((l.y - r.y) / t, dt)
            }
            _ => self.arms.fade(dt),
        };
        let [bob, knees, arms, sway] = self.scores();
        // Any one signal is enough; a second one adds a little.
        let mut s = [knees, arms, bob * 0.8, sway * 0.7];
        s.sort_by(|a, b| b.total_cmp(a));
        self.score = (s[0] + 0.15 * s[1]).min(3.0);

        // Moving or not, with hysteresis; then the pace.
        let over = if self.moving {
            self.score < STOP
        } else {
            self.score > START
        };
        self.edge = if over { self.edge + dt } else { 0.0 };
        if self.edge > if self.moving { STILL_SECS } else { START_SECS } {
            self.moving = !self.moving;
            self.edge = 0.0;
        }
        let target = if self.moving {
            COMFORT + EXTRA * smoothstep(1.0, 2.5, self.score)
        } else {
            0.0
        };
        self.drive = ema(
            self.drive,
            target,
            dt,
            if target > self.drive { 0.25 } else { 0.6 },
        );

        // Lean, in shoulder widths (against the torso's height: a turn on
        // the spot narrows the shoulders and must not read as a lean).
        let width = (rs.x - ls.x).abs().max(t * 0.6);
        self.lean_raw = ema(self.lean_raw, (sh.x - hip.x) / width, dt, 0.15);
        let mag = ((self.lean_raw.abs() - LEAN_DEAD) / LEAN_FULL).clamp(0.0, 1.0);
        self.lean = mag * self.lean_raw.signum();
        // A step aside: the hips off where they have stood lately (a slow
        // baseline, so a step held for a few seconds becomes the new spot).
        if !self.home_set {
            self.home_set = true;
            self.home_x = hip.x;
        }
        let step_raw = (hip.x - self.home_x) / width;
        self.home_x = ema(self.home_x, hip.x, dt, HOME_SECS);
        self.step = ema(self.step, step_raw, dt, 0.12);
        let step = ((self.step.abs() - STEP_DEAD) / STEP_FULL).clamp(0.0, 1.0) * self.step.signum();
        // Either counts; the bigger wins.
        self.side = if step.abs() > self.lean.abs() {
            step
        } else {
            self.lean
        };

        // Both arms up (a V): both wrists above the head.
        let head = b
            .joint(lm::NOSE)
            .or_else(|| b.joint(LEFT_EAR))
            .or_else(|| b.joint(RIGHT_EAR))
            .map_or(sh.y + t * 0.45, |n| n.y);
        self.arms_up = matches!((lw, rw), (Some(l), Some(r)) if l.y > head && r.y > head);

        // Climbing: both hands up high, moving in turn (the same band).
        let hands = match (lw, rw) {
            (Some(l), Some(r)) if l.y > sh.y && r.y > sh.y => self.hands.feed((l.y - r.y) / t, dt),
            _ => self.hands.fade(dt),
        };
        self.climb = smoothstep(0.3, 1.0, hands / CLIMB_REF);

        // The torch: a hand above the head (either; the higher one holds it).
        let up = |w: Option<Vec2>| w.is_some_and(|w| w.y > head);
        self.torch = up(lw) || up(rw);
        if self.torch {
            let high = match (lw, rw) {
                (Some(l), Some(r)) => {
                    if l.y > r.y {
                        l
                    } else {
                        r
                    }
                }
                (Some(w), None) | (None, Some(w)) => w,
                _ => sh,
            };
            self.torch_right = high.x > sh.x;
        }

        // Arms out wide: both wrists well beyond the shoulders, about level.
        self.wide = match (lw, rw) {
            (Some(l), Some(r)) => {
                let (lo, hi) = if l.x < r.x { (l, r) } else { (r, l) };
                let (sl, sr) = (ls.x.min(rs.x), ls.x.max(rs.x));
                lo.x < sl - WIDE_OUT * t
                    && hi.x > sr + WIDE_OUT * t
                    && (lo.y - sh.y).abs() < WIDE_LEVEL * t
                    && (hi.y - sh.y).abs() < WIDE_LEVEL * t
            }
            _ => false,
        };

        // Paddling: the hands below the head sweeping side to side, or
        // stroking in turn (the arms band, above).
        let sweep = match (lw, rw) {
            (Some(l), Some(r)) if l.y < head && r.y < head => {
                self.sweep.feed(((l.x + r.x) * 0.5 - hip.x) / t, dt)
            }
            _ => self.sweep.fade(dt),
        };
        let strokes = self.arms.rms() / ARMS_REF;
        let p = smoothstep(0.35, 1.0, (sweep / SWEEP_REF).max(strokes));
        self.paddle = ema(self.paddle, p, dt, 0.25);
    }

    /// The pose they're holding now, if it's one a carving asks for.
    pub fn pose(&self) -> Option<Pose> {
        if self.arms_up {
            Some(Pose::ArmsUp)
        } else if self.wide {
            Some(Pose::Wide)
        } else if self.duck {
            Some(Pose::Crouch)
        } else {
            None
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use dadtainment_sdk::protocol::LANDMARKS;

    /// A body in world units with a 200-unit torso (y up, centred at
    /// `x`). Distances below are in torso lengths (TL) unless noted.
    #[derive(Clone, Copy, Default)]
    pub struct Stance {
        pub x: f32,
        /// Everything raised (units).
        pub up: f32,
        /// Knee lifts, 0..1 (1: thigh level, ~0.52 TL).
        pub lift_l: f32,
        pub lift_r: f32,
        /// The upper body dropped (units).
        pub duck: f32,
        /// The shoulders shifted sideways (units).
        pub lean: f32,
        pub arms: bool,
        /// Wrist heights above the shoulders when climbing (units).
        pub climb: Option<(f32, f32)>,
        /// Arms pumping: each wrist raised this much (units).
        pub pump_l: f32,
        pub pump_r: f32,
        pub no_knees: bool,
        /// Arms out wide at shoulder height.
        pub wide: bool,
        /// One hand (the right) raised over the head: the torch.
        pub torch: bool,
        /// Both hands at chest height, swept this far across (units).
        pub sweep: Option<f32>,
    }

    pub fn body(s: Stance) -> Body {
        let mut j = [[0.0f32, 0.0, 0.0]; LANDMARKS];
        let mut set = |i: usize, x: f32, y: f32| j[i] = [x, y, 1.0];
        let (up, d) = (s.up, s.duck);
        let (hx, hy) = (s.x, -60.0 + up - d * 0.5);
        let (sx, sy) = (s.x + s.lean, 140.0 + up - d);
        set(lm::NOSE, sx, 260.0 + up - d);
        set(LEFT_EAR, sx - 25.0, 270.0 + up - d);
        set(RIGHT_EAR, sx + 25.0, 270.0 + up - d);
        set(lm::LEFT_SHOULDER, sx - 70.0, sy);
        set(lm::RIGHT_SHOULDER, sx + 70.0, sy);
        set(lm::LEFT_HIP, hx - 40.0, hy);
        set(lm::RIGHT_HIP, hx + 40.0, hy);
        if !s.no_knees {
            set(lm::LEFT_KNEE, hx - 42.0, hy - 136.0 + s.lift_l * 104.0);
            set(lm::RIGHT_KNEE, hx + 42.0, hy - 136.0 + s.lift_r * 104.0);
        }
        if s.wide {
            set(lm::LEFT_ELBOW, sx - 150.0, sy + 5.0);
            set(lm::RIGHT_ELBOW, sx + 150.0, sy + 5.0);
            set(lm::LEFT_WRIST, sx - 240.0, sy + 10.0);
            set(lm::RIGHT_WRIST, sx + 240.0, sy + 10.0);
        } else if s.torch {
            set(lm::LEFT_ELBOW, sx - 80.0, sy - 90.0);
            set(lm::LEFT_WRIST, sx - 60.0, sy - 170.0);
            set(lm::RIGHT_ELBOW, sx + 100.0, sy + 90.0);
            set(lm::RIGHT_WRIST, sx + 90.0, sy + 200.0);
        } else if let Some(sw) = s.sweep {
            set(lm::LEFT_WRIST, sx - 30.0 + sw, sy - 60.0);
            set(lm::RIGHT_WRIST, sx + 30.0 + sw, sy - 60.0);
        } else if s.arms {
            set(lm::LEFT_ELBOW, sx - 110.0, sy + 110.0);
            set(lm::RIGHT_ELBOW, sx + 110.0, sy + 110.0);
            set(lm::LEFT_WRIST, sx - 150.0, sy + 220.0);
            set(lm::RIGHT_WRIST, sx + 150.0, sy + 220.0);
        } else if let Some((l, r)) = s.climb {
            set(lm::LEFT_WRIST, sx - 60.0, sy + l);
            set(lm::RIGHT_WRIST, sx + 60.0, sy + r);
        } else {
            set(lm::LEFT_ELBOW, sx - 80.0, sy - 90.0);
            set(lm::RIGHT_ELBOW, sx + 80.0, sy - 90.0);
            set(lm::LEFT_WRIST, sx - 60.0, sy - 170.0 + s.pump_l);
            set(lm::RIGHT_WRIST, sx + 60.0, sy - 170.0 + s.pump_r);
        }
        Body::from_joints(0, j)
    }

    /// Keypoint jitter: every joint moved independently by up to
    /// `amount` units (uniform), a fresh draw per pose.
    fn jitter(b: Body, amount: f32, seed: &mut u32) -> Body {
        let mut j = [[0.0f32; 3]; LANDMARKS];
        for (i, jj) in j.iter_mut().enumerate() {
            let (p, v) = b.joint_raw(i);
            let mut r = || {
                *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((*seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 2.0 * amount
            };
            *jj = [p.x + r(), p.y + r(), v];
        }
        Body::from_joints(0, j)
    }

    const DT: f32 = 1.0 / 60.0;

    /// `secs` of a pose made by `f(t)`: sampled at `pose_hz` (the camera's
    /// pace, held between samples, as the core repeats a pose until the
    /// next) with `noise` units of jitter, read at 60 fps.
    fn play_real(r: &mut Reader, secs: f32, pose_hz: f32, noise: f32, f: impl Fn(f32) -> Stance) {
        let mut seed = 7u32;
        let mut t = 0.0;
        let mut next_pose = 0.0;
        let mut b = body(f(0.0));
        while t < secs {
            if t >= next_pose {
                b = jitter(body(f(t)), noise, &mut seed);
                next_pose += 1.0 / pose_hz;
            }
            r.update(&b, DT);
            t += DT;
        }
    }

    fn play(r: &mut Reader, secs: f32, f: impl Fn(f32) -> Stance) {
        play_real(r, secs, 60.0, 0.0, f);
    }

    /// Running in place at `steps` per second, with knee lift `knee`
    /// (0..1), a bob of `bob` units and arm pumps of `pump` units.
    fn jog(steps: f32, knee: f32, bob: f32, pump: f32) -> impl Fn(f32) -> Stance {
        move |t| {
            let ph = std::f32::consts::PI * steps * t;
            Stance {
                up: bob * (2.0 * ph).cos(),
                lift_l: ph.sin().max(0.0) * knee,
                lift_r: (-ph.sin()).max(0.0) * knee,
                pump_l: (-ph.sin()).max(0.0) * pump,
                pump_r: ph.sin().max(0.0) * pump,
                ..Stance::default()
            }
        }
    }

    /// From the sofa: ~3 units of jitter (1.5 % of the torso) at 25 Hz.
    const SOFA_NOISE: f32 = 3.0;
    const SOFA_HZ: f32 = 25.0;

    #[test]
    fn running_in_place_drives_the_run() {
        let mut r = Reader::default();
        play(&mut r, 3.0, jog(2.8, 1.0, 9.0, 40.0));
        assert!(r.moving && r.drive > 0.9, "drive {}", r.drive);
        assert!(!r.jump && !r.duck);
    }

    #[test]
    fn a_gentle_jog_from_the_sofa_reaches_a_comfortable_pace() {
        // Knees lifting a fifth of the way to level, a 1 % bob, small arm
        // swings, with real-camera jitter at the camera's pace.
        let mut r = Reader::default();
        play_real(&mut r, 3.0, SOFA_HZ, SOFA_NOISE, jog(2.4, 0.2, 2.0, 20.0));
        assert!(
            r.moving && r.drive > COMFORT * 0.9,
            "drive {} score {}",
            r.drive,
            r.score
        );
    }

    #[test]
    fn marching_with_the_knees_cropped_still_runs_on_the_arms() {
        let mut r = Reader::default();
        play_real(&mut r, 3.0, SOFA_HZ, SOFA_NOISE, |t| Stance {
            no_knees: true,
            ..jog(1.8, 0.0, 1.0, 30.0)(t)
        });
        assert!(
            r.moving && r.drive > COMFORT * 0.9,
            "drive {} score {}",
            r.drive,
            r.score
        );
    }

    #[test]
    fn a_small_trot_with_arms_still_runs_on_the_bob_and_sway() {
        // No knees in view, arms held still: the body's bounce and the
        // side-to-side shift of each step.
        let mut r = Reader::default();
        play_real(&mut r, 3.0, SOFA_HZ, SOFA_NOISE, |t| {
            let ph = std::f32::consts::PI * 2.6 * t;
            Stance {
                no_knees: true,
                up: 8.0 * (2.0 * ph).cos(),
                lean: 6.0 * ph.sin(),
                x: 4.0 * ph.sin(),
                ..Stance::default()
            }
        });
        assert!(r.moving, "score {}", r.score);
    }

    #[test]
    fn standing_still_in_heavy_jitter_does_not_run() {
        let mut r = Reader::default();
        play_real(&mut r, 6.0, SOFA_HZ, SOFA_NOISE * 1.5, |_| {
            Stance::default()
        });
        assert!(
            !r.moving && r.drive < 0.05,
            "drive {} score {}",
            r.drive,
            r.score
        );
    }

    #[test]
    fn swaying_slowly_or_breathing_is_not_running() {
        let mut r = Reader::default();
        play_real(&mut r, 8.0, SOFA_HZ, SOFA_NOISE, |t| Stance {
            lean: 25.0 * (t * 1.6).sin(),
            up: 3.0 * (t * 1.5).sin(),
            ..Stance::default()
        });
        assert!(!r.moving, "score {}", r.score);
    }

    #[test]
    fn stopping_eases_off_and_starting_again_is_quick() {
        let mut r = Reader {
            drive: COMFORT,
            moving: true,
            ..Reader::default()
        };
        play_real(&mut r, 3.0, SOFA_HZ, SOFA_NOISE, |_| Stance::default());
        assert!(!r.moving && r.drive < 0.2, "drive {}", r.drive);
        play_real(&mut r, 1.2, SOFA_HZ, SOFA_NOISE, jog(2.4, 0.25, 2.0, 20.0));
        assert!(r.moving && r.drive > 0.5, "drive {}", r.drive);
    }

    #[test]
    fn running_harder_adds_a_little_speed() {
        let (mut easy, mut hard) = (Reader::default(), Reader::default());
        play_real(
            &mut easy,
            3.0,
            SOFA_HZ,
            SOFA_NOISE,
            jog(2.2, 0.25, 2.0, 15.0),
        );
        play_real(
            &mut hard,
            3.0,
            SOFA_HZ,
            SOFA_NOISE,
            jog(3.0, 1.0, 10.0, 60.0),
        );
        assert!(
            hard.drive > easy.drive + 0.1 && easy.drive >= COMFORT * 0.9,
            "easy {} hard {}",
            easy.drive,
            hard.drive
        );
    }

    #[test]
    fn a_jump_reads_while_the_hips_are_up() {
        let mut r = Reader::default();
        play(&mut r, 2.0, jog(2.8, 1.0, 9.0, 40.0));
        // A half-second hop, hips up about 0.45 torso lengths at the top.
        let mut frames_up = 0;
        let mut t = 0.0;
        while t < 0.55 {
            r.update(
                &body(Stance {
                    up: 90.0 * (t / 0.55 * std::f32::consts::PI).sin(),
                    ..Stance::default()
                }),
                DT,
            );
            frames_up += r.jump as u32;
            t += DT;
        }
        assert!(frames_up > 5, "jump read for {frames_up} frames");
        play(&mut r, 1.0, jog(2.8, 1.0, 9.0, 40.0));
        assert!(!r.jump, "the jump ends when they land");
    }

    #[test]
    fn a_duck_reads_and_is_not_a_jump() {
        let mut r = Reader::default();
        play(&mut r, 2.0, jog(2.8, 1.0, 9.0, 40.0));
        play(&mut r, 0.5, |_| Stance {
            duck: 120.0,
            ..Stance::default()
        });
        assert!(r.duck && !r.jump);
    }

    #[test]
    fn lean_has_a_dead_zone_and_a_side() {
        let mut r = Reader::default();
        play(&mut r, 1.0, |_| Stance {
            lean: 8.0,
            ..Stance::default()
        });
        assert_eq!(r.lean, 0.0, "a small sway is not a lean");
        play(&mut r, 1.0, |_| Stance {
            lean: 60.0,
            ..Stance::default()
        });
        assert!(r.lean > 0.5, "lean {}", r.lean);
        play(&mut r, 1.0, |_| Stance {
            lean: -60.0,
            ..Stance::default()
        });
        assert!(r.lean < -0.5, "lean {}", r.lean);
    }

    #[test]
    fn a_step_aside_reads_as_a_side_and_the_spot_follows() {
        let mut r = Reader::default();
        play_real(&mut r, 2.0, PHONE_HZ, PHONE_NOISE, jog(2.4, 0.2, 3.0, 30.0));
        assert_eq!(r.side, 0.0, "jogging on the spot is no step");
        // A step of about half a shoulder-width-and-a-half to the right,
        // still jogging: read within half a second.
        play_real(&mut r, 0.5, PHONE_HZ, PHONE_NOISE, |t| Stance {
            x: 110.0,
            ..jog(2.4, 0.2, 3.0, 30.0)(t)
        });
        assert!(r.side > 0.5, "side {}", r.side);
        // Standing there a while: it's their spot now.
        play_real(&mut r, 12.0, PHONE_HZ, PHONE_NOISE, |t| Stance {
            x: 110.0,
            ..jog(2.4, 0.2, 3.0, 30.0)(t)
        });
        assert_eq!(r.side, 0.0, "side {}", r.side);
        // And a step back left.
        play_real(&mut r, 0.5, PHONE_HZ, PHONE_NOISE, |t| {
            jog(2.4, 0.2, 3.0, 30.0)(t)
        });
        assert!(r.side < -0.5, "side {}", r.side);
    }

    #[test]
    fn arms_up_needs_both_hands() {
        let mut r = Reader::default();
        r.update(
            &body(Stance {
                arms: true,
                ..Stance::default()
            }),
            DT,
        );
        assert!(r.arms_up);
        // One hand up (a salute-like pose) is not arms up.
        let one = body(Stance::default());
        let mut j = [[0.0f32; 3]; LANDMARKS];
        for (i, jj) in j.iter_mut().enumerate() {
            let (p, v) = one.joint_raw(i);
            *jj = [p.x, p.y, v];
        }
        j[lm::LEFT_WRIST] = [-150.0, 400.0, 1.0];
        r.update(&Body::from_joints(0, j), DT);
        assert!(!r.arms_up);
    }

    #[test]
    fn arms_held_up_still_are_not_running() {
        let mut r = Reader::default();
        play_real(&mut r, 4.0, SOFA_HZ, SOFA_NOISE, |_| Stance {
            arms: true,
            ..Stance::default()
        });
        assert!(!r.moving, "score {}", r.score);
    }

    #[test]
    fn hand_over_hand_climbs() {
        let mut r = Reader::default();
        play_real(&mut r, 2.0, SOFA_HZ, SOFA_NOISE, |t| {
            let a = (t * std::f32::consts::TAU * 1.2).sin() * 50.0;
            Stance {
                climb: Some((140.0 + a, 140.0 - a)),
                ..Stance::default()
            }
        });
        assert!(r.climb > 0.5, "climb {}", r.climb);
        // Both hands up and still (with jitter): not climbing.
        play_real(&mut r, 3.0, SOFA_HZ, SOFA_NOISE, |_| Stance {
            climb: Some((140.0, 140.0)),
            ..Stance::default()
        });
        assert!(r.climb < 0.1, "climb {}", r.climb);
    }

    #[test]
    fn one_hand_up_lifts_the_torch_and_is_not_arms_up() {
        let mut r = Reader::default();
        play_real(&mut r, 1.0, SOFA_HZ, SOFA_NOISE, |_| Stance {
            torch: true,
            ..Stance::default()
        });
        assert!(r.torch && r.torch_right && !r.arms_up);
        play_real(&mut r, 1.0, SOFA_HZ, SOFA_NOISE, |_| Stance::default());
        assert!(!r.torch);
        // Both arms up lifts it too.
        play_real(&mut r, 0.5, SOFA_HZ, SOFA_NOISE, |_| Stance {
            arms: true,
            ..Stance::default()
        });
        assert!(r.torch && r.pose() == Some(Pose::ArmsUp));
    }

    #[test]
    fn the_carvings_poses_read() {
        let mut r = Reader::default();
        play_real(&mut r, 1.0, SOFA_HZ, SOFA_NOISE, |_| Stance {
            wide: true,
            ..Stance::default()
        });
        assert_eq!(r.pose(), Some(Pose::Wide));
        play_real(&mut r, 1.0, SOFA_HZ, SOFA_NOISE, |_| Stance::default());
        assert_eq!(r.pose(), None, "standing is no pose");
        play_real(&mut r, 0.6, SOFA_HZ, SOFA_NOISE, |_| Stance {
            duck: 120.0,
            ..Stance::default()
        });
        assert_eq!(r.pose(), Some(Pose::Crouch));
    }

    #[test]
    fn sweeping_the_hands_paddles_and_standing_does_not() {
        let mut r = Reader::default();
        play_real(&mut r, 3.0, SOFA_HZ, SOFA_NOISE, |_| Stance {
            sweep: Some(0.0),
            ..Stance::default()
        });
        assert!(r.paddle < 0.2, "paddle {}", r.paddle);
        play_real(&mut r, 3.0, SOFA_HZ, SOFA_NOISE, |t| Stance {
            sweep: Some((t * std::f32::consts::TAU * 0.8).sin() * 60.0),
            ..Stance::default()
        });
        assert!(r.paddle > 0.6, "paddle {}", r.paddle);
    }

    /// The recorded session's levels, synthesised (the trace itself is personal data
    /// and stays on the PC): ~1.5 units of jitter on a 200-unit torso at
    /// the camera's ~27 Hz.
    const PHONE_NOISE: f32 = 1.5;
    const PHONE_HZ: f32 = 27.0;

    #[test]
    fn the_playtest_easy_jog_reaches_the_comfortable_pace_in_two_seconds() {
        // Knees ~0.15 TL apart peak to peak, wrists ~0.4, hips ~0.06.
        let mut r = Reader::default();
        play_real(
            &mut r,
            2.0,
            PHONE_HZ,
            PHONE_NOISE,
            jog(2.4, 0.15, 6.0, 40.0),
        );
        assert!(
            r.moving && r.drive > 0.75,
            "drive {} score {}",
            r.drive,
            r.score
        );
    }

    #[test]
    fn the_playtest_march_reaches_the_comfortable_pace_in_two_seconds() {
        // Knees ~0.9 TL apart peak to peak, wrists ~0.6, little bob.
        let mut r = Reader::default();
        play_real(&mut r, 2.0, PHONE_HZ, PHONE_NOISE, jog(1.6, 0.9, 3.0, 60.0));
        assert!(
            r.moving && r.drive > 0.75,
            "drive {} score {}",
            r.drive,
            r.score
        );
    }

    #[test]
    fn the_playtest_standing_scores_far_below_starting() {
        let mut r = Reader::default();
        play_real(&mut r, 5.0, PHONE_HZ, PHONE_NOISE, |_| Stance::default());
        assert!(!r.moving && r.score < START * 0.5, "score {}", r.score);
    }
}
