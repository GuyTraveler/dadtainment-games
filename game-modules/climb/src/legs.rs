//! Reading the player's legs for a step up: a knee driven up (or a foot
//! lifted) the way a climber brings a foot up to the next foothold. Pure,
//! tested with synthetic bodies (a small child, a child, a grown-up).
//!
//! Everything is in the player's own torso lengths (TL: the middle of the
//! shoulders to the middle of the hips), so a small child and a grown-up do
//! the same relative work:
//! - **the lift** of a leg is how much higher its knee and ankle are than
//!   the other leg's (the smaller of the two when both are seen), less the
//!   player's own standing offset (learnt while they stand), the median
//!   of the last three frames (one wild keypoint never counts), eased;
//! - standing still, swaying or shifting the weight stays about under
//!   [`DEAD`] (in the SDK's idle corpus, jittery small children far off
//!   in dim light included, it never holds past [`START`] and never
//!   reaches a step); the climber's foot leaves its hold from [`START`]
//!   held [`START_HOLD`] s, and is back on it under [`DOWN`];
//! - a step takes a lift of [`need`]: [`STEP`] for an ordinary step up,
//!   up to [`HIGH`] for a high step (a foothold near the hips), less on
//!   the easy line, and less again the longer the player has been trying
//!   (the assist), never under [`START`] plus a little;
//! - when the legs aren't in the picture (a small child at the bottom of
//!   it), `seen` is false and the game steps the feet itself.
//!
//! A knee driven to hip height lifts it about 0.7 TL (a small child's
//! thigh) to 0.86 TL (a grown-up's); an easy march step about 0.25.

use dadtainment_sdk::{Body, landmark as lm};

/// Under this (TL): standing (jitter, a weight shift).
#[allow(dead_code)]
pub const DEAD: f32 = 0.1;
/// The climber's foot leaves its hold (held [`START_HOLD`] s).
pub const START: f32 = 0.15;
pub const START_HOLD: f32 = 0.1;
/// Back down: the foot goes back to its hold (if it didn't step).
pub const DOWN: f32 = 0.1;
/// An ordinary step's lift and a high step's (TL).
pub const STEP: f32 = 0.26;
pub const HIGH: f32 = 0.44;
/// The easy line asks this much of it.
pub const EASY: f32 = 0.85;
/// The lift is held at the step's height this long to place the foot (s).
pub const PLACE: f32 = 0.12;

/// The lift a step to a foothold `rise` metres above the foot's hold
/// takes (TL), for a climber whose leg reaches `leg` metres; `assist`
/// 0..1 (the time the player has been at it) eases it.
pub fn need(rise: f32, leg: f32, easy: bool, assist: f32) -> f32 {
    let k = ((rise / leg.max(0.1) - 0.3) / 0.35).clamp(0.0, 1.0);
    let n = (STEP + (HIGH - STEP) * k) * if easy { EASY } else { 1.0 };
    (n * (1.0 - 0.35 * assist.clamp(0.0, 1.0))).max(START + 0.05)
}

/// What the legs are doing this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Legs {
    /// Each leg's lift (TL; 0 the player's left, 1 their right).
    pub lift: [f32; 2],
    /// Up: past [`START`] for a moment, until under [`DOWN`].
    pub up: [bool; 2],
    /// The legs are in the picture (knees or ankles, and the hips).
    pub seen: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LegReader {
    /// The last three raw lifts, per leg.
    raw: [[f32; 3]; 2],
    n: usize,
    lift: [f32; 2],
    /// The standing offsets of the knees' and the ankles' heights (TL).
    off: [f32; 2],
    above: [f32; 2],
    up: [bool; 2],
    /// Seconds the legs have been seen (+) or lost (-).
    seen_for: f32,
    seen: bool,
}

impl LegReader {
    pub fn new() -> LegReader {
        LegReader::default()
    }

    pub fn read(&mut self, b: Option<&Body>, dt: f32) -> Legs {
        let dt = dt.clamp(0.0, 0.1);
        let raw = b.and_then(|b| self.raw_lift(b, dt));
        match raw {
            Some(r) => {
                self.seen_for = self.seen_for.max(0.0) + dt;
                for k in 0..2 {
                    self.raw[k][self.n % 3] = r[k];
                }
                self.n += 1;
                for k in 0..2 {
                    let v = if self.n >= 3 {
                        median3(self.raw[k])
                    } else {
                        r[k]
                    };
                    // Eased: quick up, a little slower down.
                    let tau = if v > self.lift[k] { 0.06 } else { 0.09 };
                    self.lift[k] += (v - self.lift[k]) * (1.0 - (-dt / tau).exp());
                }
            }
            None => {
                self.seen_for = self.seen_for.min(0.0) - dt;
                for k in 0..2 {
                    self.lift[k] += (0.0 - self.lift[k]) * (1.0 - (-dt / 0.15).exp());
                }
            }
        }
        // Seen: for a moment (on), lost: for a while (off).
        if self.seen_for > 0.25 {
            self.seen = true;
        } else if self.seen_for < -0.8 {
            self.seen = false;
        }
        for k in 0..2 {
            if self.lift[k] > START {
                self.above[k] += dt;
            } else {
                self.above[k] = 0.0;
            }
            if !self.up[k] && self.above[k] >= START_HOLD {
                self.up[k] = true;
            } else if self.up[k] && self.lift[k] < DOWN {
                self.up[k] = false;
            }
        }
        // (One leg at a time: the higher.)
        if self.up[0] && self.up[1] {
            let lo = if self.lift[0] < self.lift[1] { 0 } else { 1 };
            self.up[lo] = false;
        }
        Legs {
            lift: self.lift,
            up: self.up,
            seen: self.seen,
        }
    }

    /// Each leg's raw lift this frame (TL), None when the legs aren't seen.
    fn raw_lift(&mut self, b: &Body, dt: f32) -> Option<[f32; 2]> {
        let j = |i: usize| b.joint(i);
        let (ls, rs, lh, rh) = (
            j(lm::LEFT_SHOULDER)?,
            j(lm::RIGHT_SHOULDER)?,
            j(lm::LEFT_HIP)?,
            j(lm::RIGHT_HIP)?,
        );
        let tl = ((ls + rs) * 0.5).distance((lh + rh) * 0.5);
        if tl < 1e-3 {
            return None;
        }
        let pair = |a: usize, b: usize| Some((j(a)?.y - j(b)?.y) / tl);
        let knees = pair(lm::LEFT_KNEE, lm::RIGHT_KNEE);
        let ankles = pair(lm::LEFT_ANKLE, lm::RIGHT_ANKLE);
        if knees.is_none() && ankles.is_none() {
            return None;
        }
        // The standing offsets: learnt slowly while the legs are level.
        let mut d = Vec::with_capacity(2);
        for (n, v) in [knees, ankles].into_iter().enumerate() {
            if let Some(v) = v {
                if (v - self.off[n]).abs() < 0.07 {
                    self.off[n] += (v - self.off[n]) * (1.0 - (-dt / 4.0).exp());
                }
                d.push(v - self.off[n]);
            }
        }
        // A knee driven up lifts knee and ankle alike: with both seen, a
        // leg's lift is the smaller of the two (one jittery keypoint alone
        // never lifts a foot).
        let (left, right) = d.iter().fold((f32::INFINITY, f32::INFINITY), |(l, r), &v| {
            (l.min(v), r.min(-v))
        });
        Some([left.max(0.0), right.max(0.0)])
    }
}

fn median3(v: [f32; 3]) -> f32 {
    v[0].max(v[1]).min(v[0].min(v[1]).max(v[2]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::{Mover, Who};
    use dadtainment_sdk::gestures::synth::{Act, Condition, Idle, Light, Performer, Size, Spot};

    #[test]
    fn median_of_three() {
        assert_eq!(median3([1.0, 2.0, 3.0]), 2.0);
        assert_eq!(median3([3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median3([2.0, 3.0, 1.0]), 2.0);
        assert_eq!(median3([0.0, 9.0, 0.1]), 0.1);
    }

    #[test]
    fn a_high_step_asks_more_than_an_ordinary_one_and_the_assist_eases_it() {
        let leg = 0.88;
        let low = need(0.2, leg, false, 0.0);
        let high = need(0.6, leg, false, 0.0);
        assert!(
            (low - STEP).abs() < 1e-4 && (high - HIGH).abs() < 1e-4,
            "{low} {high}"
        );
        assert!(need(0.6, leg, true, 0.0) < high);
        assert!(need(0.6, leg, false, 1.0) < high * 0.7);
        assert!(need(0.0, leg, true, 1.0) >= START + 0.05 - 1e-6);
    }

    /// Standing about (the SDK's idle corpus: still, swaying, fidgeting,
    /// talking, stepping aside, leaning, looking round...) never lifts a
    /// foot off its hold, for a small child, a child and a grown-up, near
    /// and far, in bright and dim light.
    #[test]
    fn standing_about_never_takes_a_step() {
        let mut worst = (0.0f32, String::new());
        let mut takes = 0;
        for size in Size::ALL {
            for near in [true, false] {
                for light in [Light::Bright, Light::Dim] {
                    for jitter in [1.0, 2.0, 3.0] {
                        for (n, idle) in Idle::ALL.into_iter().enumerate() {
                            // (Walking in changes the size: a game sees it as
                            // a new player; not a climbing stance.)
                            if idle == Idle::WalkIn {
                                continue;
                            }
                            let cond = Condition {
                                size,
                                near,
                                spot: Spot::Centre,
                                jitter,
                                light,
                                tempo: 1.0,
                                distortion: -0.07,
                            };
                            let mut p = Performer::new(
                                cond,
                                Act::Idle(idle),
                                11 + n as u64 * 7 + jitter as u64,
                            );
                            let mut r = LegReader::new();
                            let mut t = 0.0;
                            let dt = 1.0 / 60.0;
                            let mut ups = 0;
                            let mut was = [false; 2];
                            while t < p.length().max(6.0) {
                                let b = p.pose(t);
                                let l = r.read(b.as_ref(), dt);
                                for k in 0..2 {
                                    if l.lift[k] > worst.0 {
                                        worst = (
                                            l.lift[k],
                                            format!("{} {}", cond.label(), idle.name()),
                                        );
                                    }
                                    if l.up[k] && !was[k] {
                                        ups += 1;
                                    }
                                    was[k] = l.up[k];
                                }
                                t += dt;
                            }
                            takes += 1;
                            assert_eq!(
                                ups,
                                0,
                                "{} {}: a foot left its hold standing about",
                                cond.label(),
                                idle.name()
                            );
                        }
                    }
                }
            }
        }
        eprintln!(
            "{takes} idle takes; the highest lift standing about {:.3} TL ({})",
            worst.0, worst.1
        );
        // (A jitter peak may pass START for a frame or two, never held, and
        // never as high as the easiest step asks.)
        assert!(
            worst.0 < STEP * EASY,
            "standing about lifted {:.3} TL",
            worst.0
        );
    }

    /// Marching on the spot (the SDK's March takes): a march with the knees
    /// up is read as steps, each leg in turn, for every size; a light jog
    /// on the spot (the knees barely up) steps nobody up the wall.
    #[test]
    fn marching_knees_up_are_steps_and_a_light_jog_is_not() {
        for size in Size::ALL {
            let mut high = 0;
            for seed in 1..16u64 {
                let cond = Condition {
                    size,
                    near: false,
                    spot: Spot::Centre,
                    jitter: 2.0,
                    light: Light::Bright,
                    tempo: 1.0,
                    distortion: -0.07,
                };
                let mut p = Performer::new(
                    cond,
                    Act::Gesture(dadtainment_sdk::gestures::Gesture::March),
                    seed,
                );
                let mut r = LegReader::new();
                let (mut t, dt) = (0.0, 1.0 / 60.0);
                let mut ups = [0; 2];
                let mut was = [false; 2];
                let mut top = [0.0f32; 2];
                while t < p.length() {
                    let l = r.read(p.pose(t).as_ref(), dt);
                    for k in 0..2 {
                        if l.up[k] && !was[k] {
                            ups[k] += 1;
                        }
                        was[k] = l.up[k];
                        top[k] = top[k].max(l.lift[k]);
                    }
                    t += dt;
                }
                if top[0].min(top[1]) > STEP * EASY {
                    high += 1;
                    assert!(
                        ups[0] >= 1 && ups[1] >= 1,
                        "{} seed {seed}: knees up to {top:.2?} read as {ups:?}",
                        size.name()
                    );
                }
                if top[0].max(top[1]) < START {
                    assert_eq!(
                        ups,
                        [0, 0],
                        "{} seed {seed}: a light jog stepped",
                        size.name()
                    );
                }
                eprintln!(
                    "{} march seed {seed}: knees up to {top:.2?} TL, steps {ups:?}",
                    size.name()
                );
            }
            assert!(high >= 2, "{}: only {high} knees-up marches", size.name());
        }
    }

    /// The climbing step itself (the bot's knee drive, as a player does
    /// it): an ordinary and a high step reach the lift they ask for, child
    /// and grown-up alike, the other leg never moves, and the foot is down
    /// again after.
    #[test]
    fn a_knee_drive_reaches_the_step_for_children_and_grown_ups() {
        for who in [Who::SmallChild, Who::Child, Who::Adult] {
            for (leg, want) in [(0usize, STEP), (1, HIGH), (0, HIGH * EASY)] {
                let mut m = Mover::new(who, 3);
                let mut r = LegReader::new();
                let (mut t, dt) = (0.0f32, 1.0 / 30.0);
                // Standing a moment (the reader sees the legs), then the step.
                let mut reached = 0.0f32;
                let mut other = 0.0f32;
                let mut held = 0.0;
                while t < 4.0 {
                    if t > 1.0 && t < 2.6 {
                        m.lift_knee(leg, want + 0.06);
                    } else {
                        m.rest_legs();
                    }
                    m.update(dt);
                    let l = r.read(Some(&m.body(0)), dt);
                    assert!(l.seen || t < 0.5, "{who:?}: legs not seen");
                    reached = reached.max(l.lift[leg]);
                    other = other.max(l.lift[1 - leg]);
                    if l.lift[leg] >= want {
                        held += dt;
                    }
                    if t > 3.6 {
                        assert!(!l.up[leg], "{who:?}: the foot still up after the step");
                    }
                    t += dt;
                }
                eprintln!(
                    "{who:?} leg {leg}: lifted {reached:.2} TL for {want:.2} (held {held:.2} s), the other {other:.2}"
                );
                assert!(
                    held >= PLACE * 2.0,
                    "{who:?} leg {leg}: lifted only {reached:.2} TL for {want:.2}"
                );
                assert!(other < DEAD, "{who:?}: the other leg read {other:.2}");
            }
        }
    }

    /// The legs cut off (a small child at the bottom of the picture): not
    /// seen, so the game steps the feet; nothing is read as a lift.
    #[test]
    fn legs_out_of_the_picture_are_not_seen() {
        let cond = Condition {
            size: Size::SmallChild,
            near: true,
            spot: Spot::Edge,
            jitter: 2.0,
            light: Light::Bright,
            tempo: 1.0,
            distortion: -0.07,
        };
        let mut p = Performer::new(cond, Act::Idle(Idle::Fidget), 9);
        let mut r = LegReader::new();
        let (mut t, dt) = (0.0, 1.0 / 60.0);
        let mut seen_at_end = true;
        while t < 6.0 {
            let l = r.read(p.pose(t).as_ref(), dt);
            assert!(!l.up[0] && !l.up[1]);
            seen_at_end = l.seen;
            t += dt;
        }
        assert!(!seen_at_end, "a cut-off child's legs read as seen");
        // And nobody at all.
        let l = r.read(None, 1.0 / 60.0);
        assert!(!l.up[0] && !l.up[1]);
    }
}

#[cfg(test)]
mod debug {
    use dadtainment_sdk::gestures::synth::{Act, Condition, Performer, Size};
    use dadtainment_sdk::landmark as lm;
    #[test]
    #[ignore]
    fn march_trace() {
        let seed: u64 = std::env::var("SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(2);
        let cond = Condition {
            size: Size::Child,
            ..Condition::default()
        };
        let mut p = Performer::new(
            cond,
            Act::Gesture(dadtainment_sdk::gestures::Gesture::March),
            seed,
        );
        eprintln!("start {} len {}", p.start(), p.length());
        let mut t = 0.0;
        while t < p.length() {
            if let Some(b) = p.pose(t) {
                let r = |i| b.joint_raw(i);
                eprintln!(
                    "{t:.2} hip {:?} lk {:?} rk {:?} la {:?} ra {:?}",
                    r(lm::LEFT_HIP),
                    r(lm::LEFT_KNEE),
                    r(lm::RIGHT_KNEE),
                    r(lm::LEFT_ANKLE),
                    r(lm::RIGHT_ANKLE)
                );
            }
            t += 0.1;
        }
    }
}
