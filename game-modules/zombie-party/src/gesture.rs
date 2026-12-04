//! Reading the party moves from a pose, from 2D joints only.
//!
//! The players stand in place and the zombies come to them, each asking
//! for one thing. Every move has its own gesture, and every one is within
//! a small child's reach:
//!
//! - **High five** (left or right): a hand comes up to about shoulder
//!   height on that side, at or a little outside the shoulder (a bent-elbow
//!   slap), and stops there a moment or comes back down. A hand that goes
//!   on up over the head doesn't count: no move asks for a straight arm up.
//! - **Double high five**: both hands forward together in front of the
//!   chest, about shoulder height, a shoulder width apart.
//! - **Low five** (left or right): a hand out to that side, low, about hip
//!   height, away from the leg.
//! - **Hug**: arms out wide, then closed in front of the chest (the hands
//!   together, or crossed), within a couple of seconds.
//! - **Dance**: how lively each of three moves is right now: an arm wiggle
//!   (the hands waving about in front), a hip shake (the hips swaying side
//!   to side), chicken wings (hands up by the chest, elbows flapping).
//! - **Turn**: which way the body faces, from the SDK's `Turning` (the
//!   conga line, and the fireworks' aim). A turn, never a lean.
//! - **Both arms up** (the finales): both arms down, then up together.
//! - **Stomp** (the Day of the Dead's zapateado): a knee lifts and the
//!   foot comes down.
//! - **Clap** (the monsters' bats): the hands apart, then together.
//! - **Freeze** (the monsters' freeze dance): how still the body is now.
//! - **Twist** (unwinding a mummy): the body turned one way, then the
//!   other.
//! - **Pull** (a mummy's bandage): both hands forward together, then
//!   pulled down to the tummy.
//! - **Arms out** (a pose): both arms out to the sides, held a moment.
//! - **Catch** (a zombie's popped hat): both hands cupped together in
//!   front of the chest, held a moment, like a basket.
//!
//! The camera sees the players as a mirror, and the game shows their 3D
//! avatars from behind, so a player's left hand is on the screen's left
//! either way: `Side::Left` is both.
//!
//! Every measure is in the player's own torso lengths (shoulders to hips),
//! so a small child far away and a grown-up near the camera read the same.
//! The joints get a short low-pass against the phone's keypoint jitter, and
//! the dance measures a longer one. Hands on the head (the core's pause
//! pose) never make a move there.

use dadtainment_sdk::{Body, Turning, Vec2, landmark as lm};

/// The screen side of a move (the player's own side, seen from behind).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    #[cfg(test)]
    pub const BOTH: [Side; 2] = [Side::Left, Side::Right];

    /// -1 on the left, 1 on the right.
    pub fn sign(self) -> f32 {
        match self {
            Side::Left => -1.0,
            Side::Right => 1.0,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn other(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

/// The dance-off moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    /// Wiggly arms: the hands waving about in front.
    Wiggle,
    /// A hip shake: the hips swaying side to side.
    Hips,
    /// Chicken wings: hands up by the chest, elbows flapping.
    Chicken,
}

impl Move {
    pub const ALL: [Move; 3] = [Move::Wiggle, Move::Hips, Move::Chicken];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// The joints' low-pass against jitter (s); quick, so a slap reads at once.
const SMOOTH: f32 = 0.05;
/// The dance measures' positions get a longer one (s), so the phone's
/// jitter (about 0.03 torso lengths a frame) never reads as dancing.
const DANCE_POS: f32 = 0.12;
/// The dance measures' own smoothing (s): a move kept up, not a twitch.
const DANCE_SMOOTH: f32 = 0.35;
/// The torso length's slow follow (s).
const TORSO_SMOOTH: f32 = 1.0;
/// Joints count from this visibility (a turned body's far side is faint).
const FAINT: f32 = 0.2;

/// High five: the wrist from its shoulder, out (`dx`, positive away from
/// the body) and up (`dy`), in torso lengths.
const HIGH_DX: (f32, f32) = (-0.15, 1.4);
const HIGH_DY: (f32, f32) = (-0.35, 0.6);
/// A high five counts once the hand has stayed in its zone this long (s),
/// or as it leaves (not over the top) after at least MIN_DWELL: a hand
/// that just passes through on its way up over the head never counts.
const HIGH_DWELL: f32 = 0.2;
const MIN_DWELL: f32 = 0.05;
/// Leaving a zone takes this much more than entering (no flicker).
const MARGIN: f32 = 0.08;
/// A move on the same hand counts again only after this long (s).
const REFRACTORY: f32 = 0.5;
/// Low five: the wrist from the hips' height, and out from its shoulder.
const LOW_DY: (f32, f32) = (-0.65, 0.4);
const LOW_DX: (f32, f32) = (0.34, 1.6);
/// Double high five: both wrists this high (from the shoulders' middle),
/// within DOUBLE_DX of the middle, at least DOUBLE_APART apart; counted
/// like a high five (held, or brought back down).
const DOUBLE_DY: (f32, f32) = (-0.45, 0.5);
const DOUBLE_DX: f32 = 0.95;
const DOUBLE_APART: f32 = 0.35;
const DOUBLE_DWELL: f32 = 0.25;
/// Hug: both wrists this far from the middle (arms wide), then within
/// HUG_CLOSE of each other (or crossed) within HUG_WINDOW.
const HUG_WIDE: f32 = 0.95;
const HUG_CLOSE: f32 = 0.6;
const HUG_WINDOW: f32 = 2.2;
/// Launch: both wrists below the shoulders by LAUNCH_DOWN (arms down) for
/// LAUNCH_DOWN_SECS arms it, for LAUNCH_KEEP; then both above the
/// shoulders by LAUNCH_UP, at least LAUNCH_APART apart (not on the head),
/// rising fast (a thrust, not a slow stretch), launches.
const LAUNCH_DOWN: f32 = 0.55;
const LAUNCH_DOWN_SECS: f32 = 0.12;
const LAUNCH_KEEP: f32 = 1.0;
const LAUNCH_UP: f32 = 0.15;
const LAUNCH_APART: f32 = 0.6;
const LAUNCH_SPEED: f32 = 1.4;

/// Exponential smoothing towards `target` with time constant `tau`.
/// The new moves' thresholds (torso lengths, seconds).
const TWIST_TURN: f32 = 0.4;
const STOMP_LIFT: f32 = 0.22;
const CLAP_APART: f32 = 0.9;
const CLAP_CLOSE: f32 = 0.32;
const CLAP_WINDOW: f32 = 0.9;
const PULL_WINDOW: f32 = 1.4;
const WIDE_HOLD: f32 = 0.45;
/// Catch: both wrists within CATCH_CLOSE of each other, centred within
/// CATCH_DX, CATCH_DY from the shoulders (the chest, above where hands
/// rest clasped), held CATCH_HOLD.
const CATCH_CLOSE: f32 = 0.3;
const CATCH_DX: f32 = 0.6;
const CATCH_DY: (f32, f32) = (-0.75, 0.15);
const CATCH_HOLD: f32 = 0.3;

pub fn ema(cur: f32, target: f32, dt: f32, tau: f32) -> f32 {
    cur + (target - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

fn ema2(cur: Vec2, target: Vec2, dt: f32, tau: f32) -> Vec2 {
    cur + (target - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A hand (or both) in a zone: when that counts as a move.
#[derive(Clone, Copy, Debug, Default)]
struct Zone {
    inside: bool,
    dwell: f32,
    fired: bool,
}

impl Zone {
    /// This frame: `inside` the zone, or out of it `over` the top. True
    /// when the move counts: held `dwell` seconds, or left (not over the
    /// top) after a brief touch. Once per visit.
    fn step(&mut self, inside: bool, over: bool, dt: f32, dwell: f32) -> bool {
        if inside {
            if !self.inside {
                self.dwell = 0.0;
                self.fired = false;
            }
            self.inside = true;
            self.dwell += dt;
            if !self.fired && self.dwell >= dwell {
                self.fired = true;
                return true;
            }
            return false;
        }
        let left = self.inside && !self.fired && !over && self.dwell >= MIN_DWELL;
        self.inside = false;
        if left {
            self.fired = true;
        }
        left
    }

    /// Counts as already there (a new stage: a hand held up waits).
    fn hold(&mut self) {
        self.inside = true;
        self.fired = true;
    }
}

/// One player's reading, updated with each pose.
#[derive(Clone, Debug, Default)]
pub struct Reader {
    started: bool,
    torso: f32,
    /// Smoothed joints: shoulders, hips' middle, wrists, elbows (left,
    /// right).
    sh: [Vec2; 2],
    hip: Vec2,
    wrist: [Vec2; 2],
    last_wrist: [Vec2; 2],
    /// The dance measures' joints (smoothed longer), and last frame's.
    d_mid: Vec2,
    d_hip: Vec2,
    d_wrist: [Vec2; 2],
    d_elbow: [Vec2; 2],
    d_last: [Vec2; 6],
    high: [Zone; 2],
    low: [Zone; 2],
    both: Zone,
    cool: [f32; 2],
    wide: f32,
    down_for: f32,
    armed: f32,
    turning: Turning,
    // Smoothed measures (torso lengths a second).
    wiggle_speed: f32,
    hip_speed: f32,
    flap_speed: f32,
    hand_speed: f32,
    wrist_rise: f32,
    /// The turn, -1 (turned to their left: the screen's left) .. 1,
    /// smoothed; held while the arms are up (raised arms tip the
    /// shoulders, which a turn reader would misread).
    pub turn: f32,
    /// This frame's slaps: high and low fives on each side.
    pub high_five: [bool; 2],
    pub low_five: [bool; 2],
    pub double: bool,
    pub hug: bool,
    pub launch: bool,
    /// How lively each dance move is now, 0..1 (Move order).
    pub dance: [f32; 3],
    /// How lively they are at all, 0..1 (any of the moves, or the hands
    /// waving about): a dance-off counts any dancing a little.
    pub lively: f32,
    /// Both arms are down: a launch is ready (the finales).
    pub ready: bool,
    /// This frame: a stomp, a clap, a twist, a pull, arms out held.
    pub stomp: bool,
    pub clap: bool,
    pub twist: bool,
    pub pull: bool,
    pub wide_pose: bool,
    /// This frame: hands cupped together in front, held (a catch).
    pub catch: bool,
    /// Hands cupped together in front now, held a moment (a hat to land
    /// in them).
    pub cupped: bool,
    /// How still the body is now, 0..1 (a freeze).
    pub still: f32,
    knee_rest: [f32; 2],
    knee_up: [bool; 2],
    apart: f32,
    clap_cool: f32,
    twist_side: f32,
    front_for: f32,
    wide_for: f32,
    cup_for: f32,
}

impl Reader {
    /// The player faces the TV now (a round is starting): their turn's
    /// neutral.
    pub fn calibrate(&mut self, b: &Body) {
        self.turning.calibrate(b);
        self.turn = 0.0;
    }

    /// A new stage: a hand already held in a zone waits until it has
    /// left, and a half-done hug or launch is forgotten.
    pub fn settle(&mut self) {
        for z in self.high.iter_mut().chain(self.low.iter_mut()) {
            z.hold();
        }
        self.both.hold();
        self.wide = 0.0;
        self.armed = 0.0;
        self.down_for = 0.0;
    }

    /// Reads one pose, `dt` after the last. Without shoulders and hips
    /// (out of view) nothing fires and the measures ease off.
    pub fn update(&mut self, b: &Body, dt: f32) {
        self.high_five = [false; 2];
        self.low_five = [false; 2];
        self.double = false;
        self.hug = false;
        self.launch = false;
        self.stomp = false;
        self.clap = false;
        self.twist = false;
        self.pull = false;
        self.wide_pose = false;
        self.catch = false;
        self.apart = (self.apart - dt).max(0.0);
        self.clap_cool = (self.clap_cool - dt).max(0.0);
        self.front_for = (self.front_for - dt).max(0.0);
        for c in &mut self.cool {
            *c = (*c - dt).max(0.0);
        }
        self.wide = (self.wide - dt).max(0.0);
        self.armed = (self.armed - dt).max(0.0);
        let faint = |i: usize| {
            let (p, v) = b.joint_raw(i);
            (v >= FAINT).then_some(p)
        };
        let seen = b.joint(lm::LEFT_SHOULDER).is_some() || b.joint(lm::RIGHT_SHOULDER).is_some();
        let (Some(ls), Some(rs), Some(lh), Some(rh), true) = (
            faint(lm::LEFT_SHOULDER),
            faint(lm::RIGHT_SHOULDER),
            faint(lm::LEFT_HIP),
            faint(lm::RIGHT_HIP),
            seen,
        ) else {
            self.ease(dt);
            return;
        };
        // A wrist or elbow not seen stays where it was (it makes no move;
        // it just doesn't jump).
        let wr = [faint(lm::LEFT_WRIST), faint(lm::RIGHT_WRIST)];
        let el = [faint(lm::LEFT_ELBOW), faint(lm::RIGHT_ELBOW)];
        let both = wr[0].is_some() && wr[1].is_some();
        let hip = (lh + rh) * 0.5;
        let mid = (ls + rs) * 0.5;
        let torso_now = (mid.y - hip.y).abs().max(1.0);
        if !self.started {
            self.started = true;
            self.torso = torso_now;
            self.sh = [ls, rs];
            self.hip = hip;
            for k in 0..2 {
                let rest = [ls, rs][k] - Vec2::new(0.0, torso_now);
                self.wrist[k] = wr[k].unwrap_or(rest);
                self.d_wrist[k] = self.wrist[k];
                self.d_elbow[k] = el[k].unwrap_or(rest);
            }
            self.last_wrist = self.wrist;
            self.d_mid = mid;
            self.d_hip = hip;
            self.d_last = self.dance_joints();
        }
        self.torso = ema(self.torso, torso_now, dt, TORSO_SMOOTH);
        let t = self.torso;
        self.sh = [
            ema2(self.sh[0], ls, dt, SMOOTH),
            ema2(self.sh[1], rs, dt, SMOOTH),
        ];
        self.hip = ema2(self.hip, hip, dt, SMOOTH);
        self.d_mid = ema2(self.d_mid, mid, dt, DANCE_POS);
        self.d_hip = ema2(self.d_hip, hip, dt, DANCE_POS);
        for k in 0..2 {
            if let Some(w) = wr[k] {
                self.wrist[k] = ema2(self.wrist[k], w, dt, SMOOTH);
                self.d_wrist[k] = ema2(self.d_wrist[k], w, dt, DANCE_POS);
            }
            if let Some(e) = el[k] {
                self.d_elbow[k] = ema2(self.d_elbow[k], e, dt, DANCE_POS);
            }
        }
        let mid = (self.sh[0] + self.sh[1]) * 0.5;
        let inv = 1.0 / dt.max(1e-3) / t;

        // High and low fives, each hand in its own zones.
        for k in 0..2 {
            let s = if k == 0 { -1.0 } else { 1.0 };
            let w = self.wrist[k];
            let seen = wr[k].is_some();
            let dx = s * (w.x - self.sh[k].x) / t;
            let dy = (w.y - self.sh[k].y) / t;
            let m = if self.high[k].inside { MARGIN } else { 0.0 };
            let inside = seen
                && dx > HIGH_DX.0 - m
                && dx < HIGH_DX.1 + m
                && dy > HIGH_DY.0 - m
                && dy < HIGH_DY.1 + m;
            if self.high[k].step(inside, dy >= HIGH_DY.1 + m, dt, HIGH_DWELL) && self.cool[k] <= 0.0
            {
                self.high_five[k] = true;
                self.cool[k] = REFRACTORY;
            }
            let ly = (w.y - self.hip.y) / t;
            let m = if self.low[k].inside { MARGIN } else { 0.0 };
            let inside = seen
                && dx > LOW_DX.0 - m
                && dx < LOW_DX.1 + m
                && ly > LOW_DY.0 - m
                && ly < LOW_DY.1 + m;
            if self.low[k].step(inside, false, dt, 0.0) && self.cool[k] <= 0.0 {
                self.low_five[k] = true;
                self.cool[k] = REFRACTORY;
            }
        }

        // Both hands forward together.
        let [wl, wr2] = self.wrist;
        let m = if self.both.inside { MARGIN } else { 0.0 };
        let front = |w: Vec2| {
            let dy = (w.y - mid.y) / t;
            dy > DOUBLE_DY.0 - m
                && dy < DOUBLE_DY.1 + m
                && ((w.x - mid.x) / t).abs() < DOUBLE_DX + m
        };
        let inside = both && front(wl) && front(wr2) && (wr2.x - wl.x) / t > DOUBLE_APART - m;
        let over = (wl.y.min(wr2.y) - mid.y) / t >= DOUBLE_DY.1 + m;
        if self.both.step(inside, over, dt, DOUBLE_DWELL) {
            self.double = true;
        }

        // The hug: arms wide, then closed in front.
        let wide = both
            && [wl, wr2].iter().all(|w| {
                ((w.x - mid.x) / t).abs() > HUG_WIDE
                    && (w.y - mid.y) / t > -1.0
                    && (w.y - mid.y) / t < 0.8
            });
        if wide {
            self.wide = HUG_WINDOW;
        }
        let close =
            both && ((wr2.x - wl.x) / t < HUG_CLOSE || wr2.x < wl.x) && wl.distance(wr2) / t < 0.9;
        let my = ((wl.y + wr2.y) * 0.5 - mid.y) / t;
        if close && self.wide > 0.0 && my > -1.2 && my < 0.4 {
            self.hug = true;
            self.wide = 0.0;
        }

        // The dance measures, from the longer-smoothed joints.
        let now = self.dance_joints();
        let speed = |i: usize| (now[i] - self.d_last[i]).length() * inv;
        // Wrists relative to the shoulders' middle (a sway of the whole
        // body isn't an arm wiggle), while the hands are up off the hips.
        let rel = |i: usize| ((now[i] - now[4]) - (self.d_last[i] - self.d_last[4])).length() * inv;
        let up = (0..2).all(|k| (self.d_wrist[k].y - self.d_hip.y) / t > -0.3);
        self.wiggle_speed = ema(
            self.wiggle_speed,
            if up && both {
                0.5 * (rel(0) + rel(1))
            } else {
                0.0
            },
            dt,
            DANCE_SMOOTH,
        );
        // The hips against the shoulders (a shake), or the whole body
        // swaying (counted a little less).
        let off = (now[5].x - now[4].x) - (self.d_last[5].x - self.d_last[4].x);
        let hip_v = (off * inv)
            .abs()
            .max(0.6 * (now[5].x - self.d_last[5].x).abs() * inv);
        self.hip_speed = ema(self.hip_speed, hip_v, dt, DANCE_SMOOTH);
        // Elbows flapping with the hands tucked up by the chest.
        let tucked = (0..2).all(|k| self.d_wrist[k].distance(self.sh[k]) / t < 0.85);
        let flap =
            0.5 * ((now[2].y - self.d_last[2].y).abs() + (now[3].y - self.d_last[3].y).abs()) * inv;
        self.flap_speed = ema(
            self.flap_speed,
            if tucked { flap } else { 0.0 },
            dt,
            DANCE_SMOOTH,
        );
        self.hand_speed = ema(
            self.hand_speed,
            0.5 * (speed(0) + speed(1)),
            dt,
            DANCE_SMOOTH,
        );
        self.dance = [
            smoothstep(0.55, 1.2, self.wiggle_speed),
            smoothstep(0.3, 0.6, self.hip_speed),
            smoothstep(0.5, 1.0, self.flap_speed),
        ];
        self.lively = self
            .dance
            .iter()
            .copied()
            .fold(smoothstep(0.9, 1.8, self.hand_speed), f32::max);
        self.d_last = now;

        // The launch: arms down, then both thrust up.
        let lowest = (wl.y.max(wr2.y) - mid.y) / t;
        let highest = (wl.y.min(wr2.y) - mid.y) / t;
        let rise = 0.5 * ((wl.y - self.last_wrist[0].y) + (wr2.y - self.last_wrist[1].y)) * inv;
        self.wrist_rise = ema(self.wrist_rise, rise, dt, 0.08);
        if both && lowest < -LAUNCH_DOWN {
            self.down_for += dt;
            if self.down_for >= LAUNCH_DOWN_SECS {
                self.armed = LAUNCH_KEEP;
            }
        } else {
            self.down_for = 0.0;
        }
        self.ready = self.armed > 0.0;
        let apart = (wr2.x - wl.x).abs() / t;
        if both
            && self.armed > 0.0
            && highest > LAUNCH_UP
            && apart > LAUNCH_APART
            && self.wrist_rise > LAUNCH_SPEED
        {
            self.launch = true;
            self.armed = 0.0;
            self.down_for = 0.0;
        }
        self.last_wrist = self.wrist;

        // The turn: read while the hands are lower than the shoulders.
        let arms_low = !both || (wl.y.max(wr2.y) - mid.y) / t < 0.0;
        if arms_low {
            let turn = self.turning.update(b, dt);
            self.turn = ema(self.turn, turn, dt, 0.15);
        }
        // A twist: turned one way, then past the middle to the other.
        if self.turn.abs() > TWIST_TURN && self.turn.signum() != self.twist_side {
            if self.twist_side != 0.0 {
                self.twist = true;
            }
            self.twist_side = self.turn.signum();
        }

        // A stomp: a knee lifts well up from where it rests, then down.
        let kn = [faint(lm::LEFT_KNEE), faint(lm::RIGHT_KNEE)];
        for k in 0..2 {
            let Some(kp) = kn[k] else { continue };
            let h = (kp.y - self.hip.y) / t;
            if self.knee_rest[k] == 0.0 {
                self.knee_rest[k] = h;
            }
            if !self.knee_up[k] {
                self.knee_rest[k] = ema(self.knee_rest[k], h, dt, 1.5);
                if h - self.knee_rest[k] > STOMP_LIFT {
                    self.knee_up[k] = true;
                }
            } else if h - self.knee_rest[k] < STOMP_LIFT * 0.4 {
                self.knee_up[k] = false;
                self.stomp = true;
            }
        }

        // A clap: the hands well apart, then together in front.
        if both {
            let d = wl.distance(wr2) / t;
            if d > CLAP_APART {
                self.apart = CLAP_WINDOW;
            }
            if d < CLAP_CLOSE
                && self.apart > 0.0
                && self.clap_cool <= 0.0
                && (wl.y.max(wr2.y) - self.hip.y) / t > -0.2
            {
                self.clap = true;
                self.apart = 0.0;
                self.clap_cool = 0.35;
            }
        }

        // A pull: both hands forward together, then down to the tummy.
        if inside || self.both.inside {
            self.front_for = PULL_WINDOW;
        }
        let tummy = both
            && (wl.y.max(wr2.y) - self.hip.y) / t < 0.45
            && (wl.y.min(wr2.y) - self.hip.y) / t > -0.6
            && ((wl.x + wr2.x) * 0.5 - mid.x).abs() / t < 0.8;
        if tummy && self.front_for > 0.0 && self.front_for < PULL_WINDOW - 0.15 {
            self.pull = true;
            self.front_for = 0.0;
        }

        // Arms out to the sides, held a moment (a pose).
        if wide {
            self.wide_for += dt;
            if self.wide_for >= WIDE_HOLD && self.wide_for - dt < WIDE_HOLD {
                self.wide_pose = true;
            }
        } else {
            self.wide_for = 0.0;
        }

        // A catch: hands cupped together in front of the chest, held.
        let cup = both
            && wl.distance(wr2) / t < CATCH_CLOSE
            && ((wl.x + wr2.x) * 0.5 - mid.x).abs() / t < CATCH_DX
            && {
                let y = ((wl.y + wr2.y) * 0.5 - mid.y) / t;
                y > CATCH_DY.0 && y < CATCH_DY.1
            };
        if cup {
            self.cup_for += dt;
            if self.cup_for >= CATCH_HOLD && self.cup_for - dt < CATCH_HOLD {
                self.catch = true;
            }
        } else {
            self.cup_for = 0.0;
        }
        self.cupped = self.cup_for >= CATCH_HOLD;

        // Stillness: the body and the hands hardly moving.
        // (Each measure over its own jitter floor: the phone's jitter alone
        // reads still; any dance move, a waving hand, a sway does not.)
        let motion = self
            .lively
            .max(smoothstep(0.45, 0.9, self.hand_speed))
            .max(smoothstep(0.3, 0.55, self.hip_speed))
            .max(smoothstep(0.5, 0.9, self.flap_speed));
        self.still = ema(self.still, 1.0 - motion, dt, 0.25);
    }

    /// Where each wrist is from its own shoulder, in torso lengths (x out
    /// from the body, y up), smoothed as the dance measures are: what a
    /// mirroring dancer copies. None before the body is seen.
    pub fn arms(&self) -> Option<[Vec2; 2]> {
        if !self.started {
            return None;
        }
        let t = self.torso.max(1.0);
        Some(std::array::from_fn(|k| {
            let s = if k == 0 { -1.0 } else { 1.0 };
            let d = self.d_wrist[k] - self.sh[k];
            Vec2::new(s * d.x / t, d.y / t)
        }))
    }

    /// The dance measures' joints: wrists, elbows, shoulders' middle, hips.
    fn dance_joints(&self) -> [Vec2; 6] {
        [
            self.d_wrist[0],
            self.d_wrist[1],
            self.d_elbow[0],
            self.d_elbow[1],
            self.d_mid,
            self.d_hip,
        ]
    }

    /// Nobody in view: the measures ease off.
    fn ease(&mut self, dt: f32) {
        self.wiggle_speed = ema(self.wiggle_speed, 0.0, dt, DANCE_SMOOTH);
        self.hip_speed = ema(self.hip_speed, 0.0, dt, DANCE_SMOOTH);
        self.flap_speed = ema(self.flap_speed, 0.0, dt, DANCE_SMOOTH);
        self.hand_speed = ema(self.hand_speed, 0.0, dt, DANCE_SMOOTH);
        for d in &mut self.dance {
            *d = ema(*d, 0.0, dt, DANCE_SMOOTH);
        }
        self.lively = ema(self.lively, 0.0, dt, DANCE_SMOOTH);
        self.ready = false;
        self.down_for = 0.0;
        self.cup_for = 0.0;
        self.cupped = false;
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

    /// A pose in metres for a grown-up's build (the player's left at -x,
    /// as on the screen), each wrist and elbow placed from its own
    /// shoulder; `wide` scales it all to a child's.
    #[derive(Clone, Copy)]
    pub struct Pose {
        /// Turned this many degrees to the player's own right.
        pub turn: f32,
        /// Wrists from their shoulders (x outward from the body, y up).
        pub wrist: [Vec2; 2],
        /// Elbows from their shoulders (None: halfway to the wrist,
        /// bowed outward a little).
        pub elbow: [Option<Vec2>; 2],
        /// The hips' sideways sway (m), the shoulders staying.
        pub sway: f32,
        /// World units a metre (a near grown-up ~400, a far child ~180).
        pub scale: f32,
        /// Shoulder half width (m): 0.2 a grown-up, 0.14 a small child.
        pub wide: f32,
        /// Each knee lifted this far (m, a grown-up's; a stomp).
        pub knee: [f32; 2],
    }

    /// Hands resting at the sides.
    pub const REST: Vec2 = Vec2::new(0.03, -0.5);
    /// A bent-elbow slap at shoulder height on that side (a little out, a
    /// little up from the shoulder).
    pub const SLAP: Vec2 = Vec2::new(0.12, 0.08);
    /// A low five out to the side, by the hip.
    pub const LOW: Vec2 = Vec2::new(0.3, -0.42);
    /// Hands forward in front of the chest (a double high five): the
    /// wrists just inside the shoulders.
    pub const FRONT: Vec2 = Vec2::new(-0.03, 0.04);
    /// Arms out wide.
    pub const WIDE: Vec2 = Vec2::new(0.5, 0.02);
    /// Hands closed together in front of the chest.
    pub const CLOSED: Vec2 = Vec2::new(-0.2, -0.05);
    /// Hands on the head (the pause pose).
    pub const HEAD: Vec2 = Vec2::new(-0.13, 0.3);
    /// Both arms thrust up.
    pub const UP: Vec2 = Vec2::new(0.1, 0.45);
    /// Hands cupped together in front of the chest (a catch).
    pub const CUP: Vec2 = Vec2::new(-0.19, -0.18);
    /// Hands well apart in front, ready to clap.
    pub const APART: Vec2 = Vec2::new(0.25, -0.1);
    /// Both hands down at the tummy (a pull's end).
    pub const TUMMY: Vec2 = Vec2::new(-0.17, -0.42);

    impl Default for Pose {
        fn default() -> Self {
            Pose {
                turn: 0.0,
                wrist: [REST; 2],
                elbow: [None; 2],
                sway: 0.0,
                scale: 400.0,
                wide: 0.2,
                knee: [0.0; 2],
            }
        }
    }

    impl Pose {
        pub fn child() -> Pose {
            Pose {
                scale: 180.0,
                wide: 0.14,
                ..Pose::default()
            }
        }
        /// The same hand position on both sides.
        pub fn hands(self, w: Vec2) -> Pose {
            Pose {
                wrist: [w, w],
                ..self
            }
        }
        pub fn hand(self, side: Side, w: Vec2) -> Pose {
            let mut p = self;
            p.wrist[side.index()] = w;
            p
        }
    }

    /// The body (facing the camera along +z), turned, then projected;
    /// joints going behind the body are seen less. `noise`: jitter of 0.03
    /// torso a frame and visibility noise, as the phone gives.
    pub fn body(p: Pose, noise: Option<&mut Noise>) -> Body {
        let a = p.turn.to_radians();
        let w = p.wide;
        let k = w / 0.2;
        let hip_y = 0.92 * k + 0.08;
        let sh_y = hip_y + 0.5 * k;
        let sh = [Vec2::new(-w, sh_y), Vec2::new(w, sh_y)];
        let arm = |side: usize, v: Vec2| {
            let s = if side == 0 { -1.0 } else { 1.0 };
            sh[side] + Vec2::new(s * v.x, v.y) * k
        };
        let wrists = [arm(0, p.wrist[0]), arm(1, p.wrist[1])];
        let elbows: [Vec2; 2] = std::array::from_fn(|i| match p.elbow[i] {
            Some(e) => arm(i, e),
            None => {
                let s = if i == 0 { -1.0 } else { 1.0 };
                (sh[i] + wrists[i]) * 0.5 + Vec2::new(s * 0.05 * k, 0.0)
            }
        });
        let pts: [(usize, [f32; 3]); 15] = [
            (lm::NOSE, [0.0, sh_y + 0.2 * k, 0.11]),
            (lm::LEFT_EAR, [-0.075 * k, sh_y + 0.22 * k, 0.0]),
            (lm::RIGHT_EAR, [0.075 * k, sh_y + 0.22 * k, 0.0]),
            (lm::LEFT_SHOULDER, [-w, sh_y, 0.0]),
            (lm::RIGHT_SHOULDER, [w, sh_y, 0.0]),
            (lm::LEFT_ELBOW, [elbows[0].x, elbows[0].y, 0.05]),
            (lm::RIGHT_ELBOW, [elbows[1].x, elbows[1].y, 0.05]),
            (lm::LEFT_WRIST, [wrists[0].x, wrists[0].y, 0.12]),
            (lm::RIGHT_WRIST, [wrists[1].x, wrists[1].y, 0.12]),
            (lm::LEFT_HIP, [-w * 0.65 + p.sway, hip_y, 0.0]),
            (lm::RIGHT_HIP, [w * 0.65 + p.sway, hip_y, 0.0]),
            (
                lm::LEFT_KNEE,
                [
                    -w * 0.6 + p.sway * 0.5,
                    hip_y * 0.55 + p.knee[0] * k,
                    0.02 + p.knee[0] * k,
                ],
            ),
            (
                lm::RIGHT_KNEE,
                [
                    w * 0.6 + p.sway * 0.5,
                    hip_y * 0.55 + p.knee[1] * k,
                    0.02 + p.knee[1] * k,
                ],
            ),
            (lm::LEFT_ANKLE, [-w * 0.6, 0.08, 0.0]),
            (lm::RIGHT_ANKLE, [w * 0.6, 0.08, 0.0]),
        ];
        let mut joints = [[0.0, 0.0, 0.0]; LANDMARKS];
        let mut n = noise;
        let torso = 0.5 * k * p.scale;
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

    /// What a stretch of poses did.
    #[derive(Default, Debug)]
    pub struct Seen {
        pub high: [u32; 2],
        pub low: [u32; 2],
        pub double: u32,
        pub hug: u32,
        pub launch: u32,
        /// The dance measures' and liveliness's means over the stretch.
        pub dance: [f32; 3],
        pub lively: f32,
        /// The newer moves (each frame one fires counts once).
        pub stomp: u32,
        pub clap: u32,
        pub twist: u32,
        pub pull: u32,
        pub wide: u32,
        pub catch: u32,
        /// How still at the end of the stretch.
        pub still: f32,
    }

    impl Seen {
        pub fn moves(&self) -> u32 {
            self.high[0]
                + self.high[1]
                + self.low[0]
                + self.low[1]
                + self.double
                + self.hug
                + self.launch
        }
    }

    /// Feeds `secs` of poses from `f(t)` (t from 0).
    pub fn feed(
        r: &mut Reader,
        secs: f32,
        noise: &mut Option<Noise>,
        f: impl Fn(f32) -> Pose,
    ) -> Seen {
        let mut s = Seen::default();
        let n = (secs / DT).round() as usize;
        for k in 0..n {
            let b = body(f(k as f32 * DT), noise.as_mut());
            r.update(&b, DT);
            for i in 0..2 {
                s.high[i] += r.high_five[i] as u32;
                s.low[i] += r.low_five[i] as u32;
            }
            s.double += r.double as u32;
            s.hug += r.hug as u32;
            s.launch += r.launch as u32;
            for i in 0..3 {
                s.dance[i] += r.dance[i] / n as f32;
            }
            s.lively += r.lively / n as f32;
            s.stomp += r.stomp as u32;
            s.clap += r.clap as u32;
            s.twist += r.twist as u32;
            s.pull += r.pull as u32;
            s.wide += r.wide_pose as u32;
            s.catch += r.catch as u32;
            s.still = r.still;
        }
        s
    }

    /// From `a` to `b` over [t0, t0 + secs] (eased), held after.
    pub fn ramp(t: f32, t0: f32, secs: f32, a: Vec2, b: Vec2) -> Vec2 {
        let k = ((t - t0) / secs).clamp(0.0, 1.0);
        a + (b - a) * (k * k * (3.0 - 2.0 * k))
    }

    fn settled(noise: bool, base: Pose) -> (Reader, Option<Noise>) {
        let mut r = Reader::default();
        let mut n = noise.then_some(Noise(7));
        feed(&mut r, 2.0, &mut n, |_| base);
        r.calibrate(&body(base, None));
        (r, n)
    }

    const BUILDS: [fn() -> Pose; 2] = [Pose::default, Pose::child];

    #[test]
    fn standing_in_heavy_jitter_does_nothing() {
        for build in BUILDS {
            let mut r = Reader::default();
            let mut n = Some(Noise(3));
            let s = feed(&mut r, 30.0, &mut n, |_| build());
            assert_eq!(s.moves(), 0, "{s:?}");
            assert!(s.dance.iter().all(|&d| d < 0.1) && s.lively < 0.1, "{s:?}");
            assert!(r.turn.abs() < 0.15, "turn {}", r.turn);
        }
    }

    #[test]
    fn a_high_five_counts_once_on_its_own_side() {
        for build in BUILDS {
            for side in Side::BOTH {
                let (mut r, mut n) = settled(true, build());
                let s = feed(&mut r, 2.5, &mut n, |t| {
                    build().hand(side, ramp(t, 0.5, 0.35, REST, SLAP))
                });
                let i = side.index();
                assert_eq!((s.high[i], s.high[1 - i]), (1, 0), "{side:?}: {s:?}");
                assert_eq!(s.double + s.hug + s.low[0] + s.low[1], 0, "{side:?}: {s:?}");
            }
        }
    }

    #[test]
    fn a_quick_slap_that_comes_straight_back_counts() {
        let (mut r, mut n) = settled(true, Pose::default());
        let s = feed(&mut r, 2.5, &mut n, |t| {
            Pose::default().hand(
                Side::Left,
                ramp(t, 0.85, 0.25, ramp(t, 0.5, 0.25, REST, SLAP), REST),
            )
        });
        assert_eq!(s.high, [1, 0], "{s:?}");
    }

    #[test]
    fn a_slap_straight_out_in_front_counts_too() {
        // The hand forward at the shoulder (the camera sees it in front of
        // the shoulder, a little inside).
        let (mut r, mut n) = settled(true, Pose::default());
        let s = feed(&mut r, 2.5, &mut n, |t| {
            Pose::default().hand(Side::Right, ramp(t, 0.5, 0.3, REST, Vec2::new(-0.03, 0.0)))
        });
        assert_eq!(s.high, [0, 1]);
    }

    #[test]
    fn an_arm_raised_straight_up_is_never_a_high_five() {
        // No move asks for a straight arm up (it would look like a salute):
        // raised up past the shoulder and held there, it never counts.
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            let up = Vec2::new(0.05, 0.62);
            let s = feed(&mut r, 4.0, &mut n, |t| {
                build().hand(Side::Right, ramp(t, 0.6, 0.3, REST, up))
            });
            assert_eq!(s.moves(), 0, "{s:?}");
        }
    }

    #[test]
    fn hands_on_the_head_make_no_move() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 3.0, &mut n, |t| {
                build().hands(ramp(t, 0.5, 0.3, REST, HEAD))
            });
            let held = feed(&mut r, 4.0, &mut n, |_| build().hands(HEAD));
            assert_eq!(held.moves(), 0, "{held:?}");
            assert_eq!(s.double + s.hug + s.launch, 0, "{s:?}");
        }
    }

    #[test]
    fn a_low_five_counts_on_its_side_and_resting_hands_never_do() {
        for build in BUILDS {
            for side in Side::BOTH {
                let (mut r, mut n) = settled(true, build());
                let s = feed(&mut r, 2.5, &mut n, |t| {
                    build().hand(side, ramp(t, 0.5, 0.35, REST, LOW))
                });
                let i = side.index();
                assert_eq!((s.low[i], s.low[1 - i]), (1, 0), "{side:?}: {s:?}");
                assert_eq!(s.high[0] + s.high[1], 0, "{side:?}: {s:?}");
            }
            // Hands hanging and swinging a little, or on the hips: nothing.
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 8.0, &mut n, |t| {
                build().hands(REST + Vec2::new(0.06 * (t * 2.0).sin(), 0.0))
            });
            assert_eq!(s.moves(), 0, "{s:?}");
            let s = feed(&mut r, 4.0, &mut n, |t| {
                build().hands(ramp(t, 0.3, 0.5, REST, Vec2::new(-0.03, -0.45)))
            });
            assert_eq!(s.moves(), 0, "hands on hips: {s:?}");
        }
    }

    #[test]
    fn both_hands_forward_is_a_double_and_one_hand_is_not() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 2.5, &mut n, |t| {
                build().hands(ramp(t, 0.5, 0.35, REST, FRONT))
            });
            assert_eq!(s.double, 1, "{s:?}");
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 2.5, &mut n, |t| {
                build().hand(Side::Left, ramp(t, 0.5, 0.35, REST, FRONT))
            });
            assert_eq!(s.double, 0, "{s:?}");
        }
    }

    #[test]
    fn arms_wide_then_closed_is_a_hug_and_a_clap_is_not() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 3.5, &mut n, |t| {
                build().hands(ramp(t, 1.4, 0.5, ramp(t, 0.3, 0.5, REST, WIDE), CLOSED))
            });
            assert_eq!(s.hug, 1, "{s:?}");
            // A clap in front (not wide first) is no hug.
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 3.0, &mut n, |t| {
                build().hands(ramp(
                    t,
                    1.0,
                    0.2,
                    ramp(t, 0.3, 0.3, REST, Vec2::new(0.15, -0.1)),
                    CLOSED,
                ))
            });
            assert_eq!(s.hug, 0, "{s:?}");
        }
    }

    #[test]
    fn a_hug_with_crossed_arms_counts() {
        let (mut r, mut n) = settled(true, Pose::default());
        let s = feed(&mut r, 3.0, &mut n, |t| {
            Pose::default().hands(ramp(
                t,
                1.2,
                0.4,
                ramp(t, 0.3, 0.4, REST, WIDE),
                Vec2::new(-0.3, -0.1),
            ))
        });
        assert_eq!(s.hug, 1, "{s:?}");
    }

    /// A dance move at 2 Hz.
    pub fn dance(m: Move, build: Pose, t: f32) -> Pose {
        let w = (t * std::f32::consts::TAU * 2.0).sin();
        match m {
            // Hands in front of the chest, waving up and down in turn.
            Move::Wiggle => Pose {
                wrist: [
                    Vec2::new(0.05, -0.15 + 0.14 * w),
                    Vec2::new(0.05, -0.15 - 0.14 * w),
                ],
                ..build
            },
            Move::Hips => Pose {
                sway: 0.07 * w * build.wide / 0.2,
                ..build
            },
            // Hands by the armpits, elbows flapping.
            Move::Chicken => Pose {
                wrist: [Vec2::new(-0.02, -0.12); 2],
                elbow: [Some(Vec2::new(0.16 + 0.04 * w, -0.2 + 0.14 * w)); 2],
                ..build
            },
        }
    }

    #[test]
    fn each_dance_move_reads_as_itself() {
        for build in BUILDS {
            for m in Move::ALL {
                let (mut r, mut n) = settled(true, build());
                feed(&mut r, 1.0, &mut n, |t| dance(m, build(), t));
                let s = feed(&mut r, 3.0, &mut n, |t| dance(m, build(), t + 1.0));
                let i = m.index();
                assert!(s.dance[i] > 0.6, "{m:?} at {}: {s:?}", build().scale);
                assert!(s.lively > 0.6, "{m:?}: {s:?}");
                assert_eq!(s.hug + s.launch, 0, "{m:?}: {s:?}");
            }
        }
    }

    #[test]
    fn launch_needs_arms_down_then_both_up() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            // Down by the sides, then a quick thrust up (both arms).
            let s = feed(&mut r, 3.0, &mut n, |t| {
                build().hands(ramp(t, 0.8, 0.25, REST, UP))
            });
            assert_eq!(s.launch, 1, "{s:?}");
            // Held up: no more launches.
            let s = feed(&mut r, 3.0, &mut n, |_| build().hands(UP));
            assert_eq!(s.launch, 0);
            // Down again and up again: another.
            let s = feed(&mut r, 3.0, &mut n, |t| {
                build().hands(ramp(t, 1.5, 0.25, ramp(t, 0.0, 0.4, UP, REST), UP))
            });
            assert_eq!(s.launch, 1, "{s:?}");
            // One arm up alone never launches.
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 3.0, &mut n, |t| {
                build().hand(Side::Right, ramp(t, 0.8, 0.25, REST, UP))
            });
            assert_eq!(s.launch, 0, "{s:?}");
        }
    }

    #[test]
    fn a_slow_stretch_of_both_arms_is_no_launch() {
        let (mut r, mut n) = settled(true, Pose::default());
        let s = feed(&mut r, 6.0, &mut n, |t| {
            Pose::default().hands(ramp(t, 0.5, 4.5, REST, UP))
        });
        assert_eq!(s.launch, 0, "{s:?}");
    }

    #[test]
    fn turning_reads_both_ways_and_facing_the_tv_reads_ahead() {
        for build in BUILDS {
            for deg in [40.0f32, -40.0] {
                let (mut r, mut n) = settled(true, build());
                feed(&mut r, 1.5, &mut n, |_| Pose {
                    turn: deg,
                    ..build()
                });
                assert!(
                    r.turn * deg.signum() > 0.4,
                    "{deg} at {}: {}",
                    build().scale,
                    r.turn
                );
                feed(&mut r, 2.0, &mut n, |_| build());
                assert!(r.turn.abs() < 0.15, "{deg}: back to {}", r.turn);
            }
        }
    }

    #[test]
    fn the_turn_holds_while_the_arms_are_up() {
        let (mut r, mut n) = settled(true, Pose::default());
        feed(&mut r, 1.5, &mut n, |_| Pose {
            turn: 35.0,
            ..Pose::default()
        });
        let aim = r.turn;
        feed(&mut r, 1.0, &mut n, |_| {
            Pose {
                turn: 35.0,
                ..Pose::default()
            }
            .hands(UP)
        });
        assert!((r.turn - aim).abs() < 0.15, "{aim} -> {}", r.turn);
    }

    #[test]
    fn a_new_stage_waits_for_a_hand_already_up() {
        let (mut r, mut n) = settled(true, Pose::default());
        feed(&mut r, 1.0, &mut n, |_| {
            Pose::default().hand(Side::Right, SLAP)
        });
        r.settle();
        let s = feed(&mut r, 2.0, &mut n, |_| {
            Pose::default().hand(Side::Right, SLAP)
        });
        assert_eq!(s.moves(), 0, "{s:?}");
        let s = feed(&mut r, 2.0, &mut n, |t| {
            Pose::default().hand(
                Side::Right,
                ramp(t, 0.6, 0.3, ramp(t, 0.0, 0.3, SLAP, REST), SLAP),
            )
        });
        assert_eq!(s.high, [0, 1], "{s:?}");
    }

    #[test]
    fn a_stomp_counts_each_knee_up_and_down_and_standing_never_does() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            // Three stamps, left, right, left, about a beat apart.
            let s = feed(&mut r, 3.6, &mut n, |t| {
                let beat = (t / 0.9) as usize;
                let k = t % 0.9;
                let lift = if beat < 3 && k > 0.2 && k < 0.5 {
                    0.15
                } else {
                    0.0
                };
                Pose {
                    knee: if beat % 2 == 0 {
                        [lift, 0.0]
                    } else {
                        [0.0, lift]
                    },
                    ..build()
                }
            });
            assert_eq!(s.stomp, 3, "{s:?}");
            assert_eq!(s.high[0] + s.high[1] + s.double + s.hug, 0, "{s:?}");
            let s = feed(&mut r, 20.0, &mut n, |_| build());
            assert_eq!(s.stomp, 0, "standing: {s:?}");
        }
    }

    #[test]
    fn a_clap_needs_the_hands_apart_then_quickly_together() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            // Apart, then together, three times.
            let s = feed(&mut r, 4.5, &mut n, |t| {
                let k = t % 1.5;
                build().hands(if k < 0.9 {
                    ramp(k, 0.0, 0.3, REST, APART)
                } else {
                    ramp(k, 0.9, 0.15, APART, CLOSED)
                })
            });
            assert_eq!(s.clap, 3, "{s:?}");
            assert_eq!(s.hug, 0, "a clap is no hug: {s:?}");
            // Brought together slowly: no clap.
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 8.0, &mut n, |t| {
                build().hands(ramp(t, 1.5, 5.0, ramp(t, 0.0, 0.5, REST, APART), CLOSED))
            });
            assert_eq!(s.clap, 0, "{s:?}");
            // One hand alone: no clap.
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 6.0, &mut n, |t| {
                build().hand(
                    Side::Left,
                    ramp(t, 1.0, 0.2, ramp(t, 0.0, 0.3, REST, APART), CLOSED),
                )
            });
            assert_eq!(s.clap, 0, "{s:?}");
        }
    }

    #[test]
    fn standing_still_reads_still_and_dancing_does_not() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 2.0, &mut n, |_| build());
            assert!(s.still > 0.65, "standing in jitter: {s:?}");
            for m in Move::ALL {
                let s = feed(&mut r, 2.0, &mut n, |t| dance(m, build(), t));
                assert!(s.still < 0.4, "{m:?}: {s:?}");
                feed(&mut r, 2.0, &mut n, |_| build());
            }
        }
    }

    #[test]
    fn a_twist_counts_each_swing_past_the_middle() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            // Turned right, left, right, left: the first swing sets the
            // side, each one after counts.
            let s = feed(&mut r, 4.8, &mut n, |t| Pose {
                turn: if (t / 1.2) as usize % 2 == 0 {
                    40.0
                } else {
                    -40.0
                },
                ..build()
            });
            assert_eq!(s.twist, 3, "{s:?}");
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 10.0, &mut n, |_| build());
            assert_eq!(s.twist, 0, "standing: {s:?}");
            // Turned one way and held there: no twist.
            let s = feed(&mut r, 3.0, &mut n, |_| Pose {
                turn: 40.0,
                ..build()
            });
            assert_eq!(s.twist, 0, "held: {s:?}");
        }
    }

    #[test]
    fn a_pull_is_hands_forward_then_down_to_the_tummy() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 3.0, &mut n, |t| {
                build().hands(ramp(t, 1.0, 0.3, ramp(t, 0.3, 0.3, REST, FRONT), TUMMY))
            });
            assert_eq!(s.pull, 1, "{s:?}");
            // Straight to the tummy without reaching forward first: no pull.
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 3.0, &mut n, |t| {
                build().hands(ramp(t, 0.5, 0.3, REST, TUMMY))
            });
            assert_eq!(s.pull, 0, "{s:?}");
        }
    }

    #[test]
    fn arms_out_wide_count_once_held_and_not_in_passing() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 3.0, &mut n, |t| {
                build().hands(ramp(t, 0.5, 0.3, REST, WIDE))
            });
            assert_eq!(s.wide, 1, "{s:?}");
            // Out and straight back in: no pose.
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 3.0, &mut n, |t| {
                build().hands(ramp(t, 0.75, 0.15, ramp(t, 0.5, 0.15, REST, WIDE), REST))
            });
            assert_eq!(s.wide, 0, "{s:?}");
        }
    }

    #[test]
    fn cupped_hands_held_in_front_catch_and_resting_or_one_hand_do_not() {
        for build in BUILDS {
            let (mut r, mut n) = settled(true, build());
            let s = feed(&mut r, 2.5, &mut n, |t| {
                build().hands(ramp(t, 0.5, 0.35, REST, CUP))
            });
            assert_eq!(s.catch, 1, "{s:?}");
            assert_eq!(s.high[0] + s.high[1] + s.low[0] + s.low[1], 0, "{s:?}");
            // Resting, hands on the hips, one hand, a double high five
            // (hands apart) or hands on the head: no catch.
            for (what, p) in [
                ("rest", build()),
                ("hips", build().hands(Vec2::new(-0.03, -0.45))),
                ("one hand", build().hand(Side::Right, CUP)),
                ("double", build().hands(FRONT)),
                ("head", build().hands(HEAD)),
            ] {
                let (mut r, mut n) = settled(true, build());
                let s = feed(&mut r, 3.0, &mut n, |t| if t < 0.5 { build() } else { p });
                assert_eq!(s.catch, 0, "{what}: {s:?}");
            }
        }
    }

    #[test]
    fn the_mirror_reads_each_wrist_from_its_shoulder() {
        let (mut r, mut n) = settled(false, Pose::default());
        feed(&mut r, 1.5, &mut n, |_| {
            Pose::default()
                .hand(Side::Left, WIDE)
                .hand(Side::Right, SLAP)
        });
        let a = r.arms().expect("seen");
        // In torso lengths (a grown-up's torso is 0.5 m): out and level on
        // the left, up a little and a little out on the right.
        assert!((a[0].x - 1.0).abs() < 0.12 && a[0].y.abs() < 0.12, "{a:?}");
        assert!(
            (a[1].x - 0.24).abs() < 0.12 && (a[1].y - 0.16).abs() < 0.12,
            "{a:?}"
        );
        assert!(Reader::default().arms().is_none());
    }

    #[test]
    fn a_lost_body_fires_nothing() {
        let (mut r, mut n) = settled(false, Pose::default());
        feed(&mut r, 1.0, &mut n, |t| {
            dance(Move::Wiggle, Pose::default(), t)
        });
        let gone = Body::from_joints(0, [[0.0, 0.0, 0.0]; LANDMARKS]);
        for _ in 0..60 {
            r.update(&gone, DT);
            assert!(!r.high_five[0] && !r.high_five[1] && !r.double && !r.hug && !r.launch);
        }
        assert!(r.lively < 0.1);
    }
}
