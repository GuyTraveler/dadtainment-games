//! What each hand did: its recent track (body-relative, in torso lengths,
//! so a lean or a step is not a swing), cut into strokes, and whether it is
//! flailing.
//!
//! A stroke is one deliberate movement: it starts when the hand speeds up,
//! and ends when it slows down, turns more than ~70 degrees, or has gone on
//! for 0.7 s. Notes are judged on whole strokes (start-to-end displacement,
//! speed, timing), never on a single frame's velocity, so the direction a
//! hand really went is what counts (waving the arms up and down must never
//! count as a move in the wrong direction).
//!
//! Flailing: four or more quick back-and-forth strokes in a row (each
//! starting within 0.15 s of the last one's end, opposite ways, inside
//! 0.9 s), most of them not taken by a note. While a hand flails (and for
//! 0.4 s after) it scores nothing. Deliberate fast play (Expert: a note per
//! hand every 0.33 s) is not flailing, because its strokes are taken by
//! notes.
//!
//! Everything here is plain data, tested with synthetic wrist tracks below.

use std::collections::VecDeque;

use dadtainment_sdk::Vec2;

/// Speeds (torso lengths per second) that start and end a stroke.
pub const V_START: f32 = 1.4;
pub const V_END: f32 = 0.7;
/// Velocity is measured over this span (s): a few camera frames.
const SPAN: f32 = 0.1;
/// A stroke is cut after this long (s).
const MAX_STROKE: f32 = 0.8;
/// A stroke ends when the hand turns more than ~100 degrees from the way
/// it set off (a grown-up's long swing from over the head bends as it
/// goes; back-and-forth still splits: the hand stops to turn round).
const TURN_COS: f32 = -0.17;
/// A wrist the camera loses this briefly (an arm crossing in front of the
/// body) doesn't end its stroke.
const DROPOUT: f32 = 0.25;
/// Strokes shorter than this (torso lengths) are fidgets, not moves.
pub const MIN_STROKE: f32 = 0.25;

// ---- swing notes (Slash arrows) ------------------------------------------

/// A swing counts within this many seconds of the beat (its fastest moment).
pub const SWING_WINDOW: f32 = 0.32;
/// ... and is Perfect within this.
pub const SWING_PERFECT: f32 = 0.15;
/// The shortest swing (torso lengths: about a forearm's length).
pub const SWING_LEN: f32 = 0.45;
/// Direction: the swing's own bin of the eight (within 22.5 degrees of the
/// chevron)...
pub const SWING_COS: f32 = 0.924;
/// ... or, for up and down, within 35 degrees: a grown-up's long arm
/// swings down (or up) in an arc, so its chord leans further off vertical
/// (after the rework, grown-ups couldn't trigger up and down swipes).
pub const SWING_COS_VERTICAL: f32 = 0.819;
/// The swing's average speed along the arrow (torso lengths per second).
pub const SWING_SPEED: f32 = 1.2;
/// The swing passes this close to the body's middle (torso lengths): in
/// front of the body, beside it, or from over the head all count.
pub const SWING_ZONE: f32 = 2.4;
/// A full swing the wrong way this close to the beat spends the note (not
/// wider: bringing the hand back before the next swing is no mistake).
pub const SPOIL_WINDOW: f32 = 0.12;
/// How long after the beat an arrow waits for a swing still under way.
pub const SWING_LATE: f32 = SWING_WINDOW + 0.45;

/// A finished stroke of one hand (positions body-relative, torso lengths;
/// times in song seconds of the body seen).
#[derive(Clone, Debug)]
pub struct Stroke {
    pub t0: f32,
    pub t1: f32,
    /// When it was fastest, and that speed.
    pub t_peak: f32,
    pub peak: f32,
    pub path: Vec<Vec2>,
}

impl Stroke {
    pub fn from(&self) -> Vec2 {
        self.path[0]
    }
    pub fn to(&self) -> Vec2 {
        *self.path.last().unwrap_or(&Vec2::ZERO)
    }
    pub fn delta(&self) -> Vec2 {
        self.to() - self.from()
    }
    pub fn len(&self) -> f32 {
        self.delta().length()
    }
    pub fn dir(&self) -> Vec2 {
        self.delta().normalize_or_zero()
    }
    /// How close the hand's path came to `p`.
    pub fn closest(&self, p: Vec2) -> f32 {
        if self.path.len() < 2 {
            return self.from().distance(p);
        }
        self.path
            .windows(2)
            .map(|w| {
                let (a, b) = (w[0], w[1]);
                let ab = b - a;
                let k = if ab.length_squared() > 1e-9 {
                    ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (a + ab * k).distance(p)
            })
            .fold(f32::INFINITY, f32::min)
    }
}

/// What a stroke does to a swing note.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Verdict {
    /// The right swing: how far from the beat (s).
    Hit(f32),
    /// A full, fast swing the opposite way on the beat: the note is spent
    /// (its rebound cannot count).
    Spoil,
    /// Nothing to do with this note.
    Nothing,
}

/// A stroke against a swing note: `want` the arrow's direction (unit,
/// screen space), `time` its beat. Everything is in the player's own torso
/// lengths (body-relative), so a grown-up and a child are judged alike.
pub fn swing_verdict(s: &Stroke, want: Vec2, time: f32) -> Verdict {
    swing_verdict_within(s, want, time, SWING_WINDOW)
}

/// `swing_verdict` with the level's own timing window (s).
pub fn swing_verdict_within(s: &Stroke, want: Vec2, time: f32, window: f32) -> Verdict {
    let dt = s.t_peak - time;
    let len = s.len();
    if dt.abs() > window || len < SWING_LEN || s.closest(Vec2::ZERO) > SWING_ZONE {
        return Verdict::Nothing;
    }
    let cos = s.dir().dot(want);
    let along = s.delta().dot(want) / (s.t1 - s.t0).max(0.05);
    let tolerance = if want.x.abs() < 0.1 {
        SWING_COS_VERTICAL
    } else {
        SWING_COS
    };
    if cos >= tolerance && along >= SWING_SPEED {
        Verdict::Hit(dt)
    } else if cos <= -0.5 && len >= 0.6 && dt.abs() <= SPOIL_WINDOW && s.peak >= 2.5 {
        Verdict::Spoil
    } else {
        Verdict::Nothing
    }
}

/// The unit direction of a Slash arrow (0 = up, clockwise in 8 steps).
pub fn arrow_dir(dir: u8) -> Vec2 {
    Vec2::from_angle(std::f32::consts::FRAC_PI_2 - dir as f32 * std::f32::consts::FRAC_PI_4)
}

// ---- one hand -------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Past {
    t0: f32,
    t1: f32,
    dir: Vec2,
    matched: bool,
}

/// One hand's recent motion.
#[derive(Default)]
pub struct HandMotion {
    hist: VecDeque<(f32, Vec2)>,
    cur: Option<Stroke>,
    /// The stroke under way was credited to a note (Catch touches).
    cur_credited: bool,
    recent: VecDeque<Past>,
    flail_until: f32,
}

impl HandMotion {
    /// The hand's position at body time `t` (body-relative, torso lengths;
    /// None: not seen). Returns a stroke that has just finished.
    pub fn push(&mut self, t: f32, p: Option<Vec2>) -> Option<Stroke> {
        let Some(p) = p else {
            // Lost for a moment (an arm in front of the body): carry on.
            if self.hist.back().is_some_and(|s| t - s.0 <= DROPOUT) {
                return None;
            }
            self.hist.clear();
            return self.finish();
        };
        self.hist.push_back((t, p));
        while self.hist.len() > 2 && self.hist[1].0 <= t - 0.5 {
            self.hist.pop_front();
        }
        // Velocity over the last SPAN.
        let (t_old, p_old) = self
            .hist
            .iter()
            .rev()
            .find(|s| s.0 <= t - SPAN)
            .copied()
            .unwrap_or(self.hist[0]);
        let v = if t - t_old > 1e-3 {
            (p - p_old) / (t - t_old)
        } else {
            Vec2::ZERO
        };
        let speed = v.length();
        let mut done = None;
        if let Some(s) = &mut self.cur {
            let dir = p - s.from();
            let turned = dir.length() > 0.15 && v.dot(dir.normalize_or_zero()) < TURN_COS * speed;
            if speed < V_END || turned || t - s.t0 > MAX_STROKE {
                done = self.finish();
                // A turn starts the next stroke at once, from the turn.
                if turned && speed >= V_START {
                    let from = done.as_ref().map_or(p_old, |d| d.to());
                    self.start(t - SPAN * 0.5, from, p, speed, t);
                }
            } else {
                if s.path.last() != Some(&p) {
                    s.path.push(p);
                }
                if speed > s.peak {
                    s.peak = speed;
                    s.t_peak = t - SPAN * 0.5;
                }
                s.t1 = t;
            }
        } else if speed >= V_START {
            self.start(t_old, p_old, p, speed, t);
        }
        done
    }

    fn start(&mut self, t0: f32, from: Vec2, p: Vec2, speed: f32, t: f32) {
        self.cur = Some(Stroke {
            t0,
            t1: t,
            t_peak: t - SPAN * 0.5,
            peak: speed,
            path: vec![from, p],
        });
        self.cur_credited = false;
    }

    fn finish(&mut self) -> Option<Stroke> {
        let s = self.cur.take()?;
        let credited = std::mem::take(&mut self.cur_credited);
        if s.len() < MIN_STROKE {
            return None;
        }
        if credited {
            // Taken by a Catch note while under way.
            self.remember(&s, true);
            return None;
        }
        Some(s)
    }

    fn remember(&mut self, s: &Stroke, matched: bool) {
        self.recent.push_back(Past {
            t0: s.t0,
            t1: s.t1,
            dir: s.dir(),
            matched,
        });
        while self.recent.len() > 12 || self.recent.front().is_some_and(|p| p.t1 < s.t1 - 2.0) {
            self.recent.pop_front();
        }
    }

    /// Whether `s` (just finished, not yet taken by a note) continues a
    /// flail: quick alternating strokes, each starting within 0.15 s of the
    /// last one's end (3 inside 0.6 s, or 4 inside 1.1 s), most not taken.
    pub fn flailing_with(&self, s: &Stroke) -> bool {
        let mut n = 1;
        let mut unmatched = 1;
        let (mut next_t0, mut next_dir) = (s.t0, s.dir());
        let mut flail = false;
        for p in self.recent.iter().rev() {
            if next_t0 - p.t1 > 0.15 || p.dir.dot(next_dir) > -0.3 || p.t0 < s.t1 - 1.1 {
                break;
            }
            n += 1;
            unmatched += !p.matched as usize;
            next_t0 = p.t0;
            next_dir = p.dir;
            let span = s.t1 - p.t0;
            flail |= unmatched * 2 > n && (n >= 3 && span <= 0.6 || n >= 4);
        }
        flail
    }

    /// Records a finished stroke's outcome (`matched`: a note took it).
    /// An untaken stroke that continues a flail keeps the hand flailing
    /// for 0.4 s.
    pub fn record(&mut self, s: &Stroke, matched: bool) {
        if !matched && self.flailing_with(s) {
            self.flail_until = self.flail_until.max(s.t1 + 0.4);
        }
        self.remember(s, matched);
    }

    /// The hand is flailing at `t` (it scores nothing).
    pub fn flailing(&self, t: f32) -> bool {
        t < self.flail_until
    }

    /// A Catch note took this hand's move at `t`: the stroke under way, or
    /// one that just ended, is not a flail.
    pub fn credit(&mut self, t: f32) {
        if self.cur.is_some() {
            self.cur_credited = true;
        }
        if let Some(p) = self.recent.back_mut() {
            if p.t1 >= t - 0.2 {
                p.matched = true;
            }
        }
    }
}

// ---- body moves -------------------------------------------------------------

/// The net turn (radians, signed) from angle `a` to `b`.
pub fn turn(a: f32, b: f32) -> f32 {
    let mut d = b - a;
    while d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    while d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    const FPS: f32 = 60.0;
    /// The camera's rate: the hand moves in 30 Hz steps under 60 fps frames.
    const POSE_HZ: f32 = 30.0;

    /// A synthetic wrist track: `f(t)` the hand (torso lengths), sampled
    /// like the game sees it, from `t0` to `t1`.
    fn run(m: &mut HandMotion, t0: f32, t1: f32, f: impl Fn(f32) -> Vec2) -> Vec<Stroke> {
        let mut out = Vec::new();
        let mut t = t0;
        while t <= t1 {
            let pose_t = (t * POSE_HZ).floor() / POSE_HZ;
            if let Some(s) = m.push(t, Some(f(pose_t))) {
                out.push(s);
            }
            t += 1.0 / FPS;
        }
        out
    }

    /// A smooth swing from `a` to `b` taking `dur`, centred on `at`.
    fn swing(a: Vec2, b: Vec2, at: f32, dur: f32) -> impl Fn(f32) -> Vec2 {
        move |t| {
            let k = ((t - (at - dur * 0.5)) / dur).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            a + (b - a) * k
        }
    }

    /// Up/down flailing beside the body at `hz` full cycles per second.
    fn flail(hz: f32, amp: f32) -> impl Fn(f32) -> Vec2 {
        move |t| Vec2::new(0.9, amp * (t * hz * std::f32::consts::TAU).sin())
    }

    /// The game's matching: each finished stroke against the open swing
    /// notes of its hand, in time order; the first it hits takes it.
    /// Notes: (beat, arrow dir). Returns per note: Some(dt) when met.
    fn play(notes: &[(f32, u8)], t1: f32, f: impl Fn(f32) -> Vec2) -> Vec<Option<f32>> {
        let mut m = HandMotion::default();
        let strokes = run(&mut m, 0.0, t1, f);
        judge(notes, strokes)
    }

    fn judge(notes: &[(f32, u8)], strokes: Vec<Stroke>) -> Vec<Option<f32>> {
        let mut open: Vec<Option<Option<f32>>> = vec![None; notes.len()];
        // (Strokes come out in order; replay them through record.)
        let mut m2 = HandMotion::default();
        for s in strokes {
            let flailing = m2.flailing_with(&s) || m2.flailing(s.t0);
            let mut matched = false;
            for (k, &(time, dir)) in notes.iter().enumerate() {
                if open[k].is_some() {
                    continue;
                }
                match swing_verdict(&s, arrow_dir(dir), time) {
                    Verdict::Hit(dt) if !flailing => {
                        open[k] = Some(Some(dt));
                        matched = true;
                        break;
                    }
                    Verdict::Spoil => {
                        open[k] = Some(None);
                        break;
                    }
                    _ => {}
                }
            }
            m2.record(&s, matched);
        }
        open.into_iter().map(|o| o.flatten()).collect()
    }

    // ---- phone scale: world units, a ~190-unit torso, camera jitter ----

    /// A body on the phone: its torso length (world units) and how far its
    /// hand reaches (torso lengths).
    struct Build {
        torso: f32,
        reach: f32,
        /// How long a full swing takes (s).
        swing: f32,
    }
    const ADULT: Build = Build {
        torso: 190.0,
        reach: 1.45,
        swing: 0.4,
    };
    const CHILD: Build = Build {
        torso: 120.0,
        reach: 0.9,
        swing: 0.25,
    };

    /// A wrist track in world units, seen at `hz` (25-30 Hz, as the phone's
    /// camera) with ~3 units of jitter, handed to the motion in the
    /// player's torso lengths (round.rs divides by the torso the same way).
    fn run_world(
        b: &Build,
        hz: f32,
        t1: f32,
        f: impl Fn(f32) -> Vec2,
        gaps: &[(f32, f32)],
    ) -> Vec<Stroke> {
        let mut m = HandMotion::default();
        let mut out = Vec::new();
        let mut t = 0.0;
        let mut seed = 7u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        };
        let mut last = (-1.0, Vec2::ZERO);
        while t <= t1 {
            let pose_t = (t * hz).floor() / hz;
            if pose_t != last.0 {
                last = (pose_t, f(pose_t) + Vec2::new(noise(), noise()) * 6.0);
            }
            let lost = gaps.iter().any(|&(a, b)| t >= a && t < b);
            if let Some(s) = m.push(t, (!lost).then_some(last.1 / b.torso)) {
                out.push(s);
            }
            t += 1.0 / FPS;
        }
        out
    }

    /// A swing in world units for build `b`, in direction `dir`, through
    /// `through` (torso lengths from the shoulders' centre), on beat `at`.
    fn world_swing(b: &Build, dir: u8, through: Vec2, at: f32) -> impl Fn(f32) -> Vec2 {
        let d = arrow_dir(dir) * b.reach * 0.5 * b.torso;
        let c = through * b.torso;
        swing(c - d, c + d, at, b.swing)
    }

    #[test]
    fn every_direction_at_phone_scale_for_grown_ups_and_children() {
        for (name, b) in [("adult", ADULT), ("child", CHILD)] {
            for hz in [25.0, 27.0, 30.0] {
                for dir in 0..8u8 {
                    // Beside the body, and in front of it.
                    for through in [Vec2::new(0.6, 0.1), Vec2::new(0.1, -0.1)] {
                        let r = judge(
                            &[(1.0, dir)],
                            run_world(&b, hz, 2.0, world_swing(&b, dir, through, 1.0), &[]),
                        );
                        assert!(
                            r[0].is_some(),
                            "{name} at {hz} Hz, dir {dir} through {through}: missed"
                        );
                        // ... and never the opposite chevron.
                        let r = judge(
                            &[(1.0, (dir + 4) % 8)],
                            run_world(&b, hz, 2.0, world_swing(&b, dir, through, 1.0), &[]),
                        );
                        assert!(
                            r[0].is_none(),
                            "{name} at {hz} Hz, dir {dir}: met the opposite"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_grown_ups_overhead_downswing_in_an_arc_counts() {
        // From over the head, out and down past the hip in an arc (the
        // arm swings round the shoulder): its chord leans ~30 degrees.
        let b = ADULT;
        let arc = |t: f32| {
            let k = ((t - 0.8) / 0.4).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            let a = std::f32::consts::FRAC_PI_2 * 1.05 - k * 2.2;
            (Vec2::new(0.35, 0.0) + Vec2::from_angle(a) * 1.4) * b.torso
        };
        let r = judge(&[(1.0, 4)], run_world(&b, 27.0, 2.0, arc, &[]));
        assert!(r[0].is_some(), "{r:?}");
        // And the same arc upward.
        let up = |t: f32| arc(2.0 - t);
        let r = judge(&[(1.0, 0)], run_world(&b, 27.0, 2.0, up, &[]));
        assert!(r[0].is_some(), "{r:?}");
    }

    #[test]
    fn an_arm_lost_for_a_moment_in_front_of_the_body_still_counts() {
        let b = ADULT;
        let f = world_swing(&b, 4, Vec2::new(0.0, 0.0), 1.0);
        let r = judge(&[(1.0, 4)], run_world(&b, 27.0, 2.0, f, &[(0.95, 1.07)]));
        assert!(r[0].is_some());
    }

    #[test]
    fn diagonals_stay_in_their_own_bin() {
        // A down-right swing (3) is not a right (2) or a down (4) slash.
        let b = ADULT;
        for (want, other) in [(3u8, 2u8), (1, 2), (5, 6), (7, 6)] {
            let r = judge(
                &[(1.0, other)],
                run_world(
                    &b,
                    27.0,
                    2.0,
                    world_swing(&b, want, Vec2::new(0.6, 0.0), 1.0),
                    &[],
                ),
            );
            assert!(r[0].is_none(), "diagonal {want} met {other}");
        }
    }

    #[test]
    fn flailing_at_phone_scale_scores_nothing_sideways_and_little_up() {
        for b in [ADULT, CHILD] {
            let pump = move |t: f32| {
                Vec2::new(0.6, 0.9 * (t * 3.0 * std::f32::consts::TAU).sin()) * b.torso
            };
            let side: Vec<(f32, u8)> = (0..6)
                .map(|k| (1.0 + k as f32 * 0.6, [2, 6, 1, 3, 5, 7][k]))
                .collect();
            let r = judge(&side, run_world(&b, 27.0, 5.0, pump, &[]));
            assert!(r.iter().all(|x| x.is_none()), "{r:?}");
            let ups: Vec<(f32, u8)> = (0..6).map(|k| (1.5 + k as f32 * 0.6, 0)).collect();
            let r = judge(&ups, run_world(&b, 27.0, 5.5, pump, &[]));
            assert!(r.iter().filter(|x| x.is_some()).count() <= 1, "{r:?}");
        }
    }

    #[test]
    fn a_swing_in_the_arrows_direction_scores() {
        // Down arrow (4) at 1.0 s: hand from above the shoulder to below.
        let r = play(
            &[(1.0, 4)],
            2.0,
            swing(Vec2::new(1.1, 0.7), Vec2::new(1.1, -0.7), 1.0, 0.25),
        );
        let dt = r[0].expect("a down swing meets a down arrow");
        assert!(dt.abs() <= SWING_PERFECT, "on the beat: {dt}");
        // Right arrow (2) from the side, outward.
        let r = play(
            &[(1.0, 2)],
            2.0,
            swing(Vec2::new(0.4, 0.0), Vec2::new(1.5, 0.1), 1.0, 0.3),
        );
        assert!(r[0].is_some());
        // Diagonal up-right (1).
        let r = play(
            &[(1.0, 1)],
            2.0,
            swing(Vec2::new(0.6, -0.6), Vec2::new(1.4, 0.3), 1.0, 0.3),
        );
        assert!(r[0].is_some());
    }

    #[test]
    fn the_opposite_direction_does_not() {
        let r = play(
            &[(1.0, 0)],
            2.0,
            swing(Vec2::new(1.1, 0.7), Vec2::new(1.1, -0.7), 1.0, 0.25),
        );
        assert_eq!(r[0], None, "a down swing never meets an up arrow");
        let r = play(
            &[(1.0, 2)],
            2.0,
            swing(Vec2::new(1.5, 0.0), Vec2::new(0.4, 0.0), 1.0, 0.3),
        );
        assert_eq!(r[0], None);
    }

    #[test]
    fn off_by_more_than_38_degrees_does_not() {
        // A swing 45 degrees off a down arrow (down-right) misses it...
        let r = play(
            &[(1.0, 4)],
            2.0,
            swing(Vec2::new(0.8, 0.5), Vec2::new(1.5, -0.2), 1.0, 0.25),
        );
        assert_eq!(r[0], None);
        // ... 25 degrees off still meets it (children: tolerant).
        let d = Vec2::from_angle(-std::f32::consts::FRAC_PI_2 + 0.44);
        let r = play(
            &[(1.0, 4)],
            2.0,
            swing(
                Vec2::new(1.0, 0.0) - d * 0.6,
                Vec2::new(1.0, 0.0) + d * 0.6,
                1.0,
                0.25,
            ),
        );
        assert!(r[0].is_some());
    }

    #[test]
    fn a_swing_far_from_the_beat_does_not() {
        let r = play(
            &[(1.0, 4)],
            2.5,
            swing(Vec2::new(1.1, 0.7), Vec2::new(1.1, -0.7), 1.5, 0.25),
        );
        assert_eq!(r[0], None);
    }

    #[test]
    fn a_tiny_twitch_does_not() {
        let r = play(
            &[(1.0, 4)],
            2.0,
            swing(Vec2::new(1.1, 0.1), Vec2::new(1.1, -0.15), 1.0, 0.1),
        );
        assert_eq!(r[0], None);
    }

    #[test]
    fn up_down_spam_never_meets_sideways_or_diagonal_arrows() {
        let notes: Vec<(f32, u8)> = (0..8)
            .map(|k| (1.0 + k as f32 * 0.6, [2, 1, 3, 2, 1, 3, 2, 1][k]))
            .collect();
        for hz in [1.5, 2.5, 4.0] {
            let r = play(&notes, 6.5, flail(hz, 0.8));
            assert!(
                r.iter().all(|x| x.is_none()),
                "{hz} Hz up/down spam met {r:?}"
            );
        }
    }

    #[test]
    fn spam_does_not_score_up_arrows_again_and_again() {
        // Up arrows every 0.6 s; arms pumping at 3 Hz the whole time.
        let notes: Vec<(f32, u8)> = (0..6).map(|k| (1.5 + k as f32 * 0.6, 0)).collect();
        let r = play(&notes, 5.5, flail(3.0, 0.8));
        let met = r.iter().filter(|x| x.is_some()).count();
        assert!(met <= 1, "spam met {met} up arrows: {r:?}");
        // Spam that starts right on the first beat: at most that one.
        let notes = [(1.0, 0), (1.6, 0), (2.2, 0)];
        let r = play(&notes, 3.5, |t| {
            if t < 0.9 {
                Vec2::new(0.9, -0.8)
            } else {
                flail(3.0, 0.8)(t - 0.9 - 0.25 / 3.0)
            }
        });
        assert!(r.iter().filter(|x| x.is_some()).count() <= 1, "{r:?}");
    }

    #[test]
    fn a_rebound_of_a_wrong_swing_does_not_count() {
        // Down at an up arrow on the beat, then straight back up.
        let f = |t: f32| {
            if t < 1.1 {
                swing(Vec2::new(1.1, 0.7), Vec2::new(1.1, -0.7), 1.0, 0.2)(t)
            } else {
                swing(Vec2::new(1.1, -0.7), Vec2::new(1.1, 0.7), 1.2, 0.2)(t)
            }
        };
        let r = play(&[(1.0, 0)], 2.0, f);
        assert_eq!(r[0], None);
    }

    #[test]
    fn one_swing_meets_one_note() {
        // Two up arrows 0.3 s apart (closer than any chart): one swing
        // between them meets only one.
        let r = play(
            &[(1.0, 0), (1.3, 0)],
            2.0,
            swing(Vec2::new(1.1, -0.7), Vec2::new(1.1, 0.7), 1.15, 0.25),
        );
        assert_eq!(r.iter().filter(|x| x.is_some()).count(), 1);
    }

    #[test]
    fn deliberate_play_scores_every_arrow() {
        // Normal: up, back down to rest, up again 0.6 s later (each beat).
        let notes = [(1.0, 0), (1.6, 0), (2.2, 0), (2.8, 4), (3.4, 0)];
        let f = |t: f32| {
            let (lo, hi) = (Vec2::new(1.1, -0.7), Vec2::new(1.1, 0.7));
            match t {
                t if t < 1.3 => swing(lo, hi, 1.0, 0.25)(t),
                t if t < 1.6 - 0.12 => swing(hi, lo, 1.33, 0.2)(t),
                t if t < 1.9 => swing(lo, hi, 1.6, 0.25)(t),
                t if t < 2.2 - 0.12 => swing(hi, lo, 1.93, 0.2)(t),
                t if t < 2.5 => swing(lo, hi, 2.2, 0.25)(t),
                t if t < 3.1 => swing(hi, lo, 2.8, 0.25)(t),
                t => swing(lo, hi, 3.4, 0.25)(t),
            }
        };
        let r = play(&notes, 4.0, f);
        assert!(r.iter().all(|x| x.is_some()), "{r:?}");
        // Expert: alternating down/up for one hand every 0.33 s.
        let notes: Vec<(f32, u8)> = (0..6)
            .map(|k| (1.0 + k as f32 * 0.33, if k % 2 == 0 { 4 } else { 0 }))
            .collect();
        let f = |t: f32| {
            let k = ((t - 1.0) / 0.33 + 0.5).floor().clamp(0.0, 5.0) as usize;
            let (lo, hi) = (Vec2::new(1.1, -0.6), Vec2::new(1.1, 0.6));
            let (a, b) = if k % 2 == 0 { (hi, lo) } else { (lo, hi) };
            swing(a, b, 1.0 + k as f32 * 0.33, 0.2)(t)
        };
        let r = play(&notes, 3.5, f);
        assert!(r.iter().all(|x| x.is_some()), "expert {r:?}");
    }

    #[test]
    fn a_desktop_bots_jump_counts_as_its_swing() {
        // The simulator's bots put the hand at the note's start 0.45 s
        // early (a jump in any direction), then jump it along the arrow on
        // the beat (round.rs moves their guide).
        for dir in 0..8u8 {
            let want = arrow_dir(dir);
            let zone = Vec2::new(1.0, 0.0);
            let (a, b) = (zone - want * 0.5, zone + want * 0.5);
            let rest = Vec2::new(0.3, -1.0);
            let f = move |t: f32| {
                if t < 0.55 {
                    rest
                } else if t < 0.98 {
                    a
                } else {
                    b
                }
            };
            let r = {
                let mut m = HandMotion::default();
                let mut out = None;
                for s in run(&mut m, 0.0, 2.0, f) {
                    if let Verdict::Hit(dt) = swing_verdict(&s, want, 1.0) {
                        out.get_or_insert(dt);
                    }
                }
                out
            };
            assert!(
                r.is_some_and(|dt| dt.abs() <= SWING_PERFECT),
                "dir {dir}: {r:?}"
            );
        }
    }

    #[test]
    fn a_hand_held_still_makes_no_strokes() {
        let mut m = HandMotion::default();
        let s = run(&mut m, 0.0, 3.0, |t| {
            Vec2::new(0.8, 0.2) + Vec2::new((t * 40.0).sin(), (t * 33.0).cos()) * 0.01
        });
        assert!(s.is_empty());
    }

    #[test]
    fn flailing_blocks_the_hand_for_a_moment() {
        let mut m = HandMotion::default();
        for s in run(&mut m, 0.0, 2.0, flail(3.0, 0.8)) {
            m.record(&s, false);
        }
        assert!(m.flailing(2.0));
        assert!(!m.flailing(3.0), "it wears off");
    }

    #[test]
    fn circles_turn_up_signed() {
        let mut total = 0.0;
        let mut prev = 0.0f32;
        for k in 1..=60 {
            let a = k as f32 * 0.21;
            total += turn(prev, a);
            prev = a;
        }
        assert!((total - 12.6).abs() < 1e-3);
        // Back and forth adds up to nothing.
        let mut total = 0.0;
        let mut prev = 0.0f32;
        for k in 1..=60 {
            let a = (k as f32 * 0.5).sin();
            total += turn(prev, a);
            prev = a;
        }
        assert!(total.abs() < 1.0);
    }

    /// A wrist track `f(t)` seen by a 30 Hz camera and fed to the judge at
    /// `fps` game frames a second (each frame sees the latest camera
    /// sample, as the game does), with the game clock's frame times.
    fn run_at(fps: f32, t0: f32, t1: f32, f: impl Fn(f32) -> Vec2) -> Vec<Stroke> {
        let mut m = HandMotion::default();
        let mut out = Vec::new();
        let mut t = t0;
        while t < t1 {
            let seen = (t * POSE_HZ).floor() / POSE_HZ;
            if let Some(s) = m.push(t, Some(f(seen))) {
                out.push(s);
            }
            t += 1.0 / fps;
        }
        out
    }

    #[test]
    fn the_frame_rate_does_not_change_the_verdict() {
        // The same swings (a child-sized smooth swing, and a desktop bot's
        // jump) judged at 30, 60, 110 and 153 game frames a second: every
        // rate meets every direction within the Perfect window. (Desktop
        // bots once met nothing in some two-player runs at 110-153 fps.)
        for fps in [30.0f32, 60.0, 110.0, 153.0] {
            for dir in 0..8u8 {
                let want = arrow_dir(dir);
                let zone = Vec2::new(0.9, 0.0);
                let (a, b) = (zone - want * 0.5, zone + want * 0.5);
                let smooth = move |t: f32| {
                    let u = ((t - 0.85) / 0.3).clamp(0.0, 1.0);
                    a.lerp(b, u * u * (3.0 - 2.0 * u))
                };
                let jump = move |t: f32| {
                    if t < 0.55 {
                        Vec2::new(0.3, -1.0)
                    } else if t < 0.98 {
                        a
                    } else {
                        b
                    }
                };
                for (name, track) in [("smooth", &smooth as &dyn Fn(f32) -> Vec2), ("jump", &jump)]
                {
                    let hit =
                        run_at(fps, 0.0, 2.0, track).iter().find_map(|s| {
                            match swing_verdict(s, want, 1.0) {
                                Verdict::Hit(dt) => Some(dt),
                                _ => None,
                            }
                        });
                    assert!(
                        hit.is_some_and(|dt| dt.abs() <= SWING_PERFECT),
                        "{fps} fps, dir {dir}, {name}: {hit:?}"
                    );
                }
            }
        }
    }
}
