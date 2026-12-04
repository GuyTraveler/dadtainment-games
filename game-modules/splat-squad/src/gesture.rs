//! The three moves, read from a player's 2D body (world units, y up, a
//! mirror view: the player's left hand is on the screen's left).
//!
//! - **Throw**: a natural overhand pitch, with either hand. The camera
//!   faces the player, so the forward part of a pitch (the hand coming at
//!   the screen) is mostly hidden; what it does show is the wind-up and
//!   the whip:
//!   - *wind-up*: the wrist up by the head (well above the shoulder, or a
//!     little above it with the elbow up at shoulder height: the "L" arm),
//!     or, for a sidearm throw, the arm out to the side at shoulder
//!     height;
//!   - *whip*: within half a second the wrist comes away from that spot
//!     fast, at least about a forearm's length, down from the head and in
//!     across the body (as the arm comes over and points at the screen,
//!     it shortens and drops in front of the shoulder), or, sidearm, in
//!     across the body past the shoulder.
//!
//!   The throw fires as soon as the whip has gone far enough (no waiting
//!   for the follow-through). A straight-down chop works too, but it has
//!   to be quicker than a pitch, so lowering a raised hand never throws.
//!   Power is the whip's speed (its fastest stretch, averaged, so the
//!   camera's ~30 Hz and the game's frame rate don't matter). The aim is
//!   not the hand's: turning the body aims (aim.rs), held through the
//!   throw's twist.
//!   Not a throw: a raised hand (to join, to start) put down again, a
//!   wave (it never comes down from the head far enough, and a wave isn't
//!   held out to the side), a clap (both hands come in together).
//! - **Paint wave** (two-hand push): both hands come to the chest, then
//!   straight out at the camera. The camera sees the arms foreshorten: the
//!   wrists land in front of the shoulders.
//! - **Refill** (squat): the hips drop well below the player's own
//!   standing height (calibrated while they stand).
//!
//! Everything is in body units: the shoulder width, or three quarters of
//! the torso's length if that is more (a player turning side-on for a
//! throw narrows their shoulders, not their torso). So a small child and
//! a grown-up throw alike.

use dadtainment_sdk::{Body, Vec2, landmark as lm};

/// Whip speed (body units a second, over its fastest stretch) for a soft
/// lob and a full throw.
pub const SPEED_LOB: f32 = 4.5;
pub const SPEED_FULL: f32 = 16.0;
/// The least whip speed that throws: a pitch (the hand comes in across
/// the body) and a chop (straight down, or out: it has to be quicker).
const SPEED_PITCH: f32 = 4.0;
const SPEED_CHOP: f32 = 9.0;
/// The share of the whip's path that goes in across the body: up to the
/// first it's a chop, from the second a pitch (between, in between).
const CHOP_IN: f32 = 0.15;
const PITCH_IN: f32 = 0.45;
/// The whip travels at least this far (body units) from the wind-up; an
/// overhand one drops at least this much of it, and ends no higher than
/// this above the shoulder (a pitch lets go in front of the shoulder; a
/// wave stays up by the head).
const TRAVEL: f32 = 0.9;
const DROP: f32 = 0.5;
const END_HIGH: f32 = 0.35;
/// A sidearm whip goes this far in across the body, and ends this far
/// inside the throwing shoulder.
const SIDE_TRAVEL: f32 = 1.2;
const SIDE_PAST: f32 = 0.2;
/// The whip is measured from a wind-up sample this recent (seconds), and
/// at least this long ago (two camera frames' worth).
const SWING_MAX: f32 = 0.5;
const SWING_MIN: f32 = 0.05;
/// Wind-up shapes (relative to the shoulder, body units): the wrist this
/// high, or this high with the elbow up at the shoulder.
const HIGH_WRIST: f32 = 0.3;
const HIGH_WRIST_ELBOW: f32 = 0.1;
const HIGH_ELBOW: f32 = -0.15;
/// Sidearm wind-up: the wrist this far out from the shoulder, between
/// these heights.
const SIDE_OUT: f32 = 0.9;
const SIDE_LOW: f32 = -0.45;
const SIDE_HIGH: f32 = 0.5;
/// Clap: the other hand came in this far meanwhile, and the hands are
/// this close.
const CLAP_IN: f32 = 0.5;
const CLAP_NEAR: f32 = 1.0;
/// The balloon shows in the hand this long after the last wind-up pose.
const HOLD_SHOWN: f32 = 0.3;
/// The pose camera's frame time (~30 Hz).
const CAMERA_FRAME: f32 = 1.0 / 30.0;
/// After a throw, no new throw for this long (one throw per swing).
const THROW_COOLDOWN: f32 = 0.35;
/// After a throw, an arm winds up again once the wrist has been this far
/// below its shoulder (body units), or after this long.
const SPENT_LOW: f32 = -0.3;
const SPENT_SECS: f32 = 1.0;
/// The push can't repeat for this long.
const PUSH_COOLDOWN: f32 = 1.0;
/// Hands at the chest arm the push for this long.
const PUSH_ARMED: f32 = 0.8;

/// Wind-up flags of a sample.
const WIND_HIGH: u8 = 1;
const WIND_SIDE: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// power 0..1 (soft lob .. full throw); which hand.
    Throw {
        power: f32,
        right: bool,
    },
    Push,
}

/// One camera sample of a wrist.
#[derive(Clone, Copy, Default)]
struct Sample {
    t: f32,
    p: Vec2,
    /// WIND_* flags: the arm's wind-up shape at this sample.
    wind: u8,
}

/// One arm's recent wrist samples (newest first).
#[derive(Clone, Copy)]
struct Arm {
    trail: [Sample; 32],
    n: usize,
    /// When the arm was last wound up (the balloon in the hand).
    wound_at: Option<f32>,
    /// Just thrown (when): no new wind-up until the hand has come down
    /// below the shoulder (or a moment has passed), so the rest of the
    /// swing never throws again.
    spent: Option<f32>,
}

impl Default for Arm {
    fn default() -> Arm {
        Arm {
            trail: [Sample::default(); 32],
            n: 0,
            wound_at: None,
            spent: None,
        }
    }
}

impl Arm {
    /// Records a camera sample. Between camera frames (a game frame rate
    /// above the camera's) the pose repeats: a repeat is only recorded once
    /// a camera frame's time has passed (the hand really is still).
    fn push(&mut self, s: Sample) {
        if self.n > 0 && self.trail[0].p == s.p && s.t - self.trail[0].t < CAMERA_FRAME * 0.9 {
            return;
        }
        self.trail.rotate_right(1);
        self.trail[0] = s;
        self.n = (self.n + 1).min(self.trail.len());
    }

    /// The wrist about `t` (the newest sample at or before it).
    fn at(&self, t: f32) -> Option<Vec2> {
        self.trail
            .iter()
            .take(self.n)
            .find(|s| s.t <= t + 1e-4)
            .map(|s| s.p)
    }

    /// After a throw: forget the swing.
    fn thrown(&mut self, t: f32) {
        self.n = 0;
        self.wound_at = None;
        self.spent = Some(t);
    }
}

/// One player's move reader. Feed it every frame.
#[derive(Default)]
pub struct Detector {
    /// Right arm, left arm (by the body's labels).
    arms: [Arm; 2],
    /// Smoothed body unit (see the module notes).
    sw: f32,
    t: f32,
    cooldown: f32,
    push_armed: f32,
    push_cooldown: f32,
    /// The player's standing hip height (world y), learnt while standing.
    stand_hip: Option<f32>,
    pub squatting: bool,
}

/// A throw found in an arm's trail.
struct Whip {
    speed: f32,
    /// The anchor's time (for the clap check).
    from: f32,
}

impl Detector {
    /// Reads one frame of the body; returns the moves made.
    pub fn update(&mut self, body: &Body, t: f32, dt: f32) -> Vec<Move> {
        let mut out = Vec::new();
        self.t = t;
        self.cooldown -= dt;
        self.push_cooldown -= dt;
        let (Some(ls), Some(rs)) = (
            body.joint(lm::LEFT_SHOULDER),
            body.joint(lm::RIGHT_SHOULDER),
        ) else {
            return out;
        };
        let mut w = ls.distance(rs);
        if let (Some(lh), Some(rh)) = (body.joint(lm::LEFT_HIP), body.joint(lm::RIGHT_HIP)) {
            w = w.max(0.75 * ((ls + rs) * 0.5).distance((lh + rh) * 0.5));
        }
        let w = w.max(20.0);
        self.sw = if self.sw == 0.0 {
            w
        } else {
            self.sw + (w - self.sw) * 0.1
        };
        let sw = self.sw;
        let mid = (ls.x + rs.x) * 0.5;

        // Record each arm's sample, with its wind-up shape.
        const JOINTS: [(usize, usize, usize); 2] = [
            (lm::RIGHT_WRIST, lm::RIGHT_ELBOW, lm::RIGHT_SHOULDER),
            (lm::LEFT_WRIST, lm::LEFT_ELBOW, lm::LEFT_SHOULDER),
        ];
        // Per arm: (shoulder, sign of "in across the body" on x).
        let mut shoulders: [Option<(Vec2, f32)>; 2] = [None; 2];
        for (k, &(wi, ei, si)) in JOINTS.iter().enumerate() {
            let (Some(wr), Some(sh)) = (body.joint(wi), body.joint(si)) else {
                continue;
            };
            let inward = if mid >= sh.x { 1.0 } else { -1.0 };
            shoulders[k] = Some((sh, inward));
            let rel = (wr - sh) / sw;
            let out_x = -rel.x * inward;
            let elbow_up = body
                .joint(ei)
                .is_some_and(|e| e.y >= sh.y + HIGH_ELBOW * sw);
            let mut wind = 0;
            if rel.y >= HIGH_WRIST || (rel.y >= HIGH_WRIST_ELBOW && elbow_up) {
                wind |= WIND_HIGH;
            }
            if out_x >= SIDE_OUT && (SIDE_LOW..=SIDE_HIGH).contains(&rel.y) {
                wind |= WIND_SIDE;
            }
            let arm = &mut self.arms[k];
            if let Some(at) = arm.spent {
                if rel.y < SPENT_LOW || t - at > SPENT_SECS {
                    arm.spent = None;
                } else {
                    wind = 0;
                }
            }
            arm.push(Sample { t, p: wr, wind });
            if wind != 0 {
                arm.wound_at = Some(t);
            }
        }

        // A whip from a wind-up: the first arm with one throws.
        if self.cooldown <= 0.0 {
            for k in 0..2 {
                let Some((sh, inward)) = shoulders[k] else {
                    continue;
                };
                let Some(whip) = Self::whip(&self.arms[k], sh, inward, sw) else {
                    continue;
                };
                // Both hands coming in together is a clap, not a throw.
                let other = &self.arms[1 - k];
                if let (Some((_, o_in)), Some(o_then), Some(o_now)) =
                    (shoulders[1 - k], other.at(whip.from), other.at(t))
                {
                    let came_in = (o_now.x - o_then.x) * o_in / sw;
                    if came_in >= CLAP_IN
                        && o_now.distance(self.arms[k].trail[0].p) < CLAP_NEAR * sw
                    {
                        continue;
                    }
                }
                let power = ((whip.speed - SPEED_LOB) / (SPEED_FULL - SPEED_LOB)).clamp(0.0, 1.0);
                out.push(Move::Throw {
                    power,
                    right: k == 0,
                });
                for a in &mut self.arms {
                    a.thrown(t);
                }
                self.cooldown = THROW_COOLDOWN;
                break;
            }
        }

        // Two-hand push: hands at the chest, then out in front of the
        // shoulders (foreshortened arms).
        if let (Some(lw), Some(rw)) = (body.joint(lm::LEFT_WRIST), body.joint(lm::RIGHT_WRIST)) {
            let at_chest = (lw.x - mid).abs() < 0.6 * sw
                && (rw.x - mid).abs() < 0.6 * sw
                && lw.y < ls.y - 0.5 * sw
                && rw.y < rs.y - 0.5 * sw
                && lw.y > ls.y - 1.6 * sw;
            if at_chest {
                self.push_armed = PUSH_ARMED;
            } else {
                self.push_armed -= dt;
            }
            let out_front = lw.distance(ls) < 0.55 * sw
                && rw.distance(rs) < 0.55 * sw
                && (lw.y - ls.y).abs() < 0.45 * sw
                && (rw.y - rs.y).abs() < 0.45 * sw;
            if out_front && self.push_armed > 0.0 && self.push_cooldown <= 0.0 {
                out.push(Move::Push);
                self.push_cooldown = PUSH_COOLDOWN;
                self.push_armed = 0.0;
            }
        }

        // Squat: hips well below the standing height (learnt while upright).
        if let (Some(lh), Some(rh)) = (body.joint(lm::LEFT_HIP), body.joint(lm::RIGHT_HIP)) {
            let hip = (lh.y + rh.y) * 0.5;
            let stand = *self.stand_hip.get_or_insert(hip);
            if !self.squatting && stand - hip < 0.2 * sw {
                // Follow the standing height slowly (they step about).
                self.stand_hip = Some(stand + (hip - stand) * 0.02);
            }
            // A child's half squat counts (2026-11-12: children never
            // reached a full 0.9 shoulder widths): in at 0.55,
            // out again only above 0.35, so a squat doesn't flicker.
            let drop = stand - hip;
            self.squatting = if self.squatting {
                drop > 0.35 * sw
            } else {
                drop > 0.55 * sw
            };
        }
        out
    }

    /// The fastest throw in an arm's trail ending now, if there is one:
    /// from a wound-up sample of the last half second to the wrist now.
    fn whip(arm: &Arm, sh: Vec2, inward: f32, sw: f32) -> Option<Whip> {
        if arm.n < 2 {
            return None;
        }
        let now = arm.trail[0];
        let mut best: Option<Whip> = None;
        for s in arm.trail.iter().take(arm.n).skip(1) {
            let dt = now.t - s.t;
            if dt > SWING_MAX {
                break;
            }
            if dt < SWING_MIN || s.wind == 0 {
                continue;
            }
            let d = (now.p - s.p) / sw;
            let len = d.length();
            if len < TRAVEL {
                continue;
            }
            // Samples reach the game on its own frames, up to a frame
            // late: the time between two is taken in whole camera frames.
            let speed = len / ((dt / CAMERA_FRAME).round().max(1.0) * CAMERA_FRAME);
            let came_in = d.x * inward;
            let pitch = ((came_in / len - CHOP_IN) / (PITCH_IN - CHOP_IN)).clamp(0.0, 1.0);
            let overhand = s.wind & WIND_HIGH != 0
                && d.y <= -DROP
                && now.p.y <= sh.y + END_HIGH * sw
                && speed >= SPEED_CHOP + (SPEED_PITCH - SPEED_CHOP) * pitch;
            let sidearm = s.wind & WIND_SIDE != 0
                && came_in >= SIDE_TRAVEL
                && d.y <= DROP
                && (now.p.x - sh.x) * inward >= SIDE_PAST * sw
                && speed >= SPEED_PITCH;
            if (overhand || sidearm) && best.as_ref().is_none_or(|b| speed > b.speed) {
                best = Some(Whip { speed, from: s.t });
            }
        }
        best
    }

    /// The throwing hand is wound up (for the balloon in the hand):
    /// Some(true) for the right hand.
    pub fn cocked(&self) -> Option<bool> {
        let up = |a: &Arm| a.wound_at.is_some_and(|w| self.t - w <= HOLD_SHOWN);
        if up(&self.arms[0]) {
            Some(true)
        } else if up(&self.arms[1]) {
            Some(false)
        } else {
            None
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use dadtainment_sdk::protocol::LANDMARKS;

    /// A scripted body in world units: shoulders `SW * s` apart (the
    /// unit), the torso 1.3 of that long, standing at x = cx. Hands
    /// default to hanging down, elbows halfway.
    #[derive(Clone, Copy)]
    pub struct Pose {
        pub cx: f32,
        /// Size (1: a grown-up; a small child about 0.6).
        pub s: f32,
        pub drop: f32,
        pub lw: Option<Vec2>,
        pub rw: Option<Vec2>,
        pub le: Option<Vec2>,
        pub re: Option<Vec2>,
    }

    pub const SW: f32 = 100.0;

    impl Pose {
        pub fn standing(cx: f32) -> Pose {
            Pose {
                cx,
                s: 1.0,
                drop: 0.0,
                lw: None,
                rw: None,
                le: None,
                re: None,
            }
        }
        fn u(&self) -> f32 {
            SW * self.s
        }
        pub fn ls(&self) -> Vec2 {
            Vec2::new(self.cx - self.u() * 0.5, 200.0 - self.drop)
        }
        pub fn rs(&self) -> Vec2 {
            Vec2::new(self.cx + self.u() * 0.5, 200.0 - self.drop)
        }
        pub fn body(&self) -> Body {
            let u = self.u();
            let mut j = [[0.0f32, 0.0, 0.0]; LANDMARKS];
            let mut set = |i: usize, p: Vec2| j[i] = [p.x, p.y, 1.0];
            let (ls, rs) = (self.ls(), self.rs());
            set(lm::NOSE, Vec2::new(self.cx, ls.y + u));
            set(lm::LEFT_SHOULDER, ls);
            set(lm::RIGHT_SHOULDER, rs);
            let lw = self.lw.unwrap_or(ls + Vec2::new(-0.1, -2.2) * u);
            let rw = self.rw.unwrap_or(rs + Vec2::new(0.1, -2.2) * u);
            set(lm::LEFT_WRIST, lw);
            set(lm::RIGHT_WRIST, rw);
            set(lm::LEFT_ELBOW, self.le.unwrap_or((ls + lw) * 0.5));
            set(lm::RIGHT_ELBOW, self.re.unwrap_or((rs + rw) * 0.5));
            let hip = ls.y - 1.3 * u;
            set(lm::LEFT_HIP, Vec2::new(self.cx - 0.3 * u, hip));
            set(lm::RIGHT_HIP, Vec2::new(self.cx + 0.3 * u, hip));
            set(
                lm::LEFT_KNEE,
                Vec2::new(self.cx - 0.3 * u, hip - 1.7 * u + self.drop * 0.7),
            );
            set(
                lm::RIGHT_KNEE,
                Vec2::new(self.cx + 0.3 * u, hip - 1.7 * u + self.drop * 0.7),
            );
            set(
                lm::LEFT_ANKLE,
                Vec2::new(self.cx - 0.35 * u, hip - 3.4 * u + self.drop),
            );
            set(
                lm::RIGHT_ANKLE,
                Vec2::new(self.cx + 0.35 * u, hip - 3.4 * u + self.drop),
            );
            Body::from_joints(0, j)
        }
    }

    /// An arm's script: (time, wrist, elbow), relative to that arm's
    /// shoulder in body units, x out away from the body, y up. Eased
    /// between keys; held after the last.
    pub type Script<'a> = &'a [(f32, Vec2, Vec2)];

    fn v(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    /// Hanging down by the side.
    const REST: (Vec2, Vec2) = (Vec2::new(0.1, -2.2), Vec2::new(0.1, -1.1));

    fn sample(script: Script, t: f32) -> (Vec2, Vec2) {
        let Some(first) = script.first() else {
            return REST;
        };
        if t <= first.0 {
            return (first.1, first.2);
        }
        for w in script.windows(2) {
            let (a, b) = (w[0], w[1]);
            if t <= b.0 {
                let f = (t - a.0) / (b.0 - a.0).max(1e-6);
                let e = f * f * (3.0 - 2.0 * f);
                return (a.1.lerp(b.1, e), a.2.lerp(b.2, e));
            }
        }
        let last = script[script.len() - 1];
        (last.1, last.2)
    }

    /// Plays scripts for the right and left arm (empty: hanging) on a
    /// player of size `s`, poses at 30 Hz, the game at `fps`. Returns every
    /// move read.
    pub fn play(right: Script, left: Script, s: f32, fps: f32) -> Vec<Move> {
        let mut d = Detector::default();
        let base = Pose {
            s,
            ..Pose::standing(0.0)
        };
        let u = SW * s;
        let end = right
            .iter()
            .chain(left.iter())
            .map(|k| k.0)
            .fold(0.0, f32::max)
            + 0.5;
        let (mut t, dt) = (0.0f32, 1.0 / fps);
        let mut moves = Vec::new();
        while t < end {
            let ts = (t * 30.0).floor() / 30.0;
            let (rw, re) = sample(right, ts);
            let (lw, le) = sample(left, ts);
            let (rs, ls) = (base.rs(), base.ls());
            // Out away from the body: + on screen for the right arm.
            let r = |p: Vec2| rs + Vec2::new(p.x, p.y) * u;
            let l = |p: Vec2| ls + Vec2::new(-p.x, p.y) * u;
            let pose = Pose {
                rw: Some(r(rw)),
                re: Some(r(re)),
                lw: Some(l(lw)),
                le: Some(l(le)),
                ..base
            };
            moves.extend(d.update(&pose.body(), t, dt));
            t += dt;
        }
        moves
    }

    /// A grown-up's overhand pitch, its whip `whip` seconds long, letting
    /// go at `release_x` (out from the shoulder; a straight pitch lets go
    /// a little inside it).
    fn pitch(whip: f32, release_x: f32) -> Vec<(f32, Vec2, Vec2)> {
        let r = 0.65 + whip;
        vec![
            (0.0, REST.0, REST.1),
            // Wind-up: the hand back by the head, the elbow up.
            (0.45, v(0.4, 0.8), v(0.8, 0.05)),
            (0.65, v(0.5, 0.75), v(0.85, 0.0)),
            // The whip: over the shoulder, pointing at the screen.
            (r, v(release_x, 0.0), v(0.3, 0.1)),
            // Follow-through, across the body (or down the side).
            (r + 0.2, v(release_x - 0.8, -1.5), v(0.0, -0.7)),
            (r + 0.8, v(release_x - 0.8, -1.5), v(0.0, -0.7)),
        ]
    }

    fn one_throw(m: &[Move]) -> (f32, bool) {
        match m {
            [Move::Throw { power, right }] => (*power, *right),
            other => panic!("expected one throw, got {other:?}"),
        }
    }

    #[test]
    fn a_grown_ups_right_hand_pitch_throws_straight() {
        let (power, right) = one_throw(&play(&pitch(0.1, -0.35), &[], 1.0, 60.0));
        assert!(right);
        assert!(power > 0.3, "power {power}");
    }

    #[test]
    fn a_small_childs_left_hand_pitch_throws() {
        // Smaller, slower, a lower wind-up with the elbow down, and a
        // short whip that stops in front of the chest.
        let kid = [
            (0.0, v(0.1, -2.0), v(0.1, -1.0)),
            (0.6, v(0.3, 0.55), v(0.6, -0.1)),
            (0.8, v(0.3, 0.55), v(0.6, -0.1)),
            (0.98, v(-0.25, -0.3), v(0.3, -0.4)),
            (1.3, v(-0.4, -0.6), v(0.2, -0.5)),
        ];
        for fps in [30.0, 60.0] {
            let (power, right) = one_throw(&play(&[], &kid, 0.6, fps));
            assert!(!right);
            assert!(power < 0.5, "power {power}");
        }
    }

    #[test]
    fn a_sidearm_throw_counts() {
        let side = [
            (0.0, REST.0, REST.1),
            // The arm straight out to the side at shoulder height.
            (0.5, v(1.4, 0.05), v(0.7, 0.0)),
            (0.7, v(1.4, 0.05), v(0.7, 0.0)),
            // Whipped in across the body.
            (0.85, v(-0.5, -0.2), v(0.2, -0.05)),
            (1.1, v(-1.2, -0.9), v(-0.2, -0.4)),
        ];
        let (power, right) = one_throw(&play(&side, &[], 1.0, 60.0));
        assert!(right);
        assert!(power > 0.3, "power {power}");
    }

    #[test]
    fn a_straight_down_chop_still_throws() {
        let chop = [
            (0.0, REST.0, REST.1),
            (0.4, v(0.45, 1.3), v(0.4, 0.6)),
            (0.6, v(0.45, 1.3), v(0.4, 0.6)),
            (0.72, v(0.45, -1.0), v(0.3, -0.5)),
        ];
        one_throw(&play(&chop, &[], 1.0, 60.0));
    }

    #[test]
    fn a_quicker_whip_throws_harder() {
        let (hard, ..) = one_throw(&play(&pitch(0.08, -0.35), &[], 1.0, 60.0));
        let (soft, ..) = one_throw(&play(&pitch(0.2, -0.35), &[], 1.0, 60.0));
        assert!(hard > soft + 0.25, "{hard} {soft}");
    }

    #[test]
    fn power_does_not_depend_on_the_frame_rate() {
        let p = pitch(0.12, -0.35);
        let (a, ..) = one_throw(&play(&p, &[], 1.0, 60.0));
        let (b, ..) = one_throw(&play(&p, &[], 1.0, 30.0));
        let (c, ..) = one_throw(&play(&p, &[], 1.0, 120.0));
        assert!((a - b).abs() < 0.12 && (a - c).abs() < 0.12, "{a} {b} {c}");
    }

    #[test]
    fn a_pitch_throws_wherever_the_hand_lets_go() {
        // Across the body or down the side: both throw (the body's turn
        // aims, not the hand: aim.rs).
        for release in [-1.4, -0.35, 0.75] {
            let (power, right) = one_throw(&play(&pitch(0.1, release), &[], 1.0, 60.0));
            assert!(right && power > 0.2, "{release}: {power}");
        }
    }

    #[test]
    fn raising_a_hand_to_join_and_putting_it_down_is_not_a_throw() {
        for s in [1.0, 0.6] {
            // Up to head height, held (joining), then put down briskly
            // (0.7 s): by the side, or in front of the body.
            let side = [
                (0.0, REST.0, REST.1),
                (0.8, v(0.4, 0.9), v(0.6, 0.0)),
                (2.6, v(0.4, 0.9), v(0.6, 0.0)),
                (3.3, REST.0, REST.1),
            ];
            let front = [
                (0.0, REST.0, REST.1),
                (0.8, v(0.2, 1.0), v(0.5, 0.0)),
                (2.6, v(0.2, 1.0), v(0.5, 0.0)),
                (3.3, v(-0.4, -1.8), v(-0.1, -0.9)),
            ];
            for fps in [30.0, 60.0] {
                assert!(play(&side, &[], s, fps).is_empty(), "size {s}");
                assert!(play(&[], &front, s, fps).is_empty(), "size {s}");
                // Both hands up to start, and down.
                assert!(play(&side, &side, s, fps).is_empty(), "size {s}");
            }
        }
    }

    #[test]
    fn waving_is_not_a_throw() {
        for s in [1.0, 0.6] {
            // The hand up by the head, waved hard (4 Hz, the forearm 50
            // degrees either way) for one and a half seconds.
            let elbow = v(0.6, 0.1);
            let mut wave = vec![(0.0, REST.0, REST.1), (0.6, elbow + v(0.0, 1.0), elbow)];
            for k in 0..12 {
                let a = if k % 2 == 0 { 0.87f32 } else { -0.87 };
                wave.push((
                    0.6 + (k + 1) as f32 / 8.0,
                    elbow + v(a.sin(), a.cos()),
                    elbow,
                ));
            }
            wave.push((2.4, elbow + v(0.0, 1.0), elbow));
            wave.push((3.4, REST.0, REST.1));
            assert!(play(&wave, &[], s, 60.0).is_empty(), "size {s}");
            assert!(play(&[], &wave, s, 60.0).is_empty(), "size {s}");
        }
    }

    #[test]
    fn clapping_is_not_a_throw() {
        // Arms wide at the shoulders, clapped together in front of the
        // chest, four times; and four claps over the head.
        let clap = |wide: Vec2, shut: Vec2| {
            let mut v = vec![(0.0, REST.0, REST.1), (0.5, wide, wide * 0.5)];
            for k in 0..4 {
                let t = 0.5 + k as f32 * 0.5;
                v.push((t + 0.2, shut, shut * 0.5 + Vec2::new(0.3, 0.0)));
                v.push((t + 0.5, wide, wide * 0.5));
            }
            v.push((3.2, REST.0, REST.1));
            v
        };
        let wide = clap(v(1.0, -0.3), v(-0.45, -0.5));
        let high = clap(v(0.6, 1.0), v(-0.45, 1.1));
        assert!(play(&wide, &wide, 1.0, 60.0).is_empty());
        assert!(play(&high, &high, 1.0, 60.0).is_empty());
    }

    #[test]
    fn hands_from_the_chest_pushed_out_make_a_wave() {
        let mut d = Detector::default();
        let p = Pose::standing(0.0);
        let chest = |s: f32| Vec2::new(s * 30.0, p.ls().y - 90.0);
        let mut moves = Vec::new();
        let mut t = 0.0;
        for k in 0..60 {
            let f = k as f32 / 60.0;
            let (lw, rw) = if f < 0.4 {
                (chest(-1.0), chest(1.0))
            } else {
                // Arms straight at the camera: wrists in front of the shoulders.
                (
                    p.ls() + Vec2::new(4.0, -10.0),
                    p.rs() + Vec2::new(-4.0, -10.0),
                )
            };
            moves.extend(
                d.update(
                    &Pose {
                        lw: Some(lw),
                        rw: Some(rw),
                        ..p
                    }
                    .body(),
                    t,
                    1.0 / 60.0,
                ),
            );
            t += 1.0 / 60.0;
        }
        assert_eq!(moves, vec![Move::Push]);
    }

    #[test]
    fn hands_up_at_the_shoulders_without_the_chest_is_not_a_wave() {
        let mut d = Detector::default();
        let p = Pose::standing(0.0);
        let mut t = 0.0;
        for _ in 0..90 {
            let body = Pose {
                lw: Some(p.ls() + Vec2::new(4.0, -10.0)),
                rw: Some(p.rs() + Vec2::new(-4.0, -10.0)),
                ..p
            }
            .body();
            assert!(d.update(&body, t, 1.0 / 60.0).is_empty());
            t += 1.0 / 60.0;
        }
    }

    #[test]
    fn a_deep_squat_refills_and_standing_up_stops() {
        let mut d = Detector::default();
        let mut t = 0.0;
        let mut step = |drop: f32, d: &mut Detector| {
            d.update(
                &Pose {
                    drop,
                    ..Pose::standing(0.0)
                }
                .body(),
                t,
                1.0 / 60.0,
            );
            t += 1.0 / 60.0;
            d.squatting
        };
        for _ in 0..60 {
            assert!(!step(0.0, &mut d));
        }
        // A small bob is not a squat; a half squat is, and it holds while
        // the hips wobble a little on the way back up.
        assert!(!step(30.0, &mut d));
        assert!(step(70.0, &mut d));
        assert!(step(45.0, &mut d));
        assert!(!step(0.0, &mut d));
    }
}
