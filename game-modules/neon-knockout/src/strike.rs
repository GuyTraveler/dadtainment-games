//! The anchors (sound pads) round each player, and the judge that says
//! when one was struck, from the 2D pose.
//!
//! Everything is measured in the player's own **torso lengths** (shoulders'
//! middle to hips' middle), from the middle of their shoulders, y up, x as
//! on the screen. So a child and a grown-up meet the same pads with the
//! same moves, and a step to the side moves the pads with them.
//!
//! - **Hand pads** (round): either hand counts when its wrist
//!   is inside the pad and got there fast (a punch or a palm strike, not a
//!   hand resting in it). How fast says how loud the note is.
//! - **Foot pads** (square): the leg on that pad's side, by a
//!   **knee strike** (the knee raised well above where it stands; marching
//!   stays under it) or a **kick** (the ankle swung out and up). Ankles
//!   are often cropped by the camera, so the knee alone is enough.
//!
//! (There's no pad over the head: it was removed. Every pad is
//! out to the side, within a child's reach.)
//!
//! A hand never strikes a foot pad and a leg never strikes a hand pad: each
//! pad only reads its own limbs.
//!
//! **Instrument cards:** before a round (and when someone joins mid-song)
//! each player's six instruments float round their own body as big cards,
//! three a side. A hand resting on a card (no strike needed) previews it,
//! and holding it there for `PICK_HOLD` picks it ([`Picker`]).
//!
//! Plain data, tested with noisy phone-scale poses below.

use std::collections::VecDeque;

use dadtainment_sdk::{Body, Vec2, landmark};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Pad {
    HighL,
    HighR,
    MidL,
    MidR,
    LowL,
    LowR,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Limb {
    Hand,
    Foot,
}

impl Pad {
    pub const ALL: [Pad; 6] = [
        Pad::HighL,
        Pad::HighR,
        Pad::MidL,
        Pad::MidR,
        Pad::LowL,
        Pad::LowR,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn limb(self) -> Limb {
        match self {
            Pad::HighL | Pad::HighR | Pad::MidL | Pad::MidR => Limb::Hand,
            Pad::LowL | Pad::LowR => Limb::Foot,
        }
    }

    /// Where the pad floats (torso lengths from the shoulders' middle; the
    /// screen's x, y up). Laid out round the silhouette, each pad's edge at
    /// least `CLEAR` beyond it (pads too close to the body, or hidden by it,
    /// are hard to strike; tested against a grown-up's and a child's
    /// outline below): the high pads out beyond the shoulders, the middle
    /// ones beside the waist, the knee pads out to the sides at knee
    /// height. Still in a child's reach (tested too).
    pub fn spot(self) -> Vec2 {
        match self {
            Pad::HighL => Vec2::new(-1.3, 0.5),
            Pad::HighR => Vec2::new(1.3, 0.5),
            Pad::MidL => Vec2::new(-1.3, -0.6),
            Pad::MidR => Vec2::new(1.3, -0.6),
            // Further from the legs than the hand pads are from the arms
            // (a leg swings wider): along a side kick's arc, at shin height.
            Pad::LowL => Vec2::new(-1.3, -1.8),
            Pad::LowR => Vec2::new(1.3, -1.8),
        }
    }

    /// The pad's half size (torso lengths).
    #[cfg(test)]
    pub fn half(self) -> Vec2 {
        Vec2::splat(PAD_RADIUS)
    }
}

/// The instrument cards round a player (torso lengths from the shoulders'
/// middle), one per voice in `music::VOICES` order: three down the left
/// (Drum Kit, Marimba, Trumpet), three up the right (Synth Bass, Synth
/// Lead, Laser Synth). Each on an arc round its shoulder, about an arm's
/// length out: a child reaches every one without stepping (tested), and
/// none needs an arm raised straight up.
pub const CARD_SPOTS: [Vec2; 6] = [
    Vec2::new(-1.17, 0.78),
    Vec2::new(-1.38, 0.0),
    Vec2::new(-1.2, -0.78),
    Vec2::new(1.2, -0.78),
    Vec2::new(1.38, 0.0),
    Vec2::new(1.17, 0.78),
];
/// A card's drawn radius (torso lengths): as big as fits without touching
/// its neighbours.
pub const CARD_RADIUS: f32 = 0.38;
/// A hand this close to a card's centre is on it (the nearest card wins).
pub const CARD_CATCH: f32 = 0.47;
/// Holding a hand on a card this long picks it.
pub const PICK_HOLD: f32 = 0.9;
/// A hand may slip off a card this long without losing the hold (the
/// camera loses a wrist for a frame or two).
const PICK_GRACE: f32 = 0.2;

/// One player's choosing: which card a hand is on, and how long.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Picker {
    /// The card being held and for how long (s).
    pub on: Option<(usize, f32)>,
    off_for: f32,
}

/// What a frame of choosing did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickEvent {
    /// A hand arrived on a card (preview it).
    Touched(usize),
    /// Held long enough: picked.
    Picked(usize),
}

impl Picker {
    /// Hold progress 0..1 on the card being held.
    pub fn progress(&self) -> Option<(usize, f32)> {
        self.on.map(|(c, h)| (c, (h / PICK_HOLD).clamp(0.0, 1.0)))
    }

    /// One frame: the card a hand is on now (None: none).
    pub fn update(&mut self, card: Option<usize>, dt: f32) -> Option<PickEvent> {
        match (card, self.on) {
            (Some(c), Some((held, h))) if c == held => {
                self.off_for = 0.0;
                let h2 = h + dt;
                self.on = Some((c, h2));
                (h < PICK_HOLD && h2 >= PICK_HOLD).then_some(PickEvent::Picked(c))
            }
            (Some(c), _) => {
                self.off_for = 0.0;
                self.on = Some((c, 0.0));
                Some(PickEvent::Touched(c))
            }
            (None, Some(_)) => {
                self.off_for += dt;
                if self.off_for > PICK_GRACE {
                    self.on = None;
                }
                None
            }
            (None, None) => None,
        }
    }

    pub fn reset(&mut self) {
        *self = Picker::default();
    }
}

/// A pad's drawn size (torso lengths from its centre to its edge): big
/// enough that its picture reads from the sofa.
pub const PAD_RADIUS: f32 = 0.42;
/// Every pad's edge stays this far clear of the body (torso lengths); the
/// leg pads at least `CLEAR_LEGS` clear of the legs (`spot` keeps to them;
/// the tests check).
#[cfg(test)]
pub const CLEAR: f32 = 0.25;
#[cfg(test)]
pub const CLEAR_LEGS: f32 = 0.5;
/// A hand pad's catch radius (torso lengths): generous, it's a family
/// game (a little more than the pad itself).
pub const HAND_RADIUS: f32 = 0.5;
/// A wrist must have moved this fast (torso lengths per second, over a few
/// frames) in the last `RECENT` seconds: a strike, not a resting hand. A
/// relaxed punch or palm strike moves 4-8; camera jitter reads under 0.5.
pub const HAND_SPEED: f32 = 2.2;
/// (Long enough for a fist that got there a little early, before the
/// pad's window opened.)
const RECENT: f32 = 0.45;
/// Velocity is measured over this span (s).
const SPAN: f32 = 0.07;
/// A knee strike: the knee this far (torso lengths) above where it stands.
/// Marching on the spot lifts it about 0.3-0.4.
pub const KNEE_LIFT: f32 = 0.55;
/// A kick: the ankle this far from where it stands, and this much of it up.
pub const KICK_REACH: f32 = 0.75;
pub const KICK_UP: f32 = 0.35;

/// A body's frame: the shoulders' middle (world units), one torso length,
/// and the hips' middle's x.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub centre: Vec2,
    pub torso: f32,
    pub hip_x: f32,
}

impl Frame {
    pub fn of(body: &Body) -> Option<Frame> {
        let ls = body.joint(landmark::LEFT_SHOULDER)?;
        let rs = body.joint(landmark::RIGHT_SHOULDER)?;
        let centre = (ls + rs) * 0.5;
        let hips = match (
            body.joint(landmark::LEFT_HIP),
            body.joint(landmark::RIGHT_HIP),
        ) {
            (Some(a), Some(b)) => Some((a + b) * 0.5),
            (a, b) => a.or(b),
        };
        // Without the hips (sitting close), a torso is ~1.6 shoulder widths.
        let torso = hips
            .map_or(ls.distance(rs) * 1.6, |h| h.distance(centre))
            .max(20.0);
        Some(Frame {
            centre,
            torso,
            hip_x: hips.map_or(centre.x, |h| h.x),
        })
    }

    /// A world point in this frame (torso lengths).
    pub fn local(&self, p: Vec2) -> Vec2 {
        (p - self.centre) / self.torso
    }

    /// A frame point (torso lengths) in world units.
    pub fn world(&self, local: Vec2) -> Vec2 {
        self.centre + local * self.torso
    }
}

/// One wrist's recent path (time, frame point).
#[derive(Default, Clone)]
struct Track(VecDeque<(f32, Vec2)>);

impl Track {
    fn push(&mut self, t: f32, p: Vec2) {
        self.0.push_back((t, p));
        while self
            .0
            .front()
            .is_some_and(|s| t - s.0 > RECENT + SPAN + 0.1)
        {
            self.0.pop_front();
        }
    }

    fn last(&self) -> Option<Vec2> {
        self.0.back().map(|s| s.1)
    }

    /// The fastest it moved in the last RECENT seconds (each sample against
    /// the one at least SPAN before it, so jitter averages out).
    fn recent_speed(&self, t: f32) -> f32 {
        let s = &self.0;
        let mut best = 0.0f32;
        for i in 0..s.len() {
            if t - s[i].0 > RECENT {
                continue;
            }
            if let Some(j) = (0..i).rev().find(|&j| s[i].0 - s[j].0 >= SPAN) {
                best = best.max(s[i].1.distance(s[j].1) / (s[i].0 - s[j].0));
            }
        }
        best
    }
}

/// One leg: its knee and ankle now, and where they stand (slow baselines).
#[derive(Default, Clone)]
struct Leg {
    knee: Option<Vec2>,
    ankle: Option<Vec2>,
    knee_base: Option<f32>,
    ankle_base: Option<Vec2>,
    /// Which side of the screen this leg is on (-1 or +1).
    side: f32,
}

impl Leg {
    fn update(&mut self, knee: Option<Vec2>, ankle: Option<Vec2>, side: f32, dt: f32) {
        self.side = side;
        self.knee = knee;
        self.ankle = ankle;
        // Where the knee stands: down at once (it is lowest standing), up
        // only slowly (a strike is not a new stance).
        if let Some(k) = knee {
            let b = self.knee_base.get_or_insert(k.y);
            *b = if k.y < *b {
                k.y
            } else {
                *b + (k.y - *b) * (1.0 - (-dt / 5.0).exp())
            };
        }
        if let Some(a) = ankle {
            let b = self.ankle_base.get_or_insert(a);
            let k = if a.y < b.y {
                1.0 - (-dt / 0.3).exp()
            } else {
                1.0 - (-dt / 5.0).exp()
            };
            *b += (a - *b) * k;
        }
    }

    /// The knee raised high, or the foot swung out and up.
    fn struck(&self) -> bool {
        let knee = self
            .knee
            .zip(self.knee_base)
            .is_some_and(|(k, b)| k.y - b >= KNEE_LIFT);
        let kick = self.ankle.zip(self.ankle_base).is_some_and(|(a, b)| {
            let d = a - b;
            d.length() >= KICK_REACH && d.y >= KICK_UP
        });
        knee || kick
    }
}

/// One player's limbs, fed every frame; judges the pads.
#[derive(Default, Clone)]
pub struct Tracker {
    hands: [Track; 2],
    legs: [Leg; 2],
    pub frame: Option<Frame>,
    t: f32,
}

impl Tracker {
    pub fn update(&mut self, body: &Body, t: f32, dt: f32) {
        self.t = t;
        let Some(f) = Frame::of(body) else {
            return;
        };
        self.frame = Some(f);
        for (h, w) in [landmark::LEFT_WRIST, landmark::RIGHT_WRIST]
            .into_iter()
            .enumerate()
        {
            if let Some(p) = body.joint(w) {
                self.hands[h].push(t, f.local(p));
            }
        }
        let legs = [
            (
                landmark::LEFT_HIP,
                landmark::LEFT_KNEE,
                landmark::LEFT_ANKLE,
            ),
            (
                landmark::RIGHT_HIP,
                landmark::RIGHT_KNEE,
                landmark::RIGHT_ANKLE,
            ),
        ];
        for (i, (hip, knee, ankle)) in legs.into_iter().enumerate() {
            let side = body
                .joint(hip)
                .map_or(if i == 0 { -1.0 } else { 1.0 }, |h| {
                    (h.x - f.hip_x).signum()
                });
            self.legs[i].update(
                body.joint(knee).map(|p| f.local(p)),
                body.joint(ankle).map(|p| f.local(p)),
                side,
                dt,
            );
        }
    }

    /// Is `pad` being struck now (by its own limbs only)?
    pub fn strikes(&self, pad: Pad) -> bool {
        match pad.limb() {
            Limb::Hand => (0..2).any(|h| {
                let tr = &self.hands[h];
                tr.last()
                    .is_some_and(|w| w.distance(pad.spot()) < HAND_RADIUS)
                    && tr.recent_speed(self.t) >= HAND_SPEED
            }),
            Limb::Foot => {
                let side = pad.spot().x.signum();
                self.legs.iter().filter(|l| l.side == side).any(Leg::struck)
            }
        }
    }

    /// How hard `pad` is struck (torso lengths a second): the fastest
    /// recent hand inside a hand pad; legs count as a firm strike.
    pub fn strike_speed(&self, pad: Pad) -> f32 {
        match pad.limb() {
            Limb::Hand => (0..2)
                .filter(|&h| {
                    self.hands[h]
                        .last()
                        .is_some_and(|w| w.distance(pad.spot()) < HAND_RADIUS)
                })
                .map(|h| self.hands[h].recent_speed(self.t))
                .fold(0.0, f32::max),
            Limb::Foot => 5.0,
        }
    }

    /// The instrument card a hand is resting on (either hand; the card
    /// nearest its hand wins), if any.
    pub fn card(&self) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for h in &self.hands {
            let Some(w) = h.last() else { continue };
            for (i, c) in CARD_SPOTS.iter().enumerate() {
                let d = w.distance(*c);
                if d < CARD_CATCH && best.is_none_or(|b| d < b.1) {
                    best = Some((i, d));
                }
            }
        }
        best.map(|b| b.0)
    }
}

/// Turns "being struck" into one strike each time: a pad sounds when it
/// starts being struck, and again only after it stopped.
#[derive(Default, Clone, Copy)]
pub struct Edges {
    held: [bool; 6],
}

impl Edges {
    /// This frame's state of `pad`; true when it just started.
    pub fn rising(&mut self, pad: Pad, now: bool) -> bool {
        let was = std::mem::replace(&mut self.held[pad.index()], now);
        now && !was
    }

    pub fn reset(&mut self) {
        self.held = [false; 6];
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use dadtainment_sdk::protocol::LANDMARKS;

    /// A body's proportions (torso lengths from the shoulders' middle).
    #[derive(Clone, Copy)]
    pub struct Build {
        /// World units per torso length: a grown-up ~190 at the phone's
        /// playing distance, a child ~120.
        pub torso: f32,
        pub knee_y: f32,
        pub ankle_y: f32,
        pub arm: f32,
    }

    pub const ADULT: Build = Build {
        torso: 190.0,
        knee_y: -1.85,
        ankle_y: -2.7,
        arm: 1.15,
    };
    pub const CHILD: Build = Build {
        torso: 120.0,
        knee_y: -1.7,
        ankle_y: -2.4,
        arm: 1.0,
    };

    /// A pose in torso lengths: the joints a game reads.
    #[derive(Clone, Copy)]
    pub struct Pose {
        pub wrist: [Vec2; 2],
        pub knee: [Vec2; 2],
        pub ankle: [Vec2; 2],
        /// The ankles are out of the picture (cropped).
        pub no_ankles: bool,
    }

    /// Standing in guard (mirrored like a selfie: the left on screen left).
    pub fn guard(b: Build) -> Pose {
        Pose {
            wrist: [Vec2::new(-0.15, 0.1), Vec2::new(0.15, 0.1)],
            knee: [Vec2::new(-0.22, b.knee_y), Vec2::new(0.22, b.knee_y)],
            ankle: [Vec2::new(-0.22, b.ankle_y), Vec2::new(0.22, b.ankle_y)],
            no_ankles: false,
        }
    }

    fn noise(n: u32, k: u32) -> f32 {
        let mut h = n.wrapping_mul(747_796_405) ^ k.wrapping_mul(2_891_336_453);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        h ^= h >> 12;
        (h & 0xFFFF) as f32 / 65535.0 - 0.5
    }

    /// The pose as the camera reports it: world units, ~2.5 px of jitter
    /// (camera pixels, the same for a child: relatively more), standing at
    /// `x` on the screen.
    pub fn body(b: Build, p: &Pose, n: u32) -> Body {
        let mut j = [[0.0f32; 3]; LANDMARKS];
        let mut put = |i: usize, q: Vec2, k: u32| {
            j[i] = [
                300.0 + q.x * b.torso + noise(n, k) * 5.0,
                100.0 + q.y * b.torso + noise(n, k + 99) * 5.0,
                1.0,
            ];
        };
        put(landmark::NOSE, Vec2::new(0.0, 0.45), 1);
        put(landmark::LEFT_SHOULDER, Vec2::new(-0.32, 0.0), 2);
        put(landmark::RIGHT_SHOULDER, Vec2::new(0.32, 0.0), 3);
        put(
            landmark::LEFT_ELBOW,
            (Vec2::new(-0.32, 0.0) + p.wrist[0]) * 0.5 + Vec2::new(-0.1, -0.2),
            4,
        );
        put(
            landmark::RIGHT_ELBOW,
            (Vec2::new(0.32, 0.0) + p.wrist[1]) * 0.5 + Vec2::new(0.1, -0.2),
            5,
        );
        put(landmark::LEFT_WRIST, p.wrist[0], 6);
        put(landmark::RIGHT_WRIST, p.wrist[1], 7);
        put(landmark::LEFT_HIP, Vec2::new(-0.2, -1.0), 8);
        put(landmark::RIGHT_HIP, Vec2::new(0.2, -1.0), 9);
        put(landmark::LEFT_KNEE, p.knee[0], 10);
        put(landmark::RIGHT_KNEE, p.knee[1], 11);
        if !p.no_ankles {
            put(landmark::LEFT_ANKLE, p.ankle[0], 12);
            put(landmark::RIGHT_ANKLE, p.ankle[1], 13);
        }
        Body::from_joints(0, j)
    }

    fn smooth(a: f32, b: f32, x: f32) -> f32 {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// 0 -> 1 quickly before `at`, held, back slowly after.
    fn stroke(t: f32, at: f32) -> f32 {
        smooth(at - 0.15, at, t) * (1.0 - smooth(at + 0.25, at + 0.65, t))
    }

    /// Each pad's own move at time `at` (the nearest hand or the pad's leg).
    pub fn strike_move(b: Build, pad: Pad, t: f32, at: f32) -> Pose {
        let mut p = guard(b);
        let k = stroke(t, at);
        let g = guard(b);
        match pad {
            Pad::HighL | Pad::HighR | Pad::MidL | Pad::MidR => {
                let h = if pad.spot().x > 0.0 { 1 } else { 0 };
                // An arm can reach as far as it is long.
                let shoulder = Vec2::new(if h == 0 { -0.32 } else { 0.32 }, 0.0);
                let to = shoulder + (pad.spot() - shoulder).clamp_length_max(b.arm);
                p.wrist[h] = g.wrist[h].lerp(to, k);
            }
            Pad::LowL | Pad::LowR => {
                // A knee strike: the knee up to hip height, the foot under it.
                let l = if pad == Pad::LowL { 0 } else { 1 };
                let x = if l == 0 { -0.25 } else { 0.25 };
                p.knee[l] = g.knee[l].lerp(Vec2::new(x, -1.05), k);
                p.ankle[l] = g.ankle[l].lerp(Vec2::new(x * 1.1, -1.75), k);
            }
        }
        p
    }

    /// Runs a script at 25-30 Hz; returns, per pad, the times it read struck.
    pub fn run(b: Build, secs: f32, script: impl Fn(f32) -> Pose) -> Vec<(Pad, f32)> {
        let mut tr = Tracker::default();
        let mut hits = Vec::new();
        let (mut t, mut n) = (0.0, 0u32);
        while t < secs {
            tr.update(&body(b, &script(t), n), t, 1.0 / 30.0);
            for pad in Pad::ALL {
                if tr.strikes(pad) {
                    hits.push((pad, t));
                }
            }
            // The phone's camera: 25-30 frames a second, unevenly.
            t += if n % 3 == 0 { 1.0 / 25.0 } else { 1.0 / 30.0 };
            n += 1;
        }
        hits
    }

    #[test]
    fn every_pad_is_struck_by_its_own_limb() {
        for (who, b) in [("adult", ADULT), ("child", CHILD)] {
            for pad in Pad::ALL {
                let hits = run(b, 4.0, |t| strike_move(b, pad, t, 2.0));
                let mine: Vec<f32> = hits.iter().filter(|h| h.0 == pad).map(|h| h.1).collect();
                assert!(
                    mine.iter().any(|&t| (1.9..2.4).contains(&t)),
                    "{who}: {pad:?} not struck: {hits:?}"
                );
                // ... and no other pad.
                let others: Vec<_> = hits.iter().filter(|h| h.0 != pad).collect();
                assert!(others.is_empty(), "{who}: {pad:?} also struck {others:?}");
            }
        }
    }

    #[test]
    fn a_fist_there_a_little_early_still_strikes() {
        // As the autoplay bots (and eager players) do: the fist darts to the
        // pad half a second before the beat and waits there.
        for b in [ADULT, CHILD] {
            for pad in Pad::ALL.into_iter().filter(|p| p.limb() == Limb::Hand) {
                let hits = run(b, 4.0, |t| {
                    let mut p = guard(b);
                    let h = if pad.spot().x > 0.0 { 1 } else { 0 };
                    let shoulder = Vec2::new(if h == 0 { -0.32 } else { 0.32 }, 0.0);
                    let to = shoulder + (pad.spot() - shoulder).clamp_length_max(b.arm);
                    p.wrist[h] = p.wrist[h].lerp(to, smooth(1.5, 1.6, t));
                    p
                });
                assert!(
                    hits.iter()
                        .any(|h| h.0 == pad && (1.7..2.35).contains(&h.1)),
                    "{pad:?}: {hits:?}"
                );
            }
        }
    }

    #[test]
    fn a_knee_alone_strikes_a_foot_pad_when_the_ankles_are_cropped() {
        let hits = run(ADULT, 4.0, |t| Pose {
            no_ankles: true,
            ..strike_move(ADULT, Pad::LowR, t, 2.0)
        });
        assert!(hits.iter().any(|h| h.0 == Pad::LowR), "{hits:?}");
    }

    #[test]
    fn a_side_kick_strikes_its_foot_pad() {
        let hits = run(ADULT, 4.0, |t| {
            let mut p = guard(ADULT);
            let k = stroke(t, 2.0);
            // Knee only half up; the foot swings out to the side.
            p.knee[0] = p.knee[0].lerp(Vec2::new(-0.45, -1.45), k);
            p.ankle[0] = p.ankle[0].lerp(Vec2::new(-1.0, -1.6), k);
            p
        });
        assert!(hits.iter().any(|h| h.0 == Pad::LowL), "{hits:?}");
        assert!(!hits.iter().any(|h| h.0 == Pad::LowR));
    }

    #[test]
    fn the_wrong_limb_strikes_nothing() {
        for b in [ADULT, CHILD] {
            // A hand slapped down at a foot pad.
            let hits = run(b, 4.0, |t| {
                let mut p = guard(b);
                p.wrist[0] = p.wrist[0].lerp(Pad::LowL.spot(), stroke(t, 2.0));
                p
            });
            assert!(!hits.iter().any(|h| h.0.limb() == Limb::Foot), "{hits:?}");
            // A high kick at a hand pad (the hands stay in guard).
            let hits = run(b, 4.0, |t| {
                let mut p = guard(b);
                let k = stroke(t, 2.0);
                p.knee[0] = p.knee[0].lerp(Vec2::new(-0.6, -0.9), k);
                p.ankle[0] = p.ankle[0].lerp(Vec2::new(-1.0, -0.3), k);
                p
            });
            assert!(!hits.iter().any(|h| h.0.limb() != Limb::Foot), "{hits:?}");
            // A hand raised over the head strikes nothing (no pad is there).
            let hits = run(b, 4.0, |t| {
                let mut p = guard(b);
                p.wrist[1] = p.wrist[1].lerp(Vec2::new(0.25, 1.15), stroke(t, 2.0));
                p
            });
            assert!(hits.is_empty(), "{hits:?}");
        }
    }

    #[test]
    fn no_pad_is_over_the_head() {
        for pad in Pad::ALL {
            assert!(pad.spot().x.abs() > 1.0, "{pad:?} is in the middle");
            assert!(pad.spot().y < 0.8, "{pad:?} is up high");
        }
    }

    #[test]
    fn marching_and_standing_strike_no_foot_pad() {
        for b in [ADULT, CHILD] {
            // Standing in guard, then marching on the spot (knees 0.35 up).
            let hits = run(b, 12.0, |t| {
                let mut p = guard(b);
                if t > 4.0 {
                    let ph = (t - 4.0) * std::f32::consts::PI * 1.8;
                    for l in 0..2 {
                        let lift = 0.35 * (ph + l as f32 * std::f32::consts::PI).sin().max(0.0);
                        p.knee[l].y += lift;
                        p.ankle[l].y += lift * 0.9;
                    }
                }
                p
            });
            assert!(hits.is_empty(), "{hits:?}");
        }
    }

    /// The avatar's outline (torso lengths from the shoulders' middle), the
    /// engine's sculpted body at rest in guard, as boxes: the head to its
    /// crown, the shoulders with their deltoids down to the hips, the arms
    /// in guard (elbows out), the legs down to the ankles. A child's head is
    /// relatively bigger.
    fn outline(b: Build) -> Vec<(Vec2, Vec2)> {
        let head = if b.torso < 150.0 { 0.32 } else { 0.27 };
        vec![
            (Vec2::new(-head, 0.15), Vec2::new(head, 0.45 + head * 1.2)),
            (Vec2::new(-0.47, -1.05), Vec2::new(0.47, 0.12)),
            (Vec2::new(-0.52, -0.6), Vec2::new(0.52, 0.2)),
            (Vec2::new(-0.36, b.ankle_y), Vec2::new(0.36, -0.95)),
        ]
    }

    #[test]
    fn no_pad_covers_the_body() {
        for b in [ADULT, CHILD] {
            let mut boxes = outline(b);
            // The arms at rest, hanging by the sides.
            boxes.push((Vec2::new(-0.58, -1.1), Vec2::new(0.58, 0.1)));
            for pad in Pad::ALL {
                let (c, h) = (pad.spot(), pad.half());
                for &(lo, hi) in &boxes {
                    // The gap between the pad's box and the body's.
                    let gap = ((lo - (c + h)).max((c - h) - hi)).max(Vec2::ZERO).length();
                    assert!(
                        gap >= CLEAR,
                        "{pad:?} is {gap:.2} from the body ({lo:?}..{hi:?})"
                    );
                }
                // The leg pads further: clear of the legs by a leg's swing.
                if pad.limb() == Limb::Foot {
                    let legs = (Vec2::new(-0.36, b.ankle_y), Vec2::new(0.36, -0.95));
                    let gap = ((legs.0 - (c + h)).max((c - h) - legs.1))
                        .max(Vec2::ZERO)
                        .length();
                    assert!(gap >= CLEAR_LEGS, "{pad:?} is {gap:.2} from the legs");
                }
            }
        }
    }

    #[test]
    fn pads_are_in_a_childs_reach() {
        // A hand pad's nearest edge within the arm's length of its shoulder.
        for pad in Pad::ALL.into_iter().filter(|p| p.limb() == Limb::Hand) {
            let shoulder = Vec2::new(0.32 * pad.spot().x.signum(), 0.0);
            assert!(
                pad.spot().distance(shoulder) - HAND_RADIUS < CHILD.arm,
                "{pad:?}"
            );
        }
        // A knee strike needs less than a child's thigh (hip to knee) of lift.
        assert!(KNEE_LIFT < (CHILD.knee_y + 1.0).abs() * 0.8);
    }

    #[test]
    fn instrument_cards_are_big_in_reach_and_clear_of_the_body() {
        for (i, c) in CARD_SPOTS.iter().enumerate() {
            // A child's hand reaches every card from where they stand.
            let shoulder = Vec2::new(0.32 * c.x.signum(), 0.0);
            assert!(
                c.distance(shoulder) - CARD_CATCH * 0.8 < CHILD.arm,
                "card {i}"
            );
            // No card needs an arm raised straight up (no salute-like pose):
            // each is well out to the side, no higher than diagonal.
            assert!(
                c.x.abs() > 1.0 && (c.y / (c.x.abs() - 0.32)) < 1.0,
                "card {i}"
            );
            // Cards don't overlap, and each catches its own hand.
            for (j, d) in CARD_SPOTS.iter().enumerate().skip(i + 1) {
                assert!(c.distance(*d) >= 2.0 * CARD_RADIUS, "cards {i} and {j}");
            }
        }
        for b in [ADULT, CHILD] {
            let mut boxes = outline(b);
            boxes.push((Vec2::new(-0.58, -1.1), Vec2::new(0.58, 0.1)));
            for (i, c) in CARD_SPOTS.iter().enumerate() {
                let h = Vec2::splat(CARD_RADIUS);
                for &(lo, hi) in &boxes {
                    let gap = ((lo - (*c + h)).max((*c - h) - hi))
                        .max(Vec2::ZERO)
                        .length();
                    assert!(gap >= 0.2, "card {i} is {gap:.2} from the body");
                }
            }
        }
    }

    #[test]
    fn resting_a_hand_on_a_card_picks_it_and_standing_picks_nothing() {
        for b in [ADULT, CHILD] {
            for (i, c) in CARD_SPOTS.iter().enumerate() {
                let mut tr = Tracker::default();
                let mut pick = Picker::default();
                let mut events = Vec::new();
                let (mut t, mut n) = (0.0, 0u32);
                while t < 4.0 {
                    let mut p = guard(b);
                    let h = if c.x > 0.0 { 1 } else { 0 };
                    let shoulder = Vec2::new(if h == 0 { -0.32 } else { 0.32 }, 0.0);
                    let to = shoulder + (*c - shoulder).clamp_length_max(b.arm);
                    p.wrist[h] = p.wrist[h].lerp(to, smooth(1.0, 1.3, t));
                    tr.update(&body(b, &p, n), t, 1.0 / 30.0);
                    if let Some(e) = pick.update(tr.card(), 1.0 / 30.0) {
                        events.push((e, t));
                    }
                    t += 1.0 / 30.0;
                    n += 1;
                }
                assert!(
                    matches!(events.first(), Some((PickEvent::Touched(k), _)) if *k == i),
                    "card {i}: {events:?}"
                );
                let picked: Vec<_> = events
                    .iter()
                    .filter(|e| matches!(e.0, PickEvent::Picked(_)))
                    .collect();
                assert_eq!(picked.len(), 1, "card {i}: {events:?}");
                assert_eq!(picked[0].0, PickEvent::Picked(i));
                assert!(picked[0].1 < 2.6, "card {i} took {}", picked[0].1);
            }
            // Standing in guard, arms by the sides, or punching a pad: no card.
            let mut tr = Tracker::default();
            let mut pick = Picker::default();
            let (mut t, mut n) = (0.0, 0u32);
            while t < 6.0 {
                let mut p = guard(b);
                if t > 3.0 {
                    p.wrist = [Vec2::new(-0.5, -1.0), Vec2::new(0.5, -1.0)];
                }
                tr.update(&body(b, &p, n), t, 1.0 / 30.0);
                assert!(
                    !matches!(
                        pick.update(tr.card(), 1.0 / 30.0),
                        Some(PickEvent::Picked(_))
                    ),
                    "{t}"
                );
                t += 1.0 / 30.0;
                n += 1;
            }
        }
    }

    #[test]
    fn a_wrist_lost_for_a_frame_keeps_the_hold() {
        let mut p = Picker::default();
        let dt = 1.0 / 30.0;
        assert_eq!(p.update(Some(2), dt), Some(PickEvent::Touched(2)));
        for _ in 0..10 {
            p.update(Some(2), dt);
        }
        p.update(None, dt);
        p.update(None, dt);
        let mut picked = false;
        for _ in 0..30 {
            picked |= p.update(Some(2), dt) == Some(PickEvent::Picked(2));
        }
        assert!(picked);
        // Moving to another card starts again (a preview, then a new hold).
        assert_eq!(p.update(Some(4), dt), Some(PickEvent::Touched(4)));
        assert!(p.progress().unwrap().1 < 0.1);
    }

    #[test]
    fn shifting_weight_and_shuffling_strike_no_leg_pad() {
        for b in [ADULT, CHILD] {
            // Swaying from foot to foot (the body moves a third of a torso
            // each way), one knee easing a little as the weight leaves it,
            // the feet shuffling a step out and back.
            let hits = run(b, 12.0, |t| {
                let mut p = guard(b);
                let s = (t * 1.6).sin();
                for l in 0..2 {
                    let off = if l == 0 { s.max(0.0) } else { (-s).max(0.0) };
                    p.knee[l].y += 0.2 * off;
                    p.knee[l].x += 0.15 * s;
                    p.ankle[l].x += 0.35 * s;
                    p.ankle[l].y += 0.1 * off;
                }
                for j in p
                    .wrist
                    .iter_mut()
                    .chain(p.knee.iter_mut())
                    .chain(p.ankle.iter_mut())
                {
                    j.x += 0.33 * s;
                }
                p
            });
            assert!(!hits.iter().any(|h| h.0.limb() == Limb::Foot), "{hits:?}");
        }
    }

    #[test]
    fn each_strike_sounds_once_and_a_harder_one_louder() {
        // Free play: the same pad struck twice, a second apart, is two
        // strikes (not one long one, nor a stutter of many).
        for b in [ADULT, CHILD] {
            for pad in Pad::ALL {
                let mut tr = Tracker::default();
                let mut edges = Edges::default();
                let (mut t, mut n, mut count) = (0.0, 0u32, 0);
                while t < 5.0 {
                    let pose = if t < 2.6 {
                        strike_move(b, pad, t, 1.5)
                    } else {
                        strike_move(b, pad, t, 3.5)
                    };
                    tr.update(&body(b, &pose, n), t, 1.0 / 30.0);
                    if edges.rising(pad, tr.strikes(pad)) {
                        count += 1;
                    }
                    t += 1.0 / 30.0;
                    n += 1;
                }
                assert_eq!(count, 2, "{pad:?}");
            }
        }
        // A fast punch reads faster than a slow reach.
        let speed = |secs: f32| {
            let mut tr = Tracker::default();
            let mut best = 0.0f32;
            let (mut t, mut n) = (0.0, 0u32);
            while t < 3.0 {
                let mut p = guard(ADULT);
                p.wrist[1] = p.wrist[1].lerp(Pad::HighR.spot(), ((t - 1.0) / secs).clamp(0.0, 1.0));
                tr.update(&body(ADULT, &p, n), t, 1.0 / 30.0);
                best = best.max(tr.strike_speed(Pad::HighR));
                t += 1.0 / 30.0;
                n += 1;
            }
            best
        };
        assert!(
            speed(0.12) > speed(0.3) * 1.5,
            "{} {}",
            speed(0.12),
            speed(0.3)
        );
    }
}
