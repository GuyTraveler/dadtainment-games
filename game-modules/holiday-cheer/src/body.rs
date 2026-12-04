//! Reading the players' bodies into the few moves Holiday Cheer uses, one
//! clear move per action (docs/HOLIDAY-CHEER.md, "Controls"):
//!
//! | Move | Read with | Used for |
//! |---|---|---|
//! | Body turn | the SDK's `Turning` (per seat, calibrated at the countdown) | aiming a snowball, steering the sled |
//! | Squat | `Gesture::Squat` (100% in the SDK's battery) | ducking behind the fort, crouching for speed |
//! | Overhand throw | `Gesture::Throw`, or our own wind-up-and-fling reader over the smoothed hands (the SDK's throw is 51% in its battery, so either counts) | throwing |
//! | Scoop | `Gesture::Scoop` (90%) | making snowballs, lifting a snowball onto the snowman |
//! | Arms up together | `Gesture::ArmsUp` (99%, never one arm) | the star on the tree, waking the snowmen |
//! | Arms out wide | `Gesture::ArmsWide` (84%) | the snowman's stick arms |
//! | Hug | `Gesture::Hug` (99%) | the snowman's scarf |
//! | Hands | the reader's smoothed hands, torso lengths from the shoulders | hover-and-hold, placing by reaching |
//! | Rolling | how busily the hands move low in front (any circling, pushing or rubbing), plus `Stir`, `Towel`, `Stroke` | rolling the snowballs bigger |
//!
//! Every measure is in the player's own torso lengths, so a small child
//! and a grown-up play alike. The tests play the SDK's synthetic corpus
//! (phone-scale bodies, jitter, low light) through this reader.

use dadtainment_sdk::gestures::{Gesture, Recognizer};
use dadtainment_sdk::{Body, Turning, Vec2};

/// One player's moves this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moves {
    /// A body is being read.
    #[allow(dead_code)]
    pub present: bool,
    /// The body's turn, -1..1 (+ to the player's right, which is the
    /// screen's right).
    pub turn: f32,
    /// Squatting (held).
    pub crouch: bool,
    /// A throw this frame, with its power (0.3..1).
    pub throw: Option<f32>,
    /// A hand is up by the head (winding up a throw): aim is held.
    pub winding: bool,
    pub scoop: bool,
    pub arms_up: bool,
    pub arms_wide: bool,
    pub hug: bool,
    /// The hands (0 the player's left, 1 their right), torso lengths from
    /// the middle of the shoulders, x to the screen's right, y up.
    pub hands: [Option<Vec2>; 2],
    /// Rolling vigour (0..1).
    pub roll: f32,
}

/// The own throw reader's thresholds (torso lengths, seconds).
const WIND_Y: f32 = 0.0;
const WIND_KEEP: f32 = 0.75;
const FLING_DROP: f32 = 0.5;
const FLING_SPEED: f32 = 1.6;
const FLING_LOOK: f32 = 0.3;
const THROW_GAP: f32 = 0.55;
const WIND_OUT: f32 = 0.12;
/// Each hand's own side of the body on screen (0 the player's left).
const SIDE: [f32; 2] = [-1.0, 1.0];

/// Rolling: the hands' speed (TL/s) over this jitter floor counts, up to
/// FLOOR + SPAN for full vigour; measured over ROLL_LOOK s of positions
/// smoothed over ROLL_TAU s, below this height (TL).
const ROLL_FLOOR: f32 = 0.4;
const ROLL_SPAN: f32 = 1.3;
const ROLL_LOOK: f32 = 0.25;
const ROLL_TAU: f32 = 0.1;
const ROLL_BELOW: f32 = 0.35;

#[derive(Clone, Debug, Default)]
struct Arm {
    /// (time, smoothed position) recent, newest last.
    hist: Vec<(f32, Vec2)>,
    smooth: Option<Vec2>,
    /// When it was last up by the head, and how high it got.
    cocked: f32,
    top: f32,
    /// How far out to its own side it was when last up (TL).
    out: f32,
}

impl Arm {
    fn push(&mut self, t: f32, p: Option<Vec2>, dt: f32) {
        match p {
            Some(p) => {
                let k = 1.0 - (-dt / ROLL_TAU).exp();
                let s = self.smooth.map_or(p, |s| s + (p - s) * k);
                self.smooth = Some(s);
                self.hist.push((t, s));
            }
            None => {
                self.smooth = None;
            }
        }
        while self.hist.first().is_some_and(|h| t - h.0 > 1.0) {
            self.hist.remove(0);
        }
    }

    fn at(&self, t: f32) -> Option<Vec2> {
        self.hist.iter().rev().find(|h| h.0 <= t).map(|h| h.1)
    }

    /// How far it fell over the last `look` s, and how fast at most.
    fn fall(&self, t: f32, look: f32) -> (f32, f32) {
        let mut top = f32::MIN;
        let mut speed = 0.0f32;
        let mut prev: Option<(f32, Vec2)> = None;
        for &(ht, p) in self.hist.iter().filter(|h| t - h.0 <= look) {
            top = top.max(p.y);
            if let Some((pt, pp)) = prev {
                if ht > pt {
                    speed = speed.max((pp.y - p.y) / (ht - pt));
                }
            }
            prev = Some((ht, p));
        }
        let now = self.hist.last().map_or(0.0, |h| h.1.y);
        ((top - now).max(0.0), speed)
    }
}

/// One player's reader.
#[derive(Clone, Debug)]
pub struct Reader {
    rec: Recognizer,
    turning: Turning,
    arms: [Arm; 2],
    t: f32,
    last_throw: f32,
    roll: f32,
}

impl Default for Reader {
    fn default() -> Self {
        Reader::new()
    }
}

impl Reader {
    pub fn new() -> Reader {
        Reader {
            rec: Recognizer::new(),
            turning: Turning::new(),
            arms: Default::default(),
            t: 0.0,
            last_throw: -10.0,
            roll: 0.0,
        }
    }

    /// A new player in the seat.
    pub fn reset(&mut self) {
        let mut r = Reader::new();
        r.rec = self.rec.clone();
        r.rec.reset();
        *self = r;
    }

    /// Listen only for these (the mini-game's moves).
    pub fn listen(&mut self, only: &[Gesture]) {
        self.rec.listen(only);
    }

    /// Facing the TV now: the turn's neutral.
    pub fn calibrate(&mut self, b: &Body) {
        self.turning.calibrate(b);
        self.rec.calibrate(b);
    }

    pub fn read(&mut self, body: Option<&Body>, dt: f32) -> Moves {
        let dt = dt.clamp(1e-4, 0.25);
        self.t += dt;
        let t = self.t;
        let turn = body.map(|b| self.turning.update(b, dt));
        let r = *self.rec.update(body, dt);
        let mut m = Moves {
            present: r.tracked,
            turn: turn.unwrap_or(0.0),
            hands: r.hands,
            ..Moves::default()
        };
        if !r.tracked {
            self.roll *= (-dt / 0.3).exp();
            m.roll = self.roll;
            for a in &mut self.arms {
                a.push(t, None, dt);
            }
            return m;
        }
        m.crouch = r.active(Gesture::Squat);
        m.scoop = r.fired(Gesture::Scoop);
        m.arms_up = r.active(Gesture::ArmsUp);
        m.arms_wide = r.active(Gesture::ArmsWide);
        m.hug = r.fired(Gesture::Hug);
        for k in 0..2 {
            self.arms[k].push(t, r.hands[k], dt);
        }
        // The throw: wound up by the head, then flung down fast; the other
        // hand not coming down with it (both arms lowered is no throw).
        let both_up = r
            .hands
            .iter()
            .all(|h| h.is_some_and(|h| h.y > WIND_Y + 0.25));
        for k in 0..2 {
            if let Some(h) = self.arms[k].smooth {
                if h.y > WIND_Y && !both_up {
                    if t - self.arms[k].cocked > WIND_KEEP {
                        self.arms[k].top = f32::MIN;
                    }
                    // How far out to its side it is at the top of the wind-up.
                    if h.y >= self.arms[k].top {
                        self.arms[k].top = h.y;
                        self.arms[k].out = h.x * SIDE[k];
                    }
                    self.arms[k].cocked = t;
                }
            }
        }
        m.winding = (0..2).any(|k| t - self.arms[k].cocked < 0.15);
        if t - self.last_throw > THROW_GAP {
            let mut power = None;
            let wound_out = self
                .arms
                .iter()
                .any(|a| t - a.cocked <= WIND_KEEP && a.out > WIND_OUT);
            if r.fired(Gesture::Throw) && wound_out {
                power = Some((r.get(Gesture::Throw).vigor * 0.6).clamp(0.35, 1.0));
            }
            for k in 0..2 {
                let a = &self.arms[k];
                if t - a.cocked > WIND_KEEP {
                    continue;
                }
                let (drop, speed) = a.fall(t, FLING_LOOK);
                let (other, _) = self.arms[1 - k].fall(t, FLING_LOOK);
                let now = a.smooth.map_or(0.0, |s| s.y);
                // (Wound up out by its own side of the head: a hand at the
                // face or the chin lowered again is no throw.)
                if drop > FLING_DROP
                    && speed > FLING_SPEED
                    && a.top - now > FLING_DROP
                    && other < 0.35
                    && a.out > WIND_OUT
                {
                    power = power.or(Some((speed / 4.5).clamp(0.35, 1.0)));
                }
            }
            if let Some(p) = power {
                m.throw = Some(p);
                self.last_throw = t;
                for a in &mut self.arms {
                    a.cocked = -10.0;
                }
            }
        }
        // Rolling: busy hands low in front.
        let mut speed = 0.0f32;
        let mut n = 0.0f32;
        for a in &self.arms {
            if let (Some(now), Some(then)) = (a.smooth, a.at(t - ROLL_LOOK)) {
                if now.y < ROLL_BELOW {
                    speed += now.distance(then) / ROLL_LOOK;
                    n += 1.0;
                }
            }
        }
        let busy = if n > 0.0 {
            ((speed / n - ROLL_FLOOR) / ROLL_SPAN).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let rhythm = [
            Gesture::Stir,
            Gesture::Scrub,
            Gesture::Towel,
            Gesture::Stroke,
        ]
        .iter()
        .map(|g| r.strength(*g))
        .fold(0.0f32, f32::max);
        let want = busy.max(rhythm * 0.8);
        let k = 1.0 - (-dt / if want > self.roll { 0.25 } else { 0.5 }).exp();
        self.roll += (want - self.roll) * k;
        m.roll = self.roll;
        m
    }
}

/// Tests' bodies: a standing figure whose wrists go where a script says
/// (torso lengths from the middle of the shoulders), at phone scale, with
/// keypoint jitter and the core's light smoothing.
#[cfg(test)]
pub mod testkit {
    use crate::common::Rng;
    use dadtainment_sdk::{Body, Vec2, landmark as lm};

    pub struct Poser {
        rng: Rng,
        /// Torso height in the picture (px of 360) and its middle (px).
        pub torso_px: f32,
        pub centre: Vec2,
        pub jitter_px: f32,
        smooth: Option<[[f32; 3]; 33]>,
    }

    impl Poser {
        pub fn new(seed: u64, torso_px: f32, jitter_px: f32) -> Poser {
            Poser {
                rng: Rng::new(seed),
                torso_px,
                centre: Vec2::new(320.0, 150.0),
                jitter_px,
                smooth: None,
            }
        }

        /// The body with these wrists (TL), the shoulders `drop` TL lower
        /// (a squat).
        pub fn pose(&mut self, wrists: [Vec2; 2], drop: f32) -> Body {
            let tl = self.torso_px * 3.0;
            let origin = Vec2::new(
                (self.centre.x / 640.0 - 0.5) * 1920.0,
                (0.5 - self.centre.y / 360.0) * 1080.0 - drop * tl,
            );
            let at = |p: Vec2| origin + p * tl;
            let mut j = [[0.0f32, 0.0, 0.0]; 33];
            let mut set = |i: usize, p: Vec2| j[i] = [p.x, p.y, 0.92];
            let sh = [Vec2::new(-0.36, 0.0), Vec2::new(0.36, 0.0)];
            set(lm::LEFT_SHOULDER, at(sh[0]));
            set(lm::RIGHT_SHOULDER, at(sh[1]));
            set(lm::LEFT_HIP, at(Vec2::new(-0.2, -1.0 + drop * 0.6)));
            set(lm::RIGHT_HIP, at(Vec2::new(0.2, -1.0 + drop * 0.6)));
            set(lm::LEFT_KNEE, at(Vec2::new(-0.22, -1.75 + drop * 0.3)));
            set(lm::RIGHT_KNEE, at(Vec2::new(0.22, -1.75 + drop * 0.3)));
            set(lm::LEFT_ANKLE, at(Vec2::new(-0.22, -2.5 + drop)));
            set(lm::RIGHT_ANKLE, at(Vec2::new(0.22, -2.5 + drop)));
            set(lm::NOSE, at(Vec2::new(0.0, 0.55)));
            for (i, x) in [
                (1, -0.05),
                (2, -0.07),
                (3, -0.09),
                (4, 0.05),
                (5, 0.07),
                (6, 0.09),
            ] {
                set(i, at(Vec2::new(x, 0.62)));
            }
            set(lm::LEFT_EAR, at(Vec2::new(-0.15, 0.58)));
            set(lm::RIGHT_EAR, at(Vec2::new(0.15, 0.58)));
            set(9, at(Vec2::new(-0.04, 0.47)));
            set(10, at(Vec2::new(0.04, 0.47)));
            for k in 0..2 {
                let w = wrists[k];
                let e = (sh[k] + w) * 0.5 + Vec2::new(if k == 0 { -0.12 } else { 0.12 }, -0.1);
                set(
                    if k == 0 {
                        lm::LEFT_ELBOW
                    } else {
                        lm::RIGHT_ELBOW
                    },
                    at(e),
                );
                set(
                    if k == 0 {
                        lm::LEFT_WRIST
                    } else {
                        lm::RIGHT_WRIST
                    },
                    at(w),
                );
                for (n, off) in [
                    (17, Vec2::new(-0.03, -0.1)),
                    (19, Vec2::new(0.0, -0.12)),
                    (21, Vec2::new(0.03, -0.08)),
                ] {
                    set(n + k, at(w + off));
                }
            }
            for i in 29..33 {
                let a = if i % 2 == 1 {
                    lm::LEFT_ANKLE
                } else {
                    lm::RIGHT_ANKLE
                };
                j[i] = [j[a][0], j[a][1] - 10.0, 0.85];
            }
            let s = self.jitter_px * 3.0;
            for p in j.iter_mut() {
                p[0] += self.rng.gauss(s);
                p[1] += self.rng.gauss(s);
            }
            // The core's One-Euro filter, roughly: a light smoothing.
            if let Some(prev) = self.smooth {
                for i in 0..33 {
                    for c in 0..2 {
                        j[i][c] = prev[i][c] + (j[i][c] - prev[i][c]) * 0.55;
                    }
                }
            }
            self.smooth = Some(j);
            Body::from_joints(0, j)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dadtainment_sdk::gestures::synth::{Act as Take, Condition, Idle, Light, Performer, Size};

    const FPS: f32 = 30.0;

    fn conditions(dim: bool) -> Vec<Condition> {
        let mut v = Vec::new();
        for size in Size::ALL {
            for near in [true, false] {
                for jitter in [1.0, 2.0, 3.0] {
                    v.push(Condition {
                        size,
                        near,
                        jitter,
                        light: if dim { Light::Dim } else { Light::Bright },
                        ..Condition::default()
                    });
                }
            }
        }
        v
    }

    /// Plays one take through a fresh reader (after a short calm start, as
    /// a round's countdown gives), returning every frame's moves after the
    /// motion starts.
    fn play(cond: Condition, act: Take, seed: u64, listen: &[Gesture]) -> Vec<Moves> {
        let mut p = Performer::new(cond, act, seed);
        let mut r = Reader::new();
        r.listen(listen);
        let len = p.length();
        let start = p.start();
        let mut out = Vec::new();
        let mut t = 0.0;
        while t < len {
            let b = p.pose(t);
            let m = r.read(b.as_ref(), 1.0 / FPS);
            if t >= start - 0.3 {
                out.push(m);
            }
            t += 1.0 / FPS;
        }
        out
    }

    fn rate(dim: bool, act: Take, listen: &[Gesture], hit: impl Fn(&[Moves]) -> bool) -> f32 {
        let conds = conditions(dim);
        let mut ok = 0;
        let mut n = 0;
        for (i, c) in conds.iter().enumerate() {
            for seed in 0..3u64 {
                let take = play(*c, act, i as u64 * 31 + seed * 7 + 3, listen);
                n += 1;
                if hit(&take) {
                    ok += 1;
                }
            }
        }
        ok as f32 / n as f32
    }

    const FIGHT: [Gesture; 3] = [Gesture::Throw, Gesture::Scoop, Gesture::Squat];

    #[test]
    fn throws_read_on_noisy_phone_scale_bodies() {
        let bright = rate(false, Take::Gesture(Gesture::Throw), &FIGHT, |m| {
            m.iter().any(|x| x.throw.is_some())
        });
        let dim = rate(true, Take::Gesture(Gesture::Throw), &FIGHT, |m| {
            m.iter().any(|x| x.throw.is_some())
        });
        println!(
            "throw: bright {:.0}%, dim {:.0}%",
            bright * 100.0,
            dim * 100.0
        );
        assert!(bright >= 0.8, "throw in good light: {bright}");
        assert!(dim >= 0.55, "throw in low light: {dim}");
    }

    #[test]
    fn standing_about_rarely_throws_and_never_scoops_or_ducks() {
        for idle in [
            Idle::Still,
            Idle::Sway,
            Idle::Fidget,
            Idle::Talking,
            Idle::TouchFace,
            Idle::HandsOnHips,
        ] {
            let throws = rate(false, Take::Idle(idle), &FIGHT, |m| {
                m.iter().any(|x| x.throw.is_some())
            });
            let scoops = rate(false, Take::Idle(idle), &FIGHT, |m| {
                m.iter().any(|x| x.scoop)
            });
            let ducks = rate(false, Take::Idle(idle), &FIGHT, |m| {
                m.iter().any(|x| x.crouch)
            });
            println!(
                "{}: throws {:.0}%, scoops {:.0}%, ducks {:.0}%",
                idle.name(),
                throws * 100.0,
                scoops * 100.0,
                ducks * 100.0
            );
            assert!(throws <= 0.12, "{}: throws {throws}", idle.name());
            assert!(scoops <= 0.05, "{}: scoops {scoops}", idle.name());
            assert!(ducks <= 0.02, "{}: ducks {ducks}", idle.name());
        }
    }

    #[test]
    fn ducking_scooping_and_both_arms_up_read_reliably() {
        let squat = rate(false, Take::Gesture(Gesture::Squat), &FIGHT, |m| {
            m.iter().any(|x| x.crouch)
        });
        let scoop = rate(false, Take::Gesture(Gesture::Scoop), &FIGHT, |m| {
            m.iter().any(|x| x.scoop)
        });
        let up = rate(
            false,
            Take::Gesture(Gesture::ArmsUp),
            &[Gesture::ArmsUp],
            |m| m.iter().any(|x| x.arms_up),
        );
        let wide = rate(
            false,
            Take::Gesture(Gesture::ArmsWide),
            &[Gesture::ArmsWide, Gesture::Hug],
            |m| m.iter().any(|x| x.arms_wide),
        );
        let hug = rate(
            false,
            Take::Gesture(Gesture::Hug),
            &[Gesture::ArmsWide, Gesture::Hug],
            |m| m.iter().any(|x| x.hug),
        );
        println!(
            "squat {:.0}%, scoop {:.0}%, arms up {:.0}%, arms wide {:.0}%, hug {:.0}%",
            squat * 100.0,
            scoop * 100.0,
            up * 100.0,
            wide * 100.0,
            hug * 100.0
        );
        assert!(squat >= 0.95 && scoop >= 0.85 && up >= 0.95 && hug >= 0.9 && wide >= 0.75);
    }

    #[test]
    fn rolling_reads_busy_hands_and_not_still_ones() {
        let listen = [
            Gesture::Stir,
            Gesture::Scrub,
            Gesture::Towel,
            Gesture::Stroke,
            Gesture::Scoop,
        ];
        let mean = |m: &[Moves]| m.iter().map(|x| x.roll).sum::<f32>() / m.len().max(1) as f32;
        for g in [Gesture::Stir, Gesture::Towel, Gesture::Scrub] {
            let r = rate(false, Take::Gesture(g), &listen, |m| mean(m) > 0.25);
            println!("rolling by {}: {:.0}%", g.name(), r * 100.0);
            assert!(r >= 0.8, "{}: {r}", g.name());
        }
        for idle in [Idle::Still, Idle::Sway, Idle::Clasped] {
            let r = rate(false, Take::Idle(idle), &listen, |m| mean(m) > 0.2);
            println!("rolling while {}: {:.0}%", idle.name(), r * 100.0);
            assert!(r <= 0.1, "{}: {r}", idle.name());
        }
    }

    #[test]
    fn a_turn_reads_its_way() {
        // The corpus' leaners turn their bodies a little; a still body
        // reads about straight.
        let still = rate(false, Take::Idle(Idle::Still), &FIGHT, |m| {
            m.iter().all(|x| x.turn.abs() < 0.4)
        });
        assert!(still >= 0.85, "standing still aims straight: {still}");
    }
}
