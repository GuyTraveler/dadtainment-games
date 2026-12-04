//! The answer pads: four round each player, two a side (high and low),
//! chosen by reaching a hand out onto one and holding it there.
//!
//! The old middle answer (a push at the screen) was hard to choose, so the
//! answers are four options on anchor blocks at the sides, up or down, as
//! in Beat Dojo. So, as Beat Dojo's instrument cards do
//! (neon-knockout strike.rs `Picker`): a hand resting on a pad hovers it,
//! holding it there for [`HOLD`] fills it and picks it, and a hand may
//! slip off for a moment (the camera loses a wrist) without losing the
//! hold.
//!
//! **Where** (in the player's own torso lengths from the middle of their
//! shoulders, x as on the screen, y up): each pad sits along a reach from
//! its own shoulder, [`REACH`] of the player's own arm out, so a small
//! child's pads sit closer in than a grown-up's, and a broad pair of
//! shoulders moves them out:
//! - **high** pads out to the side and a little up ([`HIGH_ANGLE`] over
//!   level): about head height, never overhead, and reached by an arm out
//!   to the side, never one raised up in front (no salute-like pose);
//! - **low** pads out to the side and down ([`LOW_ANGLE`]): about hip
//!   height, out beyond the hips.
//!
//! **No accidental picks:** a hand only counts on a pad when it's really
//! reached out there: the wrist well out beyond its own shoulder
//! ([`OUT`]) and the arm mostly straightened ([`EXTEND`]). A hand resting
//! at the hip, hanging, on the tummy, scratching the head or raised
//! overhead is never on a pad (tested). Both hands on two different pads
//! (a stretch, or both arms up in a V) is nothing. A hand already on a
//! pad when the answers arrive must leave it first, so a hand left out
//! after one answer never picks the next.
//!
//! The arm's length is measured from the pose (shoulder to elbow to wrist,
//! the longest seen lately: bending doesn't shorten the bones, only
//! pointing at the camera does), the shoulders' width too, both eased so
//! the pads stay still.
//!
//! Plain data, tested with noisy phone-scale poses below.

use dadtainment_sdk::{Body, Vec2, landmark as lm};

/// Pads per player.
pub const PADS: usize = 4;
/// Over level, from the shoulder (degrees): about head height. (Not
/// lower: an arm simply held out level must stay off every pad, tested.)
pub const HIGH_ANGLE: f32 = 30.0;
/// Below level (degrees): about hip height, out beyond the hips.
pub const LOW_ANGLE: f32 = -50.0;
/// How far along the arm each pad sits (of the arm's length).
pub const REACH: f32 = 0.9;
/// A wrist this close to a pad's centre is on it (of the arm's length).
pub const CATCH: f32 = 0.42;
/// The pad's drawn radius (torso lengths): big enough for its answer to
/// read from the sofa.
pub const DRAWN: f32 = 0.5;
/// The wrist must be at least this far out beyond its shoulder (of the
/// arm's length): a reach, not a hand at the hip.
pub const OUT: f32 = 0.4;
/// And at least this far from the shoulder (of the arm's length).
pub const EXTEND: f32 = 0.55;
/// Holding a hand on a pad this long picks it (s).
pub const HOLD: f32 = 0.8;
/// A hand may slip off a pad this long without losing the hold (s).
const GRACE: f32 = 0.2;

/// The pads in reading order: high left, high right, low left, low right
/// (answer `i` goes on pad `i`).
pub fn side(i: usize) -> f32 {
    if i % 2 == 0 { -1.0 } else { 1.0 }
}

pub fn high(i: usize) -> bool {
    i < 2
}

/// A body's build for the pads (torso lengths).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// Half the shoulders' width.
    pub half_width: f32,
    /// Shoulder to wrist.
    pub arm: f32,
}

impl Build {
    /// Until the pose has shown an arm: a typical body.
    pub const TYPICAL: Build = Build {
        half_width: 0.4,
        arm: 1.1,
    };

    pub fn shoulder(&self, i: usize) -> Vec2 {
        Vec2::new(side(i) * self.half_width, 0.0)
    }

    /// Where pad `i` sits (torso lengths from the shoulders' middle).
    pub fn spot(&self, i: usize) -> Vec2 {
        let a = if high(i) { HIGH_ANGLE } else { LOW_ANGLE }.to_radians();
        self.shoulder(i) + Vec2::new(side(i) * a.cos(), a.sin()) * (REACH * self.arm)
    }

    pub fn catch(&self) -> f32 {
        CATCH * self.arm
    }

    /// Is a wrist (torso lengths) on pad `i`: near it, and reached out?
    pub fn on(&self, i: usize, wrist: Vec2) -> bool {
        let sh = self.shoulder(i);
        wrist.distance(self.spot(i)) < self.catch()
            && side(i) * wrist.x - self.half_width >= OUT * self.arm
            && wrist.distance(sh) >= EXTEND * self.arm
    }

    /// The pad a wrist is on (the nearest), if any.
    pub fn pad_of(&self, wrist: Vec2) -> Option<usize> {
        (0..PADS).filter(|&i| self.on(i, wrist)).min_by(|&a, &b| {
            wrist
                .distance(self.spot(a))
                .total_cmp(&wrist.distance(self.spot(b)))
        })
    }

    /// The pad the hands are on: one hand on one, or both on the same.
    /// Two hands on two pads (a stretch) is none.
    pub fn pad_of_hands(&self, hands: [Option<Vec2>; 2]) -> Option<usize> {
        match (
            hands[0].and_then(|w| self.pad_of(w)),
            hands[1].and_then(|w| self.pad_of(w)),
        ) {
            (Some(a), Some(b)) if a != b => None,
            (a, b) => a.or(b),
        }
    }
}

/// What a frame of reaching did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadEvent {
    /// A hand arrived on a pad.
    Touched(usize),
    /// Held long enough: picked.
    Picked(usize),
}

/// One player's pads: their build, and which pad a hand holds, how long.
#[derive(Clone, Debug)]
pub struct PadReader {
    pub build: Build,
    torso: Option<f32>,
    /// The pad being held and for how long (s).
    on: Option<(usize, f32)>,
    off_for: f32,
    /// Pads a hand was already on when the answers arrived (they must be
    /// left first); `fresh`: work them out on the next frame.
    blocked: [bool; PADS],
    fresh: bool,
    /// Picks only count from this time.
    armed_at: f32,
    /// The wrists (torso lengths) last frame, for the tests.
    pub hands: [Option<Vec2>; 2],
    /// The body's frame last seen (the shoulders' middle, a torso length,
    /// in the pose's world units).
    frame: Option<(Vec2, f32)>,
}

impl Default for PadReader {
    fn default() -> Self {
        PadReader {
            build: Build::TYPICAL,
            torso: None,
            on: None,
            off_for: 0.0,
            blocked: [false; PADS],
            fresh: true,
            armed_at: f32::INFINITY,
            hands: [None; 2],
            frame: None,
        }
    }
}

impl PadReader {
    /// New answers from time `t`: holds start again, and a hand already
    /// on a pad must leave it first.
    pub fn arm(&mut self, t: f32) {
        self.on = None;
        self.off_for = 0.0;
        self.fresh = true;
        self.armed_at = t;
    }

    /// No answers now.
    pub fn disarm(&mut self) {
        self.on = None;
        self.armed_at = f32::INFINITY;
    }

    /// A point of the body's frame (torso lengths) in the pose's world
    /// units, as last seen (where a bot's hand reaches for a pad).
    pub fn world(&self, local: Vec2) -> Option<Vec2> {
        self.frame.map(|(c, t)| c + local * t)
    }

    /// The pad being held and how far its hold has filled (0..1).
    pub fn progress(&self) -> Option<(usize, f32)> {
        self.on.map(|(p, h)| (p, (h / HOLD).clamp(0.0, 1.0)))
    }

    /// One frame of the body at time `t`.
    pub fn update(&mut self, body: &Body, t: f32, dt: f32) -> Option<PadEvent> {
        self.measure(body, dt);
        let pad = self.build.pad_of_hands(self.hands);
        if self.fresh {
            self.fresh = false;
            self.blocked =
                std::array::from_fn(|i| self.hands.iter().flatten().any(|&w| self.build.on(i, w)));
        }
        for i in 0..PADS {
            if self.blocked[i] && !self.hands.iter().flatten().any(|&w| self.build.on(i, w)) {
                self.blocked[i] = false;
            }
        }
        let pad = pad.filter(|&p| !self.blocked[p] && t >= self.armed_at);
        self.step(pad, dt)
    }

    /// The hold: on the same pad it fills; a new pad starts again; off it,
    /// a moment's grace.
    fn step(&mut self, pad: Option<usize>, dt: f32) -> Option<PadEvent> {
        match (pad, self.on) {
            (Some(p), Some((held, h))) if p == held => {
                self.off_for = 0.0;
                let h2 = h + dt;
                self.on = Some((p, h2));
                (h < HOLD && h2 >= HOLD).then_some(PadEvent::Picked(p))
            }
            (Some(p), _) => {
                self.off_for = 0.0;
                self.on = Some((p, 0.0));
                Some(PadEvent::Touched(p))
            }
            (None, Some(_)) => {
                self.off_for += dt;
                if self.off_for > GRACE {
                    self.on = None;
                }
                None
            }
            (None, None) => None,
        }
    }

    /// The body's frame, its wrists in it, and its build (eased).
    fn measure(&mut self, body: &Body, dt: f32) {
        self.hands = [None; 2];
        let (Some(ls), Some(rs)) = (
            body.joint(lm::LEFT_SHOULDER),
            body.joint(lm::RIGHT_SHOULDER),
        ) else {
            return;
        };
        let centre = (ls + rs) * 0.5;
        let hips = match (body.joint(lm::LEFT_HIP), body.joint(lm::RIGHT_HIP)) {
            (Some(a), Some(b)) => Some((a + b) * 0.5),
            (a, b) => a.or(b),
        };
        // Without the hips (close to the camera), a torso is ~1.6 shoulder
        // widths.
        let raw = hips
            .map_or(ls.distance(rs) * 1.6, |h| h.distance(centre))
            .max(20.0);
        let torso = match self.torso {
            Some(t) => t + (raw - t) * (1.0 - (-dt / 0.3).exp()),
            None => raw,
        };
        self.torso = Some(torso);
        self.frame = Some((centre, torso));
        let local = |p: Vec2| (p - centre) / torso;
        for (h, (sh, el, wr)) in [
            (lm::LEFT_SHOULDER, lm::LEFT_ELBOW, lm::LEFT_WRIST),
            (lm::RIGHT_SHOULDER, lm::RIGHT_ELBOW, lm::RIGHT_WRIST),
        ]
        .into_iter()
        .enumerate()
        {
            self.hands[h] = body.joint(wr).map(local);
            // The arm: the longest lately (up quickly, down slowly).
            if let (Some(s), Some(e), Some(w)) = (body.joint(sh), body.joint(el), body.joint(wr)) {
                let arm = ((s.distance(e) + e.distance(w)) / torso).clamp(0.8, 1.5);
                let tau = if arm > self.build.arm { 0.4 } else { 8.0 };
                self.build.arm += (arm - self.build.arm) * (1.0 - (-dt / tau).exp());
            }
        }
        // The shoulders (wider when they turn back to face the camera).
        let hw = (ls.distance(rs) * 0.5 / torso).clamp(0.25, 0.55);
        let tau = if hw > self.build.half_width { 0.5 } else { 4.0 };
        self.build.half_width += (hw - self.build.half_width) * (1.0 - (-dt / tau).exp());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use dadtainment_sdk::protocol::LANDMARKS;

    /// Gaussian noise (Box-Muller over a fixed-seed LCG).
    struct Noise(u64);
    impl Noise {
        fn uniform(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 40) as f32 + 0.5) / (1u64 << 24) as f32
        }
        fn gauss(&mut self, sigma: f32) -> f32 {
            let (u, v) = (self.uniform(), self.uniform());
            (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos() * sigma
        }
    }

    /// A body's proportions (metres) and how big it shows (world units a
    /// metre: near ~400, far ~240).
    #[derive(Clone, Copy, Debug)]
    pub struct Who {
        pub name: &'static str,
        pub shoulder_y: f32,
        pub torso: f32,
        pub half_width: f32,
        pub upper: f32,
        pub fore: f32,
        pub scale: f32,
    }

    /// A grown-up, an 8-year-old and a 4-year-old (proportions from
    /// growth charts: a small child's arm is a little shorter for their
    /// torso, their shoulders narrower), near and far.
    pub const ADULT: Who = Who {
        name: "grown-up",
        shoulder_y: 1.42,
        torso: 0.5,
        half_width: 0.2,
        upper: 0.3,
        fore: 0.27,
        scale: 260.0,
    };
    pub const CHILD: Who = Who {
        name: "child of 8",
        shoulder_y: 1.05,
        torso: 0.37,
        half_width: 0.14,
        upper: 0.21,
        fore: 0.18,
        scale: 260.0,
    };
    pub const SMALL: Who = Who {
        name: "child of 4",
        shoulder_y: 0.8,
        torso: 0.3,
        half_width: 0.11,
        upper: 0.155,
        fore: 0.135,
        scale: 240.0,
    };
    pub const EVERYONE: [Who; 4] = [
        ADULT,
        CHILD,
        SMALL,
        Who {
            scale: 420.0,
            ..SMALL
        },
    ];

    /// An arm's pose: where the wrist is from the shoulder as the camera
    /// sees it (metres, x out to that arm's own side, y up).
    #[derive(Clone, Copy, Debug)]
    pub struct Arm {
        pub to: Vec2,
        /// Towards the camera (metres): an arm pointed at it looks shorter.
        pub forward: f32,
    }

    /// Hanging at the side.
    pub fn hang(w: &Who) -> Arm {
        Arm {
            to: Vec2::new(0.04, -(w.upper + w.fore) * 0.98),
            forward: 0.0,
        }
    }

    /// A hand on the hip (the elbow out).
    pub fn on_hip(w: &Who) -> Arm {
        Arm {
            to: Vec2::new(w.half_width * 0.35, -w.torso * 0.95),
            forward: 0.0,
        }
    }

    /// Resting on the tummy, in front.
    pub fn tummy(w: &Who) -> Arm {
        Arm {
            to: Vec2::new(-w.half_width * 0.9, -w.torso * 0.7),
            forward: 0.15,
        }
    }

    /// Scratching the head.
    pub fn head(w: &Who) -> Arm {
        Arm {
            to: Vec2::new(-w.half_width * 0.4, w.torso * 0.75),
            forward: 0.05,
        }
    }

    /// Straight up over the head (a hand raised to join).
    pub fn overhead(w: &Who) -> Arm {
        Arm {
            to: Vec2::new(0.03, (w.upper + w.fore) * 0.97),
            forward: 0.0,
        }
    }

    /// Raised up in front (seen from the camera: up, in front of the face,
    /// pointing at the camera).
    pub fn up_front(w: &Who) -> Arm {
        Arm {
            to: Vec2::new(-w.half_width * 0.3, (w.upper + w.fore) * 0.5),
            forward: (w.upper + w.fore) * 0.8,
        }
    }

    /// Out to the side at chest height, hands relaxed (a stretch).
    pub fn out_level(w: &Who) -> Arm {
        Arm {
            to: Vec2::new((w.upper + w.fore) * 0.95, -0.03),
            forward: 0.0,
        }
    }

    /// Reaching for pad `i`: along the pad's angle, `ext` of the arm out
    /// (a straight arm 1.0; a child's lazy reach 0.8), with a little bend.
    pub fn reach(w: &Who, i: usize, ext: f32) -> Arm {
        let a = if high(i) { HIGH_ANGLE } else { LOW_ANGLE }.to_radians();
        Arm {
            to: Vec2::new(a.cos(), a.sin()) * (w.upper + w.fore) * ext,
            forward: 0.03,
        }
    }

    /// The joints of a body standing at `x` (metres) with its two arms
    /// (left, right as on the screen), ~3 world units of camera jitter.
    pub fn joints(w: &Who, x: f32, left: Arm, right: Arm, seed: u64) -> [[f32; 3]; LANDMARKS] {
        let mut n = Noise(seed);
        let mut j = [[0.0f32; 3]; LANDMARKS];
        let mut put = |i: usize, p: Vec2, n: &mut Noise| {
            j[i] = [
                (x + p.x) * w.scale + n.gauss(3.0),
                (p.y - 1.0) * w.scale + n.gauss(3.0),
                0.95,
            ];
        };
        let sy = w.shoulder_y;
        put(lm::NOSE, Vec2::new(0.0, sy + w.torso * 0.45), &mut n);
        put(
            lm::LEFT_EAR,
            Vec2::new(-0.07 * w.torso / 0.5, sy + w.torso * 0.48),
            &mut n,
        );
        put(
            lm::RIGHT_EAR,
            Vec2::new(0.07 * w.torso / 0.5, sy + w.torso * 0.48),
            &mut n,
        );
        for (k, arm) in [(-1.0f32, left), (1.0, right)] {
            let sh = Vec2::new(k * w.half_width, sy);
            // The wrist as the camera sees it (an arm pointed at the camera
            // looks shorter), never further than the arm reaches.
            let full = w.upper + w.fore;
            let seen = arm.to.clamp_length_max(full);
            let d2 = seen.length().max(1e-3);
            let d3 = (d2 * d2 + arm.forward * arm.forward)
                .sqrt()
                .clamp(1e-3, full);
            // The elbow: the two bones meet (in the arm's plane, the elbow
            // bent down and out), seen from the front.
            let a = (w.upper * w.upper + d3 * d3 - w.fore * w.fore) / (2.0 * d3);
            let h = (w.upper * w.upper - a * a).max(0.0).sqrt() * (d2 / d3).max(0.3);
            let dir = seen / d2;
            let elbow = dir * a * (d2 / d3) + Vec2::new(dir.y, -dir.x) * h;
            let mirror = |v: Vec2| Vec2::new(k * v.x, v.y);
            let (s_i, e_i, w_i) = if k < 0.0 {
                (lm::LEFT_SHOULDER, lm::LEFT_ELBOW, lm::LEFT_WRIST)
            } else {
                (lm::RIGHT_SHOULDER, lm::RIGHT_ELBOW, lm::RIGHT_WRIST)
            };
            put(s_i, sh, &mut n);
            put(e_i, sh + mirror(elbow), &mut n);
            put(w_i, sh + mirror(seen), &mut n);
        }
        let hip_y = sy - w.torso;
        let leg = hip_y * 0.5;
        for (k, (h, kn, an)) in [
            (-1.0f32, (lm::LEFT_HIP, lm::LEFT_KNEE, lm::LEFT_ANKLE)),
            (1.0, (lm::RIGHT_HIP, lm::RIGHT_KNEE, lm::RIGHT_ANKLE)),
        ] {
            put(h, Vec2::new(k * w.half_width * 0.6, hip_y), &mut n);
            put(kn, Vec2::new(k * w.half_width * 0.6, hip_y - leg), &mut n);
            put(an, Vec2::new(k * w.half_width * 0.6, 0.06), &mut n);
        }
        j
    }

    pub fn body(w: &Who, left: Arm, right: Arm, seed: u64) -> Body {
        Body::from_joints(0, joints(w, 0.0, left, right, seed))
    }

    /// Runs a script (time -> left arm, right arm) at 30 Hz for `secs`,
    /// armed at 0.5 s after a second of standing (for the build); the
    /// picks and when.
    fn run(
        w: &Who,
        secs: f32,
        seed: u64,
        script: impl Fn(f32) -> (Arm, Arm),
    ) -> (Vec<(f32, usize)>, PadReader) {
        let mut r = PadReader::default();
        let dt = 1.0 / 30.0;
        let mut out = Vec::new();
        let mut t = -1.0;
        while t < 0.0 {
            r.update(
                &body(w, hang(w), hang(w), seed + (t * 1000.0) as u64),
                t,
                dt,
            );
            t += dt;
        }
        r.arm(0.5);
        let mut k = 0;
        while t < secs {
            let (l, rt) = script(t);
            k += 1;
            if let Some(PadEvent::Picked(p)) = r.update(&body(w, l, rt, seed * 7919 + k), t, dt) {
                out.push((t, p));
            }
            t += dt;
        }
        (out, r)
    }

    /// The arm on pad `i`'s side reaches it (from `at`), the other rests.
    fn reaching(w: &Who, i: usize, at: f32, ext: f32) -> impl Fn(f32) -> (Arm, Arm) + '_ {
        move |t| {
            let k = ((t - at) / 0.5).clamp(0.0, 1.0);
            let from = hang(w);
            let to = reach(w, i, ext);
            let arm = Arm {
                to: from.to.lerp(to.to, k),
                forward: to.forward * k,
            };
            if side(i) < 0.0 {
                (arm, hang(w))
            } else {
                (hang(w), arm)
            }
        }
    }

    #[test]
    fn every_pad_is_in_reach_for_children_and_grown_ups() {
        for w in &EVERYONE {
            for i in 0..PADS {
                // A straight arm, and a child's lazy, bent reach.
                for ext in [1.0, 0.8] {
                    let (picks, r) = run(w, 3.0, 11 + i as u64, reaching(w, i, 0.6, ext));
                    assert_eq!(
                        picks.len(),
                        1,
                        "{} pad {i} reach {ext}: picks {picks:?} (build {:?}, hands {:?}, spot {:?})",
                        w.name,
                        r.build,
                        r.hands,
                        r.build.spot(i)
                    );
                    assert_eq!(picks[0].1, i, "{} pad {i}", w.name);
                    // About the hold after the hand gets there, not before.
                    assert!(
                        picks[0].0 > 0.6 + HOLD * 0.9 && picks[0].0 < 0.6 + 0.5 + HOLD + 0.3,
                        "{} pad {i}: at {}",
                        w.name,
                        picks[0].0
                    );
                }
            }
        }
    }

    #[test]
    fn pads_follow_each_body_and_stay_out_to_the_side() {
        for w in &EVERYONE {
            let (_, r) = run(w, 1.0, 3, |_| (hang(w), hang(w)));
            let b = r.build;
            let arm = (w.upper + w.fore) / w.torso;
            assert!(
                (b.arm - arm).abs() < 0.12,
                "{}: arm {} measured {}",
                w.name,
                arm,
                b.arm
            );
            assert!(
                (b.half_width - w.half_width / w.torso).abs() < 0.08,
                "{}: {:?}",
                w.name,
                b
            );
            let head = w.torso * 0.45 / w.torso;
            for i in 0..PADS {
                let p = b.spot(i);
                // Out to the side, clear of the body's outline.
                assert!(
                    p.x.abs() - DRAWN > b.half_width * 0.6 - 0.2,
                    "{} pad {i} {p:?}",
                    w.name
                );
                // Within the arm's reach of its shoulder.
                assert!(p.distance(b.shoulder(i)) < b.arm, "{} pad {i}", w.name);
                if high(i) {
                    // About head height: not overhead.
                    assert!(
                        (p.y - head).abs() < 0.2,
                        "{} high pad at {} (head {head})",
                        w.name,
                        p.y
                    );
                    assert!(p.y < 0.75);
                } else {
                    // About hip height (the hips are 1 torso down), but
                    // out beyond them.
                    assert!(p.y < -0.6 && p.y > -1.1, "{} low pad at {}", w.name, p.y);
                    assert!(
                        p.x.abs() > b.half_width + 0.5,
                        "{} low pad x {}",
                        w.name,
                        p.x
                    );
                }
            }
            // High and low pads on a side never overlap.
            assert!(
                b.spot(0).distance(b.spot(2)) > 2.0 * DRAWN,
                "{}: {:?} {:?}",
                w.name,
                b.spot(0),
                b.spot(2)
            );
        }
    }

    #[test]
    fn resting_hands_choose_nothing() {
        type Pose = fn(&Who) -> Arm;
        let poses: [(&str, Pose); 7] = [
            ("hanging", hang),
            ("on the hip", on_hip),
            ("on the tummy", tummy),
            ("scratching the head", head),
            ("raised overhead", overhead),
            ("raised in front", up_front),
            ("out level", out_level),
        ];
        for w in &EVERYONE {
            for (name, pose) in poses {
                for (l, rt) in [(pose(w), hang(w)), (hang(w), pose(w)), (pose(w), pose(w))] {
                    // Both arms out level is a stretch: never a pick
                    // (each on its own is nowhere near a pad either).
                    let (picks, r) = run(w, 4.0, 5, move |_| (l, rt));
                    assert!(
                        picks.is_empty(),
                        "{}: {name}: picked {picks:?} (hands {:?})",
                        w.name,
                        r.hands
                    );
                }
            }
        }
    }

    #[test]
    fn both_hands_on_two_pads_is_a_stretch_not_a_pick() {
        for w in &EVERYONE {
            let (picks, _) = run(w, 4.0, 9, |_| (reach(w, 0, 1.0), reach(w, 1, 1.0)));
            assert!(picks.is_empty(), "{}: {picks:?}", w.name);
            let (picks, _) = run(w, 4.0, 9, |_| (reach(w, 2, 1.0), reach(w, 3, 1.0)));
            assert!(picks.is_empty(), "{}: {picks:?}", w.name);
        }
    }

    #[test]
    fn a_quick_pass_over_a_pad_is_not_a_pick() {
        for w in &EVERYONE {
            // On the pad for under half the hold, then away.
            let (picks, _) = run(w, 4.0, 13, |t| {
                if (1.0..1.0 + HOLD * 0.45).contains(&t) {
                    (hang(w), reach(w, 1, 1.0))
                } else {
                    (hang(w), hang(w))
                }
            });
            assert!(picks.is_empty(), "{}: {picks:?}", w.name);
        }
    }

    #[test]
    fn a_hand_left_on_a_pad_must_leave_it_first() {
        let w = &CHILD;
        let mut r = PadReader::default();
        let dt = 1.0 / 30.0;
        let mut t = 0.0;
        let on = || body(w, hang(w), reach(w, 1, 1.0), 4);
        let off = || body(w, hang(w), hang(w), 4);
        // The hand is on pad 1 as the answers arrive: nothing, however long.
        r.arm(0.0);
        while t < 3.0 {
            assert_eq!(
                r.update(&on(), t, dt)
                    .filter(|e| matches!(e, PadEvent::Picked(_))),
                None,
                "picked at {t}"
            );
            t += dt;
        }
        // Away and back: now it counts.
        let mut picked = None;
        while t < 6.0 {
            let b = if t < 3.5 { off() } else { on() };
            if let Some(PadEvent::Picked(p)) = r.update(&b, t, dt) {
                picked = Some(p);
                break;
            }
            t += dt;
        }
        assert_eq!(picked, Some(1));
    }

    #[test]
    fn nothing_counts_before_the_answers_arrive() {
        let w = &ADULT;
        let mut r = PadReader::default();
        let dt = 1.0 / 30.0;
        r.arm(2.0);
        let mut t = 0.0;
        // Reaching before they're armed: no pick until after 2 s, then the
        // hand (still there, but it wasn't there when armed... it was,
        // the reader blocks pads touched as the answers arrive).
        let mut picks = Vec::new();
        while t < 1.9 {
            if let Some(PadEvent::Picked(p)) =
                r.update(&body(w, hang(w), reach(w, 3, 1.0), 1), t, dt)
            {
                picks.push(p);
            }
            t += dt;
        }
        assert!(picks.is_empty(), "{picks:?}");
    }
}
