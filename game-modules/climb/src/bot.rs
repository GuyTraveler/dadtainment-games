//! A pretend player for autoplay, the demo and the tests: a body in front
//! of the camera that climbs the way a player does, reaching the named
//! hand up to the hold and driving the named knee up for a step, with a
//! moment to think between moves. Its joints go through the same reading
//! as a real player's (lib.rs: the reach, legs.rs: the step), so the bots
//! climb only if the controls work.
//!
//! The body is drawn from a small child's, a child's or a grown-up's
//! proportions (the SDK's synthetic builds, torso lengths), with a little
//! keypoint jitter.

use dadtainment_sdk::gestures::synth::{Build, Size};
use dadtainment_sdk::protocol::LANDMARKS;
use dadtainment_sdk::{Body, Vec2, landmark as lm};

use crate::geo::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    SmallChild,
    Child,
    Adult,
}

impl Who {
    fn build(self) -> Build {
        match self {
            Who::SmallChild => Size::SmallChild.build(),
            Who::Child => Size::Child.build(),
            Who::Adult => Size::Adult.build(),
        }
    }
    /// Torso length in world units at playing distance.
    fn px(self) -> f32 {
        match self {
            Who::SmallChild => 150.0,
            Who::Child => 190.0,
            Who::Adult => 250.0,
        }
    }
}

/// The body's moving parts, eased toward what it wants.
#[derive(Clone, Debug)]
pub struct Mover {
    who: Who,
    b: Build,
    /// Wrists from their shoulders (TL, y up).
    wrist: [Vec2; 2],
    want_wrist: [Vec2; 2],
    /// Knee lifts (TL: how much higher the knee is than standing).
    knee: [f32; 2],
    want_knee: [f32; 2],
    /// The body's sway (TL across), with a lifted leg the weight goes over
    /// the other foot.
    sway: f32,
    /// A squat (TL down), and what it wants.
    drop: f32,
    want_drop: f32,
    pub x: f32,
    rng: Rng,
    /// Keypoint jitter (TL, one sigma).
    pub jitter: f32,
}

impl Mover {
    pub fn new(who: Who, seed: u32) -> Mover {
        let b = who.build();
        let rest = Vec2::new(0.08, -(b.upper + b.fore) * 0.97);
        Mover {
            who,
            b,
            wrist: [Vec2::new(-rest.x, rest.y), rest],
            want_wrist: [Vec2::new(-rest.x, rest.y), rest],
            knee: [0.0; 2],
            want_knee: [0.0; 2],
            sway: 0.0,
            drop: 0.0,
            want_drop: 0.0,
            x: 0.0,
            rng: Rng(seed.wrapping_mul(2654435761).max(3)),
            jitter: 0.012,
        }
    }

    pub fn arm(&self) -> f32 {
        self.b.upper + self.b.fore
    }

    /// The hand reaches `v` from its shoulder (TL), the elbow always a
    /// little bent (never one straight arm raised: a reach, not a salute).
    pub fn reach(&mut self, hand: usize, v: Vec2) {
        let a = self.arm() * 0.86;
        self.want_wrist[hand] = if v.length() > a { v.normalize() * a } else { v };
    }

    /// The hand hangs by the side.
    pub fn rest_arm(&mut self, hand: usize) {
        let s = if hand == 0 { -1.0 } else { 1.0 };
        self.want_wrist[hand] = Vec2::new(s * 0.08, -self.arm() * 0.97);
    }

    /// The knee driven up by `lift` TL (at most to hip height).
    pub fn lift_knee(&mut self, leg: usize, lift: f32) {
        self.want_knee[leg] = lift.clamp(0.0, self.b.thigh * 0.98);
        self.want_knee[1 - leg] = 0.0;
    }

    /// Down into a squat by `d` TL (0: standing).
    pub fn squat(&mut self, d: f32) {
        self.want_drop = d.max(0.0);
    }

    pub fn rest_legs(&mut self) {
        self.want_knee = [0.0; 2];
    }

    /// A frame: the limbs move toward what they want at a person's pace
    /// (a reach about 2 TL a second, a knee about 1.6).
    pub fn update(&mut self, dt: f32) {
        for k in 0..2 {
            let d = self.want_wrist[k] - self.wrist[k];
            let step = 2.0 * dt;
            self.wrist[k] += if d.length() > step {
                d.normalize() * step
            } else {
                d
            };
            let d = self.want_knee[k] - self.knee[k];
            self.knee[k] += d.clamp(-1.6 * dt, 1.6 * dt);
        }
        let want_sway = (self.knee[1] - self.knee[0]).signum()
            * if self.knee[0].max(self.knee[1]) > 0.05 {
                -0.06
            } else {
                0.0
            };
        self.sway += (want_sway - self.sway) * (1.0 - (-dt / 0.25).exp());
        // (Down into a squat at a person's pace, up quicker: a spring.)
        let dd = self.want_drop - self.drop;
        self.drop += dd.clamp(-1.6 * dt, 0.9 * dt);
    }

    /// The joints as the camera sees them (world units, y up).
    pub fn body(&mut self, slot: usize) -> Body {
        let b = self.b;
        let px = self.who.px();
        let base = Vec2::new(self.x, -480.0 + (1.0 + b.thigh + b.shin) * px);
        let mut j = [[0.0f32; 3]; LANDMARKS];
        let sway = self.sway;
        let set = |j: &mut [[f32; 3]; LANDMARKS], i: usize, p: Vec2, rng: &mut Rng, jit: f32| {
            let n = Vec2::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * jit * 1.7;
            let w = base + (p + Vec2::new(sway, 0.0) + n) * px;
            j[i] = [w.x, w.y, 0.95];
        };
        let jit = self.jitter;
        let (wrist, knee, arm) = (self.wrist, self.knee, self.arm());
        let rng = &mut self.rng;
        // (A squat: everything over the knees down by `dr`, the knees half
        // as much, the feet where they stand.)
        let dr = self.drop;
        let sh = [Vec2::new(-b.sw, -dr), Vec2::new(b.sw, -dr)];
        set(&mut j, lm::LEFT_SHOULDER, sh[0], rng, jit);
        set(&mut j, lm::RIGHT_SHOULDER, sh[1], rng, jit);
        set(&mut j, lm::NOSE, Vec2::new(0.0, b.nose - dr), rng, jit);
        for (i, dx, dy) in [
            (1, -0.04, 0.06),
            (2, -0.065, 0.06),
            (3, -0.09, 0.06),
            (4, 0.04, 0.06),
            (5, 0.065, 0.06),
            (6, 0.09, 0.06),
            (7, -0.15, 0.02),
            (8, 0.15, 0.02),
            (9, -0.04, -0.09),
            (10, 0.04, -0.09),
        ] {
            set(&mut j, i, Vec2::new(dx, b.nose + dy - dr), rng, jit);
        }
        for k in 0..2 {
            let s = if k == 0 { -1.0 } else { 1.0 };
            let w = sh[k] + wrist[k];
            // The elbow out and down off the shoulder-wrist line.
            let len = wrist[k].length();
            let bend = ((arm * arm - len * len).max(0.0)).sqrt() * 0.45;
            let e = (sh[k] + w) * 0.5 + Vec2::new(s * bend, -bend * 0.5);
            set(&mut j, [lm::LEFT_ELBOW, lm::RIGHT_ELBOW][k], e, rng, jit);
            set(&mut j, [lm::LEFT_WRIST, lm::RIGHT_WRIST][k], w, rng, jit);
            for (n, o) in [
                (17, Vec2::new(-0.02, -0.1)),
                (19, Vec2::new(0.02, -0.12)),
                (21, Vec2::new(0.04, -0.05)),
            ] {
                set(&mut j, n + k, w + Vec2::new(o.x * s, o.y), rng, jit);
            }
            // The leg: a knee driven up lifts knee and ankle alike (the
            // shin hangs down from it).
            let hip = Vec2::new(s * b.hw, -1.0 - dr);
            let kn = hip + Vec2::new(0.0, -b.thigh + knee[k] + dr * 0.5);
            let ankle = if knee[k] > 0.01 {
                kn + Vec2::new(0.0, -b.shin)
            } else {
                Vec2::new(s * b.hw, -1.0 - b.thigh - b.shin)
            };
            set(&mut j, [lm::LEFT_HIP, lm::RIGHT_HIP][k], hip, rng, jit);
            set(&mut j, [lm::LEFT_KNEE, lm::RIGHT_KNEE][k], kn, rng, jit);
            set(
                &mut j,
                [lm::LEFT_ANKLE, lm::RIGHT_ANKLE][k],
                ankle,
                rng,
                jit,
            );
            set(&mut j, 29 + k, ankle + Vec2::new(0.0, -0.04), rng, jit);
            set(&mut j, 31 + k, ankle + Vec2::new(s * 0.04, -0.06), rng, jit);
        }
        Body::from_joints(slot, j)
    }
}

/// What the game asks of the bot: the move it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    /// This hand to this place (TL from its shoulder).
    Hand(usize, Vec2),
    /// This leg's knee up by this much (TL).
    Foot(usize, f32),
    /// The dyno: squat low, then spring up with both arms high.
    Dyno,
    Rest,
}

/// The climbing bot: thinks a moment when the move changes, then makes it
/// and holds it until the game takes it.
#[derive(Clone, Debug)]
pub struct ClimbBot {
    pub mover: Mover,
    want: Want,
    since: f32,
    think: f32,
    /// Seconds to think before a move (the demo's pace).
    pub pace: f32,
}

impl ClimbBot {
    pub fn new(who: Who, seed: u32, pace: f32) -> ClimbBot {
        ClimbBot {
            mover: Mover::new(who, seed),
            want: Want::Rest,
            since: 0.0,
            think: 0.5,
            pace,
        }
    }

    pub fn drive(&mut self, want: Want, dt: f32) {
        let same = match (want, self.want) {
            (Want::Hand(a, _), Want::Hand(b, _)) => a == b,
            (Want::Foot(a, _), Want::Foot(b, _)) => a == b,
            (Want::Rest, Want::Rest) | (Want::Dyno, Want::Dyno) => true,
            _ => false,
        };
        if !same {
            self.since = 0.0;
            self.think = self.pace * self.mover.rng.range(0.35, 0.7);
        }
        self.want = want;
        self.since += dt;
        let go = self.since > self.think;
        let m = &mut self.mover;
        if want != Want::Dyno {
            m.squat(0.0);
        }
        match want {
            Want::Hand(h, v) => {
                m.rest_legs();
                m.rest_arm(1 - h);
                if go {
                    m.reach(h, v);
                }
            }
            Want::Foot(leg, lift) => {
                m.rest_arm(0);
                m.rest_arm(1);
                if go {
                    m.lift_knee(leg, lift);
                } else {
                    m.rest_legs();
                }
            }
            Want::Rest => {
                m.rest_arm(0);
                m.rest_arm(1);
                m.rest_legs();
            }
            Want::Dyno => {
                m.rest_legs();
                // A moment to think, down low for most of a second, then up
                // with both arms high (held until the game takes it).
                let t = self.since - self.think;
                if t < 0.0 {
                    m.rest_arm(0);
                    m.rest_arm(1);
                } else if t < 1.0 {
                    m.squat(0.45);
                    m.rest_arm(0);
                    m.rest_arm(1);
                } else {
                    m.squat(0.0);
                    m.reach(0, Vec2::new(-0.3, 1.0));
                    m.reach(1, Vec2::new(0.3, 1.0));
                }
            }
        }
        m.update(dt);
    }

    pub fn body(&mut self, slot: usize) -> Body {
        self.mover.body(slot)
    }
}
