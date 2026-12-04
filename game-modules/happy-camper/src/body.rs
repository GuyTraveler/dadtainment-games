//! Reading the players' bodies into Happy Camper's moves, one clear move
//! per action, on top of Holiday Cheer's reader (the SDK's
//! `Recognizer` and `Turning`, the smoothed hands):
//!
//! | Move | Read as | Used for |
//! |---|---|---|
//! | Body turn | the SDK's `Turning` (calibrated at the count-in) | steering the canoe |
//! | Paddle stroke | both hands sweep down together on one side (a one-handed or messy sweep counts smaller) | the canoe's surge; one side nudges it the other way |
//! | Axe swing | both hands up over the head, then down fast in front | chopping (bite, then split) |
//! | Rod strike | a short, quick scrape down, low in front | lighting the tinder |
//! | Place | a hand dips low and holds (reaching in, letting go) | feeding kindling |
//! | Stick height | where the hands are held: low and out to the fire, back to the chest to pull back | toasting |
//! | Turning the stick | busy hands (small circles, a wrist roll) | toasting evenly |
//!
//! Every measure is in the player's own torso lengths (TL) from the middle
//! of the shoulders (x to the screen's right, y up), so a small child and a
//! grown-up play alike. Nothing here is aimed at the fire: at the fire the
//! moves stay low (house rule).

use dadtainment_sdk::gestures::{Gesture, Recognizer};
use dadtainment_sdk::{Body, Turning, Vec2};

/// Marching in place (the hike): Lost Temple's stepping reader, shared
/// as it is (the same file), tested there on the playtest traces.
#[path = "../../lost-temple/src/gesture.rs"]
#[allow(dead_code)]
mod march;

/// One player's moves this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moves {
    /// A body is being read.
    pub present: bool,
    /// The body's turn, -1..1 (+ to the player's right: the screen's right).
    pub turn: f32,
    /// A paddle stroke this frame: (side, power): side -1 the screen's
    /// left, +1 its right; power 0.4..1.
    pub stroke: Option<(f32, f32)>,
    /// Both hands up over the head (an axe wound up).
    pub raised: bool,
    /// An axe swing came down this frame.
    pub chop: bool,
    /// A rod strike (a quick scrape down, low) this frame.
    pub strike: bool,
    /// A hand dipped low and held: a stick placed.
    pub place: bool,
    /// The hands' middle (TL), if seen.
    pub mid: Option<Vec2>,
    /// The hands (0 the player's left), TL.
    pub hands: [Option<Vec2>; 2],
    /// Busy hands (0..1): turning the stick, any arm movement.
    pub roll: f32,
    /// Squatting (held).
    pub crouch: bool,
    /// A cast this frame (a hand wound up by the head, flung forward and
    /// down), with its power 0.4..1.
    pub cast: Option<f32>,
    /// The hands lifted quickly together (striking a bite).
    pub lift: bool,
    /// Marching in place: 0 standing .. 0.8 a steady march .. ~1.1.
    pub walk: f32,
    /// Ducking (the shoulders dropped).
    pub duck: bool,
    /// Both hands up at the face (binoculars).
    pub binoculars: bool,
    /// A knee lifted high (a high step over a log, onto a stone).
    pub knee_up: bool,
}

/// A knee counts as lifted within this many torso lengths below the hips
/// (standing, the knees are about 0.75 TL below).
const KNEE_UP: f32 = 0.42;

/// Each hand's recent smoothed positions.
#[derive(Clone, Debug, Default)]
struct Arm {
    hist: Vec<(f32, Vec2)>,
    smooth: Option<Vec2>,
}

const TAU_HAND: f32 = 0.06;

impl Arm {
    fn push(&mut self, t: f32, p: Option<Vec2>, dt: f32) {
        match p {
            Some(p) => {
                let k = 1.0 - (-dt / TAU_HAND).exp();
                let s = self.smooth.map_or(p, |s| s + (p - s) * k);
                self.smooth = Some(s);
                self.hist.push((t, s));
            }
            None => self.smooth = None,
        }
        while self.hist.first().is_some_and(|h| t - h.0 > 1.2) {
            self.hist.remove(0);
        }
    }

    /// The highest y over the last `look` s, when it was, and the fastest
    /// fall (TL/s) since.
    fn fall(&self, t: f32, look: f32) -> Option<(f32, f32, f32)> {
        self.fall_since(t, look, f32::MIN)
    }

    /// `fall`, counting only what came after `since` (a move already read).
    fn fall_since(&self, t: f32, look: f32, since: f32) -> Option<(f32, f32, f32)> {
        let recent: Vec<&(f32, Vec2)> = self
            .hist
            .iter()
            .filter(|h| t - h.0 <= look && h.0 > since)
            .collect();
        let now = recent.last()?.1.y;
        let (mut top, mut top_t) = (f32::MIN, t);
        for h in &recent {
            if h.1.y >= top {
                top = h.1.y;
                top_t = h.0;
            }
        }
        let mut speed = 0.0f32;
        for w in recent.windows(2) {
            if w[1].0 > w[0].0 && w[0].0 >= top_t {
                speed = speed.max((w[0].1.y - w[1].1.y) / (w[1].0 - w[0].0));
            }
        }
        Some((top - now, speed, top))
    }

    fn at(&self, t: f32) -> Option<Vec2> {
        self.hist.iter().rev().find(|h| h.0 <= t).map(|h| h.1)
    }
}

/// Paddle strokes: the hands' middle falls at least this far (TL) within
/// STROKE_LOOK s at STROKE_SPEED TL/s, ending at least STROKE_SIDE out
/// to one side; strokes at least STROKE_GAP s apart. One hand alone
/// falling ONE_DROP counts as a smaller stroke (power ONE_POWER).
const STROKE_DROP: f32 = 0.42;
const STROKE_LOOK: f32 = 0.65;
const STROKE_SPEED: f32 = 0.9;
const STROKE_SIDE: f32 = 0.12;
const STROKE_GAP: f32 = 0.38;
const ONE_DROP: f32 = 0.45;
const ONE_POWER: f32 = 0.55;
/// The axe: both hands (or the one seen) over RAISED_Y, then within
/// CHOP_LOOK s down below CHOP_END, a fall of CHOP_DROP at CHOP_SPEED.
const RAISED_Y: f32 = 0.22;
const CHOP_LOOK: f32 = 1.1;
const CHOP_END: f32 = -0.1;
const CHOP_DROP: f32 = 0.55;
const CHOP_SPEED: f32 = 1.8;
const CHOP_GAP: f32 = 0.55;
/// The rod: a hand low in front scrapes down STRIKE_DROP within
/// STRIKE_LOOK s at STRIKE_SPEED, starting below STRIKE_TOP; STRIKE_GAP
/// apart.
const STRIKE_DROP: f32 = 0.2;
const STRIKE_LOOK: f32 = 0.3;
const STRIKE_SPEED: f32 = 0.9;
const STRIKE_TOP: f32 = 0.25;
const STRIKE_GAP: f32 = 0.42;
/// Placing: a hand from above PLACE_FROM dips below PLACE_TO and holds
/// PLACE_HOLD s; PLACE_GAP apart.
const PLACE_FROM: f32 = -0.4;
const PLACE_TO: f32 = -0.55;
const PLACE_HOLD: f32 = 0.25;
const PLACE_GAP: f32 = 0.9;

/// Casting: a hand up past CAST_TOP falls CAST_DROP within CAST_LOOK s
/// at CAST_SPEED; CAST_GAP apart. A lift: the hands rise LIFT_RISE in
/// 0.4 s.
const CAST_TOP: f32 = 0.12;
const CAST_DROP: f32 = 0.5;
const CAST_LOOK: f32 = 0.4;
const CAST_SPEED: f32 = 1.5;
const CAST_GAP: f32 = 1.0;
const LIFT_RISE: f32 = 0.35;

/// Busy hands: speed over this floor (TL/s) up to FLOOR + SPAN.
const ROLL_FLOOR: f32 = 0.35;
const ROLL_SPAN: f32 = 1.2;
const ROLL_LOOK: f32 = 0.25;

/// One player's reader.
#[derive(Clone, Debug)]
pub struct Reader {
    rec: Recognizer,
    turning: Turning,
    arms: [Arm; 2],
    mid: Arm,
    t: f32,
    last_stroke: f32,
    raised_at: f32,
    last_chop: f32,
    last_strike: f32,
    last_place: f32,
    dipped: [Option<f32>; 2],
    armed: [bool; 2],
    roll: f32,
    last_cast: f32,
    last_lift: f32,
    steps: march::Reader,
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
            mid: Arm::default(),
            t: 0.0,
            last_stroke: -10.0,
            raised_at: -10.0,
            last_chop: -10.0,
            last_strike: -10.0,
            last_place: -10.0,
            dipped: [None; 2],
            armed: [false; 2],
            roll: 0.0,
            last_cast: -10.0,
            last_lift: -10.0,
            steps: march::Reader::default(),
        }
    }

    /// A new player in the seat.
    pub fn reset(&mut self) {
        let mut r = Reader::new();
        r.rec = self.rec.clone();
        r.rec.reset();
        *self = r;
    }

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
        if let Some(b) = body {
            self.steps.update(b, dt);
        }
        m.walk = self.steps.drive;
        m.duck = self.steps.duck;
        // A knee lifted high (stepping over something): a knee up near the
        // hips' height, in torso lengths.
        if let Some(b) = body {
            use dadtainment_sdk::landmark as lm;
            if let (Some(ls), Some(rs), Some(lh), Some(rh)) = (
                b.joint(lm::LEFT_SHOULDER),
                b.joint(lm::RIGHT_SHOULDER),
                b.joint(lm::LEFT_HIP),
                b.joint(lm::RIGHT_HIP),
            ) {
                let hip = (lh + rh) * 0.5;
                let tl = ((ls + rs) * 0.5).distance(hip).max(1.0);
                for kn in [lm::LEFT_KNEE, lm::RIGHT_KNEE] {
                    if let Some(k) = b.joint(kn) {
                        if (k.y - hip.y) / tl > -KNEE_UP {
                            m.knee_up = true;
                        }
                    }
                }
            }
        }
        // Binoculars: both hands up at the face, close together.
        if let (Some(a), Some(b)) = (r.hands[0], r.hands[1]) {
            m.binoculars =
                a.y > 0.15 && b.y > 0.15 && a.y < 0.85 && b.y < 0.85 && a.distance(b) < 0.45;
        }
        if !r.tracked {
            self.roll *= (-dt / 0.3).exp();
            m.roll = self.roll;
            for a in &mut self.arms {
                a.push(t, None, dt);
            }
            self.mid.push(t, None, dt);
            return m;
        }
        m.crouch = r.active(Gesture::Squat);
        for k in 0..2 {
            self.arms[k].push(t, r.hands[k], dt);
        }
        let mid = match (self.arms[0].smooth, self.arms[1].smooth) {
            (Some(a), Some(b)) => Some((a + b) * 0.5),
            (a, b) => a.or(b),
        };
        self.mid.push(t, mid, dt);
        m.mid = mid;
        let both = self.arms[0].smooth.is_some() && self.arms[1].smooth.is_some();

        // Paddle strokes.
        if t - self.last_stroke > STROKE_GAP {
            let since = self.last_stroke;
            if let (Some((drop, speed, _)), Some(now)) =
                (self.mid.fall_since(t, STROKE_LOOK, since), mid)
            {
                let same_side = match (self.arms[0].smooth, self.arms[1].smooth) {
                    (Some(a), Some(b)) => a.x.signum() == b.x.signum() || (a.x - b.x).abs() < 0.35,
                    _ => true,
                };
                if both
                    && drop > STROKE_DROP
                    && speed > STROKE_SPEED
                    && now.x.abs() > STROKE_SIDE
                    && same_side
                {
                    m.stroke = Some((
                        now.x.signum(),
                        (0.6 + (drop - STROKE_DROP) * 0.8).clamp(0.6, 1.0),
                    ));
                }
            }
            if m.stroke.is_none() {
                // Any arm's sweep down still paddles a little.
                for (k, a) in self.arms.iter().enumerate() {
                    // (Only a truly one-handed sweep: with both hands coming
                    // down, the two-handed stroke reads it a moment later.)
                    let other = self.arms[1 - k]
                        .fall_since(t, STROKE_LOOK, since)
                        .map_or(0.0, |f| f.0);
                    if let (Some((drop, speed, _)), Some(now)) =
                        (a.fall_since(t, STROKE_LOOK, since), a.smooth)
                    {
                        if drop > ONE_DROP && speed > STROKE_SPEED && other < 0.25 {
                            let side = if now.x.abs() > 0.05 {
                                now.x.signum()
                            } else {
                                0.0
                            };
                            m.stroke = Some((side, ONE_POWER));
                            break;
                        }
                    }
                }
            }
            if m.stroke.is_some() {
                // (A sweep is one stroke: the next counts only what follows.)
                self.last_stroke = t;
            }
        }

        // The axe: wound up over the head, then down.
        let up = match (self.arms[0].smooth, self.arms[1].smooth) {
            (Some(a), Some(b)) => a.y > RAISED_Y && b.y > RAISED_Y,
            (Some(a), None) | (None, Some(a)) => a.y > RAISED_Y + 0.1,
            _ => false,
        };
        if up {
            self.raised_at = t;
        }
        m.raised = up;
        if t - self.last_chop > CHOP_GAP && t - self.raised_at < CHOP_LOOK && !up {
            if let (Some((drop, speed, _)), Some(now)) = (self.mid.fall(t, CHOP_LOOK), mid) {
                if now.y < CHOP_END && drop > CHOP_DROP && speed > CHOP_SPEED {
                    m.chop = true;
                    self.last_chop = t;
                    self.raised_at = -10.0;
                }
            }
        }

        // The rod: a quick short scrape down, low in front, with the hands
        // together (one holds the rod, the other scrapes past it); a hand
        // alone out at the side, or both far apart, is no strike.
        let together = match (self.arms[0].smooth, self.arms[1].smooth) {
            (Some(a), Some(b)) => a.distance(b) < 0.65,
            _ => true,
        };
        if t - self.last_strike > STRIKE_GAP && together {
            for a in &self.arms {
                if let (Some((drop, speed, top)), Some(_)) = (a.fall(t, STRIKE_LOOK), a.smooth) {
                    if drop > STRIKE_DROP && speed > STRIKE_SPEED && top < STRIKE_TOP {
                        m.strike = true;
                        self.last_strike = t;
                        break;
                    }
                }
            }
        }

        // Placing: a hand from the belly dips low and holds.
        for k in 0..2 {
            let Some(h) = self.arms[k].smooth else {
                self.dipped[k] = None;
                continue;
            };
            if h.y > PLACE_FROM {
                self.armed[k] = true;
                self.dipped[k] = None;
            } else if h.y < PLACE_TO && self.armed[k] {
                let still = self.arms[k]
                    .at(t - 0.15)
                    .is_none_or(|p| p.distance(h) < 0.12);
                match self.dipped[k] {
                    None => self.dipped[k] = Some(t),
                    Some(since)
                        if still && t - since >= PLACE_HOLD && t - self.last_place > PLACE_GAP =>
                    {
                        m.place = true;
                        self.last_place = t;
                        self.armed[k] = false;
                        self.dipped[k] = None;
                    }
                    _ => {}
                }
            }
        }

        // A cast: a hand up by the head flung down fast.
        if t - self.last_cast > CAST_GAP {
            for a in &self.arms {
                if let (Some((drop, speed, top)), Some(now)) = (a.fall(t, CAST_LOOK), a.smooth) {
                    if top > CAST_TOP
                        && drop > CAST_DROP
                        && speed > CAST_SPEED
                        && now.y < top - CAST_DROP
                    {
                        m.cast = Some((speed / 4.0).clamp(0.4, 1.0));
                        self.last_cast = t;
                        break;
                    }
                }
            }
        }
        // A lift: the hands' middle rising quickly.
        if t - self.last_lift > 0.8 {
            if let (Some(now), Some(then)) = (mid, self.mid.at(t - 0.4)) {
                if now.y - then.y > LIFT_RISE {
                    m.lift = true;
                    self.last_lift = t;
                }
            }
        }

        // Busy hands.
        let mut speed = 0.0f32;
        let mut n = 0.0f32;
        for a in &self.arms {
            if let (Some(now), Some(then)) = (a.smooth, a.at(t - ROLL_LOOK)) {
                speed += now.distance(then) / ROLL_LOOK;
                n += 1.0;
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
        let k = 1.0 - (-dt / if want > self.roll { 0.2 } else { 0.45 }).exp();
        self.roll += (want - self.roll) * k;
        m.roll = self.roll;
        m
    }
}

/// Tests' bodies: a standing figure whose wrists go where a script says
/// (TL from the middle of the shoulders), at phone scale, with keypoint
/// jitter and the core's light smoothing (Holiday Cheer's).
#[cfg(test)]
pub mod testkit {
    use crate::common::Rng;
    use dadtainment_sdk::{Body, Vec2, landmark as lm};

    pub struct Poser {
        rng: Rng,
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

        /// The body with these wrists (TL), the shoulders `drop` TL lower.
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

    /// A smooth path through key poses: (time, [left, right]).
    pub fn path(keys: &[(f32, [Vec2; 2])], t: f32) -> [Vec2; 2] {
        if t <= keys[0].0 {
            return keys[0].1;
        }
        for w in keys.windows(2) {
            if t <= w[1].0 {
                let k = (t - w[0].0) / (w[1].0 - w[0].0);
                let k = k * k * (3.0 - 2.0 * k);
                return [w[0].1[0].lerp(w[1].1[0], k), w[0].1[1].lerp(w[1].1[1], k)];
            }
        }
        keys[keys.len() - 1].1
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::*;
    use super::*;

    const FPS: f32 = 30.0;
    const REST: [Vec2; 2] = [Vec2::new(-0.35, -0.95), Vec2::new(0.35, -0.95)];

    /// Plays a scripted motion through a reader (each size and jitter),
    /// returning how many of the takes `hit` was true for.
    fn rate(keys: &[(f32, [Vec2; 2])], len: f32, hit: impl Fn(&[Moves]) -> bool) -> f32 {
        let mut ok = 0;
        let mut n = 0;
        for (i, torso) in [40.0f32, 55.0, 75.0, 110.0].into_iter().enumerate() {
            for jit in [1.0f32, 2.0, 3.0] {
                for seed in 0..3u64 {
                    let mut p = Poser::new(seed * 31 + i as u64 * 7 + jit as u64, torso, jit);
                    let mut r = Reader::new();
                    let mut out = Vec::new();
                    let mut t = 0.0;
                    // A calm second first (the count-in).
                    while t < len + 1.0 {
                        let w = path(keys, (t - 1.0).max(0.0));
                        let b = p.pose(w, 0.0);
                        let m = r.read(Some(&b), 1.0 / FPS);
                        if t >= 1.0 {
                            out.push(m);
                        }
                        t += 1.0 / FPS;
                    }
                    n += 1;
                    if hit(&out) {
                        ok += 1;
                    }
                }
            }
        }
        ok as f32 / n as f32
    }

    fn stroke_keys(side: f32) -> Vec<(f32, [Vec2; 2])> {
        let top = [Vec2::new(side * 0.25, 0.15), Vec2::new(side * 0.55, -0.15)];
        let bottom = [Vec2::new(side * 0.35, -0.65), Vec2::new(side * 0.65, -0.95)];
        vec![(0.0, REST), (0.5, top), (0.95, bottom), (1.5, REST)]
    }

    #[test]
    fn a_two_handed_stroke_reads_on_its_side() {
        for side in [-1.0f32, 1.0] {
            let k = stroke_keys(side);
            let r = rate(&k, 1.6, |m| {
                m.iter()
                    .any(|x| x.stroke.is_some_and(|s| s.0 == side && s.1 >= 0.6))
            });
            println!("stroke {side}: {:.0}%", r * 100.0);
            assert!(r >= 0.85, "{side}: {r}");
        }
    }

    #[test]
    fn standing_still_never_paddles_chops_or_strikes() {
        let keys = vec![
            (0.0, REST),
            (3.0, [Vec2::new(-0.33, -0.9), Vec2::new(0.37, -0.97)]),
        ];
        let strokes = rate(&keys, 3.0, |m| m.iter().any(|x| x.stroke.is_some()));
        let chops = rate(&keys, 3.0, |m| m.iter().any(|x| x.chop));
        let strikes = rate(&keys, 3.0, |m| m.iter().any(|x| x.strike));
        let places = rate(&keys, 3.0, |m| m.iter().any(|x| x.place));
        println!("still: strokes {strokes}, chops {chops}, strikes {strikes}, places {places}");
        assert!(strokes <= 0.05 && chops == 0.0 && strikes <= 0.05 && places == 0.0);
    }

    #[test]
    fn an_overhead_swing_chops_once() {
        let up = [Vec2::new(-0.08, 0.65), Vec2::new(0.08, 0.7)];
        let down = [Vec2::new(-0.05, -0.55), Vec2::new(0.05, -0.5)];
        let keys = vec![(0.0, REST), (0.7, up), (1.1, up), (1.45, down), (2.2, down)];
        let once = rate(&keys, 2.4, |m| m.iter().filter(|x| x.chop).count() == 1);
        println!("chop once: {:.0}%", once * 100.0);
        assert!(once >= 0.9, "{once}");
        // Raising both arms and lowering them slowly is no chop.
        let slow = vec![(0.0, REST), (0.7, up), (1.2, up), (3.2, REST)];
        let none = rate(&slow, 3.4, |m| m.iter().all(|x| !x.chop));
        assert!(none >= 0.9, "{none}");
    }

    #[test]
    fn a_rod_scrape_strikes_and_a_dip_places() {
        let a = [Vec2::new(-0.15, -0.3), Vec2::new(0.15, -0.25)];
        let b = [Vec2::new(-0.15, -0.3), Vec2::new(0.15, -0.62)];
        let keys = vec![(0.0, REST), (0.8, a), (1.2, a), (1.4, b), (1.9, b)];
        let strike = rate(&keys, 2.0, |m| m.iter().any(|x| x.strike));
        println!("strike {:.0}%", strike * 100.0);
        assert!(strike >= 0.85, "{strike}");
        let reach = [REST[0], Vec2::new(0.2, -0.3)];
        let low = [REST[0], Vec2::new(0.25, -0.75)];
        let keys = vec![
            (0.0, REST),
            (0.8, reach),
            (1.1, reach),
            (1.7, low),
            (2.6, low),
        ];
        let place = rate(&keys, 2.7, |m| m.iter().filter(|x| x.place).count() == 1);
        println!("place {:.0}%", place * 100.0);
        assert!(place >= 0.85, "{place}");
    }
}
