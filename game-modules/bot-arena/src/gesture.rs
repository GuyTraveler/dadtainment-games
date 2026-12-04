//! Reading a driver from a pose. Every move is a big two-armed
//! gesture from the reliable end of the gesture library's table
//! (docs/GESTURES.md in DadTainment), or a reader proven on the phone,
//! and none needs a single arm raised:
//!
//! | Action | Motion | Read by |
//! |---|---|---|
//! | Hammer: slam | both hands up over the head, then down together | the library's `ArmsUp` (99%, never one arm), then both wrists back under the shoulders within 0.9 s (Mech City's slam) |
//! | Drum spinner: spin up | both arms out wide | the library's `ArmsWide` (84%, no false positives); its strength winds the drum up at once |
//! | Flipper: flip | a scoop: both hands low together, lifted | the library's `Scoop` (90%) |
//! | Claw shell: grab | a hug: arms opened wide, closed round the chest | the library's `Hug` (99%, no false positives) |
//! | Brace (shield) | a squat | the library's `Squat` (100%), held |
//! | Drive (and the wedge's ram: drive into the other bot) | march in place | Mech City's (Lost Temple's) phone-tuned cadence reader |
//! | Steer | turn the body | the SDK's `Turning` (never a lean) |
//! | Title: next tool | one arm straight out to a side | the library's `Point` (89%, no false positives) |
//! | Title: new paint | a clap | the library's `Clap` (83%) |
//!
//! Every reader runs for every bot (the gestures don't conflict); a bot
//! fires only its own weapon's.
//!
//! Joints are in the play field's world units (y up), mirrored like a
//! mirror: the player's left hand is on the screen's left.

use dadtainment_sdk::gestures::{Gesture, Recognizer};
use dadtainment_sdk::{Body, Turning, landmark as lm};

use crate::arena::Intent;

/// The turn's damping (s) on top of the SDK reader's own smoothing.
const TURN_TAU: f32 = 0.25;
/// Calm steering (turning was too aggressive). On top of the
/// SDK reader's dead zone (about 5 degrees), a wider one here (about 11
/// degrees in all: a fidget or a glance never turns the machine), then a
/// gentle curve (small turns turn a little, a full turn the most), and a
/// cap on how fast the steer may change, so a sudden full turn eases in
/// over about 0.6 s instead of snapping.
const STEER_DEAD: f32 = 0.12;
const STEER_CURVE: f32 = 1.5;
const STEER_SLEW: f32 = 1.6;

/// The SDK reader's turn (-1..1) to the machine's steer (-1..1): the extra
/// dead zone and the gentle curve.
pub fn calm_steer(turn: f32) -> f32 {
    let a = ((turn.abs() - STEER_DEAD) / (1.0 - STEER_DEAD)).clamp(0.0, 1.0);
    turn.signum() * a.powf(STEER_CURVE)
}
/// Each stepping signal's strength at a gentle march: a score of 1 (Lost
/// Temple's playtest values, as Mech City).
const BOB_REF: f32 = 0.03;
const KNEES_REF: f32 = 0.08;
const ARMS_REF: f32 = 0.1;
const SWAY_REF: f32 = 0.03;
const START: f32 = 0.4;
const START_SECS: f32 = 0.25;
const STOP: f32 = 0.22;
const STILL_SECS: f32 = 1.0;
const COMFORT: f32 = 0.8;
const EXTRA: f32 = 0.3;
/// The chop: arms up at least this long, then both hands down under the
/// shoulders within the window. Hands resting on the head (the core's
/// pause pose) never count: up means this far (TL) over the nose.
const CHOP_UP_SECS: f32 = 0.1;
const CHOP_WINDOW: f32 = 0.9;
const CHOP_COOLDOWN: f32 = 0.6;
const UP_OVER_NOSE: f32 = 0.45;
/// Holding an arm out keeps turning the title's carousel this often.
const POINT_REPEAT: f32 = 1.1;

pub fn ema(cur: f32, target: f32, dt: f32, tau: f32) -> f32 {
    cur + (target - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One signal's strength in the stepping band (Lost Temple's).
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

/// Title screen or a bout: what the reader listens for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    Title,
    #[default]
    Play,
}

/// The title's choices this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Choice {
    /// Turn the tool carousel one card (-1 left, 1 right).
    pub step: i32,
    /// A clap: the next paint.
    pub repaint: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Reader {
    rec: Recognizer,
    turning: Turning,
    mode: Option<Mode>,
    started: bool,
    torso: f32,
    bob: Band,
    knees: Band,
    arms: Band,
    sway: Band,
    edge: f32,
    up_secs: f32,
    since_up: f32,
    chop_cool: f32,
    point_held: f32,
    pub moving: bool,
    pub drive: f32,
    pub turn: f32,
    pub score: f32,
}

impl Reader {
    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode == Some(mode) {
            return;
        }
        self.mode = Some(mode);
        match mode {
            Mode::Title => self.rec.listen(&[Gesture::Point, Gesture::Clap]),
            Mode::Play => self.rec.listen(&[
                Gesture::ArmsUp,
                Gesture::ArmsWide,
                Gesture::Scoop,
                Gesture::Hug,
                Gesture::Squat,
            ]),
        }
    }

    /// The player faces the TV now (the countdown): their neutral facing
    /// and standing height.
    pub fn calibrate(&mut self, b: &Body) {
        self.turning.calibrate(b);
        self.rec.calibrate(b);
        self.turn = 0.0;
    }

    /// Both arms up (a chop's wind-up): the core's pause pose waits.
    pub fn winding_up(&self) -> bool {
        self.up_secs > 0.0
    }

    /// The title's choices from this frame's pose.
    pub fn choose(&mut self, b: Option<&Body>, dt: f32) -> Choice {
        self.set_mode(Mode::Title);
        let r = self.rec.update(b, dt).clone();
        let mut c = Choice {
            repaint: r.fired(Gesture::Clap),
            step: 0,
        };
        let p = r.get(Gesture::Point);
        if p.active {
            let first = r.fired(Gesture::Point);
            self.point_held += dt;
            if first || self.point_held >= POINT_REPEAT {
                self.point_held = if first {
                    0.0
                } else {
                    self.point_held - POINT_REPEAT
                };
                // Pointing with the left arm (out to the screen's left) turns
                // the carousel left.
                let left = match (p.hand, p.at) {
                    (Some(h), _) => h == 0,
                    (None, Some(at)) => at.x < 0.0,
                    _ => false,
                };
                c.step = if left { -1 } else { 1 };
            }
        } else {
            self.point_held = 0.0;
        }
        c
    }

    /// One frame of play: what the machine should do.
    pub fn update(&mut self, b: Option<&Body>, dt: f32) -> Intent {
        self.set_mode(Mode::Play);
        let r = self.rec.update(b, dt).clone();
        let mut it = Intent {
            spin: r.fired(Gesture::ArmsWide),
            flip: r.fired(Gesture::Scoop),
            grab: r.fired(Gesture::Hug),
            shield: r.active(Gesture::Squat),
            charge: r.strength(Gesture::ArmsWide),
            ..Intent::default()
        };
        self.chop_cool = (self.chop_cool - dt).max(0.0);
        let Some(b) = b else {
            self.drive = ema(self.drive, 0.0, dt, 0.6);
            self.moving = self.drive > 0.2;
            self.up_secs = 0.0;
            it.drive = self.drive;
            // Lost from view: the turn eases out (never a spin on its own).
            self.turn = ema(self.turn, 0.0, dt, 0.4);
            it.steer = self.turn;
            return it;
        };
        let facing = calm_steer(self.turning.update(b, dt));
        let eased = ema(self.turn, facing, dt, TURN_TAU);
        let most = STEER_SLEW * dt;
        self.turn += (eased - self.turn).clamp(-most, most);
        it.steer = self.turn;
        let seen = |i: usize| {
            b.joint(i)
                .or_else(|| (b.joint_raw(i).1 >= 0.15).then(|| b.joint_raw(i).0))
        };
        let (Some(ls), Some(rs)) = (seen(lm::LEFT_SHOULDER), seen(lm::RIGHT_SHOULDER)) else {
            self.drive = ema(self.drive, 0.0, dt, 0.6);
            self.moving = self.drive > 0.2;
            it.drive = self.drive;
            return it;
        };
        let sh = (ls + rs) * 0.5;
        // The torso (or, with the hips cut off, from the shoulders' width).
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

        // ---- the chop: both arms up (over the head, a V), then down
        let (lw, rw) = (b.joint(lm::LEFT_WRIST), b.joint(lm::RIGHT_WRIST));
        // Hands resting on the head sit close together just over it; arms
        // up in a V are well over it, or a little over it and apart (a
        // small child's short arms beside a big head).
        let nose = b.joint(lm::NOSE).map(|n| n.y);
        let clear = match (lw, rw, nose) {
            (Some(l), Some(r), Some(n)) => {
                let over = (l.y.min(r.y) - n) / t;
                over > UP_OVER_NOSE || (over > 0.15 && (l.x - r.x).abs() / t > 0.6)
            }
            _ => true,
        };
        let up = r.active(Gesture::ArmsUp) && clear;
        it.raise = if up {
            1.0
        } else {
            r.strength(Gesture::ArmsUp) * 0.6
        };
        if up {
            self.up_secs += dt;
            self.since_up = 0.0;
        } else if self.up_secs > 0.0 {
            self.since_up += dt;
            let down = matches!((lw, rw), (Some(l), Some(r)) if l.y < sh.y && r.y < sh.y);
            if down && self.up_secs >= CHOP_UP_SECS && self.chop_cool <= 0.0 {
                it.chop = true;
                self.chop_cool = CHOP_COOLDOWN;
                self.up_secs = 0.0;
            } else if self.since_up > CHOP_WINDOW {
                self.up_secs = 0.0;
            }
        }

        // ---- marching in place drives the machine (Lost Temple's reader)
        let Some(hip) = (match hips {
            (Some(lh), Some(rh)) => Some((lh + rh) * 0.5),
            _ => None,
        }) else {
            self.drive = ema(self.drive, 0.0, dt, 0.6);
            self.moving = self.drive > 0.2;
            it.drive = self.drive;
            return it;
        };
        self.bob.feed((hip.y + sh.y) * 0.5 / t, dt);
        self.sway.feed(sh.x / t, dt);
        match (b.joint(lm::LEFT_KNEE), b.joint(lm::RIGHT_KNEE)) {
            (Some(l), Some(r)) => self.knees.feed((l.y - r.y) / t, dt),
            _ => self.knees.fade(dt),
        }
        match (lw, rw) {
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
        self.score = (s[0] + 0.15 * s[1]).min(3.0);
        // A squat (the brace) or a big arm move bobs the body once: not a march.
        let busy = it.shield || r.strength(Gesture::Squat) > 0.3 || up;
        let over = if self.moving {
            self.score < STOP
        } else {
            self.score > START && !busy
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
        it.drive = self.drive;
        it
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use dadtainment_sdk::gestures::synth::{Act, Condition, Idle, Performer, Size};
    use dadtainment_sdk::protocol::LANDMARKS;

    const LEFT_EAR: usize = 7;
    const RIGHT_EAR: usize = 8;

    /// A body in world units with a 190-unit torso (the playtest's), y up.
    /// (Mech City's test body, which rig.rs's tests use too.)
    #[derive(Clone, Copy, Default)]
    pub struct Stance {
        pub x: f32,
        pub up: f32,
        pub lift_l: f32,
        pub lift_r: f32,
        pub lean: f32,
        pub wrist_l: Option<(f32, f32)>,
        pub wrist_r: Option<(f32, f32)>,
        pub pump_l: f32,
        pub pump_r: f32,
        /// The body turned on the spot (degrees, + to the player's right).
        pub turn: f32,
    }

    pub const TORSO: f32 = 190.0;
    const UNITS_M: f32 = 380.0;

    pub fn body(s: Stance) -> Body {
        let mut j = [[0.0f32, 0.0, 0.0]; LANDMARKS];
        let (hx, hy) = (s.x, -60.0 + s.up);
        let (sx, sy) = (s.x + s.lean, hy + TORSO);
        let mut pts: Vec<(usize, f32, f32, f32)> = vec![
            (lm::NOSE, sx, sy + 115.0, 0.11 * UNITS_M),
            (LEFT_EAR, sx - 24.0, sy + 125.0, 0.0),
            (RIGHT_EAR, sx + 24.0, sy + 125.0, 0.0),
            (lm::LEFT_SHOULDER, sx - 66.0, sy, 0.0),
            (lm::RIGHT_SHOULDER, sx + 66.0, sy, 0.0),
            (lm::LEFT_HIP, hx - 38.0, hy, 0.0),
            (lm::RIGHT_HIP, hx + 38.0, hy, 0.0),
        ];
        for (knee_j, ankle_j, side, lift) in [
            (lm::LEFT_KNEE, lm::LEFT_ANKLE, -1.0f32, s.lift_l),
            (lm::RIGHT_KNEE, lm::RIGHT_ANKLE, 1.0, s.lift_r),
        ] {
            let k = (hx + side * 40.0, hy - 130.0 + lift * 100.0);
            pts.push((knee_j, k.0, k.1, 0.0));
            pts.push((ankle_j, k.0, k.1 - 133.0, 0.0));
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
    pub const PHONE_NOISE: f32 = 1.5;
    pub const PHONE_HZ: f32 = 27.0;

    /// How often each move fired, and frames braced.
    #[derive(Default, Debug, Clone, Copy, PartialEq)]
    struct Count {
        chop: u32,
        spin: u32,
        flip: u32,
        grab: u32,
        shield_frames: u32,
    }

    impl Count {
        fn add(&mut self, it: &Intent) {
            self.chop += it.chop as u32;
            self.spin += it.spin as u32;
            self.flip += it.flip as u32;
            self.grab += it.grab as u32;
            self.shield_frames += it.shield as u32;
        }
        fn moves(&self) -> u32 {
            self.chop + self.spin + self.flip + self.grab
        }
    }

    fn play(r: &mut Reader, secs: f32, noise: f32, f: impl Fn(f32) -> Stance) -> Count {
        let mut seed = 11u32;
        let (mut t, mut next) = (0.0, 0.0);
        let mut b = body(f(0.0));
        let mut c = Count::default();
        while t < secs {
            if t >= next {
                b = jitter(body(f(t)), noise, &mut seed);
                next += 1.0 / PHONE_HZ;
            }
            c.add(&r.update(Some(&b), DT));
            t += DT;
        }
        c
    }

    fn march(steps: f32, knee: f32, pump: f32) -> impl Fn(f32) -> Stance {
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

    /// Both arms up in a V for `hold` s, then down hard in front in 0.25 s.
    fn chop(hold: f32) -> impl Fn(f32) -> Stance {
        move |t| {
            if t < 0.6 {
                Stance::default()
            } else if t < 0.6 + hold {
                Stance {
                    wrist_l: Some((-40.0, 260.0)),
                    wrist_r: Some((40.0, 260.0)),
                    ..Stance::default()
                }
            } else {
                let k = ((t - 0.6 - hold) / 0.25).min(1.0);
                Stance {
                    wrist_l: Some((-40.0 + 60.0 * k, 260.0 - 410.0 * k)),
                    wrist_r: Some((40.0 - 60.0 * k, 260.0 - 410.0 * k)),
                    ..Stance::default()
                }
            }
        }
    }

    #[test]
    fn both_hands_up_then_down_chops_once() {
        let mut r = Reader::default();
        play(&mut r, 1.5, PHONE_NOISE, |_| Stance::default());
        let c = play(&mut r, 2.5, PHONE_NOISE, chop(0.7));
        assert_eq!(c.chop, 1, "{c:?}");
        assert_eq!(c.moves(), 1, "only the chop: {c:?}");
    }

    #[test]
    fn one_arm_up_never_chops() {
        // A single raised arm (the join gesture; never a required pose).
        let mut r = Reader::default();
        let c = play(&mut r, 4.0, PHONE_NOISE, |t| {
            let y = if (t % 1.2) < 0.6 { 260.0 } else { -160.0 };
            Stance {
                wrist_r: Some((40.0, y)),
                ..Stance::default()
            }
        });
        assert_eq!(c.chop, 0);
    }

    #[test]
    fn hands_on_the_head_never_chop() {
        // The core's pause pose: hands on top of the head, held, lowered.
        let mut r = Reader::default();
        let c = play(&mut r, 4.0, PHONE_NOISE, |t| {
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
        assert_eq!(c.chop, 0, "{c:?}");
    }

    #[test]
    fn holding_the_arms_up_is_not_a_chop_until_they_come_down() {
        let mut r = Reader::default();
        let c = play(&mut r, 4.0, PHONE_NOISE, |t| {
            if t < 0.5 {
                Stance::default()
            } else {
                Stance {
                    wrist_l: Some((-40.0, 260.0)),
                    wrist_r: Some((40.0, 260.0)),
                    ..Stance::default()
                }
            }
        });
        assert_eq!(c.chop, 0);
        assert!(r.winding_up());
    }

    #[test]
    fn marching_rolls_in_and_makes_no_moves() {
        let mut r = Reader::default();
        let c = play(&mut r, 8.0, PHONE_NOISE * 2.0, march(2.4, 0.9, 95.0));
        assert!(r.moving && r.drive > 0.7, "drive {}", r.drive);
        assert_eq!(c.moves(), 0, "{c:?}");
    }

    #[test]
    fn standing_still_in_jitter_does_nothing() {
        let mut r = Reader::default();
        let c = play(&mut r, 8.0, 3.0, |_| Stance::default());
        assert!(!r.moving && r.drive < 0.05 && r.turn.abs() < 0.05);
        assert_eq!(c, Count::default());
    }

    #[test]
    fn a_body_turn_circles_and_a_lean_does_not() {
        let mut r = Reader::default();
        r.calibrate(&body(Stance::default()));
        play(&mut r, 1.0, PHONE_NOISE, |_| Stance::default());
        play(&mut r, 1.5, PHONE_NOISE, |_| Stance {
            turn: 40.0,
            ..Stance::default()
        });
        assert!(r.turn > 0.4, "right {}", r.turn);
        let mut r = Reader::default();
        r.calibrate(&body(Stance::default()));
        play(&mut r, 3.0, PHONE_NOISE, |_| Stance {
            lean: 55.0,
            ..Stance::default()
        });
        assert!(r.turn.abs() < 0.15, "lean {}", r.turn);
    }

    /// Plays a Performer take (the gesture library's synthetic phone
    /// player: perspective, lens, jitter, the core's smoothing, dropouts)
    /// through a fresh reader, after a short countdown standing still.
    fn take(cond: Condition, act: Act, seed: u64) -> Count {
        let mut r = Reader::default();
        let mut idle = Performer::new(cond, Act::Idle(Idle::Still), seed + 100);
        let mut t = 0.0;
        while t < 1.8 {
            let b = idle.pose(t);
            if t > 1.5 {
                if let Some(b) = &b {
                    r.calibrate(b);
                }
            }
            r.update(b.as_ref(), DT);
            t += DT;
        }
        let mut p = Performer::new(cond, act, seed);
        let mut c = Count::default();
        let mut s = 0.0;
        while s < p.length() {
            let b = p.pose(s);
            c.add(&r.update(b.as_ref(), DT));
            s += DT;
        }
        c
    }

    fn conditions() -> Vec<Condition> {
        let mut v = Vec::new();
        for size in [Size::SmallChild, Size::Child, Size::Adult] {
            for near in [true, false] {
                v.push(Condition {
                    size,
                    near,
                    jitter: 2.0,
                    ..Condition::default()
                });
            }
        }
        v
    }

    #[test]
    fn each_move_reads_from_noisy_phone_scale_poses() {
        // The moves, by small children, children and adults, near and far,
        // at 2 px of jitter, three takes each: the move reads, and other
        // moves seldom fire with it.
        for (g, name) in [
            (Gesture::ArmsWide, "spin"),
            (Gesture::Scoop, "flip"),
            (Gesture::Hug, "grab"),
            (Gesture::Squat, "brace"),
        ] {
            let (mut ok, mut n, mut stray) = (0, 0, 0);
            for cond in conditions() {
                for seed in 0..3 {
                    let c = take(cond, Act::Gesture(g), seed);
                    n += 1;
                    let (fired, others) = match g {
                        Gesture::ArmsWide => (c.spin > 0, c.moves() - c.spin),
                        Gesture::Scoop => (c.flip > 0, c.moves() - c.flip),
                        Gesture::Hug => (c.grab > 0, c.moves() - c.grab),
                        _ => (c.shield_frames > 0, c.moves()),
                    };
                    ok += fired as u32;
                    stray += (others > 0) as u32;
                }
            }
            println!("{name}: {ok}/{n} read, {stray} with another move too");
            assert!(ok as f32 >= n as f32 * 0.8, "{name}: {ok}/{n}");
            assert!(
                stray as f32 <= n as f32 * 0.25,
                "{name}: {stray}/{n} with another move"
            );
        }
    }

    #[test]
    fn arms_up_takes_wind_up_the_chop() {
        // The library's own arms-up takes (raised, held, lowered): the
        // hammer winds up every time (quick feedback), never another move.
        let (mut wound, mut n, mut stray) = (0, 0, 0);
        for cond in conditions() {
            for seed in 0..3 {
                let mut r = Reader::default();
                let mut p = Performer::new(cond, Act::Gesture(Gesture::ArmsUp), seed);
                let (mut s, mut up, mut c) = (0.0, false, Count::default());
                while s < p.length() {
                    let b = p.pose(s);
                    c.add(&r.update(b.as_ref(), DT));
                    up |= r.winding_up();
                    s += DT;
                }
                n += 1;
                wound += up as u32;
                stray += (c.spin + c.flip + c.grab > 0) as u32;
            }
        }
        println!("arms up: {wound}/{n} wind the hammer up, {stray} with another move");
        assert!(wound as f32 >= n as f32 * 0.9, "{wound}/{n}");
        assert!(stray as f32 <= n as f32 * 0.15, "{stray}/{n}");
    }

    #[test]
    fn everyday_fidgets_make_no_moves() {
        let idles = [
            Idle::Still,
            Idle::Sway,
            Idle::Fidget,
            Idle::Clasped,
            Idle::FoldArms,
            Idle::HandsOnHips,
            Idle::Talking,
            Idle::LookAround,
            Idle::TouchFace,
            Idle::Tug,
            Idle::Lean,
            Idle::StepAside,
        ];
        let (mut n, mut moved) = (0, 0);
        for cond in conditions() {
            for (k, idle) in idles.iter().enumerate() {
                let c = take(cond, Act::Idle(*idle), k as u64);
                n += 1;
                moved += (c.moves() > 0 || c.shield_frames > 0) as u32;
            }
        }
        println!("fidgets: {moved}/{n} with a move");
        assert!(moved as f32 <= n as f32 * 0.05, "{moved}/{n}");
    }

    #[test]
    fn the_title_reads_pointing_and_clapping() {
        let cond = Condition {
            size: Size::Child,
            jitter: 2.0,
            ..Condition::default()
        };
        for (g, want) in [(Gesture::Point, "step"), (Gesture::Clap, "paint")] {
            let mut hits = 0;
            for seed in 0..6 {
                let mut r = Reader::default();
                let mut p = Performer::new(cond, Act::Gesture(g), seed);
                let mut s = 0.0;
                let mut got = false;
                while s < p.length() {
                    let b = p.pose(s);
                    let c = r.choose(b.as_ref(), DT);
                    got |= if want == "step" {
                        c.step != 0
                    } else {
                        c.repaint
                    };
                    s += DT;
                }
                hits += got as u32;
            }
            assert!(hits >= 4, "{want}: {hits}/6");
        }
    }

    /// Holds a body turn of `deg` for `secs` from facing the TV (no noise):
    /// the machine's turn rate (rad/s) each frame, new and as before the
    /// calm steering (the SDK value, eased 0.2 s, times 2.2 rad/s).
    fn hold_turn(deg: f32, secs: f32) -> (Vec<f32>, Vec<f32>) {
        let mut r = Reader::default();
        let mut sdk = Turning::default();
        let still = body(Stance::default());
        r.calibrate(&still);
        sdk.calibrate(&still);
        for _ in 0..30 {
            r.update(Some(&still), DT);
            sdk.update(&still, DT);
        }
        let b = body(Stance {
            turn: deg,
            ..Stance::default()
        });
        let (mut new, mut old, mut old_turn) = (Vec::new(), Vec::new(), 0.0);
        for _ in 0..(secs / DT) as usize {
            r.update(Some(&b), DT);
            new.push(r.turn * crate::arena::STEER_RATE);
            old_turn = ema(old_turn, sdk.update(&b, DT), DT, 0.2);
            old.push(old_turn * 2.2);
        }
        (new, old)
    }

    /// The calm steering's response (prints the old-and-new table).
    #[test]
    fn a_small_body_turn_turns_gently_and_a_full_one_eases_to_the_cap() {
        for deg in [5.0, 10.0, 15.0, 20.0, 30.0, 40.0, 50.0, 60.0] {
            let (new, old) = hold_turn(deg, 3.0);
            let (n, o) = (new[new.len() - 1], old[old.len() - 1]);
            println!(
                "turn {deg:>3} deg: old {:>5.1} deg/s, new {:>5.1} deg/s",
                o.to_degrees(),
                n.to_degrees()
            );
        }
        // A glance or a fidget (10 degrees) barely creeps (under 4 degrees
        // a second, was 28); a small turn (20) turns it gently.
        let (new, _) = hold_turn(10.0, 3.0);
        assert!(
            new.iter().all(|w| w.abs() < 0.07),
            "10 deg: {:?}",
            new.last()
        );
        let (new, old) = hold_turn(20.0, 3.0);
        let w = *new.last().unwrap();
        assert!(w > 0.05 && w < 0.35, "20 deg: {w} rad/s");
        assert!(w < 0.4 * old.last().unwrap(), "gentler than before");
        // A held full turn reaches the cap smoothly: never past it, never
        // a jump, rising all the way, there within about a second.
        let (new, old) = hold_turn(60.0, 3.0);
        let jump = |v: &[f32]| {
            v.windows(2)
                .map(|w| w[1] - w[0])
                .fold(0.0f32, f32::max)
                .to_degrees()
                * 30.0
        };
        let old_at = old.iter().position(|w| *w > 0.9 * 2.2).unwrap_or(0) as f32 * DT;
        println!(
            "full turn: old 90% after {old_at:.2} s, its turn rate rising up to {:.0} deg/s each second; new up to {:.0}",
            jump(&old),
            jump(&new)
        );
        let step = STEER_SLEW * DT * crate::arena::STEER_RATE + 1e-4;
        for k in 1..new.len() {
            assert!(
                new[k] - new[k - 1] <= step,
                "frame {k}: a jump {} -> {}",
                new[k - 1],
                new[k]
            );
            assert!(new[k] >= new[k - 1] - 1e-4, "frame {k}: dips");
            assert!(new[k] <= crate::arena::STEER_RATE + 1e-4);
        }
        let at = new
            .iter()
            .position(|w| *w > 0.9 * crate::arena::STEER_RATE)
            .expect("reaches the cap");
        println!("full turn: 90% of the cap after {:.2} s", at as f32 * DT);
        assert!(
            at as f32 * DT > 0.4 && (at as f32 * DT) < 1.3,
            "90% after {} s",
            at as f32 * DT
        );
        assert!(
            crate::arena::STEER_RATE <= 75f32.to_radians() + 1e-3
                && crate::arena::MAX_TURN <= crate::arena::STEER_RATE
        );
        // The aim assist alone never swings the machine faster than 45
        // degrees a second (0.6 of a full body turn).
        assert!(crate::arena::ASSIST_TURN <= 45f32.to_radians() + 1e-3);
    }

    #[test]
    fn losing_sight_of_the_body_eases_the_turn_out() {
        let mut r = Reader::default();
        r.calibrate(&body(Stance::default()));
        play(&mut r, 2.0, 0.0, |_| Stance {
            turn: 60.0,
            ..Stance::default()
        });
        assert!(r.turn > 0.8);
        for _ in 0..60 {
            r.update(None, DT);
        }
        assert!(r.turn.abs() < 0.05, "still turning {}", r.turn);
    }
}
