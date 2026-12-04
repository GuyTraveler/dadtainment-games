//! Reading a mech pilot from a pose: march in place to walk, turn the body
//! to steer (a lean does nothing), punch or swing an arm to knock into
//! what's in front, both arms up then down for a ground slam. 2D joints
//! only.
//!
//! The walking cadence is Lost Temple's reader (gesture.rs there), tuned on
//! the S21 FE playtest (torso ~190 units at living-room distance, ~1.5 units
//! of jitter at ~27 Hz): several stepping signals band-passed to 0.5-4 Hz,
//! any one is enough, with hysteresis so it never flickers. It is copied,
//! not re-tuned: its thresholds are the validated ones.
//!
//! What's new for the mech, all in torso lengths (TL, shoulders to hips)
//! and calibrated against the player's own neutral:
//! - **Turn**: the shoulders' centre leaning off the hips' (as Lost Temple)
//!   plus the head turning with the shoulders (the nose off the shoulders'
//!   centre), each against a neutral learnt while standing, with a dead
//!   zone, then heavily damped: a giant turns slowly and never twitches.
//! - **Punch / swing**: one wrist moving fast (a filtered velocity) and out
//!   of the marching band: at or above shoulder height, or well out to the
//!   side. Arms pumping while marching stay low and close, so they don't
//!   punch. One punch per arm per cooldown.
//! - **Slam**: both wrists above the head (a V, never one arm alone), then
//!   both down below the shoulders within a moment.
//!
//! Joints are in the play field's world units (y up), mirrored like a
//! mirror: the player's left hand is on the screen's left, and it's the
//! mech's left hand too (the mech is seen from behind).

use dadtainment_sdk::{Body, Turning, Vec2, landmark as lm};

const LEFT_EAR: usize = 7;
const RIGHT_EAR: usize = 8;

/// The turn's damping (s) on top of the SDK reader's own smoothing: a
/// giant turns heavily and never twitches.
const TURN_TAU: f32 = 0.3;
/// Arms up: both wrists this far (TL) over the nose. The top of the head
/// is about 0.35 over it, so hands on the head never count.
const UP_ABOVE_HEAD: f32 = 0.5;
/// A kick: the foot (ankle) moving this fast (TL/s), up near the knee's
/// height (a foot thrust at the camera: above this, TL from the hips) or
/// well out to the side. Marching keeps the ankle under the knee, about
/// 0.85 TL below the hips at the highest knee lift.
pub const KICK_SPEED: f32 = 2.6;
const KICK_HIGH: f32 = -0.45;
const KICK_WIDE: f32 = 0.7;
/// Without ankles (often cropped): the knee alone, faster than a step and
/// up to the hips' height or out to the side (a marching knee peaks about
/// 0.16 TL under the hips).
const KNEE_SPEED: f32 = 2.0;
const KNEE_HIGH: f32 = -0.08;
const KNEE_WIDE: f32 = 0.55;
pub const KICK_COOLDOWN: f32 = 0.7;
/// Each stepping signal's strength at a gentle jog or march: a score of 1
/// (Lost Temple's playtest values).
const BOB_REF: f32 = 0.03;
const KNEES_REF: f32 = 0.08;
const ARMS_REF: f32 = 0.1;
const SWAY_REF: f32 = 0.03;
const START: f32 = 0.4;
const START_SECS: f32 = 0.25;
const STOP: f32 = 0.22;
const STILL_SECS: f32 = 1.0;
pub const COMFORT: f32 = 0.8;
const EXTRA: f32 = 0.3;

/// A punch: the wrist's speed (TL/s) and where it must be. A brisk punch
/// moves the wrist ~0.8 TL in 0.2 s (4 TL/s); jitter alone reads ~0.3.
pub const PUNCH_SPEED: f32 = 2.4;
/// At or above this height relative to the shoulders (TL), or this far out
/// to the side of its own shoulder.
const PUNCH_HIGH: f32 = -0.15;
const PUNCH_WIDE: f32 = 0.6;
pub const PUNCH_COOLDOWN: f32 = 0.45;
/// A slam: arms up at least this long, then down within this long.
const SLAM_UP_SECS: f32 = 0.12;
const SLAM_WINDOW: f32 = 0.9;
pub const SLAM_COOLDOWN: f32 = 1.2;

/// Exponential smoothing towards `target` with time constant `tau`.
pub fn ema(cur: f32, target: f32, dt: f32, tau: f32) -> f32 {
    cur + (target - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mid(a: Vec2, b: Vec2) -> Vec2 {
    (a + b) * 0.5
}

/// One signal's strength in the stepping band (Lost Temple's).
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
        self.slow = ema(self.slow, self.fast, dt, 0.25);
        let h = self.fast - self.slow;
        self.slow2 = ema(self.slow2, h, dt, 0.25);
        let b = h - self.slow2;
        self.power = ema(self.power, b * b, dt, 0.7);
        self.power.sqrt()
    }

    pub fn fade(&mut self, dt: f32) -> f32 {
        self.started = false;
        self.power = ema(self.power, 0.0, dt, 0.5);
        self.power.sqrt()
    }

    pub fn rms(&self) -> f32 {
        self.power.sqrt()
    }
}

/// A wrist's motion relative to the shoulders, in TL: a light low-pass
/// against jitter and a filtered velocity.
#[derive(Clone, Debug, Default)]
struct Wrist {
    started: bool,
    pos: Vec2,
    vel: Vec2,
    cooldown: f32,
}

impl Wrist {
    fn feed(&mut self, p: Vec2, dt: f32) {
        if !self.started {
            self.started = true;
            self.pos = p;
            self.vel = Vec2::ZERO;
            return;
        }
        let prev = self.pos;
        self.pos = Vec2::new(ema(prev.x, p.x, dt, 0.035), ema(prev.y, p.y, dt, 0.035));
        let v = (self.pos - prev) / dt.max(1e-4);
        self.vel = Vec2::new(
            ema(self.vel.x, v.x, dt, 0.06),
            ema(self.vel.y, v.y, dt, 0.06),
        );
    }
}

/// What a pilot wants this frame (also what the autopilot fills in).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// 0 (standing) .. ~1.1: the walking pace.
    pub drive: f32,
    /// -1 (left) .. 1 (right), damped.
    pub turn: f32,
    /// A punch this frame with the left / right arm, and how high
    /// (-1 low .. 1 high, relative to the shoulders).
    pub punch_left: Option<f32>,
    pub punch_right: Option<f32>,
    pub slam: bool,
    /// Both arms up (the slam's wind-up, the co-op push).
    pub arms_up: bool,
    /// A kick with the left / right leg (true: out to the side).
    pub kick_left: Option<bool>,
    pub kick_right: Option<bool>,
}

/// One player's reading, updated every frame.
#[derive(Clone, Debug, Default)]
pub struct Reader {
    started: bool,
    torso: f32,
    base_hip: f32,
    base_sh: f32,
    /// Which way the body faces (the SDK's turn reader: this player's own
    /// neutral, smoothed, a dead zone).
    turning: Turning,
    knee_l: Wrist,
    knee_r: Wrist,
    ankle_l: Wrist,
    ankle_r: Wrist,
    bob: Band,
    knees: Band,
    arms: Band,
    sway: Band,
    edge: f32,
    left: Wrist,
    right: Wrist,
    up_secs: f32,
    since_up: f32,
    slam_cool: f32,
    pub moving: bool,
    pub score: f32,
    pub drive: f32,
    pub turn: f32,
    pub arms_up: bool,
    /// Events from the last update.
    pub punch_left: Option<f32>,
    pub punch_right: Option<f32>,
    pub slam: bool,
    /// A kick this frame with the left / right leg (true: out to the side).
    pub kick_left: Option<bool>,
    pub kick_right: Option<bool>,
}

impl Reader {
    pub fn intent(&self) -> Intent {
        Intent {
            drive: self.drive,
            turn: self.turn,
            punch_left: self.punch_left,
            punch_right: self.punch_right,
            slam: self.slam,
            arms_up: self.arms_up,
            kick_left: self.kick_left,
            kick_right: self.kick_right,
        }
    }

    /// The player faces the TV now (the ready check): their neutral facing.
    pub fn calibrate(&mut self, b: &Body) {
        self.turning.calibrate(b);
        self.turn = 0.0;
    }

    /// The four stepping signals' scores (bob, knees, arms, sway).
    pub fn scores(&self) -> [f32; 4] {
        [
            self.bob.rms() / BOB_REF,
            self.knees.rms() / KNEES_REF,
            self.arms.rms() / ARMS_REF,
            self.sway.rms() / SWAY_REF,
        ]
    }

    /// Reads one frame. Missing hips or shoulders: everything eases off.
    pub fn update(&mut self, b: &Body, dt: f32) {
        self.punch_left = None;
        self.punch_right = None;
        self.kick_left = None;
        self.kick_right = None;
        self.slam = false;
        self.knee_l.cooldown = (self.knee_l.cooldown - dt).max(0.0);
        self.knee_r.cooldown = (self.knee_r.cooldown - dt).max(0.0);
        self.slam_cool = (self.slam_cool - dt).max(0.0);
        self.left.cooldown = (self.left.cooldown - dt).max(0.0);
        self.right.cooldown = (self.right.cooldown - dt).max(0.0);
        // Which way the body faces first: turned well round, the far side is
        // faint, and the turn reader still reads it.
        let facing = self.turning.update(b, dt);
        self.turn = ema(self.turn, facing, dt, TURN_TAU);
        // A turned body shows its far shoulder and hip faintly: still there.
        let seen = |i: usize| {
            b.joint(i)
                .or_else(|| (b.joint_raw(i).1 >= 0.15).then(|| b.joint_raw(i).0))
        };
        let (Some(lh), Some(rh), Some(ls), Some(rs)) = (
            seen(lm::LEFT_HIP),
            seen(lm::RIGHT_HIP),
            seen(lm::LEFT_SHOULDER),
            seen(lm::RIGHT_SHOULDER),
        ) else {
            self.drive = ema(self.drive, 0.0, dt, 0.6);
            self.moving = self.drive > 0.2;
            for w in [
                &mut self.knee_l,
                &mut self.knee_r,
                &mut self.ankle_l,
                &mut self.ankle_r,
            ] {
                w.started = false;
            }
            self.arms_up = false;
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
        self.base_hip = ema(self.base_hip, hip.y, dt, 0.8);
        self.base_sh = ema(self.base_sh, sh.y, dt, 0.8);
        self.torso = ema(self.torso, torso_now, dt, 1.5);

        // ---- the walking cadence (Lost Temple's reader) ----
        let (lw, rw) = (b.joint(lm::LEFT_WRIST), b.joint(lm::RIGHT_WRIST));
        self.bob.feed((hip.y + sh.y) * 0.5 / t, dt);
        self.sway.feed(sh.x / t, dt);
        match (b.joint(lm::LEFT_KNEE), b.joint(lm::RIGHT_KNEE)) {
            (Some(l), Some(r)) => self.knees.feed((l.y - r.y) / t, dt),
            _ => self.knees.fade(dt),
        };
        match (lw, rw) {
            (Some(l), Some(r)) if l.y < sh.y + t * 0.3 && r.y < sh.y + t * 0.3 => {
                self.arms.feed((l.y - r.y) / t, dt)
            }
            _ => self.arms.fade(dt),
        };
        let [bob, knees, arms, sway] = self.scores();
        let mut s = [knees, arms, bob * 0.8, sway * 0.7];
        s.sort_by(|a, b| b.total_cmp(a));
        self.score = (s[0] + 0.15 * s[1]).min(3.0);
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

        // ---- turning: the body turning on the spot (never a lean) ----

        // ---- legs: kicks ----
        self.kicks(b, hip, lh, rh, t, dt);

        // ---- arms: up (a V), punches, the slam ----
        // Up means well over the head: hands on the head (the pause pose)
        // stay below this, so they never wind up a slam.
        let head = b
            .joint(lm::NOSE)
            .or_else(|| b.joint(LEFT_EAR))
            .or_else(|| b.joint(RIGHT_EAR));
        let head_y = head.map_or(sh.y + t * 0.6, |n| n.y);
        let up = matches!((lw, rw), (Some(l), Some(r)) if l.y > head_y + UP_ABOVE_HEAD * t && r.y > head_y + UP_ABOVE_HEAD * t);
        self.arms_up = up;
        if up {
            self.up_secs += dt;
            self.since_up = 0.0;
        } else {
            if self.up_secs >= SLAM_UP_SECS {
                self.since_up += dt;
            }
            let down = matches!((lw, rw), (Some(l), Some(r)) if l.y < sh.y && r.y < sh.y);
            if down
                && self.up_secs >= SLAM_UP_SECS
                && self.since_up <= SLAM_WINDOW
                && self.slam_cool <= 0.0
            {
                self.slam = true;
                self.slam_cool = SLAM_COOLDOWN;
                // A slam is not also a pair of punches.
                self.left.cooldown = PUNCH_COOLDOWN;
                self.right.cooldown = PUNCH_COOLDOWN;
            }
            if self.since_up > SLAM_WINDOW || self.slam {
                self.up_secs = 0.0;
                self.since_up = 0.0;
            }
        }
        let wind_up = self.up_secs > 0.0;
        for (w, joint, shoulder, side) in [
            (&mut self.left, lw, ls, -1.0f32),
            (&mut self.right, rw, rs, 1.0),
        ] {
            let Some(j) = joint else {
                w.started = false;
                continue;
            };
            w.feed((j - sh) / t, dt);
            let rel_y = (j.y - shoulder.y) / t;
            let out = (j.x - shoulder.x) * side / t;
            let placed = rel_y > PUNCH_HIGH || out > PUNCH_WIDE;
            if !wind_up && !up && w.cooldown <= 0.0 && placed && w.vel.length() > PUNCH_SPEED {
                w.cooldown = PUNCH_COOLDOWN;
                let height = (rel_y * 1.5).clamp(-1.0, 1.0);
                if side < 0.0 {
                    self.punch_left = Some(height)
                } else {
                    self.punch_right = Some(height)
                }
            }
        }
    }

    /// Kicks: one leg's foot (or, with the ankles cropped, its knee)
    /// thrust fast up toward the camera or out to the side, past where a
    /// marching step ever goes. Both legs at once (a hop) is not a kick.
    fn kicks(&mut self, b: &Body, hip: Vec2, lh: Vec2, rh: Vec2, t: f32, dt: f32) {
        let mut fired = [None, None];
        let legs = [
            (lm::LEFT_KNEE, lm::LEFT_ANKLE, lh, -1.0f32),
            (lm::RIGHT_KNEE, lm::RIGHT_ANKLE, rh, 1.0),
        ];
        for (i, (knee_j, ankle_j, side_hip, side)) in legs.into_iter().enumerate() {
            let (knee, ankle) = if i == 0 {
                (&mut self.knee_l, &mut self.ankle_l)
            } else {
                (&mut self.knee_r, &mut self.ankle_r)
            };
            let Some(k) = b.joint(knee_j) else {
                knee.started = false;
                ankle.started = false;
                continue;
            };
            knee.feed((k - hip) / t, dt);
            let knee_y = (k.y - hip.y) / t;
            let knee_out = (k.x - side_hip.x) * side / t;
            let kick = match b.joint(ankle_j) {
                Some(a) => {
                    ankle.feed((a - hip) / t, dt);
                    let y = (a.y - hip.y) / t;
                    let out = (a.x - side_hip.x) * side / t;
                    let fast = ankle.vel.length() > KICK_SPEED;
                    (fast && knee_y > KICK_HIGH && (y > KICK_HIGH || out > KICK_WIDE))
                        .then_some(out > KICK_WIDE * 0.8 && y < knee_y + 0.1)
                }
                None => {
                    ankle.started = false;
                    (knee.vel.length() > KNEE_SPEED && (knee_y > KNEE_HIGH || knee_out > KNEE_WIDE))
                        .then_some(knee_out > KNEE_WIDE)
                }
            };
            if knee.cooldown <= 0.0 {
                fired[i] = kick;
            }
        }
        if fired[0].is_some() && fired[1].is_some() {
            return;
        }
        if let Some(sideways) = fired[0] {
            self.knee_l.cooldown = KICK_COOLDOWN;
            self.kick_left = Some(sideways);
        }
        if let Some(sideways) = fired[1] {
            self.knee_r.cooldown = KICK_COOLDOWN;
            self.kick_right = Some(sideways);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use dadtainment_sdk::protocol::LANDMARKS;

    /// A body in world units with a 190-unit torso (the playtest's), y up,
    /// centred at `x`.
    #[derive(Clone, Copy, Default)]
    pub struct Stance {
        pub x: f32,
        pub up: f32,
        pub lift_l: f32,
        pub lift_r: f32,
        /// Shoulders shifted sideways (units): a lean.
        pub lean: f32,
        /// The nose off the shoulders' centre (units): a twist.
        pub twist: f32,
        /// Wrists relative to their shoulders (units), else hanging.
        pub wrist_l: Option<(f32, f32)>,
        pub wrist_r: Option<(f32, f32)>,
        pub pump_l: f32,
        pub pump_r: f32,
        /// The body turned on the spot (degrees, + to the player's right).
        pub turn: f32,
        /// A kick's extension (0..1) with each leg, forward or sideways.
        pub kick_l: f32,
        pub kick_r: f32,
        pub kick_side: bool,
        /// Ankles cropped out of the picture.
        pub no_ankles: bool,
    }

    pub const TORSO: f32 = 190.0;
    /// World units per metre at this torso (~0.5 m).
    const UNITS_M: f32 = 380.0;

    pub fn body(s: Stance) -> Body {
        let mut j = [[0.0f32, 0.0, 0.0]; LANDMARKS];
        let (hx, hy) = (s.x, -60.0 + s.up);
        let (sx, sy) = (s.x + s.lean, hy + TORSO);
        // (joint, x, y, depth towards the camera)
        let mut pts: Vec<(usize, f32, f32, f32)> = vec![
            (lm::NOSE, sx + s.twist, sy + 115.0, 0.11 * UNITS_M),
            (LEFT_EAR, sx + s.twist - 24.0, sy + 125.0, 0.0),
            (RIGHT_EAR, sx + s.twist + 24.0, sy + 125.0, 0.0),
            (lm::LEFT_SHOULDER, sx - 66.0, sy, 0.0),
            (lm::RIGHT_SHOULDER, sx + 66.0, sy, 0.0),
            (lm::LEFT_HIP, hx - 38.0, hy, 0.0),
            (lm::RIGHT_HIP, hx + 38.0, hy, 0.0),
        ];
        for (knee_j, ankle_j, side, lift, kick) in [
            (lm::LEFT_KNEE, lm::LEFT_ANKLE, -1.0f32, s.lift_l, s.kick_l),
            (lm::RIGHT_KNEE, lm::RIGHT_ANKLE, 1.0, s.lift_r, s.kick_r),
        ] {
            let (knee, ankle) = if kick > 0.0 && s.kick_side {
                let k = (hx + side * (40.0 + 60.0 * kick), hy - 130.0 + 70.0 * kick);
                (
                    k,
                    (k.0 + side * 130.0 * kick, k.1 - 133.0 * (1.0 - 0.85 * kick)),
                )
            } else if kick > 0.0 {
                // Thrust at the camera: the foot comes up to the knee's height.
                let k = (hx + side * 40.0, hy - 130.0 + 125.0 * kick);
                (k, (k.0 + side * 10.0 * kick, k.1 - 133.0 + 140.0 * kick))
            } else {
                let k = (hx + side * 40.0, hy - 130.0 + lift * 100.0);
                (k, (k.0, k.1 - 133.0))
            };
            pts.push((knee_j, knee.0, knee.1, 0.05 * UNITS_M * kick));
            if !s.no_ankles {
                pts.push((ankle_j, ankle.0, ankle.1, 0.3 * UNITS_M * kick));
            }
        }
        let (wl, wr) = (
            s.wrist_l.unwrap_or((10.0, -160.0 + s.pump_l)),
            s.wrist_r.unwrap_or((-10.0, -160.0 + s.pump_r)),
        );
        pts.extend([
            (lm::LEFT_ELBOW, sx - 66.0 + wl.0 * 0.5, sy + wl.1 * 0.5, 0.0),
            (
                lm::RIGHT_ELBOW,
                sx + 66.0 + wr.0 * 0.5,
                sy + wr.1 * 0.5,
                0.0,
            ),
            (lm::LEFT_WRIST, sx - 66.0 + wl.0, sy + wl.1, 0.0),
            (lm::RIGHT_WRIST, sx + 66.0 + wr.0, sy + wr.1, 0.0),
        ]);
        // Turned on the spot: round the body's vertical axis; what goes
        // behind the body is seen less (as the SDK's turn tests model it).
        let a = s.turn.to_radians();
        for (i, x, y, z) in pts {
            let dx = x - s.x;
            let (xr, zr) = (dx * a.cos() + z * a.sin(), -dx * a.sin() + z * a.cos());
            let vis = (0.95 + (zr / UNITS_M).min(0.0) * 6.0).clamp(0.05, 0.95);
            j[i] = [s.x + xr, y, vis];
        }
        Body::from_joints(0, j)
    }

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

    const DT: f32 = 1.0 / 30.0;
    /// The playtest: ~1.5 units of jitter at the camera's ~27 Hz; from a
    /// far sofa, 3 units.
    pub const PHONE_NOISE: f32 = 1.5;
    pub const PHONE_HZ: f32 = 27.0;

    /// Plays `secs` of `f(t)` sampled at `hz` with jitter, read at 30 fps
    /// (the phone's pace). Returns how many punches and slams fired.
    pub fn play(
        r: &mut Reader,
        secs: f32,
        hz: f32,
        noise: f32,
        f: impl Fn(f32) -> Stance,
    ) -> (u32, u32, u32) {
        let mut seed = 11u32;
        let (mut t, mut next) = (0.0, 0.0);
        let mut b = body(f(0.0));
        let (mut pl, mut pr, mut sl) = (0, 0, 0);
        while t < secs {
            if t >= next {
                b = jitter(body(f(t)), noise, &mut seed);
                next += 1.0 / hz;
            }
            r.update(&b, DT);
            pl += r.punch_left.is_some() as u32;
            pr += r.punch_right.is_some() as u32;
            sl += r.slam as u32;
            t += DT;
        }
        (pl, pr, sl)
    }

    /// Marching in place: knees up in turn and the arms pumping low.
    pub fn march(steps: f32, knee: f32, pump: f32) -> impl Fn(f32) -> Stance {
        move |t| {
            let ph = std::f32::consts::PI * steps * t;
            Stance {
                up: 3.0 * (2.0 * ph).cos(),
                lift_l: ph.sin().max(0.0) * knee,
                lift_r: (-ph.sin()).max(0.0) * knee,
                pump_l: (-ph.sin()).max(0.0) * pump,
                pump_r: ph.sin().max(0.0) * pump,
                ..Stance::default()
            }
        }
    }

    #[test]
    fn marching_in_place_walks_at_a_comfortable_pace() {
        let mut r = Reader::default();
        play(&mut r, 2.5, PHONE_HZ, PHONE_NOISE, march(1.6, 0.9, 60.0));
        assert!(
            r.moving && r.drive > 0.75,
            "drive {} score {}",
            r.drive,
            r.score
        );
    }

    #[test]
    fn marching_with_pumping_arms_never_punches() {
        // Vigorous pumps: the wrists swing ~0.5 TL, quickly, but low.
        let mut r = Reader::default();
        let (pl, pr, sl) = play(
            &mut r,
            8.0,
            PHONE_HZ,
            PHONE_NOISE * 2.0,
            march(2.4, 0.9, 95.0),
        );
        assert_eq!((pl, pr, sl), (0, 0, 0));
    }

    #[test]
    fn standing_still_in_jitter_does_nothing() {
        let mut r = Reader::default();
        let (pl, pr, sl) = play(&mut r, 8.0, PHONE_HZ, 3.0, |_| Stance::default());
        assert!(
            !r.moving && r.drive < 0.05 && r.turn.abs() < 0.05,
            "drive {} turn {}",
            r.drive,
            r.turn
        );
        assert_eq!((pl, pr, sl), (0, 0, 0));
    }

    #[test]
    fn a_punch_fires_once_on_the_right_arm() {
        let mut r = Reader::default();
        play(&mut r, 2.0, PHONE_HZ, PHONE_NOISE, |_| Stance::default());
        // The right fist from the chest out to the side at shoulder height
        // in a fifth of a second, then held there.
        let (pl, pr, _) = play(&mut r, 1.0, PHONE_HZ, PHONE_NOISE, |t| {
            let k = (t / 0.2).min(1.0);
            Stance {
                wrist_r: Some((-60.0 + 200.0 * k, -40.0 + 50.0 * k)),
                ..Stance::default()
            }
        });
        assert_eq!((pl, pr), (0, 1));
    }

    #[test]
    fn repeated_punches_respect_the_cooldown_and_alternate() {
        let mut r = Reader::default();
        play(&mut r, 1.0, PHONE_HZ, PHONE_NOISE, |_| Stance::default());
        // Left, right, left ... a jab every 0.5 s per arm (out and back).
        let jab = |t: f32| ((t * std::f32::consts::TAU * 1.0).sin() * 0.5 + 0.5).powf(3.0);
        let (pl, pr, _) = play(&mut r, 4.0, PHONE_HZ, PHONE_NOISE, |t| Stance {
            wrist_l: Some((-30.0 - 170.0 * jab(t), 10.0)),
            wrist_r: Some((30.0 + 170.0 * jab(t + 0.5), 10.0)),
            ..Stance::default()
        });
        assert!(
            (3..=5).contains(&pl) && (3..=5).contains(&pr),
            "left {pl} right {pr}"
        );
    }

    #[test]
    fn arms_up_then_down_slams_once() {
        let mut r = Reader::default();
        play(&mut r, 1.0, PHONE_HZ, PHONE_NOISE, |_| Stance::default());
        let (pl, pr, sl) = play(&mut r, 2.0, PHONE_HZ, PHONE_NOISE, |t| {
            if t < 0.8 {
                // Both arms up in a V over the head.
                Stance {
                    wrist_l: Some((-40.0, 230.0)),
                    wrist_r: Some((40.0, 230.0)),
                    ..Stance::default()
                }
            } else {
                // Down hard in front.
                let k = ((t - 0.8) / 0.25).min(1.0);
                Stance {
                    wrist_l: Some((-40.0 + 60.0 * k, 230.0 - 380.0 * k)),
                    wrist_r: Some((40.0 - 60.0 * k, 230.0 - 380.0 * k)),
                    ..Stance::default()
                }
            }
        });
        assert_eq!(sl, 1);
        assert_eq!(pl + pr, 0, "the slam is not also punches");
    }

    #[test]
    fn one_arm_up_is_not_arms_up_nor_a_slam() {
        let mut r = Reader::default();
        let (_, _, sl) = play(&mut r, 3.0, PHONE_HZ, PHONE_NOISE, |t| {
            let y = if (t % 1.0) < 0.5 { 230.0 } else { -160.0 };
            Stance {
                wrist_l: Some((-40.0, y)),
                ..Stance::default()
            }
        });
        assert_eq!(sl, 0);
        assert!(!r.arms_up);
    }

    #[test]
    fn holding_arms_up_still_is_not_a_slam() {
        let mut r = Reader::default();
        let (_, _, sl) = play(&mut r, 4.0, PHONE_HZ, PHONE_NOISE, |_| Stance {
            wrist_l: Some((-40.0, 230.0)),
            wrist_r: Some((40.0, 230.0)),
            ..Stance::default()
        });
        assert_eq!(sl, 0);
        assert!(r.arms_up);
    }

    /// Like `play`, counting kicks (left, right, sideways ones).
    pub fn play_kicks(
        r: &mut Reader,
        secs: f32,
        noise: f32,
        f: impl Fn(f32) -> Stance,
    ) -> (u32, u32, u32) {
        let mut seed = 23u32;
        let (mut t, mut next) = (0.0, 0.0);
        let mut b = body(f(0.0));
        let (mut kl, mut kr, mut side) = (0, 0, 0);
        while t < secs {
            if t >= next {
                b = jitter(body(f(t)), noise, &mut seed);
                next += 1.0 / PHONE_HZ;
            }
            r.update(&b, DT);
            kl += r.kick_left.is_some() as u32;
            kr += r.kick_right.is_some() as u32;
            side += (r.kick_left == Some(true) || r.kick_right == Some(true)) as u32;
            t += DT;
        }
        (kl, kr, side)
    }

    /// One kick with the right leg at `at` seconds: out in 0.18 s, held,
    /// back down in 0.3 s.
    pub fn kick_at(at: f32, side: bool, no_ankles: bool) -> impl Fn(f32) -> Stance {
        move |t| {
            let k = if t < at {
                0.0
            } else if t < at + 0.18 {
                (t - at) / 0.18
            } else if t < at + 0.45 {
                1.0
            } else {
                (1.0 - (t - at - 0.45) / 0.3).max(0.0)
            };
            Stance {
                kick_r: k,
                kick_side: side,
                no_ankles,
                ..Stance::default()
            }
        }
    }

    /// Turns the body `deg` after a second facing the TV (calibrated at the
    /// ready check).
    fn turned(r: &mut Reader, deg: f32, secs: f32) {
        r.calibrate(&body(Stance::default()));
        play(r, 1.0, PHONE_HZ, PHONE_NOISE, |_| Stance::default());
        play(r, secs, PHONE_HZ, PHONE_NOISE, |_| Stance {
            turn: deg,
            ..Stance::default()
        });
    }

    #[test]
    fn turning_the_body_steers_both_ways() {
        let mut r = Reader::default();
        turned(&mut r, 40.0, 1.5);
        assert!(r.turn > 0.4, "right: {}", r.turn);
        let mut r = Reader::default();
        turned(&mut r, -40.0, 1.5);
        assert!(r.turn < -0.4, "left: {}", r.turn);
    }

    #[test]
    fn a_bigger_turn_steers_harder() {
        let (mut a, mut b) = (Reader::default(), Reader::default());
        turned(&mut a, 20.0, 1.5);
        turned(&mut b, 45.0, 1.5);
        assert!(
            b.turn > a.turn + 0.15,
            "20 deg {} 45 deg {}",
            a.turn,
            b.turn
        );
    }

    #[test]
    fn facing_the_tv_in_jitter_does_not_steer() {
        let mut r = Reader::default();
        r.calibrate(&body(Stance::default()));
        play(&mut r, 6.0, PHONE_HZ, 3.0, |_| Stance::default());
        assert!(r.turn.abs() < 0.05, "turn {}", r.turn);
    }

    #[test]
    fn a_lean_does_not_steer() {
        let mut r = Reader::default();
        r.calibrate(&body(Stance::default()));
        play(&mut r, 3.0, PHONE_HZ, PHONE_NOISE, |_| Stance {
            lean: 55.0,
            ..Stance::default()
        });
        assert!(r.turn.abs() < 0.15, "turn {}", r.turn);
    }

    #[test]
    fn the_turn_is_damped_not_instant() {
        let mut r = Reader::default();
        r.calibrate(&body(Stance::default()));
        play(&mut r, 1.0, PHONE_HZ, 0.0, |_| Stance::default());
        let b = body(Stance {
            turn: 45.0,
            ..Stance::default()
        });
        r.update(&b, DT);
        r.update(&b, DT);
        assert!(r.turn < 0.2, "two frames in: {}", r.turn);
    }

    #[test]
    fn marching_while_turning_keeps_walking_and_turning() {
        let mut r = Reader::default();
        r.calibrate(&body(Stance::default()));
        let m = march(1.6, 0.9, 60.0);
        play(&mut r, 3.0, PHONE_HZ, PHONE_NOISE, |t| Stance {
            turn: 40.0,
            ..m(t)
        });
        assert!(
            r.moving && r.turn > 0.3,
            "drive {} turn {}",
            r.drive,
            r.turn
        );
    }

    #[test]
    fn a_forward_kick_fires_once_on_its_leg() {
        let mut r = Reader::default();
        let (kl, kr, side) = play_kicks(&mut r, 2.0, PHONE_NOISE, kick_at(0.8, false, false));
        assert_eq!((kl, kr, side), (0, 1, 0));
    }

    #[test]
    fn a_side_kick_reads_as_sideways() {
        let mut r = Reader::default();
        let (kl, kr, side) = play_kicks(&mut r, 2.0, PHONE_NOISE, kick_at(0.8, true, false));
        assert_eq!((kl, kr, side), (0, 1, 1));
    }

    #[test]
    fn with_the_ankles_cropped_the_knee_still_kicks() {
        let mut r = Reader::default();
        let (kl, kr, _) = play_kicks(&mut r, 2.0, PHONE_NOISE, kick_at(0.8, false, true));
        assert_eq!((kl, kr), (0, 1));
    }

    #[test]
    fn marching_high_and_fast_never_kicks() {
        // High knees, quick, with heavy jitter; with and without ankles.
        for no_ankles in [false, true] {
            let mut r = Reader::default();
            let m = march(2.6, 1.05, 80.0);
            let (kl, kr, _) = play_kicks(&mut r, 8.0, PHONE_NOISE * 2.0, |t| Stance {
                no_ankles,
                ..m(t)
            });
            assert_eq!((kl, kr), (0, 0), "no_ankles {no_ankles}");
        }
    }

    #[test]
    fn a_kick_while_marching_still_reads() {
        let mut r = Reader::default();
        let m = march(1.6, 0.9, 60.0);
        let k = kick_at(2.0, false, false);
        let (_, kr, _) = play_kicks(&mut r, 3.0, PHONE_NOISE, |t| {
            if (1.9..2.8).contains(&t) { k(t) } else { m(t) }
        });
        assert_eq!(kr, 1);
    }

    #[test]
    fn hands_on_the_head_never_wind_up_a_slam() {
        // The pause pose: hands on top of the head, elbows out; held, then
        // lowered.
        let mut r = Reader::default();
        let (pl, pr, sl) = play(&mut r, 4.0, PHONE_HZ, PHONE_NOISE, |t| {
            if t < 2.5 {
                Stance {
                    wrist_l: Some((50.0, 135.0)),
                    wrist_r: Some((-50.0, 135.0)),
                    ..Stance::default()
                }
            } else {
                Stance::default()
            }
        });
        assert_eq!((pl, pr, sl), (0, 0, 0));
        assert!(!r.arms_up);
    }
}
