//! The mech's upper body mirrors its pilot: a One-Euro filter on each 2D
//! joint (kills keypoint jitter, keeps quick moves), the bone directions in
//! the mech's frame (image x -> the mech's x, image up -> up; the missing
//! depth guessed from foreshortening against the torso), then a critically
//! damped spring per bone with a low natural frequency. That spring is the
//! weight: a 16 m machine follows a little behind and never shivers.
//!
//! The game's first prototype did the whole body; here the legs walk on
//! their own (a stride cycle), so only the torso lean and the arms are
//! read.

use dadtainment_sdk::scene3d::Vec3;
use dadtainment_sdk::{Body, Vec2, landmark as lm};

/// The play field's units across vs up are the same (world units), so no
/// aspect correction is needed.
const ARM_REF: f32 = 0.55;
const FOREARM_REF: f32 = 0.5;
/// Natural frequencies (rad/s): torso slowest, forearms quickest.
const W_TORSO: f32 = 3.5;
const W_UPPER: f32 = 5.5;
const W_FORE: f32 = 6.5;

#[derive(Clone, Copy, Debug, Default)]
struct OneEuro {
    x: Vec2,
    dx: Vec2,
    init: bool,
}

impl OneEuro {
    fn alpha(cut: f32, dt: f32) -> f32 {
        let tau = 1.0 / (std::f32::consts::TAU * cut);
        1.0 / (1.0 + tau / dt)
    }
    fn step(&mut self, v: Vec2, dt: f32) -> Vec2 {
        if !self.init {
            self.init = true;
            self.x = v;
            return v;
        }
        let d = (v - self.x) / dt.max(1e-4);
        self.dx = self.dx.lerp(d, Self::alpha(1.0, dt));
        let cut = 1.0 + 1.5 * self.dx.length();
        self.x = self.x.lerp(v, Self::alpha(cut, dt));
        self.x
    }
}

/// A critically damped spring on a vector.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub x: Vec3,
    v: Vec3,
}

impl Spring {
    pub fn step(&mut self, target: Vec3, w: f32, dt: f32) -> Vec3 {
        let n = (dt / (1.0 / 120.0)).ceil().max(1.0) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            let a = w * w * (target - self.x) - 2.0 * w * self.v;
            self.v += a * h;
            self.x += self.v * h;
        }
        self.x
    }
}

/// The joints the rig reads (in this order).
const JOINTS: [usize; 9] = [
    lm::LEFT_SHOULDER,
    lm::RIGHT_SHOULDER,
    lm::LEFT_ELBOW,
    lm::RIGHT_ELBOW,
    lm::LEFT_WRIST,
    lm::RIGHT_WRIST,
    lm::LEFT_HIP,
    lm::RIGHT_HIP,
    lm::NOSE,
];

/// The mirrored upper body, in the mech's local frame (x right, y up, the
/// mech facing -z). Unit bone directions.
#[derive(Clone, Copy, Debug)]
pub struct UpperPose {
    /// The torso's up direction (a lean).
    pub torso: Vec3,
    pub upper_l: Vec3,
    pub fore_l: Vec3,
    pub upper_r: Vec3,
    pub fore_r: Vec3,
}

impl Default for UpperPose {
    /// Arms hanging, a little out, elbows a little bent.
    fn default() -> Self {
        UpperPose {
            torso: Vec3::Y,
            upper_l: Vec3::new(-0.25, -1.0, 0.0).normalize(),
            fore_l: Vec3::new(-0.05, -1.0, -0.35).normalize(),
            upper_r: Vec3::new(0.25, -1.0, 0.0).normalize(),
            fore_r: Vec3::new(0.05, -1.0, -0.35).normalize(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Rig {
    filt: [OneEuro; 9],
    springs: [Spring; 5],
    torso_len: f32,
    started: bool,
}

impl Rig {
    /// Back to the default pose (a new round, a player gone).
    pub fn reset(&mut self) {
        *self = Rig::default();
    }

    /// The pose after this frame. No body (or missing joints): the arms
    /// ease back to hanging.
    pub fn update(&mut self, body: Option<&Body>, dt: f32) -> UpperPose {
        let rest = UpperPose::default();
        let mut target = [
            rest.torso,
            rest.upper_l,
            rest.fore_l,
            rest.upper_r,
            rest.fore_r,
        ];
        if let Some(b) = body {
            let mut j = [None; 9];
            for (i, &k) in JOINTS.iter().enumerate() {
                match b.joint(k) {
                    Some(p) => j[i] = Some(self.filt[i].step(p, dt)),
                    None => self.filt[i].init = false,
                }
            }
            if let (Some(ls), Some(rs), Some(lh), Some(rh)) = (j[0], j[1], j[6], j[7]) {
                let sh = (ls + rs) * 0.5;
                let hip = (lh + rh) * 0.5;
                let torso = (sh - hip).length().max(1.0);
                if !self.started {
                    self.torso_len = torso;
                    self.started = true;
                }
                self.torso_len += (torso - self.torso_len) * (dt * 0.5).min(1.0);
                let tl = self.torso_len;
                let up = sh - hip;
                target[0] = Vec3::new(up.x * 0.6, up.y, 0.0).normalize_or(Vec3::Y);
                // A bone that looks shorter than it should points at the
                // camera: forward for the mech (-z).
                let dir = |a: Vec2, b: Vec2, expect: f32| {
                    let d = b - a;
                    let e = expect * tl;
                    // Only clearly short bones count (a little short is
                    // just the camera's angle and the player's build).
                    let e2 = e * 0.85;
                    let z = (e2 * e2 - d.length_squared()).max(0.0).sqrt().min(e * 0.95);
                    Vec3::new(d.x, d.y, -z).normalize_or(Vec3::NEG_Y)
                };
                if let (Some(e), Some(w)) = (j[2], j[4]) {
                    target[1] = dir(ls, e, ARM_REF);
                    target[2] = dir(e, w, FOREARM_REF);
                }
                if let (Some(e), Some(w)) = (j[3], j[5]) {
                    target[3] = dir(rs, e, ARM_REF);
                    target[4] = dir(e, w, FOREARM_REF);
                }
            }
        } else {
            self.filt = Default::default();
        }
        if self.springs[0].x == Vec3::ZERO {
            for (s, t) in self.springs.iter_mut().zip(target) {
                s.x = t;
            }
        }
        let w = [W_TORSO, W_UPPER, W_FORE, W_UPPER, W_FORE];
        let mut out = [Vec3::ZERO; 5];
        for i in 0..5 {
            out[i] = self.springs[i]
                .step(target[i], w[i], dt)
                .normalize_or(target[i]);
        }
        UpperPose {
            torso: out[0],
            upper_l: out[1],
            fore_l: out[2],
            upper_r: out[3],
            fore_r: out[4],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gesture::tests::{PHONE_HZ, Stance, body};

    fn run(rig: &mut Rig, secs: f32, noise: f32, f: impl Fn(f32) -> Stance) -> Vec<UpperPose> {
        let mut out = vec![];
        let mut seed = 5u32;
        let (mut t, mut next) = (0.0, 0.0);
        let mut b = body(f(0.0));
        while t < secs {
            if t >= next {
                // Jitter every joint.
                let base = body(f(t));
                let mut j = [[0.0f32; 3]; dadtainment_sdk::protocol::LANDMARKS];
                for (i, jj) in j.iter_mut().enumerate() {
                    let (p, v) = base.joint_raw(i);
                    let mut r = || {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        ((seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 2.0 * noise
                    };
                    *jj = [p.x + r(), p.y + r(), v];
                }
                b = Body::from_joints(0, j);
                next += 1.0 / PHONE_HZ;
            }
            out.push(rig.update(Some(&b), 1.0 / 30.0));
            t += 1.0 / 30.0;
        }
        out
    }

    #[test]
    fn jitter_does_not_shake_the_arms() {
        // Standing still with heavy jitter (3 units on a 190 torso): the
        // forearm direction moves less than ~2 degrees frame to frame.
        let mut rig = Rig::default();
        let poses = run(&mut rig, 6.0, 3.0, |_| Stance::default());
        let worst = poses[60..]
            .windows(2)
            .map(|w| w[0].fore_r.angle_between(w[1].fore_r).to_degrees())
            .fold(0.0, f32::max);
        assert!(worst < 2.0, "worst step {worst} deg");
    }

    #[test]
    fn the_mech_mirrors_an_arm_raised_out_to_the_side() {
        let mut rig = Rig::default();
        let poses = run(&mut rig, 2.0, 1.5, |_| Stance {
            wrist_r: Some((200.0, 0.0)),
            ..Stance::default()
        });
        let p = poses.last().unwrap();
        // The right arm points out to the mech's right (+x), roughly level.
        assert!(p.upper_r.x > 0.8 && p.fore_r.x > 0.8, "{:?}", p.upper_r);
        assert!(p.upper_l.y < -0.8, "the left arm still hangs");
    }

    #[test]
    fn it_is_heavy_it_follows_a_quick_move_with_a_lag() {
        let mut rig = Rig::default();
        run(&mut rig, 1.0, 0.0, |_| Stance::default());
        let poses = run(&mut rig, 1.0, 0.0, |_| Stance {
            wrist_l: Some((-200.0, 0.0)),
            ..Stance::default()
        });
        // A tenth of a second in, the arm is well on its way, not there.
        let early = poses[3].upper_l;
        assert!(early.x > -0.8, "{early:?}");
        assert!(poses.last().unwrap().upper_l.x < -0.8);
    }

    #[test]
    fn without_a_body_the_arms_return_to_hanging() {
        let mut rig = Rig::default();
        run(&mut rig, 1.0, 0.0, |_| Stance {
            wrist_l: Some((-200.0, 0.0)),
            ..Stance::default()
        });
        let mut p = UpperPose::default();
        for _ in 0..90 {
            p = rig.update(None, 1.0 / 30.0);
        }
        assert!(p.upper_l.y < -0.9, "{:?}", p.upper_l);
    }
}
