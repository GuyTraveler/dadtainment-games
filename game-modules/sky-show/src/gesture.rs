//! Reading the show's moves from a pose, from 2D joints only.
//!
//! Each move launches its own kind of firework (show.rs):
//!
//! - **Launch** (a shell): both arms down, then thrust up together, above
//!   the head, within a second. Both arms: one arm raised (joining a seat,
//!   a wave, a salute) never launches.
//! - **Circle** (a ring): both arms swept out wide to the sides, then up
//!   overhead: a big circle drawn with both arms. It is told from a launch
//!   by the arms going out wide on the way up (a launch goes up in front).
//! - **Clap** (crackles): the hands apart, then together in front of the
//!   chest, quickly, with the hands not rising (a launch passes the chest
//!   on its way up).
//! - **Jump** (shooting comets): a jump in place, the hips and the
//!   shoulders both well above where the player stands.
//! - **Spring** (a giant willow): crouch down low for a moment, then spring
//!   up (with a jump, or by thrusting the arms up). The crouch keeps a
//!   moment after rising, so crouch, stand, then jump still springs.
//! - **Aim**: turning the body on the spot (the SDK's `Turning`, calibrated
//!   as the round starts), read only while the hands are down and the body
//!   is calm, and held through every move: the firework goes where the
//!   player was facing when they decided.
//!
//! Every measure is in the player's own torso lengths (shoulders to hips),
//! so a small child far away and a grown-up near the camera read the same.
//! A short low-pass on the joints keeps the phone's keypoint jitter (about
//! 0.02-0.07 torso lengths a frame) far below every threshold. No move
//! needs a single arm raised, none is held (so the core's hands-on-head
//! pause stays apart), and the jump is the same as Lily Hop's.

use dadtainment_sdk::{Body, Turning, Vec2, landmark as lm};

/// A launch: both wrists this far above the shoulders (torso lengths),
/// having both been this far below them within LAUNCH_WINDOW.
pub const HIGH: f32 = 0.7;
pub const LOW: f32 = 0.5;
const LAUNCH_WINDOW: f32 = 0.6;
/// A circle: the wrists this far apart, near shoulder height, then both
/// high within CIRCLE_WINDOW.
pub const WIDE: f32 = 2.0;
const CIRCLE_WINDOW: f32 = 1.6;
/// A jump: the hips this many torso lengths above where they stand, the
/// shoulders at least this share of it.
pub const JUMP_RISE: f32 = 0.17;
const JUMP_SHOULDERS: f32 = 0.6;
/// Springing out of a charged crouch: a lower rise, rising this fast.
pub const SPRING_RISE: f32 = 0.08;
pub const SPRING_SPEED: f32 = 0.9;
/// A crouch: the hips and the shoulders both this far below standing; it
/// shows fully at CROUCH_FULL. Held CROUCH_HOLD it charges, for CHARGE_KEEP
/// after rising.
pub const CROUCH_DROP: f32 = 0.24;
const CROUCH_FULL: f32 = 0.45;
const CROUCH_HOLD: f32 = 0.22;
const CHARGE_KEEP: f32 = 1.2;
/// After a jump the hips come back within this of standing before the next
/// one counts, and not sooner than this (s).
const REARM: f32 = 0.08;
const REFRACTORY: f32 = 0.4;
/// Within this of the baseline, they're standing (the baseline follows);
/// off it this long without jumping, it's their new stance.
const STILL: f32 = 0.06;
const ADOPT_SECS: f32 = 3.0;
/// A clap: the wrists this far apart, then this close within CLAP_WINDOW,
/// in front of the chest, the hands not rising faster than CLAP_RISE.
const CLAP_APART: f32 = 0.75;
const CLAP_TOGETHER: f32 = 0.3;
const CLAP_WINDOW: f32 = 0.5;
const CLAP_COOL: f32 = 0.6;
const CLAP_RISE: f32 = 1.5;
/// Moves this close are one action (a jump with the arms thrown up), unless
/// the second springs.
const ONE_ACTION: f32 = 0.45;
/// The joints' light low-pass against jitter (s), and the aim's own.
const SMOOTH: f32 = 0.035;
const AIM_SMOOTH: f32 = 0.2;
/// Hips and shoulders count from this visibility; wrists from WRIST_SEEN.
const FAINT: f32 = 0.04;
const WRIST_SEEN: f32 = 0.3;

/// Exponential smoothing towards `target` with time constant `tau`.
pub fn ema(cur: f32, target: f32, dt: f32, tau: f32) -> f32 {
    cur + (target - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A move the reader saw this frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Move {
    /// Both arms thrust up: a shell.
    Launch,
    /// Both arms swept out and up: a ring.
    Circle,
    /// A clap: crackles.
    Clap,
    /// A jump: comets.
    Jump,
    /// Crouch, then spring: the giant one.
    Spring,
}

impl Move {
    pub const ALL: [Move; 5] = [
        Move::Launch,
        Move::Circle,
        Move::Clap,
        Move::Jump,
        Move::Spring,
    ];

    /// A move by name (the desktop's `bot=` start option).
    pub fn from_arg(s: &str) -> Option<Move> {
        match s {
            "launch" => Some(Move::Launch),
            "circle" => Some(Move::Circle),
            "clap" => Some(Move::Clap),
            "jump" => Some(Move::Jump),
            "spring" => Some(Move::Spring),
            _ => None,
        }
    }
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
    /// The wrists, smoothed (world units), and whether each is seen.
    wrists: [Vec2; 2],
    wrists_seen: [bool; 2],
    wrists_started: bool,
    /// The wrists' middle's upward speed (torso lengths a second).
    hands_rise: f32,
    /// Seconds since both hands were last down (or out wide), and whether
    /// the arms went out wide since they were down.
    since_low: f32,
    since_wide: f32,
    wide_since_low: bool,
    /// The arms may launch (they came down, or out wide, since the last).
    arms_armed: bool,
    apart: f32,
    clap_cool: f32,
    /// Seconds since the last move.
    since_move: f32,
    /// The aim, -1 (turned to their left: the screen's left) .. 1, held
    /// while the hands are up or the body moves.
    pub aim: f32,
    /// 0 (standing) .. 1 (a deep crouch).
    pub crouch: f32,
    /// A crouch held long enough: the next jump or launch springs.
    pub charged: bool,
    /// How high the hands are, 0 (down) .. 1 (overhead): the HUD's hint.
    pub reach: f32,
    /// This frame's move, if any.
    pub moved: Option<Move>,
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
        self.moved = None;
        self.cool = (self.cool - dt).max(0.0);
        self.clap_cool = (self.clap_cool - dt).max(0.0);
        self.apart = (self.apart - dt).max(0.0);
        self.since_low += dt;
        self.since_wide += dt;
        self.since_move += dt;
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
            self.reach = ema(self.reach, 0.0, dt, 0.3);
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

        // The jumps (Lily Hop's reading): a hop, or a spring when charged.
        if !self.armed && rise_h < REARM {
            self.armed = true;
        }
        let mut jumped = None;
        if self.armed && self.cool <= 0.0 {
            let hop = rise_h > JUMP_RISE && rise_s > JUMP_RISE * JUMP_SHOULDERS;
            let spring = self.charge > 0.0
                && rise_h > SPRING_RISE
                && rise_s > 0.0
                && self.speed > SPRING_SPEED;
            if hop || spring {
                jumped = Some(if self.charge > 0.0 {
                    Move::Spring
                } else {
                    Move::Jump
                });
                self.armed = false;
                self.cool = REFRACTORY;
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

        // The arms.
        let arms = self.arms(b, sh_y, hip_y, t, dt, rise_h);

        // One move a frame: a spring beats everything (it is the biggest),
        // then the arms' moves, then a plain jump.
        let mut moved = match (jumped, arms) {
            (Some(Move::Spring), _) => Some(Move::Spring),
            (_, Some(a)) => Some(a),
            (j, None) => j,
        };
        // A launch or circle out of a charged crouch springs too.
        if self.charge > 0.0 && matches!(moved, Some(Move::Launch | Move::Circle | Move::Jump)) {
            moved = Some(Move::Spring);
        }
        if moved == Some(Move::Spring) {
            self.charge = 0.0;
            self.charged = false;
            self.low_for = 0.0;
        }
        // A second reading of the same action (the arms reaching the top
        // just after the jump) is not a second move.
        if moved.is_some() && moved != Some(Move::Spring) && self.since_move < ONE_ACTION {
            moved = None;
        }
        if moved.is_some() {
            self.since_move = 0.0;
        }
        self.moved = moved;

        // The aim: read only while they stand calmly with the hands down.
        let calm = rise_h.abs() < 0.1 && drop < 0.12 && self.speed.abs() < 0.8 && self.reach < 0.45;
        if calm {
            let turn = self.turning.update(b, dt);
            self.aim = ema(self.aim, turn, dt, AIM_SMOOTH);
        }
    }

    /// The arm moves: a launch, a circle or a clap.
    fn arms(
        &mut self,
        b: &Body,
        sh_y: f32,
        hip_y: f32,
        t: f32,
        dt: f32,
        rise_h: f32,
    ) -> Option<Move> {
        let raw = [b.joint_raw(lm::LEFT_WRIST), b.joint_raw(lm::RIGHT_WRIST)];
        let seen = [raw[0].1 >= WRIST_SEEN, raw[1].1 >= WRIST_SEEN];
        let mid_before = (self.wrists[0].y + self.wrists[1].y) * 0.5;
        for k in 0..2 {
            if seen[k] {
                self.wrists[k] = if self.wrists_started && self.wrists_seen[k] {
                    Vec2::new(
                        ema(self.wrists[k].x, raw[k].0.x, dt, SMOOTH),
                        ema(self.wrists[k].y, raw[k].0.y, dt, SMOOTH),
                    )
                } else {
                    raw[k].0
                };
            }
        }
        let had = self.wrists_started && self.wrists_seen[0] && self.wrists_seen[1];
        self.wrists_seen = seen;
        self.wrists_started = true;
        if !(seen[0] && seen[1]) {
            self.hands_rise = 0.0;
            self.reach = ema(self.reach, 0.0, dt, 0.3);
            return None;
        }
        let [lw, rw] = self.wrists;
        let mid_y = (lw.y + rw.y) * 0.5;
        if had {
            self.hands_rise = ema(
                self.hands_rise,
                (mid_y - mid_before) / dt.max(1e-3) / t,
                dt,
                0.05,
            );
        }
        // Heights above the shoulders, and the spread, in torso lengths.
        let (hl, hr) = ((lw.y - sh_y) / t, (rw.y - sh_y) / t);
        let spread = (lw.x - rw.x).abs() / t;
        self.reach = ema(self.reach, smoothstep(-LOW, HIGH, hl.min(hr)), dt, 0.08);

        let low = hl < -LOW && hr < -LOW;
        let wide = spread > WIDE && hl > -0.65 && hr > -0.65 && hl < HIGH && hr < HIGH;
        let high = hl > HIGH && hr > HIGH;
        if low {
            self.since_low = 0.0;
            self.wide_since_low = false;
            self.arms_armed = true;
        }
        if wide {
            self.since_wide = 0.0;
            self.wide_since_low = true;
            self.arms_armed = true;
        }
        let mut out = None;
        if high && self.arms_armed {
            if self.wide_since_low && self.since_wide < CIRCLE_WINDOW {
                out = Some(Move::Circle);
            } else if self.since_low < LAUNCH_WINDOW {
                out = Some(Move::Launch);
            }
            if out.is_some() {
                self.arms_armed = false;
                self.wide_since_low = false;
            }
        }

        // A clap in front of the chest, the hands not on their way up.
        let d = lw.distance(rw) / t;
        let front = mid_y > hip_y - 0.1 * t && mid_y < sh_y + 0.45 * t;
        if d > CLAP_APART {
            self.apart = CLAP_WINDOW;
        } else if d < CLAP_TOGETHER
            && self.apart > 0.0
            && front
            && self.clap_cool <= 0.0
            && rise_h.abs() < 0.12
            && self.hands_rise.abs() < CLAP_RISE
            && out.is_none()
        {
            self.apart = 0.0;
            self.clap_cool = CLAP_COOL;
            out = Some(Move::Clap);
        }
        out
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

    /// An arm: raised `elev` degrees from hanging down (180: straight up),
    /// in a plane `plane` degrees from the body's side (0: out to the side,
    /// as in a jumping jack; 90: forward).
    #[derive(Clone, Copy)]
    pub struct Arm {
        pub elev: f32,
        pub plane: f32,
    }

    impl Arm {
        pub const DOWN: Arm = Arm {
            elev: 8.0,
            plane: 20.0,
        };
        pub fn up_front(elev: f32) -> Arm {
            Arm { elev, plane: 80.0 }
        }
        pub fn side(elev: f32) -> Arm {
            Arm { elev, plane: 5.0 }
        }
    }

    /// A pose, built in metres and projected flat like the camera sees it.
    #[derive(Clone, Copy)]
    pub struct Pose {
        /// Turned this many degrees to the player's own right.
        pub turn: f32,
        /// Everything lifted (metres: a jump).
        pub up: f32,
        /// Crouched this far down (metres).
        pub crouch: f32,
        pub left: Arm,
        pub right: Arm,
        /// Both hands placed by hand instead: their half spacing (m) and
        /// height above the hips (m), a little in front.
        pub hands: Option<(f32, f32)>,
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
                left: Arm::DOWN,
                right: Arm::DOWN,
                hands: None,
                knee_l: 0.0,
                knee_r: 0.0,
                scale: 400.0,
                wide: 0.2,
            }
        }
    }

    /// The arm's length (m): about 1.1 torsos, grown-up or child.
    const ARM: f32 = 0.56;

    /// The body (facing the camera along +z, the player's left at -x as in
    /// the mirrored picture), turned, then projected; joints going behind
    /// the body are seen less. `noise`: jitter of 0.03 torso a frame and
    /// visibility noise, as the phone gives.
    pub fn body(p: Pose, noise: Option<&mut Noise>) -> Body {
        let a = p.turn.to_radians();
        let w = p.wide;
        let c = p.crouch;
        let hip_y = 0.92 - c + p.up;
        let sh_y = 1.42 - c * 0.92 + p.up;
        let arm = |arm: Arm, side: f32| {
            let (e, pl) = (arm.elev.to_radians(), arm.plane.to_radians());
            let d = [e.sin() * pl.cos() * side, -e.cos(), e.sin() * pl.sin()];
            let s = [w * side, sh_y, 0.0];
            let wrist = [
                s[0] + d[0] * ARM,
                s[1] + d[1] * ARM,
                s[2] + d[2] * ARM + 0.05,
            ];
            let elbow = [
                s[0] + d[0] * ARM * 0.5,
                s[1] + d[1] * ARM * 0.5,
                s[2] + d[2] * ARM * 0.5,
            ];
            (elbow, wrist)
        };
        let (mut el, mut wl) = arm(p.left, -1.0);
        let (mut er, mut wr) = arm(p.right, 1.0);
        if let Some((half, height)) = p.hands {
            wl = [-half, hip_y + height, 0.25];
            wr = [half, hip_y + height, 0.25];
            el = [-w - 0.05, (sh_y + hip_y + height) * 0.5, 0.1];
            er = [w + 0.05, (sh_y + hip_y + height) * 0.5, 0.1];
        }
        let pts: [(usize, [f32; 3]); 15] = [
            (lm::NOSE, [0.0, sh_y + 0.2, 0.11]),
            (lm::LEFT_EAR, [-0.075, sh_y + 0.22, 0.0]),
            (lm::RIGHT_EAR, [0.075, sh_y + 0.22, 0.0]),
            (lm::LEFT_SHOULDER, [-w, sh_y, 0.0]),
            (lm::RIGHT_SHOULDER, [w, sh_y, 0.0]),
            (lm::LEFT_ELBOW, el),
            (lm::RIGHT_ELBOW, er),
            (lm::LEFT_WRIST, wl),
            (lm::RIGHT_WRIST, wr),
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

    /// Feeds `secs` of poses from `f(t)` (t from 0); returns the moves seen.
    pub fn feed(
        r: &mut Reader,
        secs: f32,
        noise: &mut Option<Noise>,
        f: impl Fn(f32) -> Pose,
    ) -> Vec<Move> {
        let mut moves = Vec::new();
        let n = (secs / DT).round() as usize;
        for k in 0..n {
            let b = body(f(k as f32 * DT), noise.as_mut());
            r.update(&b, DT);
            moves.extend(r.moved);
        }
        moves
    }

    /// 0 .. 1 over [t0, t0 + secs], eased.
    fn ramp(t: f32, t0: f32, secs: f32) -> f32 {
        smoothstep(0.0, 1.0, (t - t0) / secs)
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

    /// Both arms down, then thrust up in front over `secs` from t0, held up
    /// until `hold_until`, then down again.
    fn thrust(t: f32, t0: f32, secs: f32, hold_until: f32) -> Arm {
        let up = ramp(t, t0, secs) * (1.0 - ramp(t, hold_until, 0.5));
        Arm {
            elev: 8.0 + 162.0 * up,
            plane: 80.0,
        }
    }

    fn settled(noise: bool) -> (Reader, Option<Noise>) {
        let mut r = Reader::default();
        let mut n = noise.then_some(Noise(7));
        feed(&mut r, 2.0, &mut n, |_| Pose::default());
        (r, n)
    }

    const SIZES: [(f32, f32); 2] = [(400.0, 0.2), (180.0, 0.14)];

    #[test]
    fn standing_in_heavy_jitter_does_nothing() {
        for (scale, wide) in SIZES {
            let mut r = Reader::default();
            let mut n = Some(Noise(3));
            let moves = feed(&mut r, 30.0, &mut n, |_| Pose {
                scale,
                wide,
                ..Pose::default()
            });
            assert!(moves.is_empty(), "{scale}: {moves:?}");
            assert!(r.crouch < 0.2 && !r.charged);
            assert!(r.aim.abs() < 0.15, "{scale}: aim {}", r.aim);
        }
    }

    #[test]
    fn arms_down_then_thrust_up_launches_once() {
        for (scale, wide) in SIZES {
            for secs in [0.25, 0.6] {
                let mut r = Reader::default();
                let mut n = Some(Noise(9));
                feed(&mut r, 2.0, &mut n, |_| Pose {
                    scale,
                    wide,
                    ..Pose::default()
                });
                let moves = feed(&mut r, 4.0, &mut n, |t| {
                    let a = thrust(t, 0.5, secs, 2.5);
                    Pose {
                        scale,
                        wide,
                        left: a,
                        right: a,
                        ..Pose::default()
                    }
                });
                assert_eq!(moves, vec![Move::Launch], "{scale}, {secs} s");
            }
        }
    }

    #[test]
    fn a_thrust_only_half_way_up_still_launches() {
        // Arms forward and up at 130 degrees: the wrists just above the head.
        let (mut r, mut n) = settled(true);
        let moves = feed(&mut r, 3.0, &mut n, |t| {
            let a = Arm {
                elev: 8.0 + 122.0 * ramp(t, 0.5, 0.35),
                plane: 80.0,
            };
            Pose {
                left: a,
                right: a,
                ..Pose::default()
            }
        });
        assert_eq!(moves, vec![Move::Launch]);
    }

    #[test]
    fn launching_again_and_again_counts_each_once() {
        let (mut r, mut n) = settled(true);
        let moves = feed(&mut r, 8.0, &mut n, |t| {
            let k = t.rem_euclid(2.0);
            let a = thrust(k, 0.3, 0.3, 1.0);
            Pose {
                left: a,
                right: a,
                ..Pose::default()
            }
        });
        assert_eq!(moves, vec![Move::Launch; 4], "{moves:?}");
    }

    #[test]
    fn one_arm_raised_never_launches() {
        // Raising one hand (joining a seat), a wave overhead, a salute-like
        // arm forward and up: none launch, held or repeated.
        for (scale, wide) in SIZES {
            let (mut r, mut n) = settled(true);
            let moves = feed(&mut r, 10.0, &mut n, |t| {
                let k = t.rem_euclid(2.5);
                let right = match (t / 2.5) as u32 % 3 {
                    0 => Arm::side(8.0 + 160.0 * ramp(k, 0.2, 0.3)),
                    1 => Arm {
                        elev: 150.0 + 20.0 * (t * 9.0).sin(),
                        plane: 10.0,
                    },
                    _ => Arm::up_front(8.0 + 130.0 * ramp(k, 0.2, 0.25)),
                };
                Pose {
                    scale,
                    wide,
                    right,
                    ..Pose::default()
                }
            });
            assert!(moves.is_empty(), "{scale}: {moves:?}");
        }
    }

    #[test]
    fn hands_on_the_head_or_raised_slowly_never_launch() {
        let (mut r, mut n) = settled(true);
        // The core's pause pose: the hands brought onto the head quickly.
        let moves = feed(&mut r, 4.0, &mut n, |t| {
            let k = ramp(t, 0.3, 0.4);
            Pose {
                hands: Some((0.2 - 0.12 * k, 0.1 + 0.62 * k)),
                ..Pose::default()
            }
        });
        assert!(moves.is_empty(), "hands on head: {moves:?}");
        let (mut r, mut n) = settled(true);
        // Both arms raised slowly (a stretch over three seconds).
        let moves = feed(&mut r, 5.0, &mut n, |t| {
            let a = Arm::up_front(8.0 + 162.0 * ramp(t, 0.5, 3.0));
            Pose {
                left: a,
                right: a,
                ..Pose::default()
            }
        });
        assert!(moves.is_empty(), "stretch: {moves:?}");
    }

    #[test]
    fn a_big_circle_with_both_arms_is_a_circle() {
        for (scale, wide) in SIZES {
            let mut r = Reader::default();
            let mut n = Some(Noise(13));
            feed(&mut r, 2.0, &mut n, |_| Pose {
                scale,
                wide,
                ..Pose::default()
            });
            // Out to the sides and over the top in a second, like a
            // jumping jack's arms.
            let moves = feed(&mut r, 4.0, &mut n, |t| {
                let a = Arm::side(8.0 + 165.0 * ramp(t, 0.5, 1.0) * (1.0 - ramp(t, 2.5, 0.8)));
                Pose {
                    scale,
                    wide,
                    left: a,
                    right: a,
                    ..Pose::default()
                }
            });
            assert_eq!(moves, vec![Move::Circle], "{scale}");
        }
    }

    #[test]
    fn arms_out_wide_and_held_do_nothing() {
        let (mut r, mut n) = settled(true);
        let moves = feed(&mut r, 6.0, &mut n, |t| {
            let a = Arm::side(8.0 + 82.0 * ramp(t, 0.3, 0.6));
            Pose {
                left: a,
                right: a,
                ..Pose::default()
            }
        });
        assert!(moves.is_empty(), "{moves:?}");
    }

    #[test]
    fn a_clap_crackles_and_a_launch_does_not_clap() {
        let (mut r, mut n) = settled(true);
        let moves = feed(&mut r, 2.0, &mut n, |t| {
            let half = if t < 0.6 {
                0.45
            } else if t < 0.8 {
                0.45 - 0.42 * (t - 0.6) / 0.2
            } else {
                0.03
            };
            Pose {
                hands: Some((half, 0.35)),
                ..Pose::default()
            }
        });
        assert_eq!(moves, vec![Move::Clap]);
        // Hands brought together and up in one throw (a launch with the
        // hands touching): a launch, not a clap.
        let (mut r, mut n) = settled(true);
        let moves = feed(&mut r, 3.0, &mut n, |t| {
            let k = ramp(t, 0.5, 0.35);
            Pose {
                hands: Some((0.3 - 0.27 * k, -0.05 + 1.25 * k)),
                ..Pose::default()
            }
        });
        assert_eq!(moves, vec![Move::Launch], "{moves:?}");
    }

    #[test]
    fn a_jump_is_comets_and_crouch_then_spring_is_the_big_one() {
        for (height, scale, wide) in [(0.12, 400.0, 0.2), (0.1, 180.0, 0.14)] {
            let mut r = Reader::default();
            let mut n = Some(Noise(9));
            feed(&mut r, 2.0, &mut n, |_| Pose {
                scale,
                wide,
                ..Pose::default()
            });
            let moves = feed(&mut r, 2.0, &mut n, |t| Pose {
                scale,
                wide,
                up: jump_at(t, 0.5, height, 0.35),
                ..Pose::default()
            });
            assert_eq!(moves, vec![Move::Jump], "{height} m at {scale}");
        }
        let (mut r, mut n) = settled(true);
        let moves = feed(&mut r, 3.0, &mut n, |t| {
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
        assert_eq!(moves, vec![Move::Spring]);
        assert!(!r.charged, "the charge is spent");
    }

    #[test]
    fn crouch_then_thrust_the_arms_up_springs_once() {
        let (mut r, mut n) = settled(true);
        // Crouch with the arms down, then rise (no jump) throwing the arms
        // up: one giant firework, not a launch as well.
        let moves = feed(&mut r, 4.0, &mut n, |t| {
            let crouch = 0.22 * (ramp(t, 0.2, 0.3) - ramp(t, 1.0, 0.3));
            let a = thrust(t, 1.05, 0.35, 2.5);
            Pose {
                crouch,
                left: a,
                right: a,
                ..Pose::default()
            }
        });
        assert_eq!(moves, vec![Move::Spring], "{moves:?}");
    }

    #[test]
    fn jumping_with_the_arms_up_is_one_move() {
        let (mut r, mut n) = settled(true);
        let moves = feed(&mut r, 3.0, &mut n, |t| {
            let a = thrust(t, 0.5, 0.3, 1.5);
            Pose {
                left: a,
                right: a,
                up: jump_at(t, 0.55, 0.12, 0.35),
                ..Pose::default()
            }
        });
        assert_eq!(moves.len(), 1, "{moves:?}");
    }

    #[test]
    fn marching_and_waving_do_nothing() {
        let (mut r, mut n) = settled(true);
        let moves = feed(&mut r, 8.0, &mut n, |t| {
            let s = (t * std::f32::consts::TAU * 1.6).sin();
            // March in place, swinging the arms like walking.
            let left = Arm {
                elev: 8.0 + 30.0 * s.max(0.0),
                plane: 85.0,
            };
            let right = Arm {
                elev: 8.0 + 30.0 * (-s).max(0.0),
                plane: 85.0,
            };
            Pose {
                knee_l: 0.25 * s.max(0.0),
                knee_r: 0.25 * (-s).max(0.0),
                up: 0.015 * s.abs(),
                left,
                right,
                ..Pose::default()
            }
        });
        assert!(moves.is_empty(), "march: {moves:?}");
        // Waving both hands low in front.
        let moves = feed(&mut r, 6.0, &mut n, |t| {
            let half = 0.25 + 0.1 * (t * 8.0).sin();
            Pose {
                hands: Some((half, 0.2)),
                ..Pose::default()
            }
        });
        assert!(moves.is_empty(), "wave: {moves:?}");
    }

    #[test]
    fn turning_aims_and_the_aim_holds_through_the_launch() {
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
            let moves = feed(&mut r, 3.0, &mut n, |t| {
                let a = thrust(t, 0.3, 0.3, 1.5);
                Pose {
                    turn: deg,
                    scale,
                    wide,
                    left: a,
                    right: a,
                    ..Pose::default()
                }
            });
            assert_eq!(moves, vec![Move::Launch], "{deg} at {scale}");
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
            assert!(r.moved.is_none());
        }
        assert!(r.crouch < 0.1 && !r.charged);
    }
}
