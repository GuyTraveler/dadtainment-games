//! Reading a driver from the pose: turning the body steers (the SDK's
//! `Turning`, never a lean) and marching in place is the throttle
//! (Lost Temple's phone-tuned stepping reader, as Steel Showdown uses it).
//! With no march the kart cruises on its own, so nobody ever stops.
//!
//! Joints are in the play field's units (y up), mirrored like a mirror.

use dadtainment_sdk::{Body, Turning, landmark as lm};

/// Calm steering: an extra dead zone on top of the SDK reader's (a glance
/// or a fidget never moves the kart), a gentle curve, and a cap on how
/// fast the steer may change (a sudden full turn eases in over ~0.6 s).
const STEER_DEAD: f32 = 0.12;
const STEER_CURVE: f32 = 1.4;
const STEER_SLEW: f32 = 1.8;
const TURN_TAU: f32 = 0.22;

/// Each stepping signal's strength at a gentle march (Lost Temple's).
const BOB_REF: f32 = 0.03;
const KNEES_REF: f32 = 0.08;
const ARMS_REF: f32 = 0.1;
const SWAY_REF: f32 = 0.03;
const START: f32 = 0.4;
const START_SECS: f32 = 0.25;
const STOP: f32 = 0.22;
const STILL_SECS: f32 = 0.9;

pub fn ema(cur: f32, target: f32, dt: f32, tau: f32) -> f32 {
    cur + (target - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The SDK reader's turn (-1..1) to a steer (-1..1).
pub fn calm_steer(turn: f32) -> f32 {
    let a = ((turn.abs() - STEER_DEAD) / (1.0 - STEER_DEAD)).clamp(0.0, 1.0);
    turn.signum() * a.powf(STEER_CURVE)
}

#[derive(Clone, Debug, Default)]
struct Band {
    started: bool,
    fast: f32,
    slow: f32,
    slow2: f32,
    power: f32,
}

impl Band {
    fn feed(&mut self, x: f32, dt: f32) {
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
    }
    fn fade(&mut self, dt: f32) {
        self.started = false;
        self.power = ema(self.power, 0.0, dt, 0.5);
    }
    fn rms(&self) -> f32 {
        self.power.sqrt()
    }
}

/// What a driver is doing this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// -1 (left) .. 1 (right).
    pub steer: f32,
    /// 0 (cruising) .. 1 (marching hard).
    pub march: f32,
    pub marching: bool,
    pub seen: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Reader {
    turning: Turning,
    started: bool,
    torso: f32,
    bob: Band,
    knees: Band,
    arms: Band,
    sway: Band,
    edge: f32,
    moving: bool,
    drive: f32,
    turn: f32,
}

impl Reader {
    /// The player faces the TV now: their neutral facing.
    pub fn calibrate(&mut self, b: &Body) {
        self.turning.calibrate(b);
        self.turn = 0.0;
    }

    pub fn update(&mut self, b: Option<&Body>, dt: f32) -> Intent {
        let Some(b) = b else {
            self.drive = ema(self.drive, 0.0, dt, 0.6);
            self.moving = false;
            // Out of view: the steer eases out (never a turn on its own).
            self.turn = ema(self.turn, 0.0, dt, 0.4);
            return Intent {
                steer: self.turn,
                march: self.drive,
                marching: false,
                seen: false,
            };
        };
        let facing = calm_steer(self.turning.update(b, dt));
        let eased = ema(self.turn, facing, dt, TURN_TAU);
        let most = STEER_SLEW * dt;
        self.turn += (eased - self.turn).clamp(-most, most);
        let seen = |i: usize| {
            b.joint(i)
                .or_else(|| (b.joint_raw(i).1 >= 0.15).then(|| b.joint_raw(i).0))
        };
        let out = |s: &mut Self| Intent {
            steer: s.turn,
            march: s.drive,
            marching: s.moving,
            seen: true,
        };
        let (Some(ls), Some(rs)) = (seen(lm::LEFT_SHOULDER), seen(lm::RIGHT_SHOULDER)) else {
            self.drive = ema(self.drive, 0.0, dt, 0.6);
            return out(self);
        };
        let sh = (ls + rs) * 0.5;
        let hips = (seen(lm::LEFT_HIP), seen(lm::RIGHT_HIP));
        let torso_now = match hips {
            (Some(lh), Some(rh)) => (sh.y - (lh.y + rh.y) * 0.5).max(1.0),
            _ => ((rs.x - ls.x).abs() / 0.75).max(1.0),
        };
        if !self.started {
            self.started = true;
            self.torso = torso_now;
        }
        let t = self.torso;
        self.torso = ema(self.torso, torso_now, dt, 1.5);
        // The bob: the hips' and shoulders' middle (shoulders alone when
        // the hips are cut off, as with a small child near the bottom).
        let mid = match hips {
            (Some(lh), Some(rh)) => ((lh + rh) * 0.5 + sh) * 0.5,
            _ => sh,
        };
        self.bob.feed(mid.y / t, dt);
        self.sway.feed(sh.x / t, dt);
        match (b.joint(lm::LEFT_KNEE), b.joint(lm::RIGHT_KNEE)) {
            (Some(l), Some(r)) => self.knees.feed((l.y - r.y) / t, dt),
            _ => self.knees.fade(dt),
        }
        match (b.joint(lm::LEFT_WRIST), b.joint(lm::RIGHT_WRIST)) {
            (Some(l), Some(r)) if l.y < sh.y + t * 0.3 && r.y < sh.y + t * 0.3 => {
                self.arms.feed((l.y - r.y) / t, dt)
            }
            _ => self.arms.fade(dt),
        }
        let mut s = [
            self.knees.rms() / KNEES_REF,
            self.arms.rms() / ARMS_REF,
            self.bob.rms() / BOB_REF * 0.8,
            self.sway.rms() / SWAY_REF * 0.7,
        ];
        s.sort_by(|a, b| b.total_cmp(a));
        let score = (s[0] + 0.15 * s[1]).min(3.0);
        let over = if self.moving {
            score < STOP
        } else {
            score > START
        };
        self.edge = if over { self.edge + dt } else { 0.0 };
        if self.edge > if self.moving { STILL_SECS } else { START_SECS } {
            self.moving = !self.moving;
            self.edge = 0.0;
        }
        let target = if self.moving {
            0.8 + 0.2 * smoothstep(1.0, 2.2, score)
        } else {
            0.0
        };
        self.drive = ema(
            self.drive,
            target,
            dt,
            if target > self.drive { 0.3 } else { 0.7 },
        );
        out(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_turn_is_ignored_and_a_full_turn_steers_fully() {
        assert_eq!(calm_steer(0.1), 0.0);
        assert!((calm_steer(1.0) - 1.0).abs() < 1e-5);
        assert!((calm_steer(-1.0) + 1.0).abs() < 1e-5);
        assert!(calm_steer(0.5) > 0.2 && calm_steer(0.5) < 0.5);
    }

    #[test]
    fn nobody_seen_never_steers_or_drives() {
        let mut r = Reader::default();
        for _ in 0..90 {
            let i = r.update(None, 1.0 / 30.0);
            assert_eq!(i.steer, 0.0);
            assert!(!i.marching);
        }
    }
}
