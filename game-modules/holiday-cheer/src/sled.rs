//! Sledding: a run down the hill north of the village, through the snowy
//! forest, over little ramps, home into the village at dusk.
//!
//! - **Steer** by turning the body (the house rule: a body turn steers, not
//!   a lean), read by the SDK's `Turning`, calm and damped.
//! - **Crouch** (squat) to go faster.
//! - **Stars and presents** to collect; **ramps** give a small, soft
//!   airtime; **nothing crashes**: bumping a heap of snow slows you with a
//!   puff and a wobble, then you carry on.
//! - **Two players** ride side by side on the same hill (one camera behind
//!   both); if they drift apart the screen splits, each half following its
//!   own sled, and joins again when they come back together (Skybound's
//!   dynamic split, with its hysteresis). The one behind gets a gentle
//!   tailwind, so they mostly stay together.
//! - About 2 minutes from the top to the village, a little more with bumps
//!   (120 s or so; the test keeps it between 115 and 170 s).
//!
//! The course (`Course`) is a smooth centreline sampled every metre; the
//! hill's ground and forest are built in stretches of `CHUNK` metres, shown
//! only near the camera (budget.rs counts what each view has).

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Camera3, MaterialId, Mesh3, Pbr, Quat, Tf3, Vec3, look_rotation};
use dadtainment_sdk::ui::{PLAYER_COLORS, cream, gold, muted, player_light, z};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Shape, Tf, Vec2};

use crate::art;
use crate::body::Moves;
use crate::common::*;
use crate::mesh::*;
use crate::world::{Piece, Set, World};

/// The run's length (m) and where it starts (its top, north of the
/// village) and ends (just short of the square).
pub const LENGTH: f32 = 600.0;
const Z_TOP: f32 = -650.0;
const Z_END: f32 = -44.0;
const TOP_H: f32 = 64.0;
/// The ground and forest come in stretches this long.
pub const CHUNK: f32 = 75.0;
pub const CHUNKS: usize = 9;
/// The stretches shown: from this far behind the camera's riders to this
/// far ahead (the fog has the rest); the village shows from here on.
pub const SHOW_BEHIND: f32 = 15.0;
pub const SHOW_AHEAD: f32 = 120.0;
pub const VILLAGE_FROM: f32 = LENGTH - 120.0;
/// The track's half width (m) between its banks.
pub const HALF: f32 = 6.6;
/// Past the end, the sled glides to a stop within this far (m), on the
/// flat run-out into the village (short of the houses).
const RUN_OUT: f32 = 6.0;
/// Where the rider sits on the sled (sled space: on the deck, the back
/// half; +Z is the front).
const SEAT: Vec3 = Vec3::new(0.0, 0.22, -0.25);
/// Speeds (m/s): the usual, crouching adds this share, the least.
const BASE_V: f32 = 4.4;
/// The last HOME_STRETCH m run this much slower (a calm arrival).
const HOME_STRETCH: f32 = 170.0;
const HOME_SLOW: f32 = 0.18;
const CROUCH: f32 = 0.55;
const MIN_V: f32 = 2.0;
/// Sideways speed at a full turn (m/s), eased, its change capped (m/s per
/// s): calm (the old 4.2 m/s, eased 0.3 s, was too aggressive: a full turn swung the sled 44 degrees off the hill's line
/// in about half a second).
const STEER_V: f32 = 2.6;
const STEER_TAU: f32 = 0.45;
const STEER_ACCEL: f32 = 2.5;
/// A player's body turn (the SDK's `Turning`, -1..1) to the sled's steer:
/// a wider dead zone than the reader's (about 11 degrees in all: a glance
/// or a wobble on the sled never steers) and a gentle curve.
const STEER_DEAD: f32 = 0.12;
const STEER_CURVE: f32 = 1.5;

/// A player's body turn to the sled's steer (the dead zone and the curve).
pub fn calm_turn(turn: f32) -> f32 {
    let a = ((turn.abs() - STEER_DEAD) / (1.0 - STEER_DEAD)).clamp(0.0, 1.0);
    turn.signum() * a.powf(STEER_CURVE)
}

/// A star the riders have passed shrinks away over this many metres.
pub const PASS_SHRINK: f32 = 2.5;

/// The size of a star `passed` m behind the riders it is for: whole until
/// passed, then easing smoothly to nothing (a quiet shrink, no signal).
pub fn pass_scale(passed: f32) -> f32 {
    let k = (passed / PASS_SHRINK).clamp(0.0, 1.0);
    1.0 - k * k * (3.0 - 2.0 * k)
}

/// Eased 0..1 (smoothstep): a sled growing in or shrinking away.
pub fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// "Superstar!" comes every this many stars caught (together, in two).
pub fn superstar_every(two: bool) -> u32 {
    if two { 10 } else { 5 }
}

/// Stars fit the calm steering (a reach study found half the stars needed
/// near-perfect steering before). A star is caught within STAR_CATCH
/// m across (and 0.9 m along).
pub const STAR_CATCH: f32 = 1.5;
/// The gentle pull towards a star close ahead (m/s at most; within m).
pub const PULL_V: f32 = 0.5;
pub const PULL_SIDE: f32 = 2.0;
pub const PULL_AHEAD: f32 = 6.0;
/// The pull fades out over this long (s) when the player steers away.
pub const PULL_DROP: f32 = 0.12;
/// Arcs: five stars ARC_ALONG m apart, ARC_STEP m across each.
const ARC_ALONG: f32 = 5.5;
const ARC_STEP: f32 = 1.2;
/// Stepping stones: when a group starts more than STONE_HOP m across from
/// where the last star left the rider, a short leading line of stars
/// (STONE_GAP m apart) walks them over, no hop wider than STONE_HOP.
const STONE_HOP: f32 = 1.8;
const STONE_GAP: f32 = 6.0;
/// Two players' paired star lines, this far either side of the
/// one-rider line.
const PAIR_OFF: f32 = 1.4;
/// Bonus presents, this far further across past the end of a
/// stepping-stone line, at most this many a run.
const BONUS_ACROSS: f32 = 2.0;
const BONUS_MAX: u32 = 3;
/// A star changing line mid-run shrinks away or grows in over this
/// long (s), never popping.
const SWAP_SECS: f32 = 0.6;
/// Someone joining starts this far beside the other rider (m), on
/// their own side; the other drifts over at ROOM_V (m/s) if they must.
const JOIN_GAP: f32 = 2.4;
const ROOM_V: f32 = 0.9;
/// Split screen: apart past SPLIT_AT m, together within MERGE_AT, at least
/// SPLIT_HOLD s between changes; the divider slides over SPLIT_SECS.
const SPLIT_AT: f32 = 16.0;
const MERGE_AT: f32 = 9.0;
const SPLIT_HOLD: f32 = 2.0;
const SPLIT_SECS: f32 = 0.9;

/// One metre of the course.
#[derive(Clone, Copy, Debug)]
pub struct At {
    pub pos: Vec3,
    pub fwd: Vec3,
    pub right: Vec3,
    pub slope: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Star,
    Present(u32),
    Heap,
    Ramp,
}

/// Who a thing is for: everyone, the one-rider line, or in two
/// players each colour's own line (Red's left, Blue's right of it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lane {
    Both,
    Solo,
    Pair(usize),
}

impl Lane {
    /// In play with one rider or two.
    pub fn in_play(self, two: bool) -> bool {
        match self {
            Lane::Both => true,
            Lane::Solo => !two,
            Lane::Pair(_) => two,
        }
    }

    /// Rider `k` can catch it.
    pub fn for_rider(self, k: usize) -> bool {
        match self {
            Lane::Pair(p) => p == k,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub lane: Lane,
    pub kind: Kind,
    pub s: f32,
    pub x: f32,
}

#[derive(Clone)]
pub struct Course {
    pts: Vec<At>,
    pub things: Vec<Thing>,
}

/// The centreline before resampling, by distance down the slope (z).
fn raw(u: f32) -> Vec3 {
    let span = Z_END - Z_TOP;
    let k = (u / span).clamp(0.0, 1.0);
    // Winding through the forest, straightening into the village.
    let calm = 1.0 - smoothstep(0.78, 0.96, k);
    let x =
        (16.0 * (u / 52.0).sin() + 7.0 * (u / 21.0 + 1.0).sin()) * calm * smoothstep(0.0, 0.06, k);
    let fall = (1.0 - k).powf(1.25) * TOP_H;
    let waves = (1.1 * (u / 27.0).sin() + 0.6 * (u / 11.0).cos()) * calm * smoothstep(0.0, 0.1, k);
    Vec3::new(x, fall + waves, Z_TOP + u)
}

impl Course {
    pub fn new() -> Course {
        // Sample finely, then resample every metre of real length.
        let span = Z_END - Z_TOP;
        let fine: Vec<Vec3> = (0..=(span * 4.0) as usize)
            .map(|i| raw(i as f32 * 0.25))
            .collect();
        let mut cum = vec![0.0f32];
        for w in fine.windows(2) {
            cum.push(cum.last().unwrap() + w[0].distance(w[1]));
        }
        let total = *cum.last().unwrap();
        let n = LENGTH as usize + 40;
        let mut pos = Vec::with_capacity(n);
        let mut j = 0;
        for i in 0..n {
            let want = i as f32 * total / LENGTH * (LENGTH / (LENGTH + 0.0));
            let want = want.min(total);
            while j + 1 < cum.len() - 1 && cum[j + 1] < want {
                j += 1;
            }
            let f = ((want - cum[j]) / (cum[j + 1] - cum[j]).max(1e-4)).clamp(0.0, 1.0);
            pos.push(fine[j].lerp(fine[j + 1], f));
        }
        // Past the end it runs on flat into the village, straight on
        // (each metre a metre further: the run-out).
        let end = pos[LENGTH as usize];
        for (i, p) in pos.iter_mut().enumerate().skip(LENGTH as usize) {
            *p = end + Vec3::Z * (i as f32 - LENGTH);
        }
        let pts: Vec<At> = (0..pos.len())
            .map(|i| {
                let a = pos[i.saturating_sub(1)];
                let b = pos[(i + 1).min(pos.len() - 1)];
                let d = (b - a).normalize_or(Vec3::Z);
                let flat = Vec3::new(d.x, 0.0, d.z).normalize_or(Vec3::Z);
                let right = Vec3::Y.cross(-flat).normalize_or(Vec3::X);
                At {
                    pos: pos[i],
                    fwd: d,
                    right,
                    slope: -d.y / Vec3::new(d.x, 0.0, d.z).length().max(1e-3),
                }
            })
            .collect();
        let mut c = Course {
            pts,
            things: Vec::new(),
        };
        c.things = c.lay_out();
        c
    }

    /// The course at `s` m (interpolated).
    pub fn at(&self, s: f32) -> At {
        let s = s.clamp(0.0, (self.pts.len() - 2) as f32);
        let i = s.floor() as usize;
        let f = s - i as f32;
        let (a, b) = (self.pts[i], self.pts[i + 1]);
        At {
            pos: a.pos.lerp(b.pos, f),
            fwd: a.fwd.lerp(b.fwd, f).normalize(),
            right: a.right.lerp(b.right, f).normalize(),
            slope: a.slope + (b.slope - a.slope) * f,
        }
    }

    /// A point `x` m to the right of the centre at `s`, `h` above the snow.
    pub fn place(&self, s: f32, x: f32, h: f32) -> Vec3 {
        let a = self.at(s);
        a.pos + a.right * x + Vec3::Y * (h + bowl(x))
    }

    /// What lies along the run: stars in arcs and lines, presents, heaps
    /// of snow to steer round, and ramps. Deterministic.
    ///
    /// Fitted to the calm steering (the reach study):
    /// arcs are long and narrow (5.5 m along, 1.2 m across a star), and a
    /// group that starts far from where the last star left the rider is led
    /// to by stepping stones: a short leading line of the same stars, no
    /// hop wider than STONE_HOP. A group that the gap before it can't lead
    /// to is laid the other way round (nearer the line).
    fn lay_out(&self) -> Vec<Thing> {
        let mut v: Vec<Thing> = Vec::new();
        let mut s = 30.0;
        let mut k = 0u32;
        // Where the last star left the rider (the natural line), and where.
        let (mut line, mut line_s) = (0.0f32, 0.0f32);
        let mut bonus = 0u32;
        while s < LENGTH - 40.0 {
            k += 1;
            let r = hash(k * 31);
            let hashed = if hash(k * 7) < 0.5 { -1.0 } else { 1.0 };
            let group = |side: f32| -> (Vec<Thing>, f32) {
                let mut g = Vec::new();
                let advance = match k % 5 {
                    // A long, gentle arc of stars across the track.
                    0 | 3 => {
                        for i in 0..5 {
                            let x = side * ARC_STEP * (2.0 - i as f32);
                            g.push(Thing {
                                lane: Lane::Both,
                                kind: Kind::Star,
                                s: s + i as f32 * ARC_ALONG,
                                x,
                            });
                        }
                        40.0
                    }
                    // A heap to steer round, stars beside it.
                    1 => {
                        let x = side * (1.0 + r * 2.5);
                        g.push(Thing {
                            lane: Lane::Both,
                            kind: Kind::Heap,
                            s,
                            x,
                        });
                        for i in 0..3 {
                            g.push(Thing {
                                lane: Lane::Both,
                                kind: Kind::Star,
                                s: s - 4.0 + i as f32 * 4.0,
                                x: x - side * 3.0,
                            });
                        }
                        g.push(Thing {
                            lane: Lane::Both,
                            kind: Kind::Present(k),
                            s: s + 12.0,
                            x: -side * (2.0 + r),
                        });
                        34.0
                    }
                    // A ramp with stars over its landing.
                    2 => {
                        let x = side * r * 2.0;
                        g.push(Thing {
                            lane: Lane::Both,
                            kind: Kind::Ramp,
                            s,
                            x,
                        });
                        for i in 0..3 {
                            g.push(Thing {
                                lane: Lane::Both,
                                kind: Kind::Star,
                                s: s + 4.0 + i as f32 * 2.5,
                                x,
                            });
                        }
                        36.0
                    }
                    // A line of stars down one side, a present at its end.
                    _ => {
                        let x = side * (2.5 + r * 2.0);
                        for i in 0..4 {
                            g.push(Thing {
                                lane: Lane::Both,
                                kind: Kind::Star,
                                s: s + i as f32 * 4.0,
                                x,
                            });
                        }
                        g.push(Thing {
                            lane: Lane::Both,
                            kind: Kind::Present(k + 3),
                            s: s + 20.0,
                            x,
                        });
                        g.push(Thing {
                            lane: Lane::Both,
                            kind: Kind::Heap,
                            s: s + 26.0,
                            x: -x * 0.4,
                        });
                        38.0
                    }
                };
                (g, advance)
            };
            let first = |g: &[Thing]| {
                *g.iter()
                    .filter(|t| t.kind == Kind::Star)
                    .min_by(|a, b| a.s.total_cmp(&b.s))
                    .unwrap()
            };
            // How far the gap before the group can lead (stones STONE_GAP
            // apart, each hop at most STONE_HOP).
            let (mut g, mut advance) = group(hashed);
            let reach =
                |f: &Thing| (((f.s - line_s - 4.0) / STONE_GAP).floor().max(0.0) + 1.0) * STONE_HOP;
            let f = first(&g);
            if (f.x - line).abs() > reach(&f) {
                (g, advance) = group(-hashed);
            }
            let f = first(&g);
            let dx = f.x - line;
            let n = ((dx.abs() / STONE_HOP).ceil() as i32 - 1).max(0);
            let gap = ((f.s - line_s - 4.0) / (n + 1) as f32).min(STONE_GAP);
            for i in 1..=n {
                let mut st = Thing {
                    lane: Lane::Both,
                    kind: Kind::Star,
                    s: f.s - gap * (n + 1 - i) as f32,
                    x: line + dx * i as f32 / (n + 1) as f32,
                };
                // Clear of any heap (a stone never leads into a bump).
                while v.iter().chain(g.iter()).any(|h| {
                    h.kind == Kind::Heap && (h.s - st.s).abs() < 3.0 && (h.x - st.x).abs() < 1.6
                }) {
                    st.s -= 2.0;
                }
                v.push(st);
            }
            // A bonus present just past the end of a few
            // stepping-stone lines, BONUS_ACROSS further across than where
            // the line ends (a narrow catch, no pull): a treat for the bigger
            // swing. Riding past it costs nothing. One for the one-rider
            // line, and in two players one for each colour, placed from
            // that colour's own line.
            if n >= 1 && bonus < BONUS_MAX {
                let dir = dx.signum();
                let lines = [
                    (Lane::Solo, f.x),
                    (
                        Lane::Pair(0),
                        (f.x - PAIR_OFF).clamp(-(HALF - 1.0), HALF - 1.0),
                    ),
                    (
                        Lane::Pair(1),
                        (f.x + PAIR_OFF).clamp(-(HALF - 1.0), HALF - 1.0),
                    ),
                ];
                let ps = lines.map(|(lane, x)| Thing {
                    lane,
                    kind: Kind::Present(100 + bonus),
                    s: f.s + 2.0,
                    x: x + dir * BONUS_ACROSS,
                });
                let clear = ps.iter().all(|p| {
                    p.x.abs() <= HALF - 1.2
                        && !v.iter().chain(g.iter()).any(|h| {
                            matches!(h.kind, Kind::Heap | Kind::Ramp)
                                && (h.s - p.s).abs() < 4.0
                                && (h.x - p.x).abs() < 2.0
                        })
                });
                if clear {
                    v.extend(ps);
                    bonus += 1;
                }
            }
            let last = *g
                .iter()
                .filter(|t| t.kind == Kind::Star)
                .max_by(|a, b| a.s.total_cmp(&b.s))
                .unwrap();
            (line, line_s) = (last.x, last.s);
            v.extend(g);
            s += advance;
        }
        // Two players: every star line is laid as a pair, PAIR_OFF m
        // either side of the one-rider line (Red's left, Blue's right), so
        // each colour has stars of their own and nobody rides in single
        // file behind the other. Stepping stones are paired the same way.
        let solo: Vec<Thing> = v.iter().filter(|t| t.kind == Kind::Star).copied().collect();
        for t in v.iter_mut().filter(|t| t.kind == Kind::Star) {
            t.lane = Lane::Solo;
        }
        let heaps: Vec<Thing> = v.iter().filter(|t| t.kind == Kind::Heap).copied().collect();
        for t in solo {
            for (p, off) in [(0, -PAIR_OFF), (1, PAIR_OFF)] {
                let mut st = Thing {
                    lane: Lane::Pair(p),
                    kind: Kind::Star,
                    s: t.s,
                    x: (t.x + off).clamp(-(HALF - 1.0), HALF - 1.0),
                };
                while heaps
                    .iter()
                    .any(|h| (h.s - st.s).abs() < 2.5 && (h.x - st.x).abs() < 1.5)
                {
                    st.s -= 2.0;
                }
                v.push(st);
            }
        }
        v
    }
}

impl Default for Course {
    fn default() -> Self {
        Course::new()
    }
}

/// The run's snow at (x, z) where it comes into the village (its last
/// stretch runs straight down +Z at x = 0, then on flat): the village's
/// ground keeps under it (world.rs ground_h), so the sled never sinks.
pub fn run_surface(x: f32, z: f32) -> f32 {
    raw((z - Z_TOP).min(Z_END - Z_TOP)).y + bowl(x)
}

/// The track's cross-section: a gentle bowl between soft banks, then the
/// hillside rising into the forest.
pub fn bowl(x: f32) -> f32 {
    let a = x.abs();
    let floor = 0.012 * a * a;
    let bank = smoothstep(HALF - 0.5, HALF + 2.6, a) * 1.6;
    let side = (a - HALF - 2.6).max(0.0) * 0.22;
    floor + bank + side
}

/// One rider's sled.
#[derive(Clone, Copy, Debug)]
pub struct Rider {
    pub on: bool,
    pub s: f32,
    pub x: f32,
    pub vx: f32,
    pub v: f32,
    pub air: f32,
    pub vy: f32,
    pub wobble: f32,
    pub stars: u32,
    pub presents: u32,
    pub airs: u32,
    pub bumps: u32,
    pub done: bool,
    bump_cool: f32,
    /// The gentle drift towards a star close ahead (m/s, eased).
    pub pull: f32,
    /// Sideways room still to make for someone joining beside this
    /// rider (m, signed), drifted over gently.
    pub room: f32,
    /// This frame's room-making drift (m/s): the sled carves with it.
    pub drift: f32,
}

impl Rider {
    fn new(x: f32) -> Rider {
        Rider {
            on: true,
            s: 4.0,
            x,
            vx: 0.0,
            v: 0.0,
            air: 0.0,
            vy: 0.0,
            wobble: 0.0,
            stars: 0,
            presents: 0,
            airs: 0,
            bumps: 0,
            done: false,
            bump_cool: 0.0,
            pull: 0.0,
            room: 0.0,
            drift: 0.0,
        }
    }
}

/// What a rider does this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct RideIn {
    pub turn: f32,
    pub crouch: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Star { who: usize, index: usize },
    Present { who: usize, index: usize },
    Air { who: usize },
    Bump { who: usize, at: Vec3 },
    Finish { who: usize },
}

/// What the voice might say for this frame's events: a present, once a
/// run (lib.rs's Talk keeps it rare; stars and bumps have their sounds and
/// pop-up words).
pub fn speech(sim: &Sim) -> Option<Line> {
    let mut out = Out::default();
    if sim.events.iter().any(|e| matches!(e, Ev::Present { .. })) {
        out.moment("A present!", true);
    }
    out.line
}

#[derive(Clone)]
pub struct Sim {
    pub course: Course,
    pub riders: [Rider; 2],
    pub taken: Vec<bool>,
    pub t: f32,
    pub events: Vec<Ev>,
    /// Count-in: the sleds wait at the top this long.
    pub start_in: f32,
    /// Stars and presents of riders who left mid-run: the shared
    /// count never goes down when someone leaves.
    pub banked: (u32, u32),
}

impl Sim {
    pub fn new(two: bool) -> Sim {
        Sim::with_riders([true, two])
    }

    /// A run with these riders on (rider 0 Red's side, rider 1 Blue's;
    /// Blue alone rides rider 1, so Red joining later takes the left).
    pub fn with_riders(on: [bool; 2]) -> Sim {
        let two = on[0] && on[1];
        let course = Course::new();
        // Things not in play for this many riders (the other mode's star
        // lines) start as taken: never shown, never caught.
        let taken = course.things.iter().map(|t| !t.lane.in_play(two)).collect();
        let mut riders = [
            Rider::new(if two { -1.6 } else { 0.0 }),
            Rider::new(if two { 1.6 } else { 0.0 }),
        ];
        riders[0].on = on[0];
        riders[1].on = on[1];
        Sim {
            course,
            riders,
            taken,
            t: 0.0,
            events: Vec::new(),
            start_in: 0.0,
            banked: (0, 0),
        }
    }

    /// Someone joins (beside the other) or leaves.
    pub fn seat(&mut self, k: usize, on: bool) {
        if on && !self.riders[k].on {
            // On their own line's side (rider 0 Red's left, rider 1 Blue's
            // right) of whoever is riding, so the sleds never cross; if the
            // other rider is too near that bank, they drift over gently to
            // make room (a returning rider used to be put on the
            // far side and the sleds crossed).
            let o = self.riders[1 - k];
            let side = if k == 0 { -1.0 } else { 1.0 };
            let lim = HALF - 0.8;
            let x = if o.on {
                (o.x + side * JOIN_GAP).clamp(-lim, lim)
            } else {
                side * 1.6
            };
            let mut r = Rider::new(x);
            r.s = (o.s - 2.0).max(4.0);
            r.v = o.v;
            self.riders[k] = r;
            if o.on {
                // Room still to make: the other rider ends JOIN_GAP away on
                // their own side (never past their bank).
                let want = (x - side * JOIN_GAP).clamp(-lim, lim);
                self.riders[1 - k].room = if (want - o.x) * -side > 0.0 {
                    want - o.x
                } else {
                    0.0
                };
            }
        } else if !on && self.riders[k].on {
            self.riders[k].on = false;
            self.banked.0 += self.riders[k].stars;
            self.banked.1 += self.riders[k].presents;
        }
        self.relane();
    }

    /// After someone joins or leaves mid-run: from a little ahead of the
    /// front rider on, the star lines are this many riders' (the one-rider
    /// line, or each colour's own pair); behind that nothing changes.
    pub fn relane(&mut self) {
        let two = self.riders[0].on && self.riders[1].on;
        let front = self
            .riders
            .iter()
            .filter(|r| r.on)
            .map(|r| r.s)
            .fold(0.0f32, f32::max);
        for (i, t) in self.course.things.iter().enumerate() {
            if t.lane == Lane::Both {
                continue;
            }
            if !t.lane.in_play(two) {
                self.taken[i] = true;
            } else if t.s > front + 8.0 {
                self.taken[i] = false;
            }
        }
    }

    pub fn done(&self) -> bool {
        self.riders.iter().filter(|r| r.on).all(|r| r.done) && self.riders.iter().any(|r| r.on)
    }

    pub fn count(&self) -> (u32, u32) {
        self.riders
            .iter()
            .filter(|r| r.on)
            .fold(self.banked, |a, r| (a.0 + r.stars, a.1 + r.presents))
    }

    pub fn step(&mut self, dt: f32, ins: [RideIn; 2]) {
        self.events.clear();
        self.t += dt;
        if self.t < self.start_in {
            return;
        }
        let both = self.riders[0].on && self.riders[1].on;
        for k in 0..2 {
            if !self.riders[k].on {
                continue;
            }
            let other_s = self.riders[1 - k].s;
            let r = &mut self.riders[k];
            let i = ins[k];
            let a = self.course.at(r.s);
            if r.s >= LENGTH {
                // The run-out: gliding to a stop at the village, on top of
                // the snow, within RUN_OUT however fast it came.
                let left = (LENGTH + RUN_OUT - r.s).max(0.3);
                r.v = (r.v - (r.v * r.v / (2.0 * left)).max(2.2) * dt)
                    .max(0.0)
                    .min((LENGTH + RUN_OUT - r.s).max(0.0) / dt);
                r.vx *= (-dt * 2.0).exp();
                if !r.done && r.v < 0.5 {
                    r.done = true;
                    self.events.push(Ev::Finish { who: k });
                }
                if r.v <= 0.0 {
                    r.v = 0.0;
                }
                r.pull = 0.0;
            } else {
                // Speed: the slope, a crouch, a gentle tailwind for whoever
                // is behind.
                let slope = ((a.slope - 0.1) * 2.0).clamp(-0.2, 0.3);
                // The crouch's boost eases off while a star close ahead needs
                // a crossing (an arc, a stepping stone), so a crouching child
                // still has time to swing over to it.
                let crossing = self.course.things.iter().enumerate().any(|(n, th)| {
                    th.kind == Kind::Star
                        && !self.taken[n]
                        && th.lane.for_rider(k)
                        && th.s > r.s
                        && th.s < r.s + 12.0
                        && (th.x - r.x).abs() > STAR_CATCH
                });
                let boost = if i.crouch {
                    CROUCH * if crossing { 0.15 } else { 1.0 }
                } else {
                    0.0
                };
                // A gentler last stretch into the village (the ride lasts
                // about 2 minutes), easing in over 20 m.
                let home = ((r.s - (LENGTH - HOME_STRETCH)) / 20.0).clamp(0.0, 1.0);
                let mut want = BASE_V * (1.0 + boost) * (1.0 + slope) * (1.0 - HOME_SLOW * home);
                if both {
                    if r.s < other_s - 4.0 {
                        want *= 1.15;
                    } else if r.s > other_s + 4.0 {
                        want *= 0.9;
                    }
                }
                let accel = if want > r.v { 1.4 } else { 2.0 };
                r.v += (want - r.v).clamp(-accel * dt, accel * dt);
                r.v = r.v.max(if r.s < 10.0 { 0.0 } else { MIN_V });
                if r.s < 10.0 {
                    r.v = r.v.max(1.0 + r.s * 0.3);
                }
                // Steering: turn the body.
                let want_vx = i.turn.clamp(-1.0, 1.0) * STEER_V;
                let eased = ease(r.vx, want_vx, STEER_TAU, dt);
                r.vx += (eased - r.vx).clamp(-STEER_ACCEL * dt, STEER_ACCEL * dt);
                // A gentle drift towards the nearest star close ahead (within
                // PULL_SIDE across, PULL_AHEAD along): easing in over its
                // first 2 m and out as the sled lines up with it. Only while
                // the player turns towards it or holds still; never against
                // their own steering (then it eases out over 0.12 s, its
                // target 0: a fading drift, never a push the other way).
                let mut near: Option<(f32, f32)> = None;
                for (n, th) in self.course.things.iter().enumerate() {
                    let (ahead, dx) = (th.s - r.s, th.x - r.x);
                    if th.kind == Kind::Star
                        && !self.taken[n]
                        && th.lane.for_rider(k)
                        && ahead > 0.0
                        && ahead < PULL_AHEAD
                        && dx.abs() < PULL_SIDE
                        && near.is_none_or(|(a, _)| ahead < a)
                    {
                        near = Some((ahead, dx));
                    }
                }
                let want_pull = near.map_or(0.0, |(ahead, dx)| {
                    let along = ((PULL_AHEAD - ahead) / 2.0).clamp(0.0, 1.0);
                    let lined_up = (dx.abs() / 0.4).min(1.0);
                    dx.signum() * PULL_V * along * lined_up
                });
                let turning = i.turn.abs() >= 0.02;
                let against = turning && (i.turn * want_pull < 0.0 || i.turn * r.pull < 0.0);
                r.pull = if against {
                    let drop = PULL_V / PULL_DROP * dt;
                    r.pull - r.pull.clamp(-drop, drop)
                } else {
                    ease(r.pull, want_pull, 0.25, dt)
                };
            }
            r.x += (r.vx + r.pull) * dt;
            r.drift = 0.0;
            if r.room != 0.0 {
                let m = r.room.clamp(-ROOM_V * dt, ROOM_V * dt);
                r.x += m;
                r.room -= m;
                r.drift = m / dt.max(1e-4);
            }
            // Soft banks: a push back, never a stop.
            let lim = HALF - 0.6;
            if r.x.abs() > lim {
                r.x = r.x.signum() * (lim + (r.x.abs() - lim) * 0.6).min(HALF + 0.4);
                r.vx *= 0.6;
                if r.vx.signum() == r.x.signum() {
                    r.vx = -r.vx * 0.2;
                }
            }
            let s0 = r.s;
            r.s += r.v * dt;
            // In the air: a soft arc.
            if r.air > 0.0 || r.vy > 0.0 {
                r.vy -= 9.0 * dt;
                r.air = (r.air + r.vy * dt).max(0.0);
                if r.air == 0.0 {
                    r.vy = 0.0;
                }
            }
            r.wobble = (r.wobble - dt).max(0.0);
            r.bump_cool = (r.bump_cool - dt).max(0.0);
            // What it passes.
            for (n, th) in self.course.things.iter().enumerate() {
                if th.s < s0 - 1.0 || th.s > r.s + 1.0 {
                    continue;
                }
                let crossed = s0 <= th.s && r.s > th.s;
                let dx = (r.x - th.x).abs();
                match th.kind {
                    Kind::Star
                        if !self.taken[n]
                            && th.lane.for_rider(k)
                            && (r.s - th.s).abs() < 0.9
                            && dx < STAR_CATCH =>
                    {
                        self.taken[n] = true;
                        r.stars += 1;
                        self.events.push(Ev::Star { who: k, index: n });
                    }
                    Kind::Present(_)
                        if !self.taken[n]
                            && th.lane.for_rider(k)
                            && (r.s - th.s).abs() < 0.9
                            && dx < 1.05
                            && r.air < 0.5 =>
                    {
                        self.taken[n] = true;
                        r.presents += 1;
                        self.events.push(Ev::Present { who: k, index: n });
                    }
                    Kind::Heap if crossed && dx < 0.95 && r.air < 0.3 && r.bump_cool <= 0.0 => {
                        r.v = (r.v * 0.4).max(MIN_V);
                        r.wobble = 0.7;
                        r.bump_cool = 1.0;
                        r.bumps += 1;
                        r.vx += if r.x >= th.x { 1.5 } else { -1.5 };
                        self.events.push(Ev::Bump {
                            who: k,
                            at: self.course.place(th.s, th.x, 0.5),
                        });
                    }
                    Kind::Ramp if crossed && dx < 1.9 && r.air <= 0.0 => {
                        r.vy = 2.6 + r.v * 0.12;
                        r.air = 0.01;
                        r.airs += 1;
                        self.events.push(Ev::Air { who: k });
                    }
                    _ => {}
                }
            }
        }
    }
}

/// A bot rider (autoplay and the tests): steers for the next star or
/// present, round the heaps, crouching now and then.
#[derive(Clone, Debug)]
pub struct Bot {
    rng: Rng,
    crouch_until: f32,
    next_crouch: f32,
    lane: f32,
    /// Ride this far to one side (the split screen's picture).
    pub apart: f32,
    /// Two riding together keep to their own side (Red left, Blue right).
    pub side: f32,
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot {
            rng: Rng::new(seed),
            crouch_until: 0.0,
            next_crouch: 3.0,
            lane: 0.0,
            apart: 0.0,
            side: 0.0,
        }
    }

    pub fn ride(&mut self, sim: &Sim, k: usize) -> RideIn {
        let r = sim.riders[k];
        let t = sim.t;
        // The goal: the nearest untaken star or present ahead.
        let lean = if self.apart != 0.0 {
            self.apart
        } else {
            self.side
        };
        let mut goal = self.lane * if self.side != 0.0 { 0.4 } else { 1.0 } + lean;
        // (The nearest ahead: in two players each colour's own stars come
        // after the shared things in the list.)
        if let Some((_, th)) = sim
            .course
            .things
            .iter()
            .enumerate()
            .filter(|(n, th)| {
                !sim.taken[*n]
                    && th.lane.for_rider(k)
                    && matches!(th.kind, Kind::Star | Kind::Present(_))
                    && th.s > r.s + 2.0
                    && th.s < r.s + 30.0
                    && (matches!(th.lane, Lane::Pair(_))
                        || lean == 0.0
                        || th.x.signum() == lean.signum())
            })
            .min_by(|a, b| a.1.s.total_cmp(&b.1.s))
        {
            goal = th.x;
        }
        // Round any heap close ahead.
        if let Some(h) = sim.course.things.iter().find(|th| {
            th.kind == Kind::Heap && th.s > r.s && th.s < r.s + 10.0 && (th.x - goal).abs() < 1.6
        }) {
            goal = if r.x > h.x { h.x + 2.2 } else { h.x - 2.2 };
        }
        let turn = ((goal - r.x) * 0.45 - r.vx * 0.2).clamp(-1.0, 1.0);
        if t >= self.next_crouch {
            self.crouch_until = t + self.rng.range(2.0, 6.0);
            self.next_crouch = self.crouch_until + self.rng.range(2.0, 5.0);
            self.lane = self.rng.range(-2.0, 2.0);
        }
        // Riding apart (the split screen's picture): the left one always
        // crouches, the right one never, so they drift apart down the hill.
        let crouch = if self.apart < 0.0 {
            true
        } else if self.apart > 0.0 {
            false
        } else {
            t < self.crouch_until
        };
        RideIn { turn, crouch }
    }
}

// ---- the stage ------------------------------------------------------------------

/// The split screen's state (Skybound's `SplitView`).
#[derive(Clone, Debug)]
pub struct Split {
    pub want: bool,
    pub held: f32,
    pub k: f32,
}

impl Split {
    pub fn decide(&mut self, two: bool, gap: f32, dt: f32) -> bool {
        self.held += dt;
        let want = two
            && if self.want {
                gap > MERGE_AT
            } else {
                gap > SPLIT_AT
            };
        if !two {
            self.want = false;
        } else if want != self.want && self.held >= SPLIT_HOLD {
            self.want = want;
            self.held = 0.0;
        }
        self.want
    }
    pub fn share(&self) -> f32 {
        let k = self.k.clamp(0.0, 1.0);
        0.5 * k * k * (3.0 - 2.0 * k)
    }
}

pub struct Stage {
    pub sim: Sim,
    chunks: Vec<Vec<Node>>,
    chunk_on: Vec<bool>,
    things: Vec<Node>,
    sleds: [Node; 2],
    /// Each rider's look comes from their own seat's colour (the
    /// sled, the progress mark, their star line), one of each per colour.
    sled_mesh: [MeshId; 4],
    mark_mesh: [MeshId; 4],
    lane_star: [MeshId; 4],
    sled_mat: MaterialId,
    lane_glow: MaterialId,
    pub slots: [Option<usize>; 2],
    bots: [Bot; 2],
    split: Split,
    cam: [(Vec3, Vec3); 3],
    calls: Calls,
    count: Node,
    track: Node,
    marks: [Node; 2],
    divider: Node,
    shown: (u32, u32),
    village_on: bool,
    spray_at: f32,
    star_run: u32,
    /// Stars (and presents) changing line after someone joined or
    /// left mid-run: (thing, 0..1 progress, appearing). They shrink
    /// away or grow in over SWAP_SECS instead of popping.
    swap: Vec<(usize, f32, bool)>,
    /// A sled whose seat freed: where it last stood, and how much of
    /// it is left (1 to 0 over SWAP_SECS). It shrinks away where it is.
    leaving: [Option<(Tf3, f32)>; 2],
    /// A sled taken (again): how far it has grown in (0 to 1 over
    /// SWAP_SECS), with its rider.
    arriving: [f32; 2],
    forest: f32,
}

/// The hill's pieces (for the budget): each stretch's ground and forest,
/// and what lies along it.
#[cfg_attr(not(test), allow(dead_code))]
pub fn pieces(course: &Course) -> Vec<Piece> {
    let mut v = Vec::new();
    for c in 0..CHUNKS {
        let (g, near, far) = chunk_meshes(course, c);
        let mid = course.at((c as f32 + 0.5) * CHUNK).pos;
        let pine_n = tris(&art::pine(1.0, 1.0, 3));
        let pine_f = tris(&art::pine(1.0, 0.0, 5));
        v.push(Piece {
            name: "hill",
            set: Set::Hill(c),
            centre: mid,
            radius: CHUNK * 0.75,
            tris: tris(&g) + near.len() * pine_n + far.len() * pine_f,
        });
    }
    let star = tris(&art::gold_star());
    let present = tris(&art::present(0));
    let heap = tris(&art::snow_heap(0));
    let ramp = tris(&art::ramp(3.6, 3.2, 0.55));
    for th in &course.things {
        let tr = match th.kind {
            Kind::Star => star,
            Kind::Present(_) => present,
            Kind::Heap => heap,
            Kind::Ramp => ramp,
        };
        v.push(Piece {
            name: "on the run",
            set: Set::Hill(((th.s / CHUNK) as usize).min(CHUNKS - 1)),
            centre: course.place(th.s, th.x, 0.5),
            radius: 2.0,
            tris: tr,
        });
    }
    v.push(Piece {
        name: "sleds",
        set: Set::Sled,
        centre: course.at(0.0).pos,
        radius: 3.0,
        tris: tris(&art::sled(Color::WHITE)) * 2,
    });
    v
}

/// The chase camera's place and aim: behind riders at `s` (their middle
/// `x` across, `spread` apart), further back the more they spread.
pub fn chase_at(course: &Course, s: f32, x: f32, spread: f32) -> (Vec3, Vec3) {
    let back = 6.2 + spread * 0.55;
    let behind = course.at(s - back);
    let focus = course.place(s, x * 0.8, 0.8);
    let pos = behind.pos + behind.right * x * 0.6 + Vec3::Y * (2.8 + spread * 0.15 + bowl(x * 0.6));
    let ahead = course.place(s + 12.0, x * 0.5, 0.2);
    (pos, focus.lerp(ahead, 0.55))
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn chase_camera(course: &Course, s: f32, x: f32, spread: f32) -> Camera3 {
    let (p, l) = chase_at(course, s, x, spread);
    cam(p, l, 56.0)
}

/// One stretch of the hill: its ground, and its pines (near and far).
fn chunk_meshes(course: &Course, c: usize) -> (Mesh3, Vec<Tf3>, Vec<Tf3>) {
    let cols: [f32; 19] = [
        -48.0, -32.0, -21.0, -14.0, -10.0, -8.4, -7.0, -4.8, -2.4, 0.0, 2.4, 4.8, 7.0, 8.4, 10.0,
        14.0, 21.0, 32.0, 48.0,
    ];
    let s0 = c as f32 * CHUNK;
    let s1 = ((c + 1) as f32 * CHUNK).min(LENGTH + RUN_OUT + 2.0);
    let rows = ((s1 - s0) / 2.5).ceil() as u32;
    let mut m = Mesh3::new();
    for j in 0..=rows {
        let s = s0 + (s1 - s0) * j as f32 / rows as f32;
        let a = course.at(s);
        for &x in &cols {
            let n = vnoise(s * 0.08 + x * 0.05, x * 0.11) - 0.5;
            let lift = if x.abs() > HALF + 3.0 {
                n * 1.6 + (x.abs() - 10.0).max(0.0) * 0.08
            } else {
                0.0
            };
            let p = a.pos + a.right * x + Vec3::Y * (bowl(x) + lift);
            // Shade: the track packed a little greyer-blue, trees' feet
            // darker.
            let packed = 1.0 - smoothstep(HALF - 1.0, HALF + 1.0, x.abs());
            let col = dadtainment_sdk::mix(snow(), lin(0.84, 0.88, 0.97), packed * 0.5);
            m.vertex(p, Vec3::Y, Some(Vec2::new(x * 0.1, s * 0.1)), Some(col));
        }
    }
    let w = cols.len() as u32;
    for j in 0..rows {
        for i in 0..w - 1 {
            let (a, b) = (j * w + i, (j + 1) * w + i);
            m.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    m.compute_normals();
    let mut near = Vec::new();
    let mut far = Vec::new();
    let mut k = (c as u32) * 1000;
    let mut s = s0 + 2.0;
    while s < s1 - 1.0 {
        // The last stretch opens into a meadow before the village.
        let meadow = s > LENGTH - 150.0;
        for side in [-1.0f32, 1.0] {
            k += 1;
            if meadow && hash(k + 77) < 0.6 {
                continue;
            }
            let x = side * (HALF + 4.2 + hash(k) * 7.0);
            let h = 5.5 + hash(k + 7) * 3.5;
            let p = course.place(s + hash(k + 3) * 3.0, x, -0.3);
            near.push(Tf3 {
                pos: p,
                rot: yaw(hash(k + 11) * 6.0),
                scale: Vec3::splat(h),
            });
            k += 1;
            for _ in 0..if meadow { 0 } else { 1 } {
                k += 1;
                let x = side * (HALF + 12.0 + hash(k) * 30.0);
                let ss = s + hash(k + 5) * 8.0;
                let a = course.at(ss);
                let n = vnoise(ss * 0.08 + x * 0.05, x * 0.11) - 0.5;
                let p = a.pos
                    + a.right * x
                    + Vec3::Y * (bowl(x) + n * 1.6 + (x.abs() - 10.0).max(0.0) * 0.08 - 0.3);
                far.push(Tf3 {
                    pos: p,
                    rot: yaw(hash(k + 2) * 6.0),
                    scale: Vec3::splat(6.0 + hash(k + 9) * 5.0),
                });
            }
        }
        s += 8.0;
    }
    (m, near, far)
}

impl Stage {
    pub fn spawn(ctx: &mut Ctx, w: &mut World) -> Stage {
        let sim = Sim::new(false);
        let near_m = ctx.mesh3d(&art::pine(1.0, 1.0, 3));
        let far_m = ctx.mesh3d(&art::pine(1.0, 0.0, 5));
        let mut chunks = Vec::new();
        for c in 0..CHUNKS {
            let (g, near, far) = chunk_meshes(&sim.course, c);
            let gm = ctx.mesh3d(&g);
            let mut nodes = vec![ctx.spawn3d_with(
                Some(gm),
                Some(w.mats.snow),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
                1,
            )];
            nodes.push(ctx.instances3d(near_m, w.mats.vcol, None, &near, op::NODEF_DEFAULT, 1));
            nodes.push(ctx.instances3d(far_m, w.mats.vcol, None, &far, op::NODEF_VISIBLE, 1));
            for n in &nodes {
                ctx.set_visible(*n, false);
            }
            chunks.push(nodes);
        }
        // What lies along the run.
        let star_m = ctx.mesh3d(&art::gold_star());
        // Two players: each colour's line is the same star in a
        // steady tint of its colour (Red's a warm red-gold, Blue's an icy
        // blue), so a child can tell which stars are theirs. The tint is in
        // the mesh, under one fixed neutral glow: nothing flickers or
        // changes with distance.
        // (Blue's a near-white cyan, bright enough to read against the
        // blue dusk snow from afar; Green's and Purple's for completeness.)
        let lane_star = [
            lin(1.0, 0.42, 0.26),
            lin(0.62, 0.92, 1.0),
            lin(0.55, 1.0, 0.55),
            lin(0.86, 0.62, 1.0),
        ]
        .map(|c| ctx.mesh3d(&art::tinted_star(c)));
        let lane_glow = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.97, 0.92), 5.0));
        let heap_m = ctx.mesh3d(&art::snow_heap(2));
        let ramp_m = ctx.mesh3d(&art::ramp(3.6, 3.2, 0.55));
        let presents: Vec<_> = (0..5).map(|k| ctx.mesh3d(&art::present(k))).collect();
        let mut things = Vec::new();
        for th in &sim.course.things {
            let a = sim.course.at(th.s);
            let rot = look_rotation(Vec3::new(a.fwd.x, 0.0, a.fwd.z), Vec3::Y)
                * Quat::from_rotation_y(std::f32::consts::PI);
            let (mesh, mat, h) = match th.kind {
                Kind::Star => {
                    if let Lane::Pair(p) = th.lane {
                        (lane_star[p], lane_glow, 1.05)
                    } else {
                        (star_m, w.mats.gold_glow, 1.05)
                    }
                }
                Kind::Present(k) => (presents[k as usize % 5], w.mats.gloss, 0.2),
                Kind::Heap => (heap_m, w.mats.snow, 0.0),
                Kind::Ramp => (ramp_m, w.mats.snow, 0.0),
            };
            let p = sim.course.place(th.s, th.x, h);
            let n = ctx.spawn3d_with(
                Some(mesh),
                Some(mat),
                None,
                Tf3 {
                    pos: p,
                    rot,
                    scale: Vec3::ONE,
                },
                if th.kind == Kind::Star {
                    op::NODEF_VISIBLE
                } else {
                    op::NODEF_DEFAULT
                },
                1,
            );
            ctx.set_visible(n, false);
            things.push(n);
        }
        let sled_mesh = [0usize, 1, 2, 3].map(|c| ctx.mesh3d(&art::sled(PLAYER_COLORS[c])));
        let sleds = [0usize, 1].map(|k| {
            let n = ctx.spawn3d_with(
                Some(sled_mesh[k]),
                Some(w.mats.gloss),
                None,
                Tf3::at(0.0, -50.0, 0.0),
                op::NODEF_DEFAULT,
                1,
            );
            ctx.set_visible(n, false);
            n
        });
        let calls = Calls::spawn(ctx, 6);
        let count = ctx.spawn_text("", 36.0, cream(), 3.0, None, Tf::at(0.0, -3000.0, z::HUD));
        // The progress line along the top: the hill to the village.
        let mut line = Shape::new();
        line.rounded_rect(
            Vec2::ZERO,
            Vec2::new(620.0, 8.0),
            4.0,
            Color::srgba(1.0, 1.0, 1.0, 0.35),
            Color::srgba(1.0, 1.0, 1.0, 0.25),
        );
        line.circle(Vec2::new(310.0, 0.0), 14.0, Color::srgb(1.0, 0.8, 0.4));
        let lm = ctx.mesh(&line, false);
        let track = ctx.spawn_mesh(lm, None, Tf::at(0.0, -3000.0, z::HUD));
        let mark_mesh = [0usize, 1, 2, 3].map(|c| {
            let mut s = Shape::new();
            s.circle(Vec2::ZERO, 13.0, PLAYER_COLORS[c]);
            s.circle(Vec2::ZERO, 6.0, Color::WHITE);
            ctx.mesh(&s, false)
        });
        let marks = [0usize, 1]
            .map(|k| ctx.spawn_mesh(mark_mesh[k], None, Tf::at(0.0, -3000.0, z::HUD + 0.5)));
        let mut bar = Shape::new();
        bar.rounded_rect(
            Vec2::ZERO,
            Vec2::new(14.0, 1200.0),
            0.0,
            Color::srgb(0.05, 0.05, 0.1),
            Color::srgb(0.05, 0.05, 0.1),
        );
        bar.rounded_rect(
            Vec2::ZERO,
            Vec2::new(4.0, 1200.0),
            0.0,
            Color::srgb(1.0, 0.85, 0.5),
            Color::srgb(1.0, 0.7, 0.35),
        );
        let bm = ctx.mesh(&bar, false);
        let divider = ctx.spawn_mesh(bm, None, Tf::at(0.0, -3000.0, z::HUD - 1.0));
        Stage {
            sim,
            chunks,
            chunk_on: vec![false; CHUNKS],
            things,
            sleds,
            slots: [None, None],
            bots: [Bot::new(3), Bot::new(5)],
            split: Split {
                want: false,
                held: SPLIT_HOLD,
                k: 0.0,
            },
            cam: [(Vec3::ZERO, Vec3::Z); 3],
            calls,
            count,
            track,
            marks,
            sled_mesh,
            mark_mesh,
            lane_star,
            sled_mat: w.mats.gloss,
            lane_glow,
            divider,
            shown: (u32::MAX, u32::MAX),
            village_on: true,
            spray_at: 0.0,
            star_run: 0,
            swap: Vec::new(),
            leaving: [None, None],
            arriving: [1.0, 1.0],
            forest: 1.0,
        }
    }

    pub fn set_forest(&mut self, share: f32) {
        self.forest = share;
    }

    /// Shows the hill (and its sleds) or hides it all.
    pub fn show(&mut self, ctx: &mut Ctx, w: &mut World, on: bool) {
        for (c, nodes) in self.chunks.iter().enumerate() {
            for n in nodes {
                ctx.set_visible(*n, false);
            }
            self.chunk_on[c] = false;
        }
        for n in &self.things {
            ctx.set_visible(*n, false);
        }
        for (k, s) in self.sleds.iter().enumerate() {
            ctx.set_visible(*s, on && self.slots[k].is_some());
        }
        // On the hill the village's own ring of pines stays hidden (the
        // hill has its forest); the village shows near the end.
        w.show_forest(ctx, !on);
        if !on {
            for n in [
                self.count,
                self.track,
                self.marks[0],
                self.marks[1],
                self.divider,
            ] {
                ctx.set_transform(n, Tf::at(0.0, -3000.0, z::HUD));
            }
            self.calls.clear(ctx);
            if !self.village_on {
                w.show_village(ctx, true);
                self.village_on = true;
            }
        }
    }

    /// A new run with these players (Red first).
    pub fn start(&mut self, ctx: &mut Ctx, w: &mut World, slots: &[usize], apart: f32) {
        // Each seat on its own colour's rider from the start (Blue
        // alone rides Blue's side, so Red joining later takes the left).
        self.slots = Self::assign([None, None], slots);
        self.sim = Sim::with_riders([self.slots[0].is_some(), self.slots[1].is_some()]);
        self.sim.start_in = 0.0;
        self.bots = [Bot::new(31), Bot::new(47)];
        if self.two() {
            self.bots[0].side = -2.2;
            self.bots[1].side = 2.2;
        }
        if apart > 0.0 {
            self.bots[0].apart = -apart;
            self.bots[1].apart = apart;
        }
        self.split = Split {
            want: false,
            held: SPLIT_HOLD,
            k: 0.0,
        };
        self.shown = (u32::MAX, u32::MAX);
        self.star_run = 0;
        let (p, l) = self.chase(None);
        self.cam = [(p, l); 3];
        self.dress(ctx);
        self.show(ctx, w, true);
        self.stream(ctx, w, 0.0);
    }

    /// Two riders on the hill now.
    fn two(&self) -> bool {
        self.slots.iter().all(|s| s.is_some())
    }

    /// Each rider in their own seat's colour: the sled, the progress mark
    /// and, in two players, their star line.
    fn dress(&mut self, ctx: &mut Ctx) {
        for k in 0..2 {
            let Some(seat) = self.slots[k] else { continue };
            let c = seat.min(3);
            ctx.set_mesh3d(self.sleds[k], Some(self.sled_mesh[c]), Some(self.sled_mat));
            ctx.set_mesh(self.marks[k], self.mark_mesh[c]);
            for (n, th) in self.things.iter().zip(&self.sim.course.things) {
                if th.kind == Kind::Star && th.lane == Lane::Pair(k) {
                    ctx.set_mesh3d(*n, Some(self.lane_star[c]), Some(self.lane_glow));
                }
            }
        }
    }

    /// Which rider (sled, line, side) a seat rides: the one it already has
    /// for this run; a newcomer takes their own colour's rider if it's free
    /// (Red's the left line, Blue's the right), else the free one.
    pub fn rider_for(slots: &[Option<usize>; 2], seat: usize) -> Option<usize> {
        if let Some(k) = slots.iter().position(|s| *s == Some(seat)) {
            return Some(k);
        }
        if seat < 2 && slots[seat].is_none() {
            return Some(seat);
        }
        slots.iter().position(|s| s.is_none())
    }

    /// The seat each rider carries after a change, from the seats seated
    /// now (pure, for the tests): everyone still seated keeps their rider;
    /// whoever left frees theirs; a newcomer takes their own colour's rider
    /// if free (Red the left, Blue the right), else the free one; anyone
    /// beyond two riders waits.
    pub fn assign(current: [Option<usize>; 2], seats: &[usize]) -> [Option<usize>; 2] {
        let mut slots = current.map(|s| s.filter(|seat| seats.contains(seat)));
        // Own colours first, so Red takes the left even if Blue is listed
        // first.
        let mut order: Vec<usize> = seats.to_vec();
        order.sort_by_key(|&s| if s < 2 && slots[s].is_none() { 0 } else { 1 });
        for seat in order {
            if slots.contains(&Some(seat)) {
                continue;
            }
            if let Some(k) = Self::rider_for(&slots, seat) {
                slots[k] = Some(seat);
            }
        }
        slots
    }

    /// Someone sat down or left mid-run. Everyone keeps their own sled,
    /// line, side and progress mark for the whole run (the riders
    /// used to be handed out by seat order, so when Red left, Blue jumped
    /// onto Red's sled).
    pub fn reseat(&mut self, ctx: &mut Ctx, slots: &[usize]) {
        let before = self.sim.taken.clone();
        let new = Self::assign(self.slots, slots);
        // Leavers first (their stars banked), then whoever joins.
        for k in 0..2 {
            if self.slots[k].is_some() && new[k] != self.slots[k] {
                self.sim.seat(k, false);
            }
        }
        for k in 0..2 {
            if new[k].is_some() && new[k] != self.slots[k] {
                self.sim.seat(k, true);
            }
        }
        // A sled left empty shrinks away where it stands (play), never
        // popping out of sight; one taken (again) grows in with its rider.
        for k in 0..2 {
            if self.slots[k].is_some() && new[k].is_none() {
                let (pos, rot) = self.sled_pose(k);
                self.leaving[k] = Some((
                    Tf3 {
                        pos,
                        rot,
                        scale: Vec3::ONE,
                    },
                    1.0,
                ));
            } else if new[k].is_some() {
                if self.slots[k].is_none() {
                    self.arriving[k] = 0.0;
                }
                self.leaving[k] = None;
            }
        }
        self.slots = new;
        self.dress(ctx);
        for (k, s) in self.sleds.iter().enumerate() {
            ctx.set_visible(*s, self.slots[k].is_some() || self.leaving[k].is_some());
        }
        // The star lines may have changed (one rider's line, or a pair):
        // stars and presents in view shrink away or grow in gently (no pop).
        for (i, (n, th)) in self.things.iter().zip(&self.sim.course.things).enumerate() {
            let c = ((th.s / CHUNK) as usize).min(CHUNKS - 1);
            let (was, now) = (!before[i], !self.sim.taken[i]);
            if self.chunk_on[c] && was != now && matches!(th.kind, Kind::Star | Kind::Present(_)) {
                self.swap.retain(|w| w.0 != i);
                self.swap.push((i, 0.0, now));
                if now {
                    ctx.set_visible(*n, true);
                }
            } else {
                ctx.set_visible(*n, self.chunk_on[c] && now);
            }
        }
    }

    /// The chase camera: behind one rider, or both.
    fn chase(&self, only: Option<usize>) -> (Vec3, Vec3) {
        let rs: Vec<&Rider> = self
            .sim
            .riders
            .iter()
            .enumerate()
            .filter(|(k, r)| r.on && only.is_none_or(|o| o == *k))
            .map(|(_, r)| r)
            .collect();
        let n = rs.len().max(1) as f32;
        let s = rs.iter().map(|r| r.s.min(LENGTH + 8.0)).sum::<f32>() / n;
        let x = rs.iter().map(|r| r.x).sum::<f32>() / n;
        let spread = rs
            .iter()
            .map(|r| ((r.x - x).powi(2) + (r.s - s).powi(2)).sqrt())
            .fold(0.0, f32::max);
        chase_at(&self.sim.course, s, x, spread)
    }

    /// Shows the stretches of hill near the camera, hides the rest (and
    /// the village until the end of the run is near).
    fn stream(&mut self, ctx: &mut Ctx, w: &mut World, s: f32) {
        for c in 0..CHUNKS {
            let (a, b) = (c as f32 * CHUNK, (c + 1) as f32 * CHUNK);
            let on = b > s - SHOW_BEHIND && a < s + SHOW_AHEAD;
            if on != self.chunk_on[c] {
                self.chunk_on[c] = on;
                for (i, n) in self.chunks[c].iter().enumerate() {
                    // (The far forest thins on the lowest tiers.)
                    ctx.set_visible(*n, on && (i < 2 || self.forest > 0.6));
                }
                for (i, (n, th)) in self.things.iter().zip(&self.sim.course.things).enumerate() {
                    if ((th.s / CHUNK) as usize).min(CHUNKS - 1) == c {
                        // (Caught, or the other mode's star lines: hidden.)
                        ctx.set_visible(*n, on && !self.sim.taken[i]);
                    }
                }
            }
        }
        let village = s > VILLAGE_FROM;
        if village != self.village_on {
            self.village_on = village;
            w.show_village(ctx, village);
        }
    }

    pub fn place_avatars(&self, ctx: &mut Ctx) {
        for k in 0..2 {
            let (Some(slot), r) = (self.slots[k], self.sim.riders[k]) else {
                continue;
            };
            if !r.on {
                continue;
            }
            // Seated (lib.rs asks for AV3F_SIT): the hips on the deck's back
            // half, facing down the hill with the sled (its pitch and
            // wobble too), the legs along it.
            let (p, rot) = self.sled_pose(k);
            let a = self.sim.course.at(r.s);
            // (The avatar faces its -Z down the hill, the sled its +Z: the roll flips.)
            let heading = look_rotation(a.fwd, Vec3::Y)
                * Quat::from_rotation_y(-(r.vx + r.pull + r.drift) * 0.08)
                * Quat::from_rotation_z(-self.wobble(k));
            // (Growing in with its sled when just taken: arriving.)
            let e = smooth01(self.arriving[k]).max(0.001);
            ctx.avatar3d_place(slot, p + rot * SEAT * e, heading, e, 0.0);
        }
    }

    fn sled_pose(&self, k: usize) -> (Vec3, Quat) {
        let r = self.sim.riders[k];
        let a = self.sim.course.at(r.s);
        let p = self.sim.course.place(r.s, r.x, r.air);
        // Facing down the hill (+Z of the sled along fwd), turned a little
        // into the steer, pitched with the slope.
        let rot = look_rotation(-a.fwd, Vec3::Y)
            * Quat::from_rotation_y(-(r.vx + r.pull + r.drift) * 0.08)
            * Quat::from_rotation_z(self.wobble(k));
        (p, rot)
    }

    /// A bump's wobble (roll, radians).
    fn wobble(&self, k: usize) -> f32 {
        let r = self.sim.riders[k];
        (r.wobble * 18.0).sin() * r.wobble * 0.25
    }

    pub fn cams(&self, ctx: &Ctx) -> Cams {
        let one = cam(self.cam[2].0, self.cam[2].1, 56.0);
        let share = self.split.share();
        if share > 0.0005 && ctx.split3d_available() {
            let e = share * 2.0;
            let mk = |k: usize| {
                cam(
                    self.cam[2].0.lerp(self.cam[k].0, e),
                    self.cam[2].1.lerp(self.cam[k].1, e),
                    56.0,
                )
            };
            Cams::Two(mk(0), mk(1), share)
        } else {
            Cams::One(one)
        }
    }

    /// One frame; returns true when everyone is home.
    pub fn step(
        &mut self,
        ctx: &mut Ctx,
        w: &mut World,
        moves: &[Option<Moves>; 4],
        auto: bool,
        out: &mut Out,
    ) -> bool {
        let dt = ctx.dt().min(0.1);
        let mut ins = [RideIn::default(); 2];
        for k in 0..2 {
            let Some(slot) = self.slots[k] else { continue };
            ins[k] = if auto {
                // The bot's turn is a body turn too, through the same calm
                // curve, so desktop runs show what children get.
                let b = self.bots[k].ride(&self.sim, k);
                RideIn {
                    turn: calm_turn(b.turn),
                    ..b
                }
            } else {
                moves[slot].map_or(RideIn::default(), |m| RideIn {
                    turn: calm_turn(m.turn),
                    crouch: m.crouch,
                })
            };
        }
        self.sim.step(dt, ins);
        out.line = speech(&self.sim);
        let t = self.sim.t;
        let two = self.two();
        let field = ctx.field();
        for e in self.sim.events.clone() {
            match e {
                Ev::Star { who, index } => {
                    let th = self.sim.course.things[index];
                    let p = self.sim.course.place(th.s, th.x, 1.05);
                    w.sparks.burst(p, 8, 2.2, 0.06, 0.8, index as u32 * 17);
                    ctx.set_visible(self.things[index], false);
                    out.sound("star.wav", 0.45);
                    self.star_run += 1;
                    // "Superstar!" every 5 stars alone, every 10 caught
                    // together in two players (every 5 across both
                    // came about every 4 s and stopped meaning anything).
                    if self.star_run % superstar_every(two) == 0 {
                        self.calls.pop(
                            ctx,
                            "Superstar!",
                            Vec2::new(self.half_x(field, who), 160.0),
                            gold(),
                            1.0,
                            1.2,
                        );
                    }
                }
                Ev::Present { who, index } => {
                    let th = self.sim.course.things[index];
                    let p = self.sim.course.place(th.s, th.x, 0.4);
                    w.sparks.burst(p, 12, 2.6, 0.07, 1.0, index as u32 * 29);
                    ctx.set_visible(self.things[index], false);
                    out.sound("present.wav", 0.6);
                    self.calls.pop(
                        ctx,
                        "A present!",
                        Vec2::new(self.half_x(field, who), 160.0),
                        Color::srgb(1.0, 0.6, 0.6),
                        1.0,
                        1.3,
                    );
                }
                Ev::Air { who } => {
                    out.sound("whee.wav", 0.6);
                    self.calls.pop(
                        ctx,
                        "Whee!",
                        Vec2::new(self.half_x(field, who), 200.0),
                        Color::srgb(0.75, 0.95, 1.0),
                        1.1,
                        1.0,
                    );
                }
                Ev::Bump { who, at } => {
                    w.puffs.burst(at, 16, 2.4, 0.16, 1.0, (t * 40.0) as u32);
                    out.sound("poof.wav", 0.6);
                    self.calls.pop(
                        ctx,
                        "Poof! Soft snow!",
                        Vec2::new(self.half_x(field, who), 120.0),
                        cream(),
                        0.9,
                        1.2,
                    );
                }
                Ev::Finish { .. } => {
                    out.sound("chime.wav", 0.5);
                }
            }
        }
        // Spray behind fast sleds.
        if t > self.spray_at {
            self.spray_at = t + 0.12;
            for k in 0..2 {
                let r = self.sim.riders[k];
                if r.on && r.v > 4.0 && r.air <= 0.0 && r.s < LENGTH {
                    let p = self.sim.course.place(r.s - 0.8, r.x, 0.1);
                    w.puffs.burst(
                        p,
                        2,
                        0.8 + r.v * 0.1,
                        0.08,
                        0.5,
                        (t * 300.0) as u32 + k as u32,
                    );
                }
            }
        }
        // Sleds, cameras, the hill near them.
        for k in 0..2 {
            let r = self.sim.riders[k];
            if r.on && self.slots[k].is_some() {
                let (p, rot) = self.sled_pose(k);
                self.arriving[k] = (self.arriving[k] + dt / SWAP_SECS).min(1.0);
                let e = smooth01(self.arriving[k]).max(0.001);
                ctx.set_transform3d(
                    self.sleds[k],
                    Tf3 {
                        pos: p,
                        rot,
                        scale: Vec3::splat(e),
                    },
                );
            } else if let Some((tf, left)) = self.leaving[k].as_mut() {
                // Empty, its seat freed: it shrinks away where it stands.
                *left = (*left - dt / SWAP_SECS).max(0.0);
                let e = *left * *left * (3.0 - 2.0 * *left);
                ctx.set_transform3d(
                    self.sleds[k],
                    Tf3 {
                        scale: Vec3::splat(e.max(0.001)),
                        ..*tf
                    },
                );
                if *left <= 0.0 {
                    ctx.set_visible(self.sleds[k], false);
                    self.leaving[k] = None;
                }
            }
        }
        for (i, (n, th)) in self.things.iter().zip(&self.sim.course.things).enumerate() {
            if let Kind::Present(_) = th.kind {
                // A present changing line: it shrinks away or grows
                // in where it lies, as the stars do.
                if let Some(&(_, p, appear)) = self.swap.iter().find(|w| w.0 == i) {
                    let e = p * p * (3.0 - 2.0 * p);
                    let a = self.sim.course.at(th.s);
                    let rot = look_rotation(Vec3::new(a.fwd.x, 0.0, a.fwd.z), Vec3::Y)
                        * Quat::from_rotation_y(std::f32::consts::PI);
                    let scale = if appear { e } else { 1.0 - e };
                    ctx.set_transform3d(
                        *n,
                        Tf3 {
                            pos: self.sim.course.place(th.s, th.x, 0.2),
                            rot,
                            scale: Vec3::splat(scale.max(0.001)),
                        },
                    );
                }
            }
            if th.kind == Kind::Star {
                let ahead = self
                    .sim
                    .riders
                    .iter()
                    .filter(|r| r.on)
                    .map(|r| th.s - r.s)
                    .fold(f32::MAX, |m, d| if d.abs() < m.abs() { d } else { m });
                let swap = self.swap.iter().find(|w| w.0 == i).map(|&(_, p, appear)| {
                    let e = p * p * (3.0 - 2.0 * p);
                    if appear { e } else { 1.0 - e }
                });
                // Behind every rider it is for (caught stars are already
                // gone): it shrinks away quietly over PASS_SHRINK m, so none
                // sweeps past the camera huge and glowing.
                let passed = self
                    .sim
                    .riders
                    .iter()
                    .enumerate()
                    .filter(|(k, r)| r.on && th.lane.for_rider(*k))
                    .map(|(_, r)| r.s - th.s)
                    .fold(f32::MAX, f32::min);
                let pass = if passed == f32::MAX {
                    1.0
                } else {
                    pass_scale(passed)
                };
                if ahead.abs() < 60.0 || swap.is_some() {
                    let a = self.sim.course.at(th.s);
                    let p = self
                        .sim
                        .course
                        .place(th.s, th.x, 1.05 + (t * 2.0 + th.s).sin() * 0.08);
                    // Readable from afar: a gentle sway (never edge-on,
                    // never a thin sliver), and up to 1.3x larger from 10 to
                    // 20 m ahead, smoothly with the distance (no popping).
                    let rot = look_rotation(Vec3::new(a.fwd.x, 0.0, a.fwd.z), Vec3::Y)
                        * Quat::from_rotation_y((t * 1.1 + th.x + th.s * 0.3).sin() * 0.55);
                    let far = ((ahead - 10.0) / 10.0).clamp(0.0, 1.0);
                    let scale =
                        (1.0 + 0.3 * far * far * (3.0 - 2.0 * far)) * swap.unwrap_or(1.0) * pass;
                    ctx.set_transform3d(
                        *n,
                        Tf3 {
                            pos: p,
                            rot,
                            scale: Vec3::splat(scale),
                        },
                    );
                }
            }
        }
        for w in &mut self.swap {
            w.1 = (w.1 + dt / SWAP_SECS).min(1.0);
            if w.1 >= 1.0 && !w.2 {
                ctx.set_visible(self.things[w.0], false);
            }
        }
        self.swap.retain(|w| w.1 < 1.0);
        let on: Vec<usize> = (0..2)
            .filter(|&k| self.sim.riders[k].on && self.slots[k].is_some())
            .collect();
        let two_on = on.len() == 2 && ctx.split3d_available();
        let gap = if two_on {
            let (a, b) = (self.sim.riders[0], self.sim.riders[1]);
            ((a.s - b.s).powi(2) + (a.x - b.x).powi(2)).sqrt()
        } else {
            0.0
        };
        let want = self.split.decide(two_on, gap, dt);
        self.split.k = if two_on {
            (self.split.k + if want { dt } else { -dt } / SPLIT_SECS).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let tau = 0.25;
        let (p, l) = self.chase(None);
        self.cam[2] = (
            ease3(self.cam[2].0, p, tau, dt),
            ease3(self.cam[2].1, l, tau, dt),
        );
        for k in 0..2 {
            if self.sim.riders[k].on {
                let (p, l) = self.chase(Some(k));
                if self.split.k <= 0.0 {
                    self.cam[k] = (p, l);
                } else {
                    self.cam[k] = (
                        ease3(self.cam[k].0, p, tau, dt),
                        ease3(self.cam[k].1, l, tau, dt),
                    );
                }
            }
        }
        let cam_s = self
            .sim
            .riders
            .iter()
            .filter(|r| r.on)
            .map(|r| r.s)
            .fold(f32::MAX, f32::min)
            .min(LENGTH);
        let lead_s = self
            .sim
            .riders
            .iter()
            .filter(|r| r.on)
            .map(|r| r.s)
            .fold(0.0, f32::max);
        self.stream(ctx, w, cam_s.min(lead_s));
        // The divider and the words.
        let share = self.split.share();
        if share > 0.0005 {
            let x = -field.x * 0.5 + field.x * (1.0 - share);
            ctx.set_transform(self.divider, Tf::at(x, 0.0, z::HUD - 1.0));
        } else {
            ctx.set_transform(self.divider, Tf::at(0.0, -3000.0, z::HUD - 1.0));
        }
        let (stars, presents) = self.sim.count();
        if (stars, presents) != self.shown {
            self.shown = (stars, presents);
            let mut text = match (stars, two) {
                (0, _) => String::new(),
                (1, _) => "1 star".to_string(),
                (n, true) => format!("{n} stars together"),
                (n, false) => format!("{n} stars"),
            };
            if presents > 0 {
                text.push_str(&format!(
                    "  -  {presents} {}",
                    if presents == 1 { "present" } else { "presents" }
                ));
            }
            ctx.set_text(self.count, &text);
            ctx.set_transform(
                self.count,
                Tf::at(-field.x * 0.5 + 330.0, field.y * 0.5 - 60.0, z::HUD),
            );
        }
        ctx.set_transform(self.track, Tf::at(0.0, field.y * 0.5 - 60.0, z::HUD));
        for k in 0..2 {
            let r = self.sim.riders[k];
            let y = if r.on && self.slots[k].is_some() {
                field.y * 0.5 - 60.0
            } else {
                -3000.0
            };
            ctx.set_transform(
                self.marks[k],
                Tf::at(
                    -310.0 + 620.0 * (r.s / LENGTH).clamp(0.0, 1.0),
                    y,
                    z::HUD + 0.5 + k as f32 * 0.1,
                ),
            );
        }
        self.calls.update(ctx, dt);
        let _ = (muted(), player_light(0));
        self.sim.done()
    }

    fn half_x(&self, field: Vec2, who: usize) -> f32 {
        if self.split.share() > 0.2 {
            half_centre(field, who, true)
        } else {
            0.0
        }
    }

    pub fn summary(&self) -> (String, String) {
        let (stars, presents) = self.sim.count();
        let two = self.two();
        let mut d = String::new();
        if stars > 0 {
            d.push_str(&format!(
                "{stars} {}{}",
                if stars == 1 { "star" } else { "stars" },
                if two { " together" } else { "" }
            ));
        }
        if presents > 0 {
            if !d.is_empty() {
                d.push_str("  -  ");
            }
            d.push_str(&format!(
                "{presents} {}",
                if presents == 1 { "present" } else { "presents" }
            ));
        }
        ("What a ride!".to_string(), d)
    }

    /// The cameras jump to the riders (a start further down the hill).
    pub fn snap_camera(&mut self) {
        let (p, l) = self.chase(None);
        self.cam = [(p, l); 3];
    }

    /// The run's words go (the end's celebration has the screen).
    pub fn hide_hud(&mut self, ctx: &mut Ctx) {
        for n in [
            self.count,
            self.track,
            self.marks[0],
            self.marks[1],
            self.divider,
        ] {
            ctx.set_transform(n, Tf::at(0.0, -3000.0, z::HUD));
        }
        self.shown = (u32::MAX, u32::MAX);
    }

    /// The finish: behind the riders, home at the village, its lights and
    /// the big tree ahead.
    pub fn finish_cam(&self) -> Camera3 {
        let pos = self.sim.course.place(LENGTH - 5.0, 0.0, 2.4);
        let look = self.sim.course.place(LENGTH + 30.0, 0.0, 1.2);
        cam(pos, look, 52.0)
    }

    pub fn celebrate(&mut self, ctx: &mut Ctx, w: &mut World, t: f32, dt: f32) {
        if (t * 1.5).fract() < dt * 1.5 {
            let s = LENGTH + 4.0;
            let p = self.sim.course.place(s, (t * 3.1).sin() * 3.0, 2.0);
            w.sparks.burst(p, 10, 2.0, 0.06, 1.0, (t * 100.0) as u32);
        }
        self.calls.update(ctx, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn run(two: bool, seed: u64, apart: f32) -> (Sim, f32, bool) {
        let mut sim = Sim::new(two);
        let mut bots = [Bot::new(seed), Bot::new(seed + 9)];
        bots[0].apart = -apart;
        bots[1].apart = apart;
        let mut split = Split {
            want: false,
            held: SPLIT_HOLD,
            k: 0.0,
        };
        let mut ever_split = false;
        let mut slowest = f32::MAX;
        while !sim.done() {
            let ins = [bots[0].ride(&sim, 0), bots[1].ride(&sim, 1)];
            sim.step(DT, ins);
            for r in sim.riders.iter().filter(|r| r.on) {
                if r.s > 12.0 && r.s < LENGTH {
                    slowest = slowest.min(r.v);
                }
            }
            if two {
                let (a, b) = (sim.riders[0], sim.riders[1]);
                ever_split |=
                    split.decide(true, ((a.s - b.s).powi(2) + (a.x - b.x).powi(2)).sqrt(), DT);
            }
            assert!(sim.t < 400.0, "the run ends");
        }
        (sim, slowest, ever_split)
    }

    #[test]
    fn the_run_ends_gliding_to_a_stop_on_top_of_the_snow() {
        // The last stretch and the run-out: the village's ground stays
        // under the track (it rose over it, and the sleds sank).
        let course = Course::new();
        let mut s = LENGTH - 30.0;
        while s <= LENGTH + RUN_OUT + 1.0 {
            for x in [-5.0f32, -2.0, 0.0, 2.0, 5.0] {
                let p = course.place(s, x, 0.0);
                let g = crate::world::ground_h(p.x, p.z);
                assert!(
                    p.y >= g + 0.02,
                    "under the snow at s {s}, x {x}: {} vs ground {g}",
                    p.y
                );
            }
            s += 0.5;
        }
        // However fast it comes in, it stops within the run-out, short of
        // the houses, moving on to the end.
        for (two, seed) in [(false, 1), (true, 2)] {
            let (sim, _, _) = run(two, seed, 0.0);
            for r in sim.riders.iter().filter(|r| r.on) {
                assert!(
                    r.s > LENGTH && r.s <= LENGTH + RUN_OUT + 0.01,
                    "stopped at {}",
                    r.s
                );
                let at = sim.course.place(r.s, r.x, 0.0);
                assert!(at.z > Z_END && at.z < -33.0, "{at}");
            }
        }
        let mut sim = Sim::new(false);
        sim.riders[0].s = LENGTH - 1.0;
        sim.riders[0].v = 12.0;
        sim.t = sim.start_in;
        let start = sim.course.place(LENGTH, 0.0, 0.0);
        while !sim.done() {
            sim.step(DT, [RideIn::default(), RideIn::default()]);
            assert!(sim.t < 60.0);
        }
        for _ in 0..60 {
            sim.step(DT, [RideIn::default(), RideIn::default()]);
        }
        let r = sim.riders[0];
        assert!(r.v == 0.0 && r.s <= LENGTH + RUN_OUT + 0.01, "{r:?}");
        assert!(
            sim.course.place(r.s, 0.0, 0.0).z - start.z > 3.0,
            "it glides on into the village"
        );
    }

    #[test]
    fn a_run_speaks_only_a_handful_of_lines_well_apart() {
        use crate::common::{Line, Talk, Weight, talk_check};
        for (two, seed) in [(false, 1), (true, 4)] {
            let mut sim = Sim::new(two);
            let mut bots = [Bot::new(seed), Bot::new(seed + 9)];
            let mut talk = Talk::default();
            let mut spoken = Vec::new();
            let must = |text: &str| {
                Some(Line {
                    text: text.into(),
                    bright: false,
                    weight: Weight::Must,
                })
            };
            spoken.extend(
                talk.offer(0.0, must("Turn your body to steer."))
                    .map(|l| (0.0, l)),
            );
            while !sim.done() {
                let ins = [bots[0].ride(&sim, 0), bots[1].ride(&sim, 1)];
                sim.step(DT, ins);
                spoken.extend(talk.offer(sim.t, speech(&sim)).map(|l| (sim.t, l)));
            }
            let end = sim.t;
            spoken.extend(talk.offer(end, must("What a ride!")).map(|l| (end, l)));
            let mut t = end;
            for _ in 0..300 {
                t += DT;
                spoken.extend(talk.offer(t, None).map(|l| (t, l)));
            }
            println!(
                "{:?}",
                spoken
                    .iter()
                    .map(|s| (s.0 as u32, s.1.text.as_str()))
                    .collect::<Vec<_>>()
            );
            talk_check::check(&spoken, 4);
            assert_eq!(
                spoken.last().map(|s| s.1.text.as_str()),
                Some("What a ride!")
            );
        }
    }

    #[test]
    fn a_run_takes_two_to_three_minutes_with_one_or_two() {
        for two in [false, true] {
            for seed in [1, 2, 3] {
                let (sim, slowest, _) = run(two, seed, 0.0);
                println!(
                    "{} rider(s), seed {seed}: {:.0} s, {:?} stars/presents, slowest {slowest:.1} m/s",
                    if two { 2 } else { 1 },
                    sim.t,
                    sim.count()
                );
                assert!((115.0..=170.0).contains(&sim.t), "{}", sim.t);
                assert!(slowest >= MIN_V - 0.01, "never stops: {slowest}");
                assert!(sim.count().0 >= 15, "stars: {:?}", sim.count());
            }
        }
    }

    #[test]
    fn crouching_is_faster_and_bumping_only_slows() {
        let ride = |crouch: bool| {
            let mut sim = Sim::new(false);
            sim.course.things.clear();
            sim.taken.clear();
            while sim.riders[0].s < 200.0 {
                sim.step(DT, [RideIn { turn: 0.0, crouch }, RideIn::default()]);
            }
            sim.t
        };
        assert!(ride(true) < ride(false) * 0.85);
        let mut sim = Sim::new(false);
        let heap = sim
            .course
            .things
            .iter()
            .find(|t| t.kind == Kind::Heap)
            .copied()
            .unwrap();
        sim.course.things = vec![heap];
        sim.taken = vec![false];
        sim.riders[0].x = heap.x;
        let mut bumped = false;
        while sim.riders[0].s < heap.s + 20.0 {
            sim.step(DT, [RideIn::default(); 2]);
            bumped |= sim.events.iter().any(|e| matches!(e, Ev::Bump { .. }));
            assert!(sim.riders[0].v >= MIN_V.min(sim.riders[0].v) && sim.riders[0].s < 1000.0);
        }
        assert!(
            bumped && sim.riders[0].v > MIN_V,
            "a bump slows, then on it goes"
        );
    }

    #[test]
    fn the_turn_steers_and_the_banks_hold() {
        let mut sim = Sim::new(false);
        sim.course.things.clear();
        sim.taken.clear();
        for _ in 0..90 {
            sim.step(
                DT,
                [
                    RideIn {
                        turn: 1.0,
                        crouch: false,
                    },
                    RideIn::default(),
                ],
            );
        }
        assert!(sim.riders[0].x > 3.0);
        for _ in 0..300 {
            sim.step(
                DT,
                [
                    RideIn {
                        turn: 1.0,
                        crouch: false,
                    },
                    RideIn::default(),
                ],
            );
            assert!(sim.riders[0].x <= HALF + 0.41);
        }
        for _ in 0..200 {
            sim.step(
                DT,
                [
                    RideIn {
                        turn: -1.0,
                        crouch: false,
                    },
                    RideIn::default(),
                ],
            );
        }
        assert!(sim.riders[0].x < -3.0);
    }

    /// The SDK `Turning`'s steady value for a body turn held still (its
    /// scale, 1 at 50 degrees, and its 0.1 dead zone).
    fn sdk_turn(deg: f32) -> f32 {
        let raw = (deg.to_radians().sin() / 50f32.to_radians().sin()).min(1.0);
        ((raw - 0.1) / 0.9).max(0.0)
    }

    /// A body turn of `deg` held for `secs` from riding straight, from the
    /// far side of the track: the sled's sideways speed each frame (m/s),
    /// until it nears the bank.
    fn hold_turn(deg: f32, secs: f32) -> Vec<f32> {
        let mut sim = Sim::new(false);
        sim.course.things.clear();
        sim.taken.clear();
        while sim.t < sim.start_in + 1.0 {
            sim.step(DT, [RideIn::default(), RideIn::default()]);
        }
        sim.riders[0].x = -(HALF - 1.0);
        let mut out = Vec::new();
        for _ in 0..(secs / DT) as usize {
            if sim.riders[0].x > HALF - 1.5 {
                break;
            }
            sim.step(
                DT,
                [
                    RideIn {
                        turn: calm_turn(sdk_turn(deg)),
                        crouch: false,
                    },
                    RideIn::default(),
                ],
            );
            out.push(sim.riders[0].vx);
        }
        out
    }

    /// The calm steering's response (prints the old-and-new table).
    #[test]
    fn a_small_body_turn_drifts_gently_and_a_full_one_eases_to_the_cap() {
        for deg in [5.0, 10.0, 15.0, 20.0, 30.0, 40.0, 50.0, 60.0] {
            let new = *hold_turn(deg, 3.0).last().unwrap();
            let old = sdk_turn(deg).min(1.0) * 4.2;
            let a = |v: f32| (v / BASE_V).atan().to_degrees();
            println!(
                "turn {deg:>3} deg: old {old:.2} m/s ({:>4.1} deg off the line), new {new:.2} m/s ({:>4.1} deg)",
                a(old),
                a(new)
            );
        }
        // A glance (10 degrees) never steers; a small turn (20) drifts.
        assert!(hold_turn(10.0, 3.0).iter().all(|v| v.abs() < 0.05));
        let v = *hold_turn(20.0, 3.0).last().unwrap();
        assert!(v > 0.1 && v < 0.6, "20 deg: {v} m/s");
        assert!(v < 0.4 * sdk_turn(20.0) * 4.2, "gentler than before");
        // A held full turn eases to the cap: no jump, rising all the way.
        let vs = hold_turn(60.0, 4.0);
        for k in 1..vs.len() {
            assert!(
                vs[k] - vs[k - 1] <= STEER_ACCEL * DT + 1e-4,
                "frame {k}: a jump"
            );
            assert!(vs[k] >= vs[k - 1] - 1e-4 && vs[k] <= STEER_V + 1e-4);
        }
        let at = vs
            .iter()
            .position(|v| *v > 0.9 * STEER_V)
            .expect("reaches the cap") as f32
            * DT;
        println!("full turn: 90% of the cap after {at:.2} s");
        assert!(at > 0.7 && at < 2.0, "90% after {at} s");
        // At most about 30 degrees off the hill's line at the usual speed.
        assert!((STEER_V / BASE_V).atan().to_degrees() < 31.0);
    }

    #[test]
    fn ramps_give_a_little_air() {
        let (sim, _, _) = run(false, 4, 0.0);
        assert!(sim.riders[0].airs >= 1);
    }

    #[test]
    fn riders_apart_split_the_screen_and_together_do_not() {
        let (_, _, split) = run(true, 5, 0.0);
        assert!(!split, "two riding together share one view");
        let (_, _, split) = run(true, 5, 5.5);
        assert!(split, "two far apart split");
    }

    #[test]
    fn the_course_is_smooth_and_downhill() {
        let c = Course::new();
        let mut last = c.at(0.0);
        for i in 1..LENGTH as usize {
            let a = c.at(i as f32);
            assert!(a.pos.distance(last.pos) < 1.3, "metre {i}");
            assert!(
                a.pos.y <= last.pos.y + 0.12,
                "downhill at {i}: {} {}",
                a.pos.y,
                last.pos.y
            );
            assert!(a.fwd.dot(last.fwd) > 0.98);
            last = a;
        }
        assert!(c.at(LENGTH).pos.z > -60.0 && c.at(LENGTH).pos.y < 1.5);
    }
}

/// Every star fits the calm steering (the reach study). The same harness as the study: the real sim, course and catch;
/// a body turn read as the SDK's steady state, through `calm_turn`.
///
/// Caveats: the SDK reader's own smoothing and lag
/// are not modelled (the 0.6 s reaction stands in for them); the per-star
/// classes start from where an ideal rider leaves the previous star
/// (exactly on its line), so "no turn needed" describes that ideal line.
#[cfg(test)]
mod reach {
    use super::*;

    const DT: f32 = 1.0 / 30.0;
    /// A child's reaction (s) after the previous star.
    const REACT: f32 = 0.6;

    /// The SDK's `Turning` value for a held body turn (1 at 50 degrees, its
    /// 0.1 dead zone).
    fn sdk(deg: f32) -> f32 {
        let raw = (deg.to_radians().sin() / 50f32.to_radians().sin()).min(1.0);
        ((raw - 0.1) / 0.9).max(0.0)
    }

    /// The stars rider `k` can catch in this mode, by distance.
    fn stars(sim: &Sim, k: usize) -> Vec<usize> {
        let two = sim.riders[1].on;
        let mut v: Vec<usize> = sim
            .course
            .things
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == Kind::Star && t.lane.in_play(two) && t.lane.for_rider(k))
            .map(|(n, _)| n)
            .collect();
        v.sort_by(|a, b| sim.course.things[*a].s.total_cmp(&sim.course.things[*b].s));
        v
    }

    fn started(two: bool) -> Sim {
        let mut sim = Sim::new(two);
        while sim.t < sim.start_in + 0.01 {
            sim.step(DT, [RideIn::default(); 2]);
        }
        sim
    }

    fn input(k: usize, turn: f32, crouch: bool) -> [RideIn; 2] {
        let mut ins = [RideIn::default(); 2];
        ins[k] = RideIn { turn, crouch };
        ins
    }

    /// Rider `k` rides straight for `delay` s, then turns towards `tx` with
    /// SDK amplitude `amp` (easing in over the last 0.6 m), until `s_end`.
    fn go(mut sim: Sim, k: usize, tx: f32, amp: f32, delay: f32, s_end: f32, crouch: bool) -> Sim {
        let mut t = 0.0;
        while sim.riders[k].s < s_end && sim.riders[k].s < LENGTH {
            let err = tx - sim.riders[k].x;
            let s = if t < delay {
                0.0
            } else {
                (err / 0.6).clamp(-1.0, 1.0) * amp
            };
            sim.step(DT, input(k, calm_turn(s), crouch));
            t += DT;
        }
        sim
    }

    pub struct Row {
        pub s: f32,
        pub x: f32,
        pub from: f32,
        pub gap_t: f32,
        pub need: f32,
        pub avail: f32,
        pub full_late: Option<f32>,
        pub part_late: Option<f32>,
        pub class: &'static str,
    }

    /// Each of rider `k`'s stars from where the previous one left them: the
    /// time to it, the lateral needed (beyond the catch) and available (a
    /// full turn), the latest start for a full and a 25-degree turn, the
    /// class. (In two players the other rider rides straight on.)
    pub fn analyse(two: bool, k: usize, crouch: bool) -> Vec<Row> {
        let base = started(two);
        let list = stars(&base, k);
        let mut sim = base.clone();
        let mut rows = Vec::new();
        for &n in &list {
            let th = sim.course.things[n];
            let from = sim.riders[k].x;
            let end = th.s + 0.95;
            let mut probe = sim.clone();
            let mut gap_t = 0.0;
            while probe.riders[k].s < th.s {
                probe.step(DT, input(k, 0.0, crouch));
                gap_t += DT;
            }
            let need = ((th.x - from).abs() - STAR_CATCH).max(0.0);
            let dir = (th.x - from).signum();
            let mut far = sim.clone();
            while far.riders[k].s < th.s {
                far.step(DT, input(k, calm_turn(dir), crouch));
            }
            let avail = (far.riders[k].x - from) * dir;
            let latest = |amp: f32| -> Option<f32> {
                let mut best = None;
                let mut d = 0.0;
                while d <= gap_t + 0.05 {
                    if go(sim.clone(), k, th.x, amp, d, end, crouch).taken[n] {
                        best = Some(d);
                    }
                    d += 0.05;
                }
                best
            };
            let free = go(sim.clone(), k, th.x, 0.0, 0.0, end, crouch).taken[n];
            let (full, part) = (latest(1.0), latest(sdk(25.0)));
            let class = match (full, part) {
                _ if free => "easy (no turn needed)",
                (_, Some(d)) if d >= REACT => "easy",
                (_, Some(_)) => "anticipate",
                (Some(_), None) => "near-perfect",
                (None, None) => "unreachable",
            };
            rows.push(Row {
                s: th.s,
                x: th.x,
                from,
                gap_t,
                need,
                avail,
                full_late: full.map(|d| gap_t - d),
                part_late: part.map(|d| gap_t - d),
                class,
            });
            sim = go(sim.clone(), k, th.x, 1.0, 0.0, th.s, crouch);
        }
        rows
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum Style {
        /// At once, a full turn, easing in near the star.
        Optimal,
        /// 0.6 s late, an 18-35 degree turn, a wobble, stopping once
        /// within 0.7 m.
        Kid,
        /// As Kid, but a third of the time first turning the wrong way for
        /// 0.4 s, and always overshooting for real: it keeps turning the
        /// way it set off for 0.4 s after crossing the star's line, then
        /// holds still (it was a dither within 0.5 m).
        Sloppy,
        /// As Kid, but reacting 1.0 s late (a slower child, or the SDK's
        /// smoothing and lag on top of a 0.6 s reaction).
        KidSlow,
        /// No input at all, the whole run.
        Idle,
    }

    /// A whole run, each rider steered in `style`: stars caught, of how
    /// many in play.
    pub fn play(two: bool, style: Style, seed: u64) -> (u32, usize) {
        let mut sim = started(two);
        let total = stars(&sim, 0).len() + if two { stars(&sim, 1).len() } else { 0 };
        let mut rng = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut rnd = move || {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((rng >> 40) as f32) / (1u64 << 24) as f32
        };
        let (mut target, mut since, mut amp, mut wrong) =
            ([None::<usize>; 2], [0.0f32; 2], [1.0f32; 2], [false; 2]);
        // The sloppy kid: the way it set off, and how long since it crossed.
        let (mut set_off, mut past) = ([0.0f32; 2], [0.0f32; 2]);
        let mut t = 0.0f32;
        while !(sim.riders[0].done && (!two || sim.riders[1].done)) && t < 400.0 {
            let mut ins = [RideIn::default(); 2];
            for k in 0..if two { 2 } else { 1 } {
                if style == Style::Idle {
                    continue;
                }
                let r = sim.riders[k];
                let ahead: Vec<usize> = stars(&sim, k)
                    .into_iter()
                    .filter(|&n| {
                        !sim.taken[n]
                            && sim.course.things[n].s > r.s + 0.5
                            && sim.course.things[n].s < r.s + 30.0
                    })
                    .collect();
                let pick = ahead.first().map(|&f| {
                    let s0 = sim.course.things[f].s;
                    *ahead
                        .iter()
                        .filter(|&&n| sim.course.things[n].s < s0 + 2.0)
                        .min_by(|a, b| {
                            (sim.course.things[**a].x - r.x)
                                .abs()
                                .total_cmp(&(sim.course.things[**b].x - r.x).abs())
                        })
                        .unwrap()
                });
                if pick != target[k] {
                    target[k] = pick;
                    since[k] = 0.0;
                    amp[k] = if style == Style::Optimal {
                        1.0
                    } else {
                        sdk(18.0 + rnd() * 17.0)
                    };
                    wrong[k] = style == Style::Sloppy && rnd() < 0.33;
                    set_off[k] = 0.0;
                    past[k] = 0.0;
                }
                since[k] += DT;
                let Some(n) = target[k] else { continue };
                let err = sim.course.things[n].x - r.x;
                let wobble = 0.08 * (t * 8.0 + k as f32).sin();
                let s = match style {
                    Style::Optimal => (err / 0.6).clamp(-1.0, 1.0),
                    Style::Kid | Style::KidSlow => {
                        let react = if style == Style::KidSlow { 1.0 } else { REACT };
                        if since[k] < react || err.abs() < 0.7 {
                            0.0
                        } else {
                            err.signum() * amp[k] + wobble
                        }
                    }
                    Style::Sloppy => {
                        if since[k] < REACT {
                            0.0
                        } else if wrong[k] && since[k] < REACT + 0.4 {
                            -err.signum() * amp[k]
                        } else {
                            if set_off[k] == 0.0 {
                                set_off[k] = if err.abs() < 0.05 { 1.0 } else { err.signum() };
                            }
                            if err * set_off[k] > 0.0 && past[k] == 0.0 {
                                set_off[k] * amp[k] + wobble
                            } else {
                                // Crossed its line: carries on 0.4 s, then holds.
                                past[k] += DT;
                                if past[k] < 0.4 {
                                    set_off[k] * amp[k] + wobble
                                } else {
                                    0.0
                                }
                            }
                        }
                    }
                    Style::Idle => 0.0,
                };
                ins[k] = RideIn {
                    turn: calm_turn(s.clamp(-1.0, 1.0)),
                    crouch: false,
                };
            }
            sim.step(DT, ins);
            t += DT;
        }
        (
            sim.riders[0].stars + if two { sim.riders[1].stars } else { 0 },
            total,
        )
    }

    fn share(two: bool, style: Style) -> (f32, f32, usize) {
        let seeds = if matches!(style, Style::Kid | Style::KidSlow | Style::Sloppy) {
            5u64
        } else {
            1
        };
        let (mut got, mut tot) = (0u32, 0usize);
        for seed in 0..seeds {
            let (g, t) = play(two, style, seed);
            got += g;
            tot += t;
        }
        (
            got as f32 / tot as f32,
            got as f32 / seeds as f32,
            tot / seeds as usize,
        )
    }

    #[test]
    fn every_star_fits_the_calm_steering() {
        let mut out = String::new();
        let mut fails = Vec::new();
        // Solo, and each colour's own line in two players; riding and
        // crouching.
        for (two, k, who) in [
            (false, 0, "solo"),
            (true, 0, "2P Red (left line)"),
            (true, 1, "2P Blue (right line)"),
        ] {
            for crouch in [false, true] {
                let rows = analyse(two, k, crouch);
                let mut counts = std::collections::BTreeMap::new();
                for r in &rows {
                    *counts.entry(r.class).or_insert(0) += 1;
                }
                out += &format!(
                    "\n## calm steering, {who}{}: {} stars: {:?}\n",
                    if crouch { ", crouching" } else { "" },
                    rows.len(),
                    counts
                );
                {
                    out += "| # | s (m) | star x | from x | time to it (s) | lateral needed (m) | lateral available, full turn (m) | slack (m) | latest start, full turn (s before) | latest start, 25 deg turn (s before) | class |\n|---|---|---|---|---|---|---|---|---|---|---|\n";
                    for (j, r) in rows.iter().enumerate() {
                        let f = |o: Option<f32>| {
                            o.map_or("no".to_string(), |v| {
                                if v <= 0.01 {
                                    "no turn needed".to_string()
                                } else {
                                    format!("{v:.2}")
                                }
                            })
                        };
                        out += &format!(
                            "| {} | {:.0} | {:.1} | {:.1} | {:.2} | {:.2} | {:.2} | {:.2} | {} | {} | {} |\n",
                            j + 1,
                            r.s,
                            r.x,
                            r.from,
                            r.gap_t,
                            r.need,
                            r.avail,
                            r.avail - r.need,
                            f(r.full_late),
                            f(r.part_late),
                            r.class
                        );
                    }
                }
                for r in &rows {
                    let hard = r.class == "near-perfect" || r.class == "unreachable";
                    if hard {
                        fails.push(format!(
                            "{who}{}: star at {:.0} m (x {:.1}, from {:.1}): {}",
                            if crouch { ", crouching" } else { "" },
                            r.s,
                            r.x,
                            r.from,
                            r.class
                        ));
                    }
                }
            }
        }
        if let Ok(p) = std::env::var("REACH_OUT") {
            std::fs::write(p, out).unwrap();
        }
        assert!(fails.is_empty(), "{fails:#?}");
    }

    #[test]
    fn kids_catch_most_stars_and_doing_nothing_does_not() {
        let mut out =
            String::from("| players | style | stars caught | share |\n|---|---|---|---|\n");
        for two in [false, true] {
            for style in [
                Style::Optimal,
                Style::Kid,
                Style::KidSlow,
                Style::Sloppy,
                Style::Idle,
            ] {
                let (sh, got, tot) = share(two, style);
                let name = match style {
                    Style::Optimal => "optimal",
                    Style::Kid => "kid (0.6 s late, partial 18-35 deg, wobbly; mean of 5)",
                    Style::KidSlow => "kid reacting 1.0 s late (otherwise as kid; mean of 5)",
                    Style::Sloppy => {
                        "sloppy kid (wrong way first a third of the time, overshoots 0.4 s past every star; mean of 5)"
                    }
                    Style::Idle => "idle (no input at all)",
                };
                out += &format!(
                    "| {} | {name} | {got:.1} of {tot} | {:.0}% |\n",
                    if two { 2 } else { 1 },
                    sh * 100.0
                );
                match style {
                    Style::Optimal => assert!(sh >= 0.98, "two {two} optimal {sh}"),
                    Style::Kid => assert!(sh >= 0.67, "two {two} kid {sh}"),
                    Style::KidSlow => assert!(sh >= 0.6, "two {two} slow kid {sh}"),
                    Style::Sloppy => assert!(sh >= 0.6, "two {two} sloppy {sh}"),
                    // Doing nothing never gets most of them (the challenge
                    // can't quietly go flat).
                    Style::Idle => {
                        assert!(sh <= if two { 0.70 } else { 0.65 }, "two {two} idle {sh}")
                    }
                }
            }
        }
        if let Ok(p) = std::env::var("PLAY_OUT") {
            std::fs::write(p, out).unwrap();
        }
    }

    #[test]
    fn stars_keep_clear_of_heaps_and_lead_by_small_hops() {
        let c = Course::new();
        for lane in [Lane::Solo, Lane::Pair(0), Lane::Pair(1)] {
            let mut st: Vec<Thing> = c
                .things
                .iter()
                .copied()
                .filter(|t| t.kind == Kind::Star && t.lane == lane)
                .collect();
            st.sort_by(|a, b| a.s.total_cmp(&b.s));
            for t in &st {
                assert!(
                    !c.things.iter().any(|h| h.kind == Kind::Heap
                        && (h.s - t.s).abs() < 2.5
                        && (h.x - t.x).abs() < 1.5),
                    "{lane:?}: star at {:.0} m on a heap",
                    t.s
                );
            }
            // Within any 4 s (about 20 m), no star more than about 3 m from
            // the last one's line.
            for w in st.windows(2) {
                if w[1].s - w[0].s < 20.0 {
                    assert!(
                        (w[1].x - w[0].x).abs() <= 3.0,
                        "{lane:?} {:.0} m: {:.1} -> {:.1}",
                        w[1].s,
                        w[0].x,
                        w[1].x
                    );
                }
            }
        }
    }

    #[test]
    fn two_players_each_have_their_own_line() {
        let c = Course::new();
        let solo = c
            .things
            .iter()
            .filter(|t| t.kind == Kind::Star && t.lane == Lane::Solo)
            .count();
        for p in 0..2 {
            assert_eq!(
                c.things
                    .iter()
                    .filter(|t| t.kind == Kind::Star && t.lane == Lane::Pair(p))
                    .count(),
                solo
            );
        }
        // Red's star is left of Blue's, about 2.8 m apart.
        let red: Vec<&Thing> = c
            .things
            .iter()
            .filter(|t| t.lane == Lane::Pair(0))
            .collect();
        let blue: Vec<&Thing> = c
            .things
            .iter()
            .filter(|t| t.lane == Lane::Pair(1))
            .collect();
        for (r, b) in red.iter().zip(&blue) {
            assert!(
                b.x - r.x > 1.5,
                "{:.0} m: Red {:.1}, Blue {:.1}",
                r.s,
                r.x,
                b.x
            );
        }
        // Each rider catches only their own colour's stars.
        let mut sim = started(true);
        let n = sim
            .course
            .things
            .iter()
            .position(|t| t.lane == Lane::Pair(1))
            .unwrap();
        let blue_star = sim.course.things[n];
        sim.riders[0].s = blue_star.s - 3.0;
        sim.riders[0].x = blue_star.x;
        sim.riders[1].s = 4.0;
        for _ in 0..40 {
            sim.step(DT, [RideIn::default(); 2]);
        }
        assert!(!sim.taken[n], "Red never takes Blue's star");
        // And one rider's stars never show in the other mode.
        let solo_sim = started(false);
        assert!(
            solo_sim
                .course
                .things
                .iter()
                .enumerate()
                .all(|(i, t)| !matches!(t.lane, Lane::Pair(_)) || solo_sim.taken[i])
        );
        assert!(
            sim.course
                .things
                .iter()
                .enumerate()
                .all(|(i, t)| t.lane != Lane::Solo || sim.taken[i])
        );
    }

    #[test]
    fn a_few_bonus_presents_wait_past_stepping_stones() {
        // For the one-rider line and each colour's own line in two players:
        // 2-3 bonus presents; riding the line passes each by (costing
        // nothing), and a full turn from the last stepping stone gets it.
        for (lane, two, k) in [
            (Lane::Solo, false, 0usize),
            (Lane::Pair(0), true, 0),
            (Lane::Pair(1), true, 1),
        ] {
            let base = started(two);
            let bonus: Vec<(usize, Thing)> = base
                .course
                .things
                .iter()
                .copied()
                .enumerate()
                .filter(|(_, t)| t.lane == lane && matches!(t.kind, Kind::Present(b) if b >= 100))
                .collect();
            assert!(
                (2..=3).contains(&bonus.len()),
                "{lane:?}: {} bonus presents",
                bonus.len()
            );
            for (n, p) in bonus {
                assert!(p.x.abs() <= HALF - 1.2);
                let line: Vec<Thing> = base
                    .course
                    .things
                    .iter()
                    .copied()
                    .filter(|t| t.lane == lane && t.kind == Kind::Star)
                    .collect();
                let first = *line
                    .iter()
                    .filter(|t| t.s < p.s && t.s > p.s - 3.0)
                    .max_by(|a, b| a.s.total_cmp(&b.s))
                    .expect("the line's star by it");
                let stone = *line
                    .iter()
                    .filter(|t| t.s < first.s - 1.0)
                    .max_by(|a, b| a.s.total_cmp(&b.s))
                    .expect("a stepping stone");
                let at_stone = || {
                    let mut sim = base.clone();
                    for j in 0..2 {
                        sim.riders[j].s = stone.s;
                        sim.riders[j].v = BASE_V;
                        sim.riders[j].vx = 0.0;
                    }
                    sim.riders[k].x = stone.x;
                    sim.riders[1 - k].x = -stone.x.signum() * 5.0;
                    sim
                };
                let riding = go(at_stone(), k, first.x, 1.0, 0.0, p.s + 1.0, false);
                assert!(
                    !riding.taken[n],
                    "{lane:?} at {:.0} m: riding the line passes it by",
                    p.s
                );
                let swing = go(at_stone(), k, p.x, 1.0, 0.0, p.s + 1.0, false);
                assert!(
                    swing.taken[n],
                    "{lane:?} at {:.0} m: a full turn from the stone gets it",
                    p.s
                );
            }
        }
    }

    #[test]
    fn the_pull_never_works_against_the_player() {
        let mut sim = started(false);
        sim.course.things = vec![Thing {
            lane: Lane::Both,
            kind: Kind::Star,
            s: sim.riders[0].s + 5.0,
            x: sim.riders[0].x + 1.5,
        }];
        sim.taken = vec![false];
        // Steering away (left) from a star close on the right: no pull.
        for _ in 0..20 {
            sim.step(
                DT,
                [
                    RideIn {
                        turn: -0.3,
                        crouch: false,
                    },
                    RideIn::default(),
                ],
            );
            assert!(sim.riders[0].pull <= 0.0, "pull {}", sim.riders[0].pull);
        }
        // Holding still: it drifts gently towards it, never past 0.5 m/s.
        let mut sim = started(false);
        sim.course.things = vec![Thing {
            lane: Lane::Both,
            kind: Kind::Star,
            s: sim.riders[0].s + 5.5,
            x: sim.riders[0].x + 1.8,
        }];
        sim.taken = vec![false];
        let mut most = 0.0f32;
        for _ in 0..30 {
            sim.step(DT, [RideIn::default(); 2]);
            most = most.max(sim.riders[0].pull);
        }
        assert!(most > 0.1 && most <= PULL_V + 1e-4, "pull {most}");
        // Then steering away: it fades to 0 within about 0.12 s, never
        // flipping to push the other way, and never a one-frame jump.
        let before = sim.riders[0].pull;
        let mut last = before;
        for f in 0..8 {
            sim.step(
                DT,
                [
                    RideIn {
                        turn: -0.3,
                        crouch: false,
                    },
                    RideIn::default(),
                ],
            );
            let p = sim.riders[0].pull;
            assert!(p >= 0.0 && p <= last + 1e-5, "frame {f}: {p}");
            assert!(
                last - p <= PULL_V / PULL_DROP * DT + 1e-4,
                "frame {f}: a jump {last} -> {p}"
            );
            last = p;
        }
        assert!(last < 1e-4 && before > 0.1, "faded {before} -> {last}");
    }

    #[test]
    fn a_small_counter_turn_inside_the_dead_zone_counts_as_holding_still() {
        // A body turned 8 degrees away from a star close on the right: the
        // calm curve reads it as no turn at all, so the sled keeps its line
        // and the pull (gentle, at most 0.5 m/s) may still help.
        assert_eq!(calm_turn(-sdk(8.0)), 0.0);
        let mut sim = started(false);
        sim.course.things = vec![Thing {
            lane: Lane::Both,
            kind: Kind::Star,
            s: sim.riders[0].s + 5.5,
            x: sim.riders[0].x + 1.8,
        }];
        sim.taken = vec![false];
        for _ in 0..30 {
            sim.step(
                DT,
                [
                    RideIn {
                        turn: calm_turn(-sdk(8.0)),
                        crouch: false,
                    },
                    RideIn::default(),
                ],
            );
            assert!(sim.riders[0].vx.abs() < 1e-4 && sim.riders[0].pull <= PULL_V + 1e-4);
        }
        // A clear counter-turn (20 degrees) is the player's own steering:
        // the pull stays out of it.
        let mut sim = started(false);
        sim.course.things = vec![Thing {
            lane: Lane::Both,
            kind: Kind::Star,
            s: sim.riders[0].s + 5.5,
            x: sim.riders[0].x + 1.8,
        }];
        sim.taken = vec![false];
        for _ in 0..30 {
            sim.step(
                DT,
                [
                    RideIn {
                        turn: calm_turn(-sdk(20.0)),
                        crouch: false,
                    },
                    RideIn::default(),
                ],
            );
            assert!(sim.riders[0].pull <= 1e-5, "pull {}", sim.riders[0].pull);
        }
    }

    #[test]
    fn superstar_is_rare_in_two_players() {
        // Two kids catch about 133 stars in about 124 s: every 10 together
        // is about every 9 s (every 5 was about every 4 s).
        assert_eq!(superstar_every(false), 5);
        assert_eq!(superstar_every(true), 10);
    }

    #[test]
    fn seats_map_to_sleds_through_leaves_returns_and_swaps() {
        let a = Stage::assign;
        // A run starts: each colour on its own side, whatever the order.
        assert_eq!(a([None, None], &[0, 1]), [Some(0), Some(1)]);
        assert_eq!(a([None, None], &[1, 0]), [Some(0), Some(1)]);
        assert_eq!(a([None, None], &[0]), [Some(0), None]);
        assert_eq!(
            a([None, None], &[1]),
            [None, Some(1)],
            "Blue alone rides Blue's side"
        );
        // Red leaves; Blue keeps rider 1. Red returns to rider 0.
        let left = a([Some(0), Some(1)], &[1]);
        assert_eq!(left, [None, Some(1)]);
        assert_eq!(a(left, &[0, 1]), [Some(0), Some(1)]);
        // Blue leaves; Red keeps rider 0. Blue returns to rider 1.
        let left = a([Some(0), Some(1)], &[0]);
        assert_eq!(left, [Some(0), None]);
        assert_eq!(a(left, &[0, 1]), [Some(0), Some(1)]);
        // Blue starts alone, Red joins: Red on the left, Blue stays right.
        assert_eq!(a([None, Some(1)], &[0, 1]), [Some(0), Some(1)]);
        // A swap in one go (Red out, Green in): Green takes the free rider,
        // Blue never moves.
        assert_eq!(a([Some(0), Some(1)], &[1, 2]), [Some(2), Some(1)]);
        // Nobody changes rider when nothing changes; a third seat waits.
        assert_eq!(a([Some(0), Some(1)], &[0, 1, 2]), [Some(0), Some(1)]);
    }

    #[test]
    fn red_joining_a_lone_blue_takes_the_left_and_blue_makes_room() {
        for blue_x in [-4.0, -1.0, 0.0, 2.0] {
            let mut sim = Sim::with_riders([false, true]);
            while sim.riders[1].s < 80.0 {
                sim.step(DT, [RideIn::default(); 2]);
            }
            sim.riders[1].x = blue_x;
            sim.seat(0, true);
            let mut drifted = false;
            for f in 0..150 {
                assert!(
                    sim.riders[0].x <= sim.riders[1].x + 1e-3,
                    "Blue at {blue_x}, frame {f}: Red right of Blue"
                );
                sim.step(DT, [RideIn::default(); 2]);
                // Blue's room-making drift carves the sled (it turns with it).
                drifted |= sim.riders[1].drift.abs() > 0.1;
            }
            assert!(sim.riders[1].x - sim.riders[0].x >= 1.5, "side by side");
            if blue_x - JOIN_GAP < -(HALF - 0.8) {
                assert!(drifted, "Blue at {blue_x}: made room, carving");
            }
        }
    }

    #[test]
    fn passed_stars_shrink_away_quietly() {
        assert_eq!(pass_scale(-5.0), 1.0);
        assert_eq!(pass_scale(0.0), 1.0);
        assert!(pass_scale(PASS_SHRINK) < 1e-6);
        let mut last = 1.0;
        for i in 0..=50 {
            let s = pass_scale(i as f32 * PASS_SHRINK / 50.0);
            assert!(s <= last + 1e-6 && last - s < 0.06, "smooth, no jump");
            last = s;
        }
    }

    #[test]
    fn everyone_keeps_their_own_sled_when_someone_leaves_or_returns() {
        // Red rides rider 0 (the left line), Blue rider 1 (the right).
        let mut slots = [Some(0), Some(1)];
        // Red leaves: Blue stays on rider 1; Red comes back to rider 0.
        slots[0] = None;
        assert_eq!(Stage::rider_for(&slots, 1), Some(1));
        assert_eq!(Stage::rider_for(&slots, 0), Some(0));
        // Blue leaves: Red stays on rider 0; Blue comes back to rider 1.
        let slots = [Some(0), None];
        assert_eq!(Stage::rider_for(&slots, 0), Some(0));
        assert_eq!(Stage::rider_for(&slots, 1), Some(1));
        // Someone else (Green) takes whichever rider is free.
        assert_eq!(Stage::rider_for(&[None, Some(1)], 2), Some(0));
        assert_eq!(Stage::rider_for(&[Some(0), None], 2), Some(1));
        assert_eq!(Stage::rider_for(&[Some(0), Some(1)], 2), None);
    }

    #[test]
    fn a_rider_joining_takes_their_own_side_and_nobody_crosses() {
        // Each colour leaving and coming back, with the other rider
        // anywhere across the track (also on the "wrong" side).
        for k in 0..2usize {
            let side = if k == 0 { -1.0 } else { 1.0 };
            for other_x in [-5.6, -3.0, -1.0, 0.0, 1.0, 3.0, 5.6] {
                let mut sim = started(true);
                while sim.riders[0].s < 100.0 {
                    sim.step(DT, [RideIn::default(); 2]);
                }
                sim.seat(k, false);
                sim.riders[1 - k].x = other_x;
                sim.riders[1 - k].vx = 0.0;
                for _ in 0..60 {
                    sim.step(DT, [RideIn::default(); 2]);
                }
                sim.seat(k, true);
                let gap = |sim: &Sim| (sim.riders[k].x - sim.riders[1 - k].x) * side;
                assert!(
                    gap(&sim) >= 0.0,
                    "rider {k}, other at {other_x}: joined on the wrong side ({:.2})",
                    gap(&sim)
                );
                for f in 0..150 {
                    sim.step(DT, [RideIn::default(); 2]);
                    assert!(
                        gap(&sim) >= -1e-3,
                        "rider {k}, other at {other_x}, frame {f}: crossed ({:.2})",
                        gap(&sim)
                    );
                }
                // Side by side (the pull may draw each towards their own line).
                assert!(
                    gap(&sim) >= 1.5,
                    "rider {k}, other at {other_x}: room made ({:.2})",
                    gap(&sim)
                );
                for r in &sim.riders {
                    assert!(r.x.abs() <= HALF + 0.41);
                }
            }
        }
    }

    #[test]
    fn someone_joining_mid_run_gets_their_own_line_ahead() {
        let mut sim = started(false);
        while sim.riders[0].s < 150.0 {
            sim.step(DT, [RideIn::default(); 2]);
        }
        sim.seat(1, true);
        let front = sim.riders[0].s;
        for (i, t) in sim.course.things.iter().enumerate() {
            if t.s > front + 8.0 {
                match t.lane {
                    Lane::Solo => assert!(sim.taken[i], "the one-rider line ahead is put away"),
                    Lane::Pair(_) => assert!(!sim.taken[i], "each colour's line ahead is out"),
                    Lane::Both => {}
                }
            }
        }
        // And back to one rider: the one-rider line returns ahead, and the
        // shared count never goes down.
        sim.riders[1].stars = 3;
        let before = sim.count();
        sim.seat(1, false);
        assert_eq!(sim.count(), before);
        for (i, t) in sim.course.things.iter().enumerate() {
            if t.s > front + 8.0 && t.kind == Kind::Star {
                assert_eq!(sim.taken[i], t.lane != Lane::Solo);
            }
        }
    }
}
