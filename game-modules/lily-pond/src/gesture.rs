//! Reading a frog's moves from a pose, from 2D joints only.
//!
//! - **Hop**: jump in place. The hips and the shoulders both rise well
//!   above where the player stands (a stretch or a shrug lifts the
//!   shoulders only, a step nearer the camera moves everything slowly).
//! - **Big leap**: crouch down low for a moment (the hips and the shoulders
//!   both drop), then spring up. A crouch held about a quarter of a second
//!   charges the leap, and it stays charged a moment after rising, so a
//!   child who crouches, stands and then jumps still gets their big leap.
//!   Springing up out of the crouch needs less height than a hop from
//!   standing (it is fast instead): small children barely leave the floor.
//! - **Aim**: turning the body on the spot, read by the SDK's `Turning`
//!   (one per seat, calibrated as the round starts). Facing the TV aims
//!   straight ahead. The aim is held while crouching and jumping: a squat
//!   tips the torso, which a turn reader would misread, and the frog
//!   should go where the player was facing when they decided.
//! - **Croak**: a clap in front of the chest (the hands apart, then
//!   together, quickly). The frog puffs its throat and says ribbit. It
//!   does nothing else: it's for fun.
//!
//! Every measure is in the player's own torso lengths (shoulders to hips),
//! so a small child far away and a grown-up near the camera read the same.
//! A short low-pass on the hips and shoulders keeps the phone's keypoint
//! jitter (about 0.02-0.07 torso lengths a frame) far below every
//! threshold. No move needs a single arm raised, and none puts the hands on
//! the head (the core's pause pose).

use dadtainment_sdk::{Body, Turning, landmark as lm};

/// A hop: the hips this many torso lengths above where they stand, the
/// shoulders at least this share of it.
pub const JUMP_RISE: f32 = 0.17;
const JUMP_SHOULDERS: f32 = 0.6;
/// Springing out of a charged crouch: a lower rise, rising this fast
/// (torso lengths a second).
pub const SPRING_RISE: f32 = 0.08;
pub const SPRING_SPEED: f32 = 0.9;
/// A crouch: the hips and the shoulders both this far below standing; it
/// shows fully (the frog's squash) at CROUCH_FULL.
pub const CROUCH_DROP: f32 = 0.24;
const CROUCH_FULL: f32 = 0.45;
/// Held this long, a crouch charges a big leap, which keeps for this long
/// after rising.
const CROUCH_HOLD: f32 = 0.22;
const CHARGE_KEEP: f32 = 1.2;
/// After a jump the hips come back within this of standing before the
/// next one counts, and not sooner than this (s).
const REARM: f32 = 0.08;
const REFRACTORY: f32 = 0.4;
/// Within this of the baseline, they're standing (the baseline follows).
const STILL: f32 = 0.06;
/// Off the baseline this long without jumping: they moved (stepped nearer
/// the camera, sat on their heels): that is their new stance.
const ADOPT_SECS: f32 = 3.0;
/// The hips' and shoulders' light low-pass against jitter (s).
const SMOOTH: f32 = 0.035;
/// The aim's own extra smoothing (s): calm, after the helper's own.
const AIM_SMOOTH: f32 = 0.2;
/// A clap: the wrists this far apart (torso lengths), then this close
/// within CLAP_WINDOW, in front of the chest.
const CLAP_APART: f32 = 0.75;
const CLAP_TOGETHER: f32 = 0.3;
const CLAP_WINDOW: f32 = 0.5;
const CLAP_COOL: f32 = 0.6;
/// Hips and shoulders count from this visibility (one shoulder at least
/// clearly seen).
const FAINT: f32 = 0.04;

/// Exponential smoothing towards `target` with time constant `tau`.
pub fn ema(cur: f32, target: f32, dt: f32, tau: f32) -> f32 {
    cur + (target - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A jump the reader saw this frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Jump {
    /// Jumped in place.
    Hop,
    /// Crouched, then sprang up.
    Leap,
}

/// One player's reading, updated with each pose.
#[derive(Clone, Debug, Default)]
pub struct Reader {
    started: bool,
    torso: f32,
    base_hip: f32,
    base_sh: f32,
    hip: f32,
    sh: f32,
    last_hip: f32,
    /// The hips' upward speed (torso lengths a second), smoothed.
    pub speed: f32,
    low_for: f32,
    charge: f32,
    armed: bool,
    cool: f32,
    off_for: f32,
    turning: Turning,
    /// The aim, -1 (turned to their left: the screen's left) .. 1, held
    /// still while they crouch or jump.
    pub aim: f32,
    /// 0 (standing) .. 1 (a deep crouch): the frog squashes with it.
    pub crouch: f32,
    /// A crouch held long enough: the next jump is a big leap.
    pub charged: bool,
    /// The hips above standing (torso lengths, 0 when lower).
    pub rise: f32,
    /// This frame's jump, if any.
    pub jump: Option<Jump>,
    /// This frame's clap.
    pub croak: bool,
    apart: f32,
    clap_cool: f32,
}

impl Reader {
    /// The player faces the TV now (the round is starting): their turn's
    /// neutral, and the aim straight ahead.
    pub fn calibrate(&mut self, b: &Body) {
        self.turning.calibrate(b);
        self.aim = 0.0;
    }

    /// Reads one pose, `dt` after the last. Without hips or shoulders (they
    /// stepped out of view) the crouch eases off and nothing fires.
    pub fn update(&mut self, b: &Body, dt: f32) {
        self.jump = None;
        self.croak = false;
        self.cool = (self.cool - dt).max(0.0);
        self.clap_cool = (self.clap_cool - dt).max(0.0);
        self.apart = (self.apart - dt).max(0.0);
        // Turned, the far shoulder and hip go behind the body and are seen
        // faintly; where the camera puts them is still about right.
        let faint = |i: usize| {
            let (p, v) = b.joint_raw(i);
            (v >= FAINT).then_some(p)
        };
        let seen = b.joint(lm::LEFT_SHOULDER).is_some() || b.joint(lm::RIGHT_SHOULDER).is_some();
        let (Some(lh), Some(rh), Some(ls), Some(rs), true) = (
            faint(lm::LEFT_HIP),
            faint(lm::RIGHT_HIP),
            faint(lm::LEFT_SHOULDER),
            faint(lm::RIGHT_SHOULDER),
            seen,
        ) else {
            self.crouch = ema(self.crouch, 0.0, dt, 0.3);
            self.charge = (self.charge - dt).max(0.0);
            self.charged = self.charge > 0.0;
            self.low_for = 0.0;
            self.rise = 0.0;
            return;
        };
        let hip_y = (lh.y + rh.y) * 0.5;
        let sh_y = (ls.y + rs.y) * 0.5;
        let torso_now = (sh_y - hip_y).max(1.0);
        if !self.started {
            self.started = true;
            self.torso = torso_now;
            self.base_hip = hip_y;
            self.base_sh = sh_y;
            self.hip = hip_y;
            self.sh = sh_y;
            self.last_hip = hip_y;
            self.armed = true;
        }
        self.hip = ema(self.hip, hip_y, dt, SMOOTH);
        self.sh = ema(self.sh, sh_y, dt, SMOOTH);
        let t = self.torso;
        let v = (self.hip - self.last_hip) / dt.max(1e-3) / t;
        self.last_hip = self.hip;
        self.speed = ema(self.speed, v, dt, 0.05);
        let rise_h = (self.hip - self.base_hip) / t;
        let rise_s = (self.sh - self.base_sh) / t;
        self.rise = rise_h.max(0.0);

        // The crouch: both the hips and the shoulders lower (a bow lowers
        // only the shoulders).
        let drop = (-rise_h).min(-rise_s);
        self.crouch = ema(self.crouch, smoothstep(0.08, CROUCH_FULL, drop), dt, 0.08);
        if drop > CROUCH_DROP {
            self.low_for += dt;
            if self.low_for >= CROUCH_HOLD {
                self.charge = CHARGE_KEEP;
            }
        } else {
            self.low_for = 0.0;
            self.charge = (self.charge - dt).max(0.0);
        }
        self.charged = self.charge > 0.0;

        // The jumps.
        if !self.armed && rise_h < REARM {
            self.armed = true;
        }
        if self.armed && self.cool <= 0.0 {
            let hop = rise_h > JUMP_RISE && rise_s > JUMP_RISE * JUMP_SHOULDERS;
            let spring = self.charge > 0.0
                && rise_h > SPRING_RISE
                && rise_s > 0.0
                && self.speed > SPRING_SPEED;
            if hop || spring {
                self.jump = Some(if self.charge > 0.0 {
                    Jump::Leap
                } else {
                    Jump::Hop
                });
                self.armed = false;
                self.cool = REFRACTORY;
                self.charge = 0.0;
                self.charged = false;
                self.low_for = 0.0;
            }
        }

        // The baselines follow them while they stand; a stance held a
        // while off it (they stepped nearer, or knelt) becomes the new one.
        if rise_h.abs() < STILL && rise_s.abs() < STILL * 1.5 {
            self.off_for = 0.0;
            self.base_hip = ema(self.base_hip, self.hip, dt, 1.2);
            self.base_sh = ema(self.base_sh, self.sh, dt, 1.2);
            self.torso = ema(self.torso, torso_now, dt, 1.5);
        } else {
            self.off_for += dt;
            if self.off_for > ADOPT_SECS && self.speed.abs() < 0.3 {
                self.base_hip = self.hip;
                self.base_sh = self.sh;
                self.torso = torso_now;
                self.off_for = 0.0;
                self.charge = 0.0;
                self.low_for = 0.0;
            }
        }

        // The aim: read only while they stand calmly (held through a crouch
        // and a jump).
        let calm = rise_h.abs() < 0.1 && drop < 0.12 && self.speed.abs() < 0.8;
        if calm {
            let turn = self.turning.update(b, dt);
            self.aim = ema(self.aim, turn, dt, AIM_SMOOTH);
        }

        // A clap in front of the chest.
        if let (Some(lw), Some(rw)) = (b.joint(lm::LEFT_WRIST), b.joint(lm::RIGHT_WRIST)) {
            let d = lw.distance(rw) / t;
            let y = (lw.y + rw.y) * 0.5;
            let front = y > hip_y - 0.1 * t && y < sh_y + 0.45 * t;
            if d > CLAP_APART {
                self.apart = CLAP_WINDOW;
            } else if d < CLAP_TOGETHER
                && self.apart > 0.0
                && front
                && self.clap_cool <= 0.0
                && rise_h.abs() < 0.12
            {
                self.croak = true;
                self.apart = 0.0;
                self.clap_cool = CLAP_COOL;
            }
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use dadtainment_sdk::protocol::LANDMARKS;

    /// Gaussian noise (Box-Muller over a fixed-seed LCG).
    pub struct Noise(pub u64);
    impl Noise {
        pub fn uniform(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 40) as f32 + 0.5) / (1u64 << 24) as f32
        }
        pub fn gauss(&mut self, sigma: f32) -> f32 {
            let (u, v) = (self.uniform(), self.uniform());
            (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos() * sigma
        }
    }

    /// A pose, built in metres and projected flat like the camera sees it.
    #[derive(Clone, Copy)]
    pub struct Pose {
        /// Turned this many degrees to the player's own right.
        pub turn: f32,
        /// Everything lifted (metres: a jump).
        pub up: f32,
        /// Crouched this far down (metres: the hips and shoulders drop,
        /// the knees bend forward).
        pub crouch: f32,
        /// Shoulders lifted alone (a shrug or a stretch).
        pub shrug: f32,
        /// Wrists: their half spacing (m) and height above the hips (m).
        pub hands: (f32, f32),
        /// Knee lifts (a march), metres.
        pub knee_l: f32,
        pub knee_r: f32,
        /// World units a metre (a near grown-up ~400, a far child ~180).
        pub scale: f32,
        /// Shoulder half width (m): 0.2 a grown-up, 0.14 a small child.
        pub wide: f32,
    }

    impl Default for Pose {
        fn default() -> Self {
            Pose {
                turn: 0.0,
                up: 0.0,
                crouch: 0.0,
                shrug: 0.0,
                hands: (0.25, 0.0),
                knee_l: 0.0,
                knee_r: 0.0,
                scale: 400.0,
                wide: 0.2,
            }
        }
    }

    /// The body (facing the camera along +z, the player's left at -x as in
    /// the mirrored picture), turned, then projected; joints going behind
    /// the body are seen less. `noise`: jitter of 0.03 torso a frame and
    /// visibility noise, as the phone gives.
    pub fn body(p: Pose, noise: Option<&mut Noise>) -> Body {
        let a = p.turn.to_radians();
        let w = p.wide;
        let c = p.crouch;
        let hip_y = 0.92 - c + p.up;
        let sh_y = 1.42 - c * 0.92 + p.up + p.shrug;
        let pts: [(usize, [f32; 3]); 15] = [
            (lm::NOSE, [0.0, sh_y + 0.2, 0.11]),
            (lm::LEFT_EAR, [-0.075, sh_y + 0.22, 0.0]),
            (lm::RIGHT_EAR, [0.075, sh_y + 0.22, 0.0]),
            (lm::LEFT_SHOULDER, [-w, sh_y, 0.0]),
            (lm::RIGHT_SHOULDER, [w, sh_y, 0.0]),
            (
                lm::LEFT_ELBOW,
                [-w - 0.05, (sh_y + hip_y + p.hands.1) * 0.5, 0.05],
            ),
            (
                lm::RIGHT_ELBOW,
                [w + 0.05, (sh_y + hip_y + p.hands.1) * 0.5, 0.05],
            ),
            (lm::LEFT_WRIST, [-p.hands.0, hip_y + p.hands.1, 0.12]),
            (lm::RIGHT_WRIST, [p.hands.0, hip_y + p.hands.1, 0.12]),
            (lm::LEFT_HIP, [-w * 0.65, hip_y, 0.0]),
            (lm::RIGHT_HIP, [w * 0.65, hip_y, 0.0]),
            (
                lm::LEFT_KNEE,
                [-w * 0.6, 0.5 - c * 0.4 + p.up + p.knee_l, 0.02 + c * 0.5],
            ),
            (
                lm::RIGHT_KNEE,
                [w * 0.6, 0.5 - c * 0.4 + p.up + p.knee_r, 0.02 + c * 0.5],
            ),
            (lm::LEFT_ANKLE, [-w * 0.6, 0.08 + p.up, 0.0]),
            (lm::RIGHT_ANKLE, [w * 0.6, 0.08 + p.up, 0.0]),
        ];
        let mut joints = [[0.0, 0.0, 0.0]; LANDMARKS];
        let mut n = noise;
        let torso = 0.5 * p.scale;
        for (i, [x, y, z]) in pts {
            let (xr, zr) = (x * a.cos() + z * a.sin(), -x * a.sin() + z * a.cos());
            let mut vis = (0.95 + zr.min(0.0) * 6.0).clamp(0.05, 0.95);
            let mut q = [xr * p.scale, (y - 1.2) * p.scale];
            if let Some(n) = n.as_deref_mut() {
                q[0] += n.gauss(0.03 * torso);
                q[1] += n.gauss(0.03 * torso);
                vis = (vis + n.gauss(0.1)).clamp(0.0, 1.0);
            }
            joints[i] = [q[0], q[1], vis];
        }
        Body::from_joints(0, joints)
    }

    pub const DT: f32 = 1.0 / 27.0;

    /// Feeds `secs` of poses from `f(t)` (t from 0); returns the jumps seen
    /// and the number of croaks.
    pub fn feed(
        r: &mut Reader,
        secs: f32,
        noise: &mut Option<Noise>,
        f: impl Fn(f32) -> Pose,
    ) -> (Vec<Jump>, u32) {
        let mut jumps = Vec::new();
        let mut croaks = 0;
        let n = (secs / DT).round() as usize;
        for k in 0..n {
            let b = body(f(k as f32 * DT), noise.as_mut());
            r.update(&b, DT);
            jumps.extend(r.jump);
            croaks += r.croak as u32;
        }
        (jumps, croaks)
    }

    /// A jump of `height` metres (up and down over `secs`), starting at t0.
    fn jump_at(t: f32, t0: f32, height: f32, secs: f32) -> f32 {
        let k = (t - t0) / secs;
        if (0.0..1.0).contains(&k) {
            height * 4.0 * k * (1.0 - k)
        } else {
            0.0
        }
    }

    fn settled(noise: bool) -> (Reader, Option<Noise>) {
        let mut r = Reader::default();
        let mut n = noise.then_some(Noise(7));
        feed(&mut r, 2.0, &mut n, |_| Pose::default());
        (r, n)
    }

    #[test]
    fn standing_in_heavy_jitter_does_nothing() {
        for (scale, wide) in [(400.0, 0.2), (180.0, 0.14)] {
            let mut r = Reader::default();
            let mut n = Some(Noise(3));
            let (jumps, croaks) = feed(&mut r, 30.0, &mut n, |_| Pose {
                scale,
                wide,
                ..Pose::default()
            });
            assert!(jumps.is_empty(), "{scale}: {jumps:?}");
            assert_eq!(croaks, 0);
            assert!(r.crouch < 0.2 && !r.charged);
            assert!(r.aim.abs() < 0.15, "{scale}: aim {}", r.aim);
        }
    }

    #[test]
    fn a_jump_in_place_is_one_hop() {
        // The pose's torso is 0.5 m: a grown-up near the camera jumping
        // 0.24 torso lengths, and a small child far away jumping 0.2
        // (barely off the floor).
        for (height, scale, wide) in [(0.12, 400.0, 0.2), (0.1, 180.0, 0.14)] {
            let mut r = Reader::default();
            let mut n = Some(Noise(9));
            feed(&mut r, 2.0, &mut n, |_| Pose {
                scale,
                wide,
                ..Pose::default()
            });
            let (jumps, _) = feed(&mut r, 2.0, &mut n, |t| Pose {
                scale,
                wide,
                up: jump_at(t, 0.5, height, 0.35),
                ..Pose::default()
            });
            assert_eq!(jumps, vec![Jump::Hop], "{height} m at {scale}");
        }
    }

    #[test]
    fn a_tiny_bounce_is_not_a_hop() {
        let (mut r, mut n) = settled(true);
        let (jumps, _) = feed(&mut r, 3.0, &mut n, |t| Pose {
            up: jump_at(t, 0.5, 0.03, 0.3),
            ..Pose::default()
        });
        assert!(jumps.is_empty(), "{jumps:?}");
    }

    #[test]
    fn crouch_then_spring_is_a_big_leap() {
        let (mut r, mut n) = settled(true);
        // Down 0.2 m over 0.3 s, held 0.5 s, then a quick spring up to
        // just 5 cm above standing.
        let (jumps, _) = feed(&mut r, 3.0, &mut n, |t| {
            let crouch = if t < 0.3 {
                0.2 * t / 0.3
            } else if t < 0.8 {
                0.2
            } else if t < 0.95 {
                0.2 * (1.0 - (t - 0.8) / 0.15)
            } else {
                0.0
            };
            Pose {
                crouch,
                up: jump_at(t, 0.95, 0.05, 0.25),
                ..Pose::default()
            }
        });
        assert_eq!(jumps, vec![Jump::Leap]);
        assert!(!r.charged, "the charge is spent");
    }

    #[test]
    fn crouch_stand_then_jump_still_leaps() {
        let (mut r, mut n) = settled(true);
        let (jumps, _) = feed(&mut r, 3.0, &mut n, |t| {
            let crouch = if (0.2..0.8).contains(&t) { 0.2 } else { 0.0 };
            Pose {
                crouch,
                up: jump_at(t, 1.4, 0.1, 0.35),
                ..Pose::default()
            }
        });
        assert_eq!(jumps, vec![Jump::Leap]);
    }

    #[test]
    fn standing_up_slowly_from_a_crouch_does_not_jump() {
        let (mut r, mut n) = settled(true);
        let (jumps, _) = feed(&mut r, 4.0, &mut n, |t| {
            let crouch = if t < 0.4 {
                0.22 * t / 0.4
            } else if t < 1.2 {
                0.22
            } else if t < 2.4 {
                0.22 * (1.0 - (t - 1.2) / 1.2)
            } else {
                0.0
            };
            Pose {
                crouch,
                ..Pose::default()
            }
        });
        assert!(jumps.is_empty(), "{jumps:?}");
        assert!(r.crouch < 0.1);
    }

    #[test]
    fn a_quick_dip_before_a_jump_is_still_a_hop() {
        // The natural dip (countermovement) before any jump: shallow and
        // short, so it charges nothing.
        let (mut r, mut n) = settled(true);
        let (jumps, _) = feed(&mut r, 2.0, &mut n, |t| {
            let crouch = if (0.3..0.45).contains(&t) { 0.08 } else { 0.0 };
            Pose {
                crouch,
                up: jump_at(t, 0.45, 0.12, 0.35),
                ..Pose::default()
            }
        });
        assert_eq!(jumps, vec![Jump::Hop]);
    }

    #[test]
    fn the_crouch_shows_as_it_deepens() {
        let (mut r, mut n) = settled(false);
        feed(&mut r, 1.0, &mut n, |_| Pose {
            crouch: 0.13,
            ..Pose::default()
        });
        let half = r.crouch;
        feed(&mut r, 1.0, &mut n, |_| Pose {
            crouch: 0.25,
            ..Pose::default()
        });
        assert!(half > 0.2 && half < 0.8, "{half}");
        assert!(r.crouch > 0.9, "{}", r.crouch);
        assert!(r.charged);
    }

    #[test]
    fn marching_shrugging_and_stretching_never_hop() {
        let (mut r, mut n) = settled(true);
        // March in place: the knees lift in turn, the body bobs 1.5 cm.
        let (jumps, _) = feed(&mut r, 8.0, &mut n, |t| {
            let s = (t * std::f32::consts::TAU * 1.6).sin();
            Pose {
                knee_l: 0.25 * s.max(0.0),
                knee_r: 0.25 * (-s).max(0.0),
                up: 0.015 * s.abs(),
                ..Pose::default()
            }
        });
        assert!(jumps.is_empty(), "march: {jumps:?}");
        // A big shrug and a stretch with both hands high.
        let (jumps, _) = feed(&mut r, 4.0, &mut n, |t| {
            let k = (t * 1.5).sin().max(0.0);
            Pose {
                shrug: 0.1 * k,
                hands: (0.3, 1.1 * k),
                ..Pose::default()
            }
        });
        assert!(jumps.is_empty(), "stretch: {jumps:?}");
    }

    #[test]
    fn jumping_again_and_again_counts_each_jump_once() {
        let (mut r, mut n) = settled(true);
        let (jumps, _) = feed(&mut r, 6.2, &mut n, |t| {
            let k = t.rem_euclid(1.2);
            Pose {
                up: jump_at(k, 0.4, 0.12, 0.35),
                ..Pose::default()
            }
        });
        assert_eq!(jumps.len(), 5, "{jumps:?}");
        assert!(jumps.iter().all(|&j| j == Jump::Hop));
    }

    #[test]
    fn stepping_nearer_the_camera_settles_without_hopping() {
        let (mut r, mut n) = settled(true);
        // A step nearer: the body grows 30% and sits a little lower in
        // the picture over half a second.
        let (jumps, _) = feed(&mut r, 6.0, &mut n, |t| {
            let k = (t / 0.5).min(1.0);
            Pose {
                scale: 400.0 * (1.0 + 0.3 * k),
                up: -0.05 * k,
                ..Pose::default()
            }
        });
        assert!(jumps.is_empty(), "{jumps:?}");
        // Jumping still works there.
        let (jumps, _) = feed(&mut r, 2.0, &mut n, |t| Pose {
            scale: 520.0,
            up: -0.05 + jump_at(t, 0.5, 0.12, 0.35),
            ..Pose::default()
        });
        assert_eq!(jumps, vec![Jump::Hop]);
    }

    #[test]
    fn a_clap_croaks_once() {
        let (mut r, mut n) = settled(true);
        // Hands out wide, then together in front of the chest quickly.
        let (_, croaks) = feed(&mut r, 2.0, &mut n, |t| {
            let half = if t < 0.6 {
                0.45
            } else if t < 0.8 {
                0.45 - 0.42 * (t - 0.6) / 0.2
            } else {
                0.03
            };
            Pose {
                hands: (half, 0.35),
                ..Pose::default()
            }
        });
        assert_eq!(croaks, 1);
        // Hands held together a while, or brought together slowly: nothing.
        let (_, croaks) = feed(&mut r, 4.0, &mut n, |t| Pose {
            hands: (0.45 - 0.42 * (t / 4.0), 0.35),
            ..Pose::default()
        });
        assert_eq!(croaks, 0);
    }

    #[test]
    fn hands_on_the_head_never_croak() {
        let (mut r, mut n) = settled(true);
        let (_, croaks) = feed(&mut r, 3.0, &mut n, |t| {
            let half = if t < 0.5 { 0.45 } else { 0.08 };
            let height = if t < 0.5 { 0.3 } else { 0.85 };
            Pose {
                hands: (half, height),
                ..Pose::default()
            }
        });
        assert_eq!(croaks, 0);
    }

    #[test]
    fn turning_aims_and_the_aim_holds_through_the_crouch_and_jump() {
        for (deg, scale, wide) in [
            (35.0f32, 400.0, 0.2),
            (-35.0, 400.0, 0.2),
            (35.0, 180.0, 0.14),
            (-35.0, 180.0, 0.14),
        ] {
            let mut r = Reader::default();
            let mut n = Some(Noise(11));
            feed(&mut r, 1.0, &mut n, |_| Pose {
                scale,
                wide,
                ..Pose::default()
            });
            r.calibrate(&body(
                Pose {
                    scale,
                    wide,
                    ..Pose::default()
                },
                None,
            ));
            feed(&mut r, 1.5, &mut n, |_| Pose {
                turn: deg,
                scale,
                wide,
                ..Pose::default()
            });
            let aim = r.aim;
            assert!(aim * deg.signum() > 0.35, "{deg} at {scale}: aim {aim}");
            // Turned, crouch and spring: the aim stays where it was.
            let (jumps, _) = feed(&mut r, 2.0, &mut n, |t| {
                let crouch = if (0.1..0.7).contains(&t) { 0.2 } else { 0.0 };
                Pose {
                    turn: deg,
                    scale,
                    wide,
                    crouch,
                    up: jump_at(t, 0.7, 0.06, 0.25),
                    ..Pose::default()
                }
            });
            assert_eq!(jumps, vec![Jump::Leap], "{deg} at {scale}");
            assert!(
                (r.aim - aim).abs() < 0.2,
                "{deg} at {scale}: aim {aim} -> {}",
                r.aim
            );
        }
    }

    #[test]
    fn facing_the_tv_aims_ahead() {
        let mut r = Reader::default();
        let mut n = Some(Noise(5));
        feed(&mut r, 1.0, &mut n, |_| Pose::default());
        r.calibrate(&body(Pose::default(), None));
        feed(&mut r, 1.0, &mut n, |_| Pose {
            turn: 40.0,
            ..Pose::default()
        });
        assert!(r.aim > 0.3);
        feed(&mut r, 2.0, &mut n, |_| Pose::default());
        assert!(r.aim.abs() < 0.12, "{}", r.aim);
    }

    #[test]
    fn a_lost_body_lets_the_crouch_go() {
        let (mut r, mut n) = settled(false);
        feed(&mut r, 1.0, &mut n, |_| Pose {
            crouch: 0.25,
            ..Pose::default()
        });
        assert!(r.charged);
        let gone = Body::from_joints(0, [[0.0, 0.0, 0.0]; LANDMARKS]);
        for _ in 0..60 {
            r.update(&gone, DT);
            assert!(r.jump.is_none());
        }
        assert!(r.crouch < 0.1 && !r.charged);
    }
}
