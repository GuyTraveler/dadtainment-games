//! Reading a bowling delivery from the camera. The bowler faces the TV, so
//! the camera sees them from the front, in 2D: wrists, elbows, shoulders,
//! hips, knees and ankles, no hand orientation, depth only from how big
//! they look. A delivery is:
//!
//! 1. The set-up: the ball cradled in both hands, together, about chest
//!    high, held for a moment (the ball shows in their hands).
//! 2. The approach: a step or two, if they like (seen as a foot lifting or
//!    the body growing as it comes closer; never needed).
//! 3. The push-away and the backswing: one hand leaves the cradle going
//!    down (that's the bowling hand), past the hip and up behind. From the
//!    front that's a drop then a rise, and the hand may go out of sight
//!    behind the body for a moment.
//! 4. The forward swing and the release: down again past the hip and up in
//!    front, low. The ball leaves the hand as it starts to rise.
//!
//! Kids roll granny style too: both hands staying together through the
//! swing bowl as one. A wave, or a hand raised to join, never has the
//! cradle and the double dip, so it never bowls.
//!
//! The release decides the roll (physics.rs), all of it from the moments
//! around the bottom of the forward swing:
//! - where the hand is across the floor: the board it starts on;
//! - the forward swing's sideways lean: the launch angle;
//! - how fast the hand comes down and up through the bottom: the speed;
//! - a sideways sweep of the hand through the release (across the body or
//!   out): side spin, the hook, which curves the ball the way the hand
//!   swept. A right-hander sweeping across their body hooks it left, a
//!   left-hander right. A swing straight through rolls it straight.
//!
//! And the aim ([`Aim`]) (2026-11-09: moving side to side wasn't enough;
//! a bowler must be able to turn to attack the pins at an angle). The bowler turns their body to aim, as
//! at a real lane: standing at one side and turned towards the pocket,
//! the ball heads across the lane at it. The turn (the SDK's `Turning`)
//! is read while they hold the ball, with their facing-the-TV neutral
//! refreshed as they pick it up, and kept from the moment the swing
//! begins (the swing itself twists the body). Its heading adds to the
//! launch angle, clamped so the ball still reaches the pins.

use std::collections::VecDeque;

use dadtainment_sdk::{Body, Turning, Vec2, landmark as lm};

use crate::physics::{HEAD_PIN, Release};

// Distances in torso lengths (shoulders to hips), heights above the hips.

/// The cradle: both hands within this of each other...
const CRADLE_GAP: f32 = 0.5;
/// ...between these heights (the belly to over the shoulders)...
const CRADLE_LOW: f32 = 0.15;
const CRADLE_HIGH: f32 = 1.5;
/// ...in front of the body (this far either side of its middle)...
const CRADLE_WIDE: f32 = 0.9;
/// ...for this long (s).
const CRADLE_HOLD: f32 = 0.35;
/// A hand lost or apart this long doesn't break the cradle (s); once set,
/// the push-away may take this long to get going.
const GRACE: f32 = 0.25;
const SET_GRACE: f32 = 0.8;
/// Leaving the cradle: the hands this far apart, the lower one this far
/// below where the ball was held (two hands together: further).
const SPLIT: f32 = 0.6;
const PUSH_DROP: f32 = 0.3;
/// The bottom of the swing: lower than this (just under the hips).
const LOW: f32 = -0.05;
/// The backswing: back up this much from the bottom, or out of sight
/// behind the body this long (s)...
const BACK_RISE: f32 = 0.2;
const HIDDEN: f32 = 0.12;
/// ...the forward swing: down this much from the top of the backswing...
const FORWARD_DROP: f32 = 0.15;
/// ...the release: down past the bottom again (within this of `LOW`), then
/// up this much, rising at least this fast (torso lengths a second).
const BOTTOM_SLACK: f32 = 0.12;
const RELEASE_RISE: f32 = 0.18;
const MIN_RISE: f32 = 0.8;
/// The follow-through read after the ball has gone, for its sweep (s).
const FOLLOW: f32 = 0.1;
/// A part of the swing that takes longer than this was something else (s).
const PHASE_SECS: f32 = 2.0;
/// The hand out of sight longer than this loses the swing (s).
const LOST_SECS: f32 = 0.9;
/// The ball in the hands: its radius, torso lengths (a 22 cm ball and a
/// 50 cm torso).
const BALL_SIZE: f32 = 0.22;

// The release, mapped to the roll. Set from real deliveries on the phone
// (2026-10-31, one adult): forward swings of 9 to 17 torso lengths a
// second, leans of 0.2 to 1.1 and sweeps of 2 to 5 a second from ordinary,
// straight-meant swings.

/// The forward swing's vertical speed (torso lengths a second) gives the
/// ball's speed: `SPEED.0` m/s at `SWING.0`, rising evenly to `SPEED.1`
/// at `SWING.1`, no more. Slower swings (children) go slower, down to
/// `SPEED_FLOOR`, which still reaches the pins.
const SWING: (f32, f32) = (8.0, 17.0);
const SPEED: (f32, f32) = (5.5, 9.0);
const SPEED_FLOOR: f32 = 5.0;
/// The forward swing's sideways lean (across over down) under this is
/// an ordinary swing (the arm comes through a little across, and the
/// tracking wobbles); beyond it, each unit turns the ball this much
/// (radians), at most `MAX_ANGLE`: about 0.25 m off by the head pin.
const LEAN_DEAD: f32 = 1.2;
const ANGLE_PER_LEAN: f32 = 0.008;
const MAX_ANGLE: f32 = 0.0135;
/// The sweep through the release (torso lengths a second, sideways): under
/// this it's an ordinary swing; beyond, revs from `REVS.0` rad/s up
/// `REVS.1` a unit to `REVS.2`, and the axis turns `AXIS_PER` radians a
/// unit, to `MAX_AXIS`.
const SWEEP_DEAD: f32 = 1.5;
const REVS: (f32, f32, f32) = (15.0, 2.5, 30.0);
const AXIS_PER: f32 = 0.07;
const MAX_AXIS: f32 = 0.45;
/// The furthest from the middle of the lane the ball is laid down (m).
pub const BOARD_MAX: f32 = 0.42;
/// The heading a full turn of the body (the SDK's 1: 50 degrees) gives
/// the ball (radians): a turn of about 20 degrees from one side of the
/// lane heads the ball at the pocket, as a bowler angling in does (a 20
/// degree turn reads about 0.4 on the phone's camera).
pub const HEADING_PER_TURN: f32 = 0.05;
/// However they turn, the ball heads at most this far from the lane's
/// middle by the head pin (m): still among the pins (the corner pins stand
/// 0.46 m out).
pub const PIN_REACH: f32 = 0.42;

/// The heading (radians off straight, positive to the right) a body turn
/// gives (-1 .. 1, positive turned to their right, the screen's right).
pub fn heading(turn: f32) -> f32 {
    turn.clamp(-1.0, 1.0) * HEADING_PER_TURN
}

/// A launch `angle` from board `x` (m) kept to what still reaches the pins.
pub fn reach(x: f32, angle: f32) -> f32 {
    let lo = ((-PIN_REACH - x) / HEAD_PIN).atan();
    let hi = ((PIN_REACH - x) / HEAD_PIN).atan();
    angle.clamp(lo.min(0.0), hi.max(0.0))
}

/// The pose is averaged over about this long (s) for the neutral: one
/// frame on the phone jitters too much to calibrate from.
const CALM: f32 = 0.2;

/// The bowler's aim: which way their body faces down the lane.
#[derive(Clone, Copy, Debug, Default)]
pub struct Aim {
    turning: Turning,
    /// Their pose lately, averaged (for the neutral).
    calm: Option<[[f32; 3]; dadtainment_sdk::protocol::LANDMARKS]>,
    /// The heading now (radians, + right), and whether it's kept for this
    /// ball (the swing has begun).
    heading: f32,
    locked: bool,
    /// This ball has been picked up (the neutral refreshed then).
    picked_up: bool,
}

impl Aim {
    /// Someone else bowls from this spot now.
    pub fn reset(&mut self) {
        *self = Aim::default();
    }

    /// Their pose lately, averaged.
    fn settle(&mut self, body: &Body, dt: f32) -> Body {
        let k = (dt / CALM).min(1.0);
        let calm = self.calm.get_or_insert_with(|| {
            core::array::from_fn(|i| {
                let (p, v) = body.joint_raw(i);
                [p.x, p.y, v]
            })
        });
        for (i, j) in calm.iter_mut().enumerate() {
            let (p, v) = body.joint_raw(i);
            for (c, now) in j.iter_mut().zip([p.x, p.y, v]) {
                *c += (now - *c) * k;
            }
        }
        Body::from_joints(0, *calm)
    }

    /// A new ball: the heading follows them again.
    pub fn new_ball(&mut self) {
        self.locked = false;
        self.picked_up = false;
    }

    /// The heading, as kept or as it is now.
    pub fn heading(&self) -> f32 {
        self.heading
    }

    /// Kept for this ball (the swing is on).
    #[cfg(test)]
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// A frame of the bowler up's aim: their pose, and where their
    /// delivery is. The heading follows their turn until the swing begins,
    /// then stays. Picking the ball up facing the TV (no turn read)
    /// refreshes their neutral, so a drifting neutral or a new stance
    /// doesn't read as a turn; picked up already turned, the turn stands.
    pub fn update(&mut self, body: &Body, dt: f32, phase: Phase) -> f32 {
        let calm = self.settle(body, dt);
        match phase {
            Phase::Idle => {
                // Put down, or a fresh ball: following again.
                self.locked = false;
                self.picked_up = false;
            }
            Phase::Cradle | Phase::Set => {
                if !self.picked_up {
                    self.picked_up = true;
                    if self.turning.value() == 0.0 {
                        self.turning.calibrate(&calm);
                    }
                }
            }
            _ => self.locked = true,
        }
        if self.locked {
            return self.heading;
        }
        // Read from the pose averaged a moment: the phone's jitter on the
        // nose and shoulders otherwise reads as turns this way and that.
        let turn = self.turning.update(&calm, dt);
        self.heading = heading(turn);
        self.heading
    }

    /// Autoplay: a bot "turned" this much (it has no body to turn).
    pub fn set_turn(&mut self, turn: f32) {
        if !self.locked {
            self.heading = heading(turn);
        }
    }
}

/// The bowler's lane's foul line on screen: its middle, and pixels per
/// metre across it there. The ball is laid down right under where it left
/// the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub centre_x: f32,
    pub px: f32,
}

/// Where the bowler is in their delivery.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// Waiting for the ball to be picked up (both hands together).
    Idle,
    /// The hands came together: holding...
    Cradle,
    /// Held long enough: ready to swing.
    Set,
    /// The bowling hand left the cradle, going down.
    PushAway,
    /// Past the bottom and up behind.
    Backswing,
    /// Coming down and through.
    Forward,
    /// Gone down the lane.
    Released,
}

/// Which hand bowled.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hand {
    Left,
    Right,
    /// Both together (granny style).
    Both,
}

/// A delivery: the roll it gives, and what was read from the swing (for
/// the log, to tune on real cameras).
#[derive(Clone, Copy, Debug)]
pub struct Delivery {
    pub release: Release,
    pub hand: Hand,
    /// Steps taken on the approach.
    pub steps: u8,
    /// The forward swing's speed (torso lengths a second), its sideways
    /// lean (across over down) and the sweep through the release
    /// (torso lengths a second, screen right positive).
    pub swing: f32,
    pub lean: f32,
    pub sweep: f32,
}

/// One look at the bowling hand: when, where relative to the body (x
/// across, y height above the hips, torso lengths), and where on screen.
#[derive(Clone, Copy, Debug)]
struct Sample {
    t: f32,
    rel: Vec2,
    screen: Vec2,
}

pub struct Swing {
    phase: Phase,
    /// When this phase began.
    since: f32,
    hand: Hand,
    /// The bowling hand's track, since it left the cradle.
    track: VecDeque<Sample>,
    /// When the bowling hand was last seen.
    seen: f32,
    /// The cradle: since when, last seen together, at what height.
    cradle_from: Option<f32>,
    together_at: f32,
    cradle_h: f32,
    /// Lowest and highest points of the swing so far: (height, time).
    bottom: (f32, f32),
    top: (f32, f32),
    /// When the forward swing began.
    forward_at: f32,
    /// The approach: torso length when set, which feet are up, steps.
    torso_set: f32,
    foot_up: [bool; 2],
    steps: u8,
    /// Where the ball is drawn while held (screen centre, radius).
    held: Option<(Vec2, f32)>,
    /// Where it left the hand, and the hand then.
    released_at: Option<(Vec2, f32)>,
    let_go: Option<Sample>,
}

impl Default for Swing {
    fn default() -> Self {
        Swing {
            phase: Phase::Idle,
            since: 0.0,
            hand: Hand::Right,
            track: VecDeque::new(),
            seen: 0.0,
            cradle_from: None,
            together_at: f32::MIN,
            cradle_h: 0.0,
            bottom: (f32::MAX, 0.0),
            top: (f32::MIN, 0.0),
            forward_at: 0.0,
            torso_set: 0.0,
            foot_up: [false; 2],
            steps: 0,
            held: None,
            released_at: None,
            let_go: None,
        }
    }
}

/// The body's frame for a moment: hips, torso length.
struct Frame {
    hip: Vec2,
    torso: f32,
}

impl Frame {
    fn of(body: &Body) -> Option<Frame> {
        let hip = mean(body, lm::LEFT_HIP, lm::RIGHT_HIP)?;
        let shoulder = mean(body, lm::LEFT_SHOULDER, lm::RIGHT_SHOULDER)?;
        Some(Frame {
            hip,
            torso: (shoulder.y - hip.y).max(60.0),
        })
    }

    fn rel(&self, p: Vec2) -> Vec2 {
        (p - self.hip) / self.torso
    }
}

/// A wrist on screen: seen, or (hidden) carried on from the elbow along
/// the upper arm (a bowling arm is straight).
fn wrist(body: &Body, k: usize) -> Option<Vec2> {
    let (w, e, s) = [
        (lm::LEFT_WRIST, lm::LEFT_ELBOW, lm::LEFT_SHOULDER),
        (lm::RIGHT_WRIST, lm::RIGHT_ELBOW, lm::RIGHT_SHOULDER),
    ][k];
    body.joint(w).or_else(|| {
        let (e, s) = (body.joint(e)?, body.joint(s)?);
        Some(e + (e - s))
    })
}

impl Swing {
    pub fn reset(&mut self) {
        *self = Swing::default();
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The hand bowling (from the push-away on; Right until then).
    pub fn hand(&self) -> Hand {
        self.hand
    }

    /// The ball in the bowler's hands: screen centre and radius.
    pub fn held(&self) -> Option<(Vec2, f32)> {
        self.held
    }

    /// Where the ball left the hand (screen centre and radius).
    #[allow(dead_code)]
    pub fn released_at(&self) -> Option<(Vec2, f32)> {
        self.released_at
    }

    /// What to tell the bowler now (`first`: the frame's first ball).
    pub fn cue(&self, first: bool) -> &'static str {
        match self.phase {
            Phase::Idle if first => "Hold the ball up\nwith both hands!",
            Phase::Idle => "Roll again! Hold the ball\nup with both hands",
            Phase::Cradle => "Hold it...",
            Phase::Set => "Swing it back...",
            Phase::PushAway | Phase::Backswing => "...and forward...",
            Phase::Forward => "...and roll!",
            Phase::Released => "",
        }
    }

    fn enter(&mut self, phase: Phase, t: f32) {
        self.phase = phase;
        self.since = t;
    }

    /// Back to waiting for the ball to be picked up.
    fn drop_it(&mut self, t: f32) {
        let steps = self.steps;
        self.reset();
        self.steps = steps;
        self.since = t;
    }

    /// Follows the bowler; a delivery when the ball leaves their hand.
    /// `line`: their lane's foul line on screen.
    pub fn update(&mut self, t: f32, body: &Body, line: Line) -> Option<Delivery> {
        let f = Frame::of(body)?;
        let w = [wrist(body, 0), wrist(body, 1)];
        if matches!(
            self.phase,
            Phase::Set | Phase::PushAway | Phase::Backswing | Phase::Forward
        ) {
            self.approach(body, &f);
        }
        match self.phase {
            Phase::Idle | Phase::Cradle | Phase::Set => self.cradle(t, &f, w),
            Phase::PushAway | Phase::Backswing | Phase::Forward => {
                return self.swinging(t, body, &f, w, line);
            }
            Phase::Released => {}
        }
        None
    }

    /// Picking the ball up and holding it; then one hand (or both) taking
    /// it down into the swing.
    fn cradle(&mut self, t: f32, f: &Frame, w: [Option<Vec2>; 2]) {
        let together = match w {
            [Some(a), Some(b)] => {
                let mid = f.rel((a + b) * 0.5);
                (a.distance(b) / f.torso < CRADLE_GAP
                    && (CRADLE_LOW..CRADLE_HIGH).contains(&mid.y)
                    && mid.x.abs() < CRADLE_WIDE)
                    .then_some((a + b) * 0.5)
            }
            _ => None,
        };
        if let Some(mid) = together {
            self.together_at = t;
            self.held = Some((mid + Vec2::new(0.0, 0.05 * f.torso), BALL_SIZE * f.torso));
            let from = *self.cradle_from.get_or_insert(t);
            self.cradle_h = f.rel(mid).y;
            if self.phase == Phase::Idle {
                self.enter(Phase::Cradle, t);
            }
            if self.phase == Phase::Cradle && t - from >= CRADLE_HOLD {
                self.enter(Phase::Set, t);
                self.torso_set = f.torso;
            }
            return;
        }
        if self.phase == Phase::Set {
            if self.leaving(t, f, w) {
                return;
            }
            // The hands parting: the ball goes with the lower one.
            if let [Some(a), Some(b)] = w {
                let low = if a.y < b.y { a } else { b };
                self.held = Some((low + Vec2::new(0.0, -0.1 * f.torso), BALL_SIZE * f.torso));
            }
        }
        // A blink of the tracking, or the swing starting: wait and see;
        // longer, it was put down (or never picked up).
        let grace = if self.phase == Phase::Set {
            SET_GRACE
        } else {
            GRACE
        };
        if self.phase != Phase::Idle && t - self.together_at > grace {
            self.drop_it(t);
        }
    }

    /// From the cradle into the swing: the hand that leaves going down
    /// bowls (both, if they stay together).
    fn leaving(&mut self, t: f32, f: &Frame, w: [Option<Vec2>; 2]) -> bool {
        let [Some(a), Some(b)] = w else { return false };
        let (ra, rb) = (f.rel(a), f.rel(b));
        let hand = if a.distance(b) / f.torso < CRADLE_GAP {
            let mid = (ra + rb) * 0.5;
            (mid.y < self.cradle_h - PUSH_DROP - 0.1 && mid.y < CRADLE_LOW).then_some(Hand::Both)
        } else if a.distance(b) / f.torso > SPLIT {
            let (low, k) = if ra.y < rb.y {
                (ra, Hand::Left)
            } else {
                (rb, Hand::Right)
            };
            (low.y < self.cradle_h - PUSH_DROP).then_some(k)
        } else {
            None
        };
        let Some(hand) = hand else { return false };
        self.hand = hand;
        self.held = None;
        self.enter(Phase::PushAway, t);
        self.bottom = (f32::MAX, t);
        self.top = (f32::MIN, t);
        self.seen = t;
        self.sample(t, f, w);
        true
    }

    /// The bowling hand (or the pair's middle) on screen.
    fn bowling(&self, w: [Option<Vec2>; 2]) -> Option<Vec2> {
        match (self.hand, w) {
            (Hand::Left, [a, _]) => a,
            (Hand::Right, [_, b]) => b,
            (Hand::Both, [Some(a), Some(b)]) => Some((a + b) * 0.5),
            (Hand::Both, [a, b]) => a.or(b),
        }
    }

    fn sample(&mut self, t: f32, f: &Frame, w: [Option<Vec2>; 2]) -> Option<Sample> {
        let p = self.bowling(w)?;
        let s = Sample {
            t,
            rel: f.rel(p),
            screen: p,
        };
        self.track.push_back(s);
        while self.track.len() > 120 {
            self.track.pop_front();
        }
        self.seen = t;
        Some(s)
    }

    /// The pendulum: down, back, forward, and the release.
    fn swinging(
        &mut self,
        t: f32,
        body: &Body,
        f: &Frame,
        w: [Option<Vec2>; 2],
        line: Line,
    ) -> Option<Delivery> {
        let now = self.sample(t, f, w);
        // The ball goes with the hand: hanging from the fingers, past the
        // wrist along the forearm.
        self.held = now.map(|s| {
            let elbow = match self.hand {
                Hand::Left => body.joint(lm::LEFT_ELBOW),
                Hand::Right => body.joint(lm::RIGHT_ELBOW),
                Hand::Both => None,
            };
            let along = elbow
                .map(|e| (s.screen - e).normalize_or(Vec2::NEG_Y))
                .unwrap_or(Vec2::NEG_Y);
            (
                s.screen + along * BALL_SIZE * 0.7 * f.torso,
                BALL_SIZE * f.torso,
            )
        });
        if t - self.since > PHASE_SECS || t - self.seen > LOST_SECS {
            self.drop_it(t);
            return None;
        }
        let hidden = t - self.seen;
        match self.phase {
            Phase::PushAway => {
                if let Some(s) = now {
                    if s.rel.y < self.bottom.0 {
                        self.bottom = (s.rel.y, t);
                    }
                    if self.bottom.0 < LOW && s.rel.y > self.bottom.0 + BACK_RISE {
                        self.enter(Phase::Backswing, t);
                        self.top = (s.rel.y, t);
                    }
                } else if hidden > HIDDEN && self.bottom.0 < LOW + 0.3 {
                    // Gone behind the body: that's the backswing.
                    self.enter(Phase::Backswing, t);
                }
            }
            Phase::Backswing => {
                if let Some(s) = now {
                    // Back in sight from behind the body already low: it's
                    // coming through.
                    let came_back_low = self.top.0 == f32::MIN && s.rel.y < LOW + BOTTOM_SLACK;
                    if s.rel.y > self.top.0 {
                        self.top = (s.rel.y, t);
                    }
                    if s.rel.y < self.top.0 - FORWARD_DROP || came_back_low {
                        self.enter(Phase::Forward, t);
                        self.forward_at = self.top.1.max(self.since);
                        self.bottom = (s.rel.y, t);
                    }
                }
            }
            Phase::Forward => {
                // Let go: the ball is away; the follow-through a moment
                // longer tells the sweep better.
                if let Some(go) = self.let_go {
                    self.held = self.released_at;
                    if t - go.t >= FOLLOW || now.is_none() {
                        let d = self.delivery(go, line);
                        self.held = None;
                        self.enter(Phase::Released, t);
                        return Some(d);
                    }
                    return None;
                }
                let s = now?;
                if s.rel.y < self.bottom.0 {
                    self.bottom = (s.rel.y, t);
                }
                let rising = self.velocity(t, 0.12).y;
                if self.bottom.0 < LOW + BOTTOM_SLACK
                    && s.rel.y > self.bottom.0 + RELEASE_RISE
                    && rising >= MIN_RISE
                {
                    self.let_go = Some(s);
                    self.released_at = self.held;
                }
            }
            _ => {}
        }
        None
    }

    /// The bowling hand's velocity over the last `span` s (torso lengths a
    /// second, relative to the body).
    fn velocity(&self, t: f32, span: f32) -> Vec2 {
        let Some(last) = self.track.back() else {
            return Vec2::ZERO;
        };
        let Some(first) = self.track.iter().find(|s| t - s.t <= span) else {
            return Vec2::ZERO;
        };
        let dt = last.t - first.t;
        if dt < 0.02 {
            Vec2::ZERO
        } else {
            (last.rel - first.rel) / dt
        }
    }

    /// Reads the release from the forward swing.
    fn delivery(&self, at: Sample, line: Line) -> Delivery {
        let fwd: Vec<Sample> = self
            .track
            .iter()
            .filter(|s| s.t >= self.forward_at - 1e-4)
            .copied()
            .collect();
        // Speed: the fastest the hand went up or down through the swing,
        // over a tenth of a second at a time.
        let mut swing = 0.0f32;
        for (i, s) in fwd.iter().enumerate() {
            if let Some(p) = fwd[..i].iter().rev().find(|p| s.t - p.t >= 0.08) {
                swing = swing.max((s.rel.y - p.rel.y).abs() / (s.t - p.t));
            }
        }
        // The launch: the forward swing's sideways lean on the way down.
        let bottom_t = self.bottom.1;
        let down: Vec<&Sample> = fwd.iter().filter(|s| s.t <= bottom_t).collect();
        let lean = match (down.first(), down.last()) {
            (Some(a), Some(b)) if a.rel.y - b.rel.y > 0.1 => {
                (b.rel.x - a.rel.x) / (a.rel.y - b.rel.y)
            }
            _ => 0.0,
        };
        // The sweep: the hand's sideways speed from the bottom through the
        // follow-through, against its sideways speed coming down into it
        // (each a line fitted through the samples: steadier than two).
        let before = fwd
            .iter()
            .filter(|s| s.t <= bottom_t && bottom_t - s.t <= 0.15)
            .copied()
            .collect::<Vec<_>>();
        let after = fwd
            .iter()
            .filter(|s| s.t >= bottom_t)
            .copied()
            .collect::<Vec<_>>();
        let sweep = sideways(&after) - sideways(&before);
        // Laid down under where the ball was when it left the hand (beside
        // the hip), as drawn: it rolls away from there.
        let x = self.released_at.map_or(at.screen.x, |(c, _)| c.x);
        let release = Release {
            x: board(x, line),
            ..roll(swing, lean, sweep)
        };
        Delivery {
            release,
            hand: self.hand,
            steps: self.steps,
            swing,
            lean,
            sweep,
        }
    }

    /// The approach: a foot lifting (an ankle well above the other) and
    /// setting down again is a step.
    fn approach(&mut self, body: &Body, f: &Frame) {
        let (Some(l), Some(r)) = (body.joint(lm::LEFT_ANKLE), body.joint(lm::RIGHT_ANKLE)) else {
            return;
        };
        let lift = (l.y - r.y) / f.torso;
        for (k, up) in [lift > 0.12, -lift > 0.12].into_iter().enumerate() {
            if self.foot_up[k] && !up && lift.abs() < 0.05 {
                self.steps = self.steps.saturating_add(1);
                self.foot_up[k] = false;
            } else if up {
                self.foot_up[k] = true;
            }
        }
        // Coming closer to the camera (a step forward) without a foot seen
        // lifting counts once.
        if self.steps == 0 && self.torso_set > 0.0 && f.torso > self.torso_set * 1.08 {
            self.steps = 1;
        }
    }
}

fn mean(body: &Body, a: usize, b: usize) -> Option<Vec2> {
    match (body.joint(a), body.joint(b)) {
        (Some(a), Some(b)) => Some((a + b) * 0.5),
        (a, b) => a.or(b),
    }
}

/// Sideways speed through samples (torso lengths a second): the slope of
/// a line fitted through them; 0 for too few.
fn sideways(v: &[Sample]) -> f32 {
    if v.len() < 2 || v[v.len() - 1].t - v[0].t < 0.03 {
        return 0.0;
    }
    let n = v.len() as f32;
    let (mt, mx) = (
        v.iter().map(|s| s.t).sum::<f32>() / n,
        v.iter().map(|s| s.rel.x).sum::<f32>() / n,
    );
    let (num, den) = v.iter().fold((0.0, 0.0), |(a, b), s| {
        (a + (s.t - mt) * (s.rel.x - mx), b + (s.t - mt).powi(2))
    });
    if den > 1e-9 { num / den } else { 0.0 }
}

fn beyond(v: f32, dead: f32) -> f32 {
    v.signum() * (v.abs() - dead).max(0.0)
}

/// The board the ball starts on (m across the lane) for a ball at screen
/// x: the spot on the foul line right under it, as the lane is drawn (so
/// the ball rolls away from beside the bowler, where it left the hand).
pub fn board(x: f32, line: Line) -> f32 {
    ((x - line.centre_x) / line.px).clamp(-BOARD_MAX, BOARD_MAX)
}

/// The roll from the release (all but the board): `swing` the forward
/// swing's speed, `lean` its sideways lean, `sweep` the sideways sweep
/// through the release (see the constants).
pub fn roll(swing: f32, lean: f32, sweep: f32) -> Release {
    let k = (swing - SWING.0) / (SWING.1 - SWING.0);
    let speed = (SPEED.0 + (SPEED.1 - SPEED.0) * k).clamp(SPEED_FLOOR, SPEED.1);
    let angle = (beyond(lean, LEAN_DEAD) * ANGLE_PER_LEAN).clamp(-MAX_ANGLE, MAX_ANGLE);
    let sweep = beyond(sweep, SWEEP_DEAD);
    // A slower arm spins the ball less as well as rolling it slower (a
    // slow ball hooks far more for the same spin): the same sweep hooks
    // about as much at any speed.
    let arm = speed / SPEED.1;
    let revs = (REVS.0 + REVS.1 * sweep.abs()).min(REVS.2) * arm;
    let axis = (sweep * AXIS_PER).clamp(-MAX_AXIS, MAX_AXIS) * arm;
    Release {
        x: 0.0,
        speed,
        angle,
        revs,
        axis,
    }
}

/// Where the ball waits for a bowler standing on their floor (m across
/// the lane): in front of their middle.
pub fn start_x(body: &Body, line: Line) -> Option<f32> {
    let hip = mean(body, lm::LEFT_HIP, lm::RIGHT_HIP).or_else(|| body.joint(lm::NOSE))?;
    Some(board(hip.x, line))
}

/// The bowler's middle on screen (for the light at their feet).
pub fn body_x(body: &Body) -> Option<f32> {
    mean(body, lm::LEFT_HIP, lm::RIGHT_HIP)
        .or_else(|| body.joint(lm::NOSE))
        .map(|p| p.x)
}

// ---- bots ------------------------------------------------------------------

/// A bot's delivery (desktop autoplay): its hands are led through the
/// cradle, push-away, backswing and forward swing, and the swing reader
/// above reads it like anyone's. Varied each ball.
#[derive(Clone, Copy, Debug)]
pub struct BotPlan {
    pub right: bool,
    /// Where the hand comes through, across from the hip (torso lengths).
    pub offset: f32,
    /// The forward swing's sideways drift, and the sweep through the
    /// release (torso lengths, screen right positive).
    pub lean: f32,
    pub sweep: f32,
    /// 1 an easy swing (about 8 torso lengths a second through the bottom,
    /// like a real one), more a brisker one.
    pub tempo: f32,
}

impl BotPlan {
    /// A plausible delivery (`r` gives 0..1): mostly right-handed, some
    /// sweeping across the body for a hook, most nearly straight, a few
    /// out.
    pub fn random(mut r: impl FnMut() -> f32) -> BotPlan {
        let right = r() < 0.7;
        let s = if right { 1.0 } else { -1.0 };
        BotPlan {
            right,
            offset: 0.2 + 0.25 * r(),
            lean: (r() - 0.5) * 0.4,
            sweep: -s * (r() * 1.4 - 0.3),
            tempo: 0.9 + 0.8 * r(),
        }
    }

    /// How long it takes (s).
    pub fn secs(&self) -> f32 {
        2.0 + 0.41 / self.tempo + 0.5
    }

    /// Where the bot's hands go (left, right; screen) `t` s in, for its
    /// `body` (None once done).
    pub fn hands(&self, t: f32, body: &Body) -> Option<[Vec2; 2]> {
        let f = Frame::of(body)?;
        let s = if self.right { 1.0 } else { -1.0 };
        let (down, up) = (0.17 / self.tempo, 0.24 / self.tempo);
        // Key poses (time, bowling hand, other hand), in torso lengths
        // from the hips.
        let o = s * self.offset;
        let keys = [
            (0.0, Vec2::new(s * 0.3, 0.0), Vec2::new(-s * 0.3, 0.0)),
            (0.5, Vec2::new(s * 0.06, 0.75), Vec2::new(-s * 0.06, 0.75)),
            (1.2, Vec2::new(s * 0.06, 0.78), Vec2::new(-s * 0.06, 0.78)),
            (1.6, Vec2::new(o, -0.45), Vec2::new(-s * 0.5, 0.15)),
            (
                2.0,
                Vec2::new(o + s * 0.08, 0.35),
                Vec2::new(-s * 0.55, 0.2),
            ),
            (
                2.0 + down,
                Vec2::new(o + self.lean, -0.45),
                Vec2::new(-s * 0.55, 0.25),
            ),
            (
                2.0 + down + up,
                Vec2::new(o + self.lean * 1.3 + self.sweep, 0.9),
                Vec2::new(-s * 0.55, 0.3),
            ),
        ];
        if t > self.secs() {
            return None;
        }
        let i = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0);
        let (a, b) = (keys[i], keys[(i + 1).min(keys.len() - 1)]);
        let u = if b.0 > a.0 {
            ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let ease = u * u * (3.0 - 2.0 * u);
        // Through the release the hand sweeps early (ease out), rises
        // smoothly.
        let across = if i == 5 {
            1.0 - (1.0 - u) * (1.0 - u)
        } else {
            ease
        };
        let at = |p: Vec2, q: Vec2| {
            f.hip + Vec2::new(p.x + (q.x - p.x) * across, p.y + (q.y - p.y) * ease) * f.torso
        };
        let (bowl, other) = (at(a.1, b.1), at(a.2, b.2));
        Some(if self.right {
            [other, bowl]
        } else {
            [bowl, other]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::{HEAD_PIN, Lane};

    /// A body facing the camera (torso 250, hips at y 0, x `x`) with its
    /// wrists at `left` and `right` (relative to the hips; None hidden).
    fn body(x: f32, left: Option<Vec2>, right: Option<Vec2>) -> Body {
        let mut j = [[0.0f32; 3]; dadtainment_sdk::protocol::LANDMARKS];
        let mut set = |i: usize, p: Vec2| j[i] = [x + p.x, p.y, 0.99];
        set(lm::NOSE, Vec2::new(0.0, 360.0));
        set(lm::LEFT_SHOULDER, Vec2::new(-85.0, 250.0));
        set(lm::RIGHT_SHOULDER, Vec2::new(85.0, 250.0));
        set(lm::LEFT_HIP, Vec2::new(-55.0, 0.0));
        set(lm::RIGHT_HIP, Vec2::new(55.0, 0.0));
        set(lm::LEFT_ANKLE, Vec2::new(-65.0, -420.0));
        set(lm::RIGHT_ANKLE, Vec2::new(65.0, -420.0));
        if let Some(p) = left {
            set(lm::LEFT_WRIST, p);
        }
        if let Some(p) = right {
            set(lm::RIGHT_WRIST, p);
        }
        Body::from_joints(0, j)
    }

    /// Runs a track of (time, left wrist, right wrist) (torso lengths from
    /// the hips) through a swing at 30 frames a second, the phases seen
    /// and the delivery, if any.
    fn run(keys: &[(f32, Option<Vec2>, Option<Vec2>)]) -> (Vec<Phase>, Option<Delivery>) {
        let mut sw = Swing::default();
        let mut phases = vec![Phase::Idle];
        let end = keys.last().unwrap().0;
        let mut t = 0.0;
        while t <= end + 1e-4 {
            let i = keys.iter().rposition(|k| k.0 <= t).unwrap();
            let (a, b) = (keys[i], keys[(i + 1).min(keys.len() - 1)]);
            let u = if b.0 > a.0 {
                (t - a.0) / (b.0 - a.0)
            } else {
                0.0
            };
            let lerp = |p: Option<Vec2>, q: Option<Vec2>| match (p, q) {
                (Some(p), Some(q)) => Some((p + (q - p) * u) * 250.0),
                _ => None,
            };
            if let Some(d) = sw.update(t, &body(0.0, lerp(a.1, b.1), lerp(a.2, b.2)), LINE) {
                phases.push(sw.phase());
                return (phases, Some(d));
            }
            if phases.last() != Some(&sw.phase()) {
                phases.push(sw.phase());
            }
            t += 1.0 / 30.0;
        }
        (phases, None)
    }

    fn v(x: f32, y: f32) -> Option<Vec2> {
        Some(Vec2::new(x, y))
    }

    /// The tests' lane: its foul line's middle at screen x 0.
    const LINE: Line = Line {
        centre_x: 0.0,
        px: 560.0,
    };

    /// A delivery with the bowling hand on `side` (-1 left, 1 right),
    /// coming through `lean` sideways and sweeping `sweep` (torso lengths)
    /// through the release, `tempo` 1 an easy swing: about 9.5 torso
    /// lengths a second through the bottom, as an adult's ordinary swing
    /// measured on the phone (9 to 17).
    fn delivery(
        side: f32,
        lean: f32,
        sweep: f32,
        tempo: f32,
    ) -> Vec<(f32, Option<Vec2>, Option<Vec2>)> {
        let s = side;
        let hand = |b: Option<Vec2>, o: Option<Vec2>| if s > 0.0 { (o, b) } else { (b, o) };
        let k = |t: f32, b: Option<Vec2>, o: Option<Vec2>| {
            let (l, r) = hand(b, o);
            (t, l, r)
        };
        let (down, up) = (0.1 / tempo, 0.15 / tempo);
        vec![
            k(0.0, v(s * 0.3, -0.1), v(-s * 0.3, -0.1)),
            k(0.4, v(s * 0.06, 0.75), v(-s * 0.06, 0.75)),
            k(1.0, v(s * 0.06, 0.78), v(-s * 0.06, 0.78)),
            k(1.4, v(s * 0.3, -0.35), v(-s * 0.5, 0.15)),
            k(1.85, v(s * 0.36, 0.55), v(-s * 0.5, 0.2)),
            k(1.85 + down, v(s * 0.3 + lean, -0.4), v(-s * 0.5, 0.2)),
            k(
                1.85 + down + 0.04 / tempo,
                v(s * 0.3 + lean + sweep * 0.35, -0.1),
                v(-s * 0.5, 0.2),
            ),
            k(
                1.85 + down + up,
                v(s * 0.3 + lean + sweep, 1.2),
                v(-s * 0.5, 0.2),
            ),
            // The follow-through held a moment.
            k(
                1.85 + down + up + 0.3,
                v(s * 0.3 + lean + sweep * 1.1, 1.25),
                v(-s * 0.5, 0.2),
            ),
        ]
    }

    fn path_end(r: Release) -> f32 {
        let mut lane = Lane::default();
        lane.roll(r);
        while lane
            .ball
            .is_some_and(|b| !b.gone && b.pos.y < HEAD_PIN - 0.6)
        {
            lane.step(1.0 / 60.0);
        }
        lane.ball.unwrap().pos.x
    }

    #[test]
    fn a_delivery_goes_through_its_phases() {
        let (phases, d) = run(&delivery(1.0, 0.0, 0.0, 1.0));
        println!("{phases:?} {d:?}");
        assert_eq!(
            phases,
            [
                Phase::Idle,
                Phase::Cradle,
                Phase::Set,
                Phase::PushAway,
                Phase::Backswing,
                Phase::Forward,
                Phase::Released
            ]
        );
        let d = d.unwrap();
        assert_eq!(d.hand, Hand::Right);
        // Straight through: a straight ball, on the right of the lane (the
        // right hand comes through right of the hips).
        assert_eq!(d.release.axis, 0.0);
        assert!(d.release.angle.abs() < 0.01, "{}", d.release.angle);
        assert!(d.release.x > 0.03 && d.release.x < 0.2, "{}", d.release.x);
        assert!(
            d.release.speed > 5.5 && d.release.speed < 9.0,
            "{}",
            d.release.speed
        );
        // Laid down right under where the ball left the hand, as drawn.
        let (at, _) = run_released(&delivery(1.0, 0.0, 0.0, 1.0));
        assert!(
            (LINE.centre_x + d.release.x * LINE.px - at.x).abs() < 0.5,
            "{} vs {}",
            d.release.x * LINE.px,
            at.x
        );
    }

    /// Where the ball was when it left the hand (screen), for a track.
    fn run_released(keys: &[(f32, Option<Vec2>, Option<Vec2>)]) -> (Vec2, f32) {
        let mut sw = Swing::default();
        let mut t = 0.0;
        while t <= keys.last().unwrap().0 + 1e-4 {
            let i = keys.iter().rposition(|k| k.0 <= t).unwrap();
            let (a, b) = (keys[i], keys[(i + 1).min(keys.len() - 1)]);
            let u = if b.0 > a.0 {
                (t - a.0) / (b.0 - a.0)
            } else {
                0.0
            };
            let lerp =
                |p: Option<Vec2>, q: Option<Vec2>| p.zip(q).map(|(p, q)| (p + (q - p) * u) * 250.0);
            if sw
                .update(t, &body(0.0, lerp(a.1, b.1), lerp(a.2, b.2)), LINE)
                .is_some()
            {
                return sw.released_at().unwrap();
            }
            t += 1.0 / 30.0;
        }
        panic!("no delivery");
    }

    /// The real releases logged on the phone (2026-10-31, an adult alone,
    /// ordinary swings meant straight): (swing, lean, sweep). Each rolls at
    /// 5.5 to 9 m/s, straight off the hand (no launch angle), hooking a
    /// little at most; none of them heads for the gutter.
    #[test]
    fn real_swings_roll_true() {
        let logged = [
            (14.47, 0.70, -5.02),
            (10.77, 0.26, -0.07),
            (11.70, 0.50, -2.41),
            (10.74, 0.18, -2.16),
            (9.44, -1.08, 2.18),
            (16.58, -0.42, 0.94),
        ];
        for (swing, lean, sweep) in logged {
            let r = Release {
                x: 0.1,
                ..roll(swing, lean, sweep)
            };
            let hook = path_end(r) - r.x;
            println!(
                "swing {swing:.2} lean {lean:.2} sweep {sweep:.2}: {:.1} m/s, angle {:.4}, {:.0} rad/s, axis {:.2}: {hook:.3} m by the pins",
                r.speed, r.angle, r.revs, r.axis
            );
            assert!((5.5..=9.0).contains(&r.speed), "{}", r.speed);
            assert_eq!(r.angle, 0.0);
            assert!(r.axis.abs() <= 0.25, "{}", r.axis);
            assert!(hook.abs() < 0.12, "{hook}");
        }
        // The speed: 8 a second rolls 5.5 m/s, 17 rolls 9, a child's slower
        // swing slower but never too slow to reach the pins.
        assert!((roll(8.0, 0.0, 0.0).speed - 5.5).abs() < 1e-4);
        assert!((roll(17.0, 0.0, 0.0).speed - 9.0).abs() < 1e-4);
        assert_eq!(roll(25.0, 0.0, 0.0).speed, 9.0);
        assert_eq!(roll(3.0, 0.0, 0.0).speed, SPEED_FLOOR);
        let mut lane = Lane::default();
        lane.roll(Release {
            x: 0.0,
            ..roll(0.0, 0.0, 0.0)
        });
        while lane.ball.is_some_and(|b| !b.gone) {
            lane.step(1.0 / 60.0);
        }
        assert!(lane.knocked() > 0);
    }

    /// The hook from the sweep, across the speeds people swing: an
    /// ordinary swing (under the dead zone) rolls straight, a deliberate
    /// sweep across the body hooks into the pocket's few boards, and no
    /// sweep hooks a ball across the lane.
    #[test]
    fn hooks_stay_in_the_lane() {
        for swing in [5.0, 8.0, 12.0, 17.0] {
            let row: Vec<String> = [0.0, 1.5, 2.5, 3.5, 5.0, 7.0, 9.0, 14.0]
                .iter()
                .map(|&sweep| {
                    let r = Release {
                        x: 0.15,
                        ..roll(swing, 0.0, -sweep)
                    };
                    let hook = r.x - path_end(r);
                    if sweep <= SWEEP_DEAD {
                        assert_eq!(hook.abs(), 0.0);
                    }
                    format!("{sweep}: {hook:.2}")
                })
                .collect();
            for h in &row {
                let hook: f32 = h.split(": ").nth(1).unwrap().parse().unwrap();
                assert!(hook < 0.4, "swing {swing}: {}", row.join(", "));
            }
            println!(
                "swing {swing} ({:.1} m/s): hook by the pins (m) for sweeps {}",
                roll(swing, 0.0, 0.0).speed,
                row.join(", ")
            );
        }
        // A deliberate sweep at an ordinary speed reaches the pocket from
        // a right-hander's spot.
        let r = Release {
            x: 0.2,
            ..roll(11.0, 0.0, -7.0)
        };
        let hook = r.x - path_end(r);
        assert!(hook > 0.08, "{hook}");
    }

    #[test]
    fn the_hand_that_leaves_bowls() {
        let (_, d) = run(&delivery(-1.0, 0.0, 0.0, 1.0));
        let d = d.unwrap();
        assert_eq!(d.hand, Hand::Left);
        assert!(d.release.x < -0.03, "{}", d.release.x);
    }

    /// The same swing, the same roll.
    #[test]
    fn same_swing_same_roll() {
        let a = run(&delivery(1.0, 0.1, -0.5, 1.1)).1.unwrap().release;
        let b = run(&delivery(1.0, 0.1, -0.5, 1.1)).1.unwrap().release;
        assert_eq!(a, b);
        assert_eq!(path_end(a), path_end(b));
    }

    /// A sweep across the body hooks the ball: left for a right-hander,
    /// right for a left-hander; sweeping out hooks it the other way.
    #[test]
    fn the_sweep_sets_the_hook() {
        for (side, sweep, hooks) in [
            (1.0, -2.5, -1.0),
            (-1.0, 2.5, 1.0),
            (1.0, 2.5, 1.0),
            (-1.0, -2.5, -1.0),
        ] {
            let d = run(&delivery(side, 0.0, sweep, 1.0)).1.unwrap();
            let r = d.release;
            let moved = path_end(r) - r.x;
            println!(
                "hand {side} sweep {sweep}: read {:.2}, axis {:.2}, revs {:.1}, hooks {moved:.3} m",
                d.sweep, r.axis, r.revs
            );
            assert_eq!(r.axis.signum(), hooks);
            assert!(moved * hooks > 0.08, "{moved}");
        }
        // A little sideways through the release (an ordinary swing): no
        // hook.
        let d = run(&delivery(1.0, 0.0, -0.2, 1.0)).1.unwrap();
        println!("ordinary: read {:.2}, axis {:.2}", d.sweep, d.release.axis);
        assert_eq!(d.release.axis, 0.0);
    }

    /// Faster arms roll faster balls.
    #[test]
    fn a_brisker_swing_rolls_faster() {
        let easy = run(&delivery(1.0, 0.0, 0.0, 0.8)).1.unwrap();
        let brisk = run(&delivery(1.0, 0.0, 0.0, 1.4)).1.unwrap();
        println!(
            "swing {:.2} -> {:.2} m/s, {:.2} -> {:.2} m/s",
            easy.swing, easy.release.speed, brisk.swing, brisk.release.speed
        );
        assert!(brisk.release.speed > easy.release.speed + 0.5);
    }

    /// An ordinary swing, a little across, rolls straight off the hand;
    /// swinging deliberately across aims the ball that way, a little: at
    /// most about 0.25 m off by the head pin.
    #[test]
    fn the_lean_aims() {
        let plain = run(&delivery(1.0, 0.5, 0.0, 1.0)).1.unwrap();
        println!(
            "ordinary lean {:.2}: angle {:.4}",
            plain.lean, plain.release.angle
        );
        assert_eq!(plain.release.angle, 0.0);
        let l = run(&delivery(1.0, -2.0, 0.0, 1.0)).1.unwrap();
        let r = run(&delivery(1.0, 2.0, 0.0, 1.0)).1.unwrap();
        println!(
            "lean left {:.2}: {:.4}, right {:.2}: {:.4}",
            l.lean, l.release.angle, r.lean, r.release.angle
        );
        assert!(l.release.angle < -0.002 && r.release.angle > 0.002);
        for lean in [-9.0, 9.0] {
            let a = roll(10.0, lean, 0.0).angle;
            assert!((a.tan() * HEAD_PIN).abs() <= 0.25, "{a}");
        }
    }

    /// Granny style: both hands together through the swing.
    #[test]
    fn both_hands_together_bowl() {
        let mut keys = delivery(1.0, 0.0, 0.0, 1.0);
        for k in keys.iter_mut().skip(3) {
            let p = k.2.unwrap();
            k.1 = Some(p - Vec2::new(0.12, 0.0));
            k.2 = Some(p + Vec2::new(0.12, 0.0));
        }
        let (phases, d) = run(&keys);
        println!("{phases:?}");
        assert_eq!(d.unwrap().hand, Hand::Both);
    }

    /// The hand going out of sight behind the body in the backswing.
    #[test]
    fn a_hidden_backswing_still_bowls() {
        let mut keys = delivery(1.0, 0.0, 0.0, 1.0);
        keys.insert(4, (1.5, v(-0.5, 0.15), None));
        keys[5].2 = None;
        keys.insert(6, (2.15, v(-0.5, 0.2), v(0.3, 0.1)));
        let (phases, d) = run(&keys);
        println!("{phases:?}");
        assert!(d.is_some());
    }

    /// Waving, raising a hand, and swinging an arm without picking the
    /// ball up never bowl; nor does dropping the hands after picking it up.
    #[test]
    fn casual_moves_never_bowl() {
        // A wave: the hand up high, side to side.
        let mut wave = vec![(0.0, v(-0.3, -0.1), v(0.3, -0.1))];
        for k in 0..12 {
            wave.push((
                0.4 + k as f32 * 0.25,
                v(-0.3, -0.1),
                v(if k % 2 == 0 { 0.2 } else { 0.7 }, 1.3),
            ));
        }
        assert!(run(&wave).1.is_none());
        // The old swing: the hand low by the hip, then up fast in front.
        let old = [
            (0.0, v(-0.3, -0.1), v(0.3, -0.3)),
            (0.5, v(-0.3, -0.1), v(0.3, -0.3)),
            (0.8, v(-0.3, -0.1), v(0.3, 0.9)),
            (1.4, v(-0.3, -0.1), v(0.3, 0.9)),
        ];
        assert!(run(&old).1.is_none());
        // Arm swinging back and forth by the side, never cradled.
        let mut swingy = vec![];
        for k in 0..10 {
            swingy.push((
                k as f32 * 0.3,
                v(-0.3, -0.1),
                v(0.3, if k % 2 == 0 { -0.35 } else { 0.4 }),
            ));
        }
        assert!(run(&swingy).1.is_none());
        // Picked up, then a wave with one hand (up, not down into a swing).
        let mut up = vec![
            (0.0, v(-0.3, -0.1), v(0.3, -0.1)),
            (0.4, v(-0.06, 0.75), v(0.06, 0.75)),
            (1.0, v(-0.06, 0.75), v(0.06, 0.75)),
        ];
        for k in 0..8 {
            up.push((
                1.3 + k as f32 * 0.25,
                v(-0.06, 0.75),
                v(if k % 2 == 0 { 0.3 } else { 0.8 }, 1.4),
            ));
        }
        assert!(run(&up).1.is_none());
        // Picked up, then both hands dropped to the sides and left there.
        let rest = [
            (0.0, v(-0.3, -0.1), v(0.3, -0.1)),
            (0.4, v(-0.06, 0.75), v(0.06, 0.75)),
            (1.0, v(-0.06, 0.75), v(0.06, 0.75)),
            (1.4, v(-0.35, -0.3), v(0.35, -0.3)),
            (4.0, v(-0.35, -0.3), v(0.35, -0.3)),
        ];
        assert!(run(&rest).1.is_none());
    }

    /// The bots' deliveries read as deliveries, varied.
    #[test]
    fn bot_deliveries_bowl() {
        let mut seed = 7u32;
        let mut r = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) as f32 / 65536.0
        };
        let mut boards = Vec::new();
        for _ in 0..12 {
            let plan = BotPlan::random(&mut r);
            let mut sw = Swing::default();
            let mut got = None;
            let mut t = 0.0;
            let mut b = body(-480.0, None, None);
            while t < plan.secs() && got.is_none() {
                let [l, rr] = plan.hands(t, &b).unwrap();
                let hip = Vec2::new(-480.0, 0.0);
                b = body(-480.0, Some(l - hip), Some(rr - hip));
                got = sw.update(
                    t,
                    &b,
                    Line {
                        centre_x: -486.0,
                        px: 560.0,
                    },
                );
                t += 1.0 / 30.0;
            }
            let d = got.unwrap_or_else(|| panic!("{plan:?} stuck in {:?}", sw.phase()));
            println!(
                "{plan:?}\n  -> swing {:.1}, lean {:.2}, sweep {:.2}: {:?}",
                d.swing, d.lean, d.sweep, d.release
            );
            boards.push(d.release.x);
            // Swung like people do (9 to 17 a second on the phone).
            assert!((6.0..20.0).contains(&d.swing), "{}", d.swing);
        }
        assert!(boards.iter().any(|&x| x > 0.05) && boards.iter().any(|&x| x < -0.05));
    }

    // ---- the aim: turning to attack the pins at an angle ------------------------

    use crate::testkit::{Noise, body as pose_of, person};

    /// A bowler on the phone's camera (a torso of 190, jittering 0.02 to
    /// 0.07 of it a frame), at 30 frames a second: facing the TV a second
    /// as the game starts, then for a ball turned `pickup` degrees (to their
    /// right +) as they pick it up, `held` while they hold it, then their
    /// body twisting every which way through the swing. The heading kept.
    fn aim_for(pickup: f32, held: f32, seed: u64) -> f32 {
        let mut n = Noise(seed);
        let dt = 1.0 / 30.0;
        let pose = |deg: f32, n: &mut Noise| pose_of(person(0.0, deg, [None, None], Some(n)));
        let mut aim = Aim::default();
        for _ in 0..30 {
            aim.update(&pose(0.0, &mut n), dt, Phase::Idle);
        }
        aim.new_ball();
        for i in 1..=15 {
            aim.update(&pose(pickup * i as f32 / 15.0, &mut n), dt, Phase::Idle);
        }
        for _ in 0..10 {
            aim.update(&pose(pickup, &mut n), dt, Phase::Cradle);
        }
        for i in 1..=12 {
            aim.update(
                &pose(pickup + (held - pickup) * i as f32 / 12.0, &mut n),
                dt,
                Phase::Set,
            );
        }
        // Aiming a moment before the swing.
        for _ in 0..20 {
            aim.update(&pose(held, &mut n), dt, Phase::Set);
        }
        let kept = aim.heading();
        for phase in [Phase::PushAway, Phase::Backswing, Phase::Forward] {
            for _ in 0..10 {
                let twist = held + n.gauss(20.0);
                assert_eq!(
                    aim.update(&pose(twist, &mut n), dt, phase),
                    kept,
                    "the swing moved the aim"
                );
            }
        }
        assert!(aim.locked());
        kept
    }

    /// Turning aims: the way they turn, more for more, either turned as
    /// they pick the ball up or turning while they hold it; facing the TV
    /// it's straight.
    #[test]
    fn turning_aims_the_ball() {
        for seed in 1..=3 {
            for (pickup, held) in [(0.0, 1.0), (1.0, 1.0)] {
                let mut last = 0.0;
                for d in [15.0f32, 20.0, 30.0, 45.0] {
                    let (r, l) = (
                        aim_for(pickup * d, d, seed),
                        aim_for(-pickup * d, -d * held, seed + 10),
                    );
                    println!(
                        "seed {seed}, turned {d} deg ({}): heading {r:.4} / {l:.4} rad",
                        if pickup == 0.0 {
                            "while holding"
                        } else {
                            "picking it up"
                        }
                    );
                    assert!(r > last - 0.002 && r > 0.0, "{d}: {r} after {last}");
                    assert!(l < 0.0, "{d}: {l}");
                    last = r;
                }
                assert!(
                    last > 0.6 * HEADING_PER_TURN,
                    "a big turn aims well across: {last}"
                );
            }
            let straight = aim_for(0.0, 0.0, seed);
            assert!(
                straight.abs() < 0.002,
                "facing the TV aims straight: {straight}"
            );
        }
    }

    /// Where a release ends up by the pins, and how many it knocks down.
    fn rolled(r: Release) -> (f32, u8) {
        let end = path_end(r);
        let mut lane = Lane::default();
        lane.roll(r);
        while lane.ball.is_some_and(|b| !b.gone) {
            lane.step(1.0 / 60.0);
        }
        (end, lane.knocked())
    }

    /// From the left of the lane, turned about 20 degrees to the right, a
    /// straight ball (no hook) heads across for the pocket and carries
    /// pins; facing straight it runs down its own board; however far they
    /// turn, it still reaches the pins (clamped), and the same release
    /// always rolls the same.
    #[test]
    fn an_angled_ball_attacks_the_pocket() {
        let ball = |x: f32, heading: f32| Release {
            x,
            angle: reach(x, heading),
            ..roll(11.0, 0.0, 0.0)
        };
        let mut ends = Vec::new();
        for seed in 1..=8 {
            let turned = aim_for(0.0, 20.0, seed);
            let (end, pins) = rolled(ball(-0.3, turned));
            println!(
                "from -0.30 turned 20 deg ({turned:.4} rad): {end:.3} m by the pins, {pins} pins"
            );
            assert!((-0.15..0.3).contains(&end), "{end}");
            ends.push((end, pins));
        }
        let pocket = ends
            .iter()
            .filter(|(end, pins)| (-0.05..0.2).contains(end) && *pins >= 5)
            .count();
        assert!(pocket >= 5, "{ends:?}");
        let turned = aim_for(0.0, 20.0, 1);
        let (straight, _) = rolled(ball(-0.3, aim_for(0.0, 0.0, 4)));
        assert!((straight + 0.3).abs() < 0.05, "{straight}");
        // The other way, from the right.
        let (end, _) = rolled(ball(0.3, aim_for(0.0, -20.0, 5)));
        assert!((-0.2..0.08).contains(&end), "{end}");
        // Turned right round from the very edge: across, still among the
        // pins.
        for (x, d) in [(-BOARD_MAX, 60.0), (BOARD_MAX, -60.0), (0.0, 60.0)] {
            let r = ball(x, aim_for(d, d, 6));
            let (end, pins) = rolled(r);
            println!(
                "from {x:.2} turned {d} deg: angle {:.4}, {end:.3} m by the pins, {pins} pins",
                r.angle
            );
            assert!(end.abs() <= PIN_REACH + 0.01, "{end}");
            assert!(pins > 0, "from {x} turned {d}: no pins");
        }
        // Turned away from the pins at the edge: straight down, not into
        // the gutter.
        assert_eq!(reach(BOARD_MAX, 0.05), 0.0);
        assert_eq!(reach(-BOARD_MAX, -0.05), 0.0);
        let r = ball(-0.3, turned);
        assert_eq!(rolled(r), rolled(r));
    }
}
