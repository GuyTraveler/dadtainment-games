//! Canoe Trip: each player captains their own canoe down the river,
//! steering round the rock gardens, over the gentle falls and out across
//! the lake home to camp (about two minutes).
//!
//! - **Paddle strokes move you**: both hands sweeping down one side is a
//!   stroke (body.rs); each adds a surge that glides for a few seconds.
//!   Strokes on one side nudge the canoe the other way, as in real
//!   paddling. The current always carries you, so you never stop.
//! - **The body turn steers** (the house rule; the sled's calm curve).
//! - **Your own line**: a dotted, softly glowing line in your colour weaves
//!   round the rocks of your garden (Red's on the left, Blue's on the
//!   right; alone, one line down the middle). It's only a guide to look at
//!   (nothing moves the canoe sideways but the player); the gaps are wide and the kingfisher flies ahead over it.
//! - **A bump is soft**: a bonk, a small splash, a wobble and a slow-down,
//!   "Bump! Steer round it". No stop, no damage, no push aside, and the
//!   rock still counts: "12 rocks steered round together".
//! - **The falls** (the high point): a soft, slow tip over a small fall,
//!   a big splash, spray and a rainbow; the canoe always lands upright.
//!   The camera cuts to the side for the drop, as the reference does, and
//!   eases back behind afterwards.
//! - **Two players**: one camera behind both (split only if they drift far
//!   apart along the river, with the sled's hysteresis); the one behind
//!   gets a gentle current; paddling in step makes a golden wake.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Camera3, Mesh3, Quat, Tf3, Vec3, look_rotation};
use dadtainment_sdk::ui::{cream, gold};
use dadtainment_sdk::{Color, Ctx, Node, Vec2};

use crate::art;
use crate::body::Moves;
use crate::common::*;
use crate::hud::{Hud, counted};
use crate::mesh::*;
use crate::objs;
use crate::world::{
    self, FALLS_Z, RIVER_MOUTH, RIVER_TOP, World, river_half, river_x, terrain_h, water_y,
};

use std::f32::consts::{PI, TAU};

/// The trip ends this close to the landing (z).
const END_Z: f32 = world::LANDING.z + 3.0;
/// The ground, water and forest come in stretches this long (m along).
const CHUNK: f32 = 40.0;
/// Where the paddler sits in the canoe (canoe space: bow towards -Z).
/// (Mid-canoe, so the seated legs, however they lie, stay in the hull.)
const SEAT: Vec3 = Vec3::new(0.0, 0.13, -0.15);
/// Half the canoe's beam, for bumps (m).
const BEAM: f32 = 0.46;
/// Speeds (m/s): a stroke's surge (times its power), the most surge, how
/// long a glide lasts (s).
const SURGE: f32 = 1.05;
const SURGE_MAX: f32 = 2.6;
const GLIDE: f32 = 2.6;
/// Steering: sideways speed at a full turn, eased, its change capped.
const STEER_V: f32 = 2.3;
const STEER_TAU: f32 = 0.45;
const STEER_ACCEL: f32 = 2.6;
const STEER_DEAD: f32 = 0.12;
const STEER_CURVE: f32 = 1.5;
/// A stroke on one side nudges the canoe the other way (m/s).
const STROKE_NUDGE: f32 = 0.5;
/// Two players' lines either side of the middle (m).
const PAIR_OFF: f32 = 2.3;
/// Strokes within this long of each other (s) are "together".
const SYNC: f32 = 0.5;
/// Split view: apart along the river past SPLIT_AT m, together within
/// MERGE_AT, at least SPLIT_HOLD s between changes; the divider slides.
const SPLIT_AT: f32 = 16.0;
const MERGE_AT: f32 = 9.0;
const SPLIT_HOLD: f32 = 2.0;
const SPLIT_SECS: f32 = 0.9;

/// A player's body turn to the canoe's steer (a dead zone and a curve).
pub fn calm_turn(turn: f32) -> f32 {
    let a = ((turn.abs() - STEER_DEAD) / (1.0 - STEER_DEAD)).clamp(0.0, 1.0);
    turn.signum() * a.powf(STEER_CURVE)
}

/// The trip's stretches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stretch {
    Launch,
    Garden,
    Calm,
    Rapids,
    Lip,
    Pool,
    Lake,
}

impl Stretch {
    /// The tag's words.
    pub fn tag(self) -> &'static str {
        match self {
            Stretch::Launch => "Push off",
            Stretch::Garden => "Rock garden",
            Stretch::Calm => "Calm water",
            Stretch::Rapids => "Rapids",
            Stretch::Lip => "The big falls",
            Stretch::Pool => "Calm water",
            Stretch::Lake => "The lake",
        }
    }
    /// The river's own speed here (m/s).
    pub fn current(self) -> f32 {
        match self {
            // (Strokes add up to SURGE_MAX on top: paddling clearly matters,
            // and the current alone still brings a resting canoe home.)
            Stretch::Launch => 2.2,
            Stretch::Garden => 2.7,
            Stretch::Calm => 2.5,
            Stretch::Rapids => 3.2,
            Stretch::Lip => 2.4,
            Stretch::Pool => 2.6,
            Stretch::Lake => 2.5,
        }
    }
}

/// Where each stretch starts (z, going downstream).
const STRETCHES: [(f32, Stretch); 7] = [
    (RIVER_TOP, Stretch::Launch),
    (-26.0, Stretch::Garden),
    (-114.0, Stretch::Calm),
    (-160.0, Stretch::Rapids),
    (-258.0, Stretch::Lip),
    (FALLS_Z, Stretch::Pool),
    (RIVER_MOUTH, Stretch::Lake),
];

/// One metre of the course.
#[derive(Clone, Copy, Debug)]
pub struct At {
    /// The river's middle on the water.
    pub pos: Vec3,
    /// Downstream, level (unit).
    pub fwd: Vec3,
    /// To the right going downstream (unit).
    pub side: Vec3,
    pub half: f32,
    pub stretch: Stretch,
}

pub struct Course {
    pts: Vec<At>,
    pub len: f32,
    /// Along the course: the falls' lip, the river's mouth.
    pub fall_s: f32,
    pub mouth_s: f32,
}

impl Course {
    pub fn new() -> Course {
        // Arc length along the middle line, finely.
        let mut zs = Vec::new();
        let mut acc = 0.0f32;
        let mut z = RIVER_TOP;
        let mut prev = Vec2::new(river_x(z), z);
        zs.push((0.0f32, z));
        while z > END_Z {
            z -= 0.1;
            let p = Vec2::new(river_x(z), z);
            acc += p.distance(prev);
            prev = p;
            zs.push((acc, z));
        }
        let len = acc;
        let z_at = |s: f32| -> f32 {
            let i = zs.partition_point(|e| e.0 < s).min(zs.len() - 1);
            zs[i].1
        };
        let n = len.floor() as usize + 1;
        let mut pts = Vec::with_capacity(n);
        for i in 0..n {
            let z = z_at(i as f32);
            let a = Vec3::new(river_x(z + 0.5), 0.0, z + 0.5);
            let b = Vec3::new(river_x(z - 0.5), 0.0, z - 0.5);
            let fwd = (b - a).normalize();
            let side = fwd.cross(Vec3::Y).normalize();
            let stretch = STRETCHES
                .iter()
                .rev()
                .find(|e| z <= e.0)
                .map_or(Stretch::Launch, |e| e.1);
            pts.push(At {
                pos: Vec3::new(river_x(z), water_y(z), z),
                fwd,
                side,
                half: river_half(z),
                stretch,
            });
        }
        let s_of = |zz: f32| zs.iter().find(|e| e.1 <= zz).map_or(len, |e| e.0);
        Course {
            pts,
            len,
            fall_s: s_of(FALLS_Z),
            mouth_s: s_of(RIVER_MOUTH),
        }
    }

    pub fn at(&self, s: f32) -> At {
        let s = s.clamp(0.0, (self.pts.len() - 1) as f32);
        let i = (s.floor() as usize).min(self.pts.len() - 2);
        let k = s - i as f32;
        let (a, b) = (self.pts[i], self.pts[i + 1]);
        At {
            pos: a.pos.lerp(b.pos, k),
            fwd: a.fwd.lerp(b.fwd, k).normalize(),
            side: a.side.lerp(b.side, k).normalize(),
            half: a.half + (b.half - a.half) * k,
            stretch: if k < 0.5 { a.stretch } else { b.stretch },
        }
    }

    /// A point `x` m across (to the right going downstream) and `lift` m
    /// over the water at `s` (the water's height per side of the falls).
    pub fn place(&self, s: f32, x: f32, lift: f32) -> Vec3 {
        let a = self.at(s);
        let mut p = a.pos + a.side * x;
        p.y = water_y(p.z) + lift;
        p
    }

    /// Where along the course a stretch starts.
    pub fn stretch_s(&self, which: Stretch) -> f32 {
        self.pts
            .iter()
            .position(|a| a.stretch == which)
            .unwrap_or(0) as f32
    }
}

impl Default for Course {
    fn default() -> Self {
        Course::new()
    }
}

/// The canoe's height over the upper water as it goes over the falls
/// (`d` m past the lip): a soft tip, a slow drop, a dip on landing; and
/// its pitch (radians, nose down negative).
pub fn falls_profile(d: f32) -> (f32, f32) {
    let u = (d / 2.6).clamp(0.0, 1.0);
    let drop = world::UPPER_Y * smooth(u);
    let dip = if d > 2.6 {
        0.16 * ((d - 2.6) / 1.6 * PI).sin().max(0.0) * (d < 4.2) as i32 as f32
    } else {
        0.0
    };
    let pitch = if d < 0.0 {
        0.0
    } else if d < 2.6 {
        -0.42 * (u * PI).sin()
    } else {
        0.1 * ((d - 2.6) / 1.6 * PI).sin().max(0.0) * (d < 4.2) as i32 as f32
    };
    (-drop - dip, pitch)
}

/// A rock in the river: along, across (from the middle), radius, whose
/// line (None: a bank rock, not counted).
#[derive(Clone, Copy, Debug)]
pub struct Rock {
    pub s: f32,
    pub x: f32,
    pub r: f32,
    pub line: Option<usize>,
}

/// One player's line: waypoints (along, offset from the line's base).
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub base: f32,
    pub pts: Vec<(f32, f32)>,
}

impl Line {
    /// The line across (from the river's middle) at `s`: eased between
    /// waypoints, straight at the base elsewhere.
    pub fn x(&self, s: f32) -> f32 {
        if self.pts.is_empty() {
            return self.base;
        }
        let first = self.pts[0];
        let last = self.pts[self.pts.len() - 1];
        // (Leading in from the base over 8 m, back out after.)
        if s <= first.0 {
            return self.base + first.1 * smooth((s - (first.0 - 8.0)) / 8.0);
        }
        if s >= last.0 {
            return self.base + last.1 * (1.0 - smooth((s - last.0) / 8.0));
        }
        let i = self.pts.partition_point(|p| p.0 <= s).max(1) - 1;
        let (a, b) = (self.pts[i], self.pts[(i + 1).min(self.pts.len() - 1)]);
        let k = if b.0 > a.0 {
            (s - a.0) / (b.0 - a.0)
        } else {
            0.0
        };
        self.base + a.1 + (b.1 - a.1) * smooth(k)
    }
}

/// The lines and rocks for one or two players (`seed` varies the bank
/// rocks only: the gardens are the same every trip, so they're learnt).
pub fn layout(course: &Course, two: bool) -> ([Line; 2], Vec<Rock>) {
    let bases = if two {
        [-PAIR_OFF, PAIR_OFF]
    } else {
        [0.0, 0.0]
    };
    let mut lines = [
        Line {
            base: bases[0],
            pts: Vec::new(),
        },
        Line {
            base: bases[1],
            pts: Vec::new(),
        },
    ];
    let mut rocks = Vec::new();
    let n_lines = if two { 2 } else { 1 };
    for (from, to, every, amp, gap, first) in [
        (
            course.stretch_s(Stretch::Garden) + 8.0,
            course.stretch_s(Stretch::Calm) - 8.0,
            13.0f32,
            1.0f32,
            2.45f32,
            0.0f32,
        ),
        (
            course.stretch_s(Stretch::Rapids) + 6.0,
            course.stretch_s(Stretch::Lip) - 8.0,
            11.5,
            1.1,
            2.4,
            0.5,
        ),
    ] {
        for k in 0..n_lines {
            let mut s = from + first + k as f32 * 4.5;
            let mut i = 0u32;
            while s < to {
                let sign = if (i + k as u32) % 2 == 0 { -1.0 } else { 1.0 };
                lines[k].pts.push((s, sign * amp));
                // The rock on the inside of the bend the line makes round it.
                let r = 0.8 + hash(i * 7 + k as u32 * 3 + s as u32) * 0.25;
                rocks.push(Rock {
                    s,
                    x: lines[k].base + sign * amp - sign * gap,
                    r,
                    line: Some(k),
                });
                s += every;
                i += 1;
            }
        }
    }
    if !two {
        lines[1] = lines[0].clone();
    }
    // Bank rocks (not counted): along the edges, a few mid-river in the
    // rapids beyond the lines.
    let mut i = 0u32;
    let mut s = 20.0;
    while s < course.mouth_s - 10.0 {
        i += 1;
        let a = course.at(s);
        if a.stretch != Stretch::Lip && a.stretch != Stretch::Pool || s > course.fall_s + 25.0 {
            let side = if hash(i * 3) < 0.5 { -1.0 } else { 1.0 };
            let x = side * (a.half - 0.8 - hash(i * 5) * 1.6);
            rocks.push(Rock {
                s,
                x,
                r: 0.4 + hash(i * 11) * 0.6,
                line: None,
            });
        }
        s += 9.0 + hash(i * 13) * 12.0;
    }
    (lines, rocks)
}

/// One canoe.
#[derive(Clone, Copy, Debug, Default)]
pub struct Canoe {
    pub on: bool,
    pub s: f32,
    pub x: f32,
    pub vx: f32,
    pub v: f32,
    pub surge: f32,
    pub nudge: f32,
    /// A bump's wobble (1 just bumped, fading).
    pub wobble: f32,
    pub last_stroke: f32,
    pub last_side: f32,
    /// Over the falls: its drop and pitch now.
    pub drop: f32,
    pub pitch: f32,
    pub home: bool,
    /// Strokes in a steady left-right rhythm (solo sparkles).
    pub rhythm: u32,
    pub boost: f32,
    /// The body turn steering it (held through strokes).
    pub turn: f32,
    /// How long the bow has rested against a rock.
    pub held: f32,
}

/// What a player does this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct PaddleIn {
    pub stroke: Option<(f32, f32)>,
    pub turn: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Stroke(usize, f32),
    Bump(usize, usize),
    Passed(usize),
    Together,
    Rhythm(usize),
    Tip(usize),
    Splash(usize),
    Home(usize),
}

pub struct Sim {
    pub course: Course,
    pub lines: [Line; 2],
    pub rocks: Vec<Rock>,
    pub two: bool,
    pub canoes: [Canoe; 2],
    pub t: f32,
    pub count: u32,
    bumped: Vec<[bool; 2]>,
    passed: Vec<[bool; 2]>,
    pub events: Vec<Ev>,
    sync_cool: f32,
}

impl Sim {
    pub fn new(course: Course, on: [bool; 2]) -> Sim {
        let two = on[0] && on[1];
        let (lines, rocks) = layout(&course, two);
        let n = rocks.len();
        let mut s = Sim {
            course,
            lines,
            rocks,
            two,
            canoes: [Canoe::default(); 2],
            t: 0.0,
            count: 0,
            bumped: vec![[false; 2]; n],
            passed: vec![[false; 2]; n],
            events: Vec::new(),
            sync_cool: 0.0,
        };
        for k in 0..2 {
            if on[k] {
                s.seat(k);
            }
        }
        s
    }

    /// A canoe on its line at the start (or beside the other, joining).
    pub fn seat(&mut self, k: usize) {
        let other = self.canoes[1 - k];
        let s = if other.on { other.s - 1.5 } else { 2.0 };
        let x = if self.two {
            self.lines[k].x(s)
        } else if other.on {
            other.x + if k == 0 { -PAIR_OFF } else { PAIR_OFF }
        } else {
            self.lines[k].x(s)
        };
        self.canoes[k] = Canoe {
            on: true,
            s,
            x,
            v: 2.0,
            last_stroke: -10.0,
            ..Canoe::default()
        };
    }

    pub fn leave(&mut self, k: usize) {
        self.canoes[k].on = false;
    }

    /// Every canoe on the water is home.
    pub fn done(&self) -> bool {
        self.canoes.iter().any(|c| c.on) && self.canoes.iter().filter(|c| c.on).all(|c| c.home)
    }

    /// Which line a canoe follows (alone: the middle one).
    pub fn line_of(&self, k: usize) -> Line {
        let mut l = self.lines[if self.two { k } else { 0 }].clone();
        // Someone joined a trip laid out for one, late: each takes a line
        // well out to their own side of the rocks (Red left, Blue right).
        if !self.two && self.canoes[0].on && self.canoes[1].on {
            l.base += if k == 0 { -4.6 } else { 4.6 };
        }
        l
    }

    fn rock_for(&self, i: usize, k: usize) -> bool {
        match self.rocks[i].line {
            Some(l) => !self.two || l == k,
            None => true,
        }
    }

    pub fn step(&mut self, dt: f32, ins: [PaddleIn; 2]) {
        self.t += dt;
        self.sync_cool -= dt;
        self.events.clear();
        let lead = self
            .canoes
            .iter()
            .filter(|c| c.on)
            .map(|c| c.s)
            .fold(f32::MIN, f32::max);
        let both = self.canoes[0].on && self.canoes[1].on;
        for k in 0..2 {
            if !self.canoes[k].on {
                continue;
            }
            let mut c = self.canoes[k];
            let a = self.course.at(c.s);
            let fall_d = c.s - self.course.fall_s;
            let on_rails = (-1.0..5.0).contains(&fall_d);
            // Strokes.
            if let Some((side, power)) = ins[k].stroke {
                if !c.home {
                    c.surge = (c.surge + SURGE * power).min(SURGE_MAX);
                    if side != 0.0 {
                        c.nudge = -side * STROKE_NUDGE * power;
                    }
                    // A steady left-right rhythm.
                    if side != 0.0 && side != c.last_side && self.t - c.last_stroke < 1.8 {
                        c.rhythm += 1;
                        if c.rhythm % 4 == 0 && !self.two {
                            self.events.push(Ev::Rhythm(k));
                            c.boost = 2.0;
                        }
                    } else {
                        c.rhythm = 0;
                    }
                    c.last_side = side;
                    // Paddling together.
                    let o = self.canoes[1 - k];
                    if both
                        && (self.t - o.last_stroke) < SYNC
                        && (o.s - c.s).abs() < 6.0
                        && self.sync_cool <= 0.0
                    {
                        self.sync_cool = 12.0;
                        self.events.push(Ev::Together);
                        c.boost = 2.5;
                        self.canoes[1 - k].boost = 2.5;
                    }
                    c.last_stroke = self.t;
                    self.events.push(Ev::Stroke(k, side));
                }
            }
            c.surge *= (-dt / GLIDE).exp();
            c.nudge *= (-dt / 0.8).exp();
            c.boost = (c.boost - dt).max(0.0);
            c.wobble = (c.wobble - dt * 0.8).max(0.0);
            // Forward: the current, the surge, a tailwind for the one behind.
            let mut want_v = a.stretch.current() + c.surge + if c.boost > 0.0 { 0.45 } else { 0.0 };
            if both {
                let gap = lead - c.s;
                want_v += ((gap - 2.0) * 0.3).clamp(0.0, 1.2);
            }
            if on_rails {
                want_v = 3.0;
            }
            // Home: gliding in to the landing and stopping.
            let to_end = self.course.len - c.s;
            if to_end < 14.0 {
                want_v = want_v.min(0.3 + to_end * 0.2);
            }
            c.v = ease(c.v, want_v, 0.6, dt);
            c.s += c.v * dt;
            if !c.home && to_end < 1.5 {
                c.home = true;
                self.events.push(Ev::Home(k));
            }
            // Steering.
            if on_rails {
                // Over the falls: straight on, where the player steered it
                // (inside the sheet's width; nothing moves it sideways).
                c.vx = ease(c.vx, 0.0, 0.3, dt);
                c.x = c.x.clamp(-6.0, 6.0);
            } else {
                // A two-handed sweep down one side twists the shoulders
                // towards it: the turn is held as it was through a stroke,
                // so paddling never steers by itself.
                // (Slowed, not frozen: a child paddling steadily still steers.)
                let tau = if self.t - c.last_stroke > 0.5 {
                    0.12
                } else {
                    0.6
                };
                c.turn = ease(c.turn, ins[k].turn, tau, dt);
                let turn = c.turn;
                let want = calm_turn(turn) * STEER_V + c.nudge;
                let eased = ease(c.vx, want, STEER_TAU, dt);
                c.vx += (eased - c.vx).clamp(-STEER_ACCEL * dt, STEER_ACCEL * dt);
                // (The guide line is only a picture: nothing but the
                // player's own turn and strokes moves the canoe sideways.)
                c.x += c.vx * dt;
                // The banks stop it (a wall, never a push).
                let room = a.half - 1.3;
                if c.x.abs() > room {
                    c.x = c.x.signum() * room;
                    c.vx *= 0.5;
                }
            }
            // Over the falls.
            let (drop, pitch) = falls_profile(fall_d);
            c.drop = if fall_d < 0.0 { 0.0 } else { drop };
            c.pitch = pitch;
            if (0.0..dt * 4.0).contains(&fall_d) {
                self.events.push(Ev::Tip(k));
            }
            if (2.6..2.6 + c.v * dt + 1e-4).contains(&fall_d) {
                self.events.push(Ev::Splash(k));
            }
            self.canoes[k] = c;
        }
        // Rocks: bumps and passing.
        for k in 0..2 {
            if !self.canoes[k].on {
                continue;
            }
            let mut touching = false;
            for i in 0..self.rocks.len() {
                if !self.rock_for(i, k) {
                    continue;
                }
                let r = self.rocks[i];
                let c = self.canoes[k];
                let along = c.s - r.s;
                if along > 6.0 || along < -8.0 {
                    continue;
                }
                let across = c.x - r.x;
                if (-0.8..2.0).contains(&along) && across.abs() < r.r + BEAM {
                    let c = &mut self.canoes[k];
                    // The bow rests against the rock (nothing moves it
                    // aside: the player steers round). After a short
                    // while the current eases it past, so nobody is stuck.
                    touching = true;
                    if along < 0.0 && c.held < 2.5 {
                        c.s = r.s - 0.8;
                        c.v = c.v.min(0.6);
                    }
                    c.held += dt;
                    if !self.bumped[i][k] {
                        self.bumped[i][k] = true;
                        // (A soft bonk: a wobble and a slow-down. The rock
                        // only stops the hull going into it; no kick aside.)
                        c.wobble = 1.0;
                        c.surge *= 0.5;
                        c.v *= 0.8;
                        self.events.push(Ev::Bump(k, i));
                    }
                }
                if r.line.is_some() && along > 1.0 && !self.passed[i][k] {
                    self.passed[i][k] = true;
                    // (Two players each have their own rocks; alone, each once.)
                    if self.two || !self.passed[i][1 - k] {
                        self.count += 1;
                        self.events.push(Ev::Passed(k));
                    }
                }
            }
            if !touching {
                self.canoes[k].held = 0.0;
            }
        }
    }
}

/// The desktop's simulated paddler: follows the line with body turns,
/// paddles left-right, now and then drifts wide.
pub struct Bot {
    rng: Rng,
    next: f32,
    side: f32,
    t: f32,
    lazy: f32,
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot {
            rng: Rng::new(seed),
            next: 0.5,
            side: 1.0,
            t: 0.0,
            lazy: 0.0,
        }
    }

    pub fn paddle(&mut self, sim: &Sim, k: usize, dt: f32) -> PaddleIn {
        self.t += dt;
        let c = sim.canoes[k];
        let want = sim.line_of(k).x(c.s + 3.5);
        if self.rng.chance(dt * 0.05) {
            self.lazy = 2.0;
        }
        self.lazy -= dt;
        let turn = if self.lazy > 0.0 {
            0.0
        } else {
            ((want - c.x) * 0.9 - c.vx * 0.2).clamp(-1.0, 1.0)
        };
        let mut stroke = None;
        if self.t >= self.next {
            self.next = self.t + 0.8 + self.rng.f() * 0.5;
            self.side = -self.side;
            stroke = Some((self.side, 0.7 + self.rng.f() * 0.3));
        }
        PaddleIn {
            stroke,
            turn: turn * 0.9,
        }
    }
}

/// Split view's state (the sled's): apart past SPLIT_AT, together within
/// MERGE_AT, holding each state at least SPLIT_HOLD s; the share eases.
#[derive(Clone, Copy, Debug, Default)]
pub struct Split {
    pub on: bool,
    held: f32,
    share: f32,
}

impl Split {
    pub fn decide(&mut self, two: bool, gap: f32, dt: f32) -> bool {
        self.held += dt;
        let want = two
            && if self.on {
                gap > MERGE_AT
            } else {
                gap > SPLIT_AT
            };
        if want != self.on && self.held >= SPLIT_HOLD {
            self.on = want;
            self.held = 0.0;
        }
        let target = if self.on { 0.5 } else { 0.0 };
        self.share += (target - self.share).clamp(-dt / SPLIT_SECS * 0.5, dt / SPLIT_SECS * 0.5);
        self.on
    }
    pub fn share(&self) -> f32 {
        self.share
    }
}

/// The trip's 3D world, its canoes and its words.
pub struct Stage {
    pub sim: Sim,
    course_two: bool,
    pub slots: [Option<usize>; 2],
    chunks: Vec<Vec<Node>>,
    chunk_on: Vec<bool>,
    chunk_forest: Vec<Vec<(Node, f32)>>,
    rocks: [Node; 2],
    foam: [Node; 2],
    bank_rocks: Node,
    bank_foam: Node,
    dots: [Node; 2],
    dot_s: [Vec<f32>; 2],
    dot_hidden: [usize; 2],
    canoes: [Node; 2],
    paddles: [Node; 2],
    paddle_dir: [Vec3; 2],
    /// The paddle's grip, eased (a hand to the gunwale glides, never jumps),
    /// in canoe space.
    paddle_top: [Vec3; 2],
    wakes: [Node; 2],
    bird: Node,
    wings: [Node; 2],
    bird_pos: Vec3,
    rainbow: Node,
    rainbow_k: f32,
    mist: Node,
    deer: Node,
    falls: Node,
    calls: Calls,
    hud: Hud,
    bots: [Bot; 2],
    split: Split,
    /// The cameras: [0] Red's, [1] Blue's, [2] both (pos, look).
    cam: [(Vec3, Vec3); 3],
    /// The falls' cut: how long the side view has shown (None: behind).
    cut: Option<f32>,
    cut_back: f32,
    said: Vec<&'static str>,
    shown: bool,
    camp_from: f32,
    forest_share: f32,
    reach: f32,
    dot_mats: [dadtainment_sdk::scene3d::MaterialId; 2],
}

/// The pieces of one stretch of the river's banks and water.
fn chunk_meshes(course: &Course, c: usize) -> (Mesh3, Mesh3, Vec<Tf3>, Vec<Tf3>, Mesh3) {
    let s0 = c as f32 * CHUNK;
    let s1 = ((c + 1) as f32 * CHUNK).min(course.mouth_s + 2.0);
    // Ground: rows across the river every 2 m, dense near the water.
    let offs: Vec<f32> = {
        let mut v = Vec::new();
        for i in 0..=28 {
            let u = i as f32 / 28.0 * 2.0 - 1.0;
            v.push(u.signum() * u.abs().powf(1.7) * 80.0);
        }
        v
    };
    let rows = ((s1 - s0) / 2.0).ceil() as usize;
    let mut g = Mesh3::new();
    for j in 0..=rows {
        let s = (s0 + j as f32 * 2.0).min(s1);
        let a = course.at(s);
        for &o in &offs {
            let p = a.pos + a.side * o;
            let y = terrain_h(p.x, p.z);
            g.vertex(
                Vec3::new(p.x, y, p.z),
                Vec3::Y,
                Some(Vec2::new(p.x * 0.2, p.z * 0.2)),
                Some(world::ground_colour(p.x, y, p.z)),
            );
        }
    }
    let w = offs.len() as u32;
    for j in 0..rows as u32 {
        for i in 0..w - 1 {
            let (a, b) = (j * w + i, (j + 1) * w + i);
            g.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    g.compute_normals();
    // Water: across the river every metre along, cut at the falls (the
    // sheet bridges the drop).
    let mut wm = Mesh3::new();
    let across = 10;
    let mut s = s0;
    let mut prev_row: Option<u32> = None;
    let foot = course.fall_s + 1.6;
    while s <= s1 + 1e-3 {
        let a = course.at(s);
        if s > course.fall_s && s < foot {
            prev_row = None;
            s = foot;
            continue;
        }
        let row = wm.pos.len() as u32;
        let half = a.half + 1.5;
        for i in 0..=across {
            let u = i as f32 / across as f32 * 2.0 - 1.0;
            let x = u * half;
            let p = a.pos + a.side * x;
            let y = water_y(if s <= course.fall_s {
                a.pos.z + 0.01
            } else {
                a.pos.z - 0.01
            }) + 0.01;
            // The banks' reflections near the edges; foam in the rapids
            // and below the falls.
            let edge = smoothstep(a.half - 3.5, a.half + 0.5, x.abs());
            let col = dadtainment_sdk::mix(Color::WHITE, lin(0.3, 0.42, 0.26), edge * 0.75);
            let mut foam = match a.stretch {
                Stretch::Rapids => 0.08 + 0.22 * smoothstep(0.45, 0.8, vnoise(s * 0.12, x * 0.3)),
                Stretch::Lip => 0.08,
                _ => 0.0,
            };
            let below = s - foot;
            if (0.0..30.0).contains(&below) {
                // (White water at the foot, breaking up into the pool.)
                let centre = 1.0 - smoothstep(a.half * 0.4, a.half + 1.0, x.abs());
                foam = foam.max(0.7 * (1.0 - smoothstep(1.0, 12.0, below)) * (0.5 + 0.5 * centre));
            }
            foam = foam.max(edge * 0.25);
            wm.vertex(
                Vec3::new(p.x, y, p.z),
                Vec3::Y,
                Some(Vec2::new(x, s)),
                Some(col.with_alpha(foam)),
            );
        }
        if let Some(pr) = prev_row {
            for i in 0..across as u32 {
                let (a, b) = (pr + i, row + i);
                wm.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
        prev_row = Some(row);
        if s >= s1 {
            break;
        }
        s = (s + 1.0).min(s1);
    }
    // Pines on both banks (two kinds), reeds and grass at the water.
    let mut pines = Vec::new();
    let mut pines2 = Vec::new();
    let mut extra = Mesh3::new();
    let n = ((s1 - s0) * 0.9) as u32;
    for i in 0..n {
        let h = |j: u32| hash(c as u32 * 7919 + i * 31 + j);
        let s = s0 + h(1) * (s1 - s0);
        let a = course.at(s);
        let side = if h(2) < 0.5 { -1.0 } else { 1.0 };
        let off = side * (a.half + 4.0 + h(3).powf(1.6) * 60.0);
        let p = a.pos + a.side * off;
        let y = terrain_h(p.x, p.z);
        let t = Tf3 {
            pos: Vec3::new(p.x, y - 0.1, p.z),
            rot: yaw(h(4) * TAU),
            scale: Vec3::splat(7.0 + h(5) * 7.0),
        };
        if h(6) < 0.5 {
            pines.push(t)
        } else {
            pines2.push(t)
        }
    }
    for i in 0..((s1 - s0) / 6.0) as u32 {
        let h = |j: u32| hash(c as u32 * 104_729 + i * 17 + j);
        let s = s0 + h(1) * (s1 - s0);
        let a = course.at(s);
        if s > course.fall_s - 3.0 && s < foot + 2.0 {
            continue;
        }
        let side = if h(2) < 0.5 { -1.0 } else { 1.0 };
        let off = side * (a.half + 0.3 + h(3) * 1.5);
        let p = a.pos + a.side * off;
        add(
            &mut extra,
            &art::reeds(c as u32 * 50 + i),
            Tf3::at(p.x, terrain_h(p.x, p.z).max(water_y(p.z) - 0.1), p.z),
        );
        if h(7) < 0.35 {
            let p = a.pos + a.side * (side * (a.half + 2.5 + h(8) * 3.0));
            add(
                &mut extra,
                &art::boulder(0.5 + h(9) * 0.9, i + c as u32 * 9),
                Tf3 {
                    pos: Vec3::new(p.x, terrain_h(p.x, p.z) - 0.1, p.z),
                    rot: yaw(h(10) * TAU),
                    scale: Vec3::ONE,
                },
            );
        }
    }
    (g, wm, pines, pines2, extra)
}

impl Stage {
    pub fn spawn(ctx: &mut Ctx, w: &mut World) -> Stage {
        let course = Course::new();
        let n_chunks = (course.mouth_s / CHUNK).ceil() as usize + 1;
        let mut chunks = Vec::new();
        let mut chunk_forest = Vec::new();
        let pine_a = ctx.mesh3d(&art::pine(1.0, 3));
        let pine_b = ctx.mesh3d(&art::pine(1.0, 4));
        for c in 0..n_chunks {
            let (g, wm, p1, p2, extra) = chunk_meshes(&course, c);
            let mut nodes = Vec::new();
            let mut forest = Vec::new();
            let gm = ctx.mesh3d(&g);
            nodes.push(ctx.spawn3d_with(
                Some(gm),
                Some(w.mats.vcol),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
                1,
            ));
            if !wm.idx.is_empty() {
                let m = ctx.mesh3d(&wm);
                nodes.push(ctx.spawn3d_with(
                    Some(m),
                    Some(w.mats.water),
                    None,
                    Tf3::IDENTITY,
                    op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
                    1,
                ));
            }
            if !extra.idx.is_empty() {
                let m = ctx.mesh3d(&extra);
                nodes.push(ctx.spawn3d_with(
                    Some(m),
                    Some(w.mats.vcol),
                    None,
                    Tf3::IDENTITY,
                    op::NODEF_DEFAULT,
                    1,
                ));
            }
            for (k, (items, mesh)) in [(p1, pine_a), (p2, pine_b)].into_iter().enumerate() {
                if !items.is_empty() {
                    let n = ctx.instances3d(mesh, w.mats.vcol, None, &items, op::NODEF_DEFAULT, 1);
                    nodes.push(n);
                    forest.push((n, if k == 0 { 0.3 } else { 0.8 }));
                }
            }
            chunks.push(nodes);
            chunk_forest.push(forest);
        }
        // The falls' sheet: its lip at the falls, across the river.
        let fx = river_x(FALLS_Z);
        let sheet = objs::load(objs::FALL_SHEET, Color::WHITE, false);
        let sm = ctx.mesh3d(&sheet);
        let fa = course.at(course.fall_s);
        let falls = ctx.spawn3d_with(
            Some(sm),
            Some(w.mats.falls),
            None,
            Tf3 {
                pos: Vec3::new(fx, world::UPPER_Y + 0.01, FALLS_Z),
                rot: look_rotation(fa.fwd, Vec3::Y),
                scale: Vec3::new(1.05, 1.0, 1.0),
            },
            op::NODEF_VISIBLE,
            1,
        );
        // Rocks for one or two (only one set shows), bank rocks, foam.
        let rock_mesh = ctx.mesh3d(&art::boulder(1.0, 5));
        let rock_mesh2 = ctx.mesh3d(&art::boulder(1.0, 9));
        let quad = ctx.mesh3d(&art::flat_quad());
        let mut rocks = [Node(0); 2];
        let mut foam = [Node(0); 2];
        for (i, two) in [false, true].into_iter().enumerate() {
            let (_, rs) = layout(&course, two);
            let counted: Vec<Rock> = rs.iter().filter(|r| r.line.is_some()).copied().collect();
            rocks[i] = ctx.instances3d(
                rock_mesh,
                w.mats.vcol,
                None,
                &rock_tfs(&course, &counted),
                op::NODEF_DEFAULT,
                1,
            );
            foam[i] = ctx.instances3d(
                quad,
                w.mats.foam,
                None,
                &foam_tfs(&course, &counted),
                op::NODEF_VISIBLE,
                1,
            );
        }
        let (_, rs) = layout(&course, false);
        let bank: Vec<Rock> = rs.iter().filter(|r| r.line.is_none()).copied().collect();
        let bank_rocks = ctx.instances3d(
            rock_mesh2,
            w.mats.vcol,
            None,
            &rock_tfs(&course, &bank),
            op::NODEF_DEFAULT,
            1,
        );
        let bank_foam = ctx.instances3d(
            quad,
            w.mats.foam,
            None,
            &foam_tfs(&course, &bank),
            op::NODEF_VISIBLE,
            1,
        );
        // Guide dots, one group per line.
        let dot = ctx.mesh3d(&art::dot(0.24));
        let dots = [0, 1].map(|k| {
            ctx.instances3d(
                dot,
                w.mats.glow[k],
                None,
                &[],
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            )
        });
        // Canoes and paddles.
        let hull_src = objs::load(objs::CANOE_HULL, Color::WHITE, false);
        let wood = ctx.mesh3d(&objs::load(objs::CANOE_WOOD, lin(0.66, 0.48, 0.3), true));
        let paddle = ctx.mesh3d(&objs::load(objs::PADDLE, lin(0.7, 0.52, 0.32), false));
        let mut canoes = [Node(0); 2];
        let mut paddles = [Node(0); 2];
        let mut wakes = [Node(0); 2];
        for k in 0..2 {
            let hc = if k == 0 {
                lin(0.76, 0.2, 0.15)
            } else {
                lin(0.22, 0.34, 0.72)
            };
            let hull = paint(hull_src.clone(), |p, _, _| {
                if p.y > 0.4 {
                    dadtainment_sdk::shade(hc, 0.85)
                } else {
                    hc
                }
            });
            let hm = ctx.mesh3d(&hull);
            let g = ctx.spawn3d(None, None, None, Tf3::at(0.0, -100.0, 0.0));
            ctx.spawn3d_with(
                Some(hm),
                Some(w.mats.gloss),
                Some(g),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            ctx.spawn3d_with(
                Some(wood),
                Some(w.mats.vcol),
                Some(g),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            canoes[k] = g;
            paddles[k] = ctx.spawn3d_with(
                Some(paddle),
                Some(w.mats.vcol),
                None,
                Tf3::at(0.0, -100.0, 0.0),
                op::NODEF_DEFAULT,
                1,
            );
            wakes[k] = ctx.spawn3d_with(
                Some(quad),
                Some(w.mats.foam),
                None,
                Tf3::at(0.0, -100.0, 0.0),
                op::NODEF_VISIBLE,
                1,
            );
        }
        // The kingfisher.
        let (body, wing) = art::kingfisher();
        let bm = ctx.mesh3d(&body);
        let wm = ctx.mesh3d(&wing);
        let bird = ctx.spawn3d_with(
            Some(bm),
            Some(w.mats.vcol),
            None,
            Tf3::at(0.0, -100.0, 0.0),
            op::NODEF_VISIBLE | op::NODEF_CAST_SHADOW,
            1,
        );
        let wings = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(wm),
                Some(w.mats.vcol),
                Some(bird),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            )
        });
        // The rainbow and the spray over the falls' pool.
        let rb = ctx.mesh3d(&art::rainbow(7.0, 1.1));
        let pool = course.at(course.fall_s + 16.0);
        let rainbow = ctx.spawn3d_with(
            Some(rb),
            Some(w.mats.rainbow),
            None,
            Tf3 {
                pos: pool.pos + Vec3::Y * -0.3,
                rot: look_rotation(pool.fwd, Vec3::Y),
                scale: Vec3::ONE,
            },
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let mist_mat = ctx.shader_material(&dadtainment_sdk::scene3d::ShaderMat {
            alpha: dadtainment_sdk::scene3d::Alpha::Add,
            vertex: true,
            depth_write: false,
            double_sided: true,
            params: &[[0.9, 0.95, 1.0, 0.13], [2.2, 0.0, 0.0, 0.0]],
            ..dadtainment_sdk::scene3d::ShaderMat::new(dadtainment_sdk::scene3d::ShaderSrc::Inline(
                crate::shaders::HALO,
            ))
        });
        let card = ctx.mesh3d(&art::card());
        let foot = course.at(course.fall_s + 2.0);
        let mist_items: Vec<Tf3> = (0..6)
            .map(|i| Tf3 {
                pos: foot.pos
                    + foot.side * ((i as f32 - 2.5) * 2.6)
                    + Vec3::Y * (0.6 + 0.3 * (i % 2) as f32)
                    + foot.fwd * (0.5 + (i % 3) as f32),
                rot: Quat::IDENTITY,
                scale: Vec3::splat(1.0),
            })
            .collect();
        let mist = ctx.instances3d(
            card,
            mist_mat,
            None,
            &mist_items,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        // A deer drinking on the calm stretch's left bank.
        let calm = course.at(course.stretch_s(Stretch::Calm) + 22.0);
        let dp = calm.pos - calm.side * (calm.half + 0.8);
        let dm = ctx.mesh3d(&art::deer());
        let deer = ctx.spawn3d_with(
            Some(dm),
            Some(w.mats.vcol),
            None,
            Tf3 {
                pos: Vec3::new(dp.x, terrain_h(dp.x, dp.z), dp.z),
                rot: look_rotation(calm.side, Vec3::Y),
                scale: Vec3::splat(1.0),
            },
            op::NODEF_DEFAULT,
            1,
        );
        let n_chunk = chunks.len();
        let camp_from = course.mouth_s - 140.0;
        let sim = Sim::new(course, [true, false]);
        let mut st = Stage {
            sim,
            course_two: false,
            slots: [None; 2],
            chunks,
            chunk_on: vec![true; n_chunk],
            chunk_forest,
            rocks,
            foam,
            bank_rocks,
            bank_foam,
            dots,
            dot_s: [Vec::new(), Vec::new()],
            dot_hidden: [0; 2],
            canoes,
            paddles,
            paddle_dir: [Vec3::NEG_Y; 2],
            paddle_top: [Vec3::ZERO; 2],
            wakes,
            bird,
            wings,
            bird_pos: Vec3::ZERO,
            rainbow,
            rainbow_k: 0.0,
            mist,
            deer,
            falls,
            calls: Calls::spawn(ctx, 4),
            hud: Hud::spawn(ctx),
            bots: [Bot::new(3), Bot::new(8)],
            split: Split::default(),
            cam: [(Vec3::ZERO, Vec3::NEG_Z); 3],
            cut: None,
            cut_back: 1.0,
            said: Vec::new(),
            shown: true,
            camp_from,
            forest_share: 1.0,
            reach: 160.0,
            dot_mats: w.mats.glow,
        };
        st.show(ctx, w, false);
        st
    }

    pub fn set_tier(&mut self, ctx: &mut Ctx, forest: f32, reach: f32) {
        self.forest_share = forest;
        self.reach = reach;
        if self.shown {
            for (c, f) in self.chunk_forest.iter().enumerate() {
                for (n, share) in f {
                    ctx.set_visible(*n, self.chunk_on[c] && *share < forest + 0.05);
                }
            }
        }
    }

    /// Shows or hides everything of the trip.
    pub fn show(&mut self, ctx: &mut Ctx, w: &mut World, on: bool) {
        self.shown = on;
        for (c, nodes) in self.chunks.iter().enumerate() {
            for n in nodes {
                ctx.set_visible(*n, on);
            }
            self.chunk_on[c] = on;
        }
        for n in [
            self.bank_rocks,
            self.bank_foam,
            self.bird,
            self.rainbow,
            self.mist,
            self.deer,
            self.falls,
        ] {
            ctx.set_visible(n, on);
        }
        for k in 0..2 {
            let mine = on && (k == 1) == self.course_two;
            ctx.set_visible(self.rocks[k], mine);
            ctx.set_visible(self.foam[k], mine);
            ctx.set_visible(self.dots[k], on);
            ctx.set_visible(self.canoes[k], on && self.slots[k].is_some());
            ctx.set_visible(self.paddles[k], on && self.slots[k].is_some());
            ctx.set_visible(self.wakes[k], on && self.slots[k].is_some());
        }
        if !on {
            self.hud.hide(ctx);
            self.calls.clear(ctx);
            w.show_camp(ctx, true);
        }
    }

    /// A new trip for these seats (Red the left canoe, Blue the right).
    pub fn start(&mut self, ctx: &mut Ctx, w: &mut World, seats: &[usize]) {
        let mut slots = [None; 2];
        for &s in seats {
            let k = if s < 2 && slots[s].is_none() {
                s
            } else if slots[0].is_none() {
                0
            } else {
                1
            };
            if slots[k].is_none() {
                slots[k] = Some(s);
            }
        }
        self.slots = slots;
        let course = std::mem::take(&mut self.sim.course);
        self.sim = Sim::new(course, [slots[0].is_some(), slots[1].is_some()]);
        self.course_two = self.sim.two;
        self.split = Split::default();
        self.cut = None;
        self.cut_back = 1.0;
        self.said.clear();
        self.rainbow_k = 0.0;
        ctx.set_params(w.mats.rainbow, 0, &[[0.0, 0.0, 0.0, 0.0]]);
        self.lay_dots(ctx);
        self.show(ctx, w, true);
        w.show_camp(ctx, false);
        w.fire.level = 0.0;
        w.light_to(world::Tod::morning(), 0.0);
        self.snap_camera();
        self.hud.tag(ctx, Stretch::Launch.tag());
        self.hud.count(ctx, "");
    }

    /// The guide dots along each line in play (from the start to the
    /// lake), every 1.5 m.
    fn lay_dots(&mut self, ctx: &mut Ctx) {
        for k in 0..2 {
            let on = self.slots[k].is_some() && (self.sim.two || k == self.solo_k());
            let mut items = Vec::new();
            let mut ss = Vec::new();
            if on {
                let line = self.sim.line_of(k).clone();
                let mut s = 6.0;
                while s < self.sim.course.mouth_s + 20.0 {
                    if !(self.sim.course.fall_s - 2.0..self.sim.course.fall_s + 4.0).contains(&s) {
                        let p = self.sim.course.place(s, line.x(s), 0.03);
                        items.push(Tf3::at_v(p));
                        ss.push(s);
                    }
                    s += 1.5;
                }
            }
            // (Each group keeps its size: unused dots stay at zero scale.)
            ctx.despawn(self.dots[k]);
            let dot = ctx.mesh3d(&art::dot(0.24));
            let mat = self.dot_mat(k);
            self.dots[k] = ctx.instances3d(
                dot,
                mat,
                None,
                &items,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            );
            self.dot_s[k] = ss;
            self.dot_hidden[k] = 0;
        }
    }

    fn dot_mat(&self, k: usize) -> dadtainment_sdk::scene3d::MaterialId {
        // Alone, the line takes the player's own colour.
        let colour = if self.sim.two {
            k
        } else {
            self.slots
                .iter()
                .flatten()
                .next()
                .copied()
                .unwrap_or(0)
                .min(1)
        };
        self.dot_mats[colour]
    }

    fn solo_k(&self) -> usize {
        if self.slots[0].is_some() { 0 } else { 1 }
    }

    /// Someone joined or left mid-trip: everyone keeps their canoe.
    pub fn reseat(&mut self, ctx: &mut Ctx, seats: &[usize]) {
        for k in 0..2 {
            if let Some(s) = self.slots[k] {
                if !seats.contains(&s) {
                    self.slots[k] = None;
                    self.sim.leave(k);
                    ctx.set_visible(self.canoes[k], false);
                    ctx.set_visible(self.paddles[k], false);
                    ctx.set_visible(self.wakes[k], false);
                }
            }
        }
        for &s in seats {
            if self.slots.contains(&Some(s)) {
                continue;
            }
            let k = if s < 2 && self.slots[s].is_none() {
                s
            } else if self.slots[0].is_none() {
                0
            } else if self.slots[1].is_none() {
                1
            } else {
                continue;
            };
            self.slots[k] = Some(s);
            self.sim.seat(k);
            ctx.set_visible(self.canoes[k], true);
            ctx.set_visible(self.paddles[k], true);
            ctx.set_visible(self.wakes[k], true);
        }
        // A second player joining before the first rock garden: the trip
        // is laid out again for two (each their own line and rocks).
        let lead = self
            .sim
            .canoes
            .iter()
            .filter(|c| c.on)
            .map(|c| c.s)
            .fold(0.0, f32::max);
        if self.two() && !self.sim.two && lead < self.sim.course.stretch_s(Stretch::Garden) - 6.0 {
            let old = self.sim.canoes;
            let course = std::mem::take(&mut self.sim.course);
            let count = self.sim.count;
            self.sim = Sim::new(course, [true, true]);
            self.sim.count = count;
            for k in 0..2 {
                self.sim.canoes[k].s = old[k].s.max(0.5);
                self.sim.canoes[k].v = old[k].v;
            }
            self.course_two = true;
            for k in 0..2 {
                ctx.set_visible(self.rocks[k], k == 1);
                ctx.set_visible(self.foam[k], k == 1);
            }
            self.lay_dots(ctx);
        }
    }

    pub fn two(&self) -> bool {
        self.slots.iter().filter(|s| s.is_some()).count() == 2
    }

    /// How loud the river runs (0..1): with the canoes' speed, louder in
    /// the rapids, a rush rising towards the falls, calm on the lake.
    pub fn water_loudness(&self) -> f32 {
        let c = self.sim.canoes[self.lead()];
        let a = self.sim.course.at(c.s);
        let speed = ((c.v - 2.0) / 3.0).clamp(0.0, 1.0);
        let to_falls = self.sim.course.fall_s - c.s;
        let rush = if (-6.0..40.0).contains(&to_falls) {
            1.0 - smooth(to_falls / 40.0)
        } else {
            0.0
        };
        let base = match a.stretch {
            Stretch::Rapids => 0.6,
            Stretch::Lake => 0.15,
            Stretch::Pool => 0.45,
            _ => 0.3,
        };
        (base + speed * 0.3 + rush * 0.5).clamp(0.0, 1.0)
    }

    fn canoe_pose(&self, k: usize) -> (Vec3, Quat) {
        let c = self.sim.canoes[k];
        let a = self.sim.course.at(c.s);
        let fall_d = c.s - self.sim.course.fall_s;
        let base_y = if fall_d < 0.0 {
            world::UPPER_Y
        } else if fall_d < 4.5 {
            world::UPPER_Y
        } else {
            0.0
        };
        let mut p = a.pos + a.side * c.x;
        p.y = base_y
            + if fall_d >= 0.0 && fall_d < 4.5 {
                c.drop
            } else {
                0.0
            };
        if fall_d < 0.0 && a.pos.z > FALLS_Z {
            p.y = world::UPPER_Y;
        }
        // A gentle bob on the water.
        let t = self.sim.t;
        p.y += 0.025 * (t * 1.7 + k as f32 * 2.0).sin();
        let yaw_off = -((c.vx) / c.v.max(1.0)).clamp(-0.9, 0.9) * 0.8;
        let wob = (c.wobble * 14.0).sin() * c.wobble * 0.14;
        let rot = look_rotation(a.fwd, Vec3::Y)
            * Quat::from_rotation_y(yaw_off)
            * Quat::from_rotation_x(-c.pitch)
            * Quat::from_rotation_z(wob + 0.015 * (t * 1.3 + k as f32).sin());
        (p, rot)
    }

    pub fn place_avatars(&self, ctx: &mut Ctx) {
        for k in 0..2 {
            let (Some(slot), c) = (self.slots[k], self.sim.canoes[k]) else {
                continue;
            };
            if !c.on {
                continue;
            }
            let (p, rot) = self.canoe_pose(k);
            ctx.avatar3d_place(slot, p + rot * SEAT, rot, 1.0, 0.0);
        }
    }

    /// The chase camera behind one canoe or both.
    fn chase(&self, only: Option<usize>) -> (Vec3, Vec3) {
        let on: Vec<usize> = (0..2)
            .filter(|&k| self.sim.canoes[k].on && only.is_none_or(|o| o == k))
            .collect();
        if on.is_empty() {
            return self.cam[2];
        }
        let n = on.len() as f32;
        let s = on.iter().map(|&k| self.sim.canoes[k].s).sum::<f32>() / n;
        let x = on.iter().map(|&k| self.sim.canoes[k].x).sum::<f32>() / n;
        let spread = if on.len() == 2 {
            (self.sim.canoes[0].x - self.sim.canoes[1].x).abs()
        } else {
            0.0
        };
        let a = self.sim.course.at(s);
        let back = self.sim.course.at((s - 7.0).max(0.0));
        let centre = self.sim.course.place(s, x * 0.85, 0.0);
        let behind = back.pos + back.side * x * 0.85;
        let lift = 3.0 + spread * 0.12;
        // (Over the falls the water drops: the camera keeps the upper
        // level until it's past, then eases down.)
        let wy = centre.y.max(behind.y.min(world::UPPER_Y));
        let pos = Vec3::new(behind.x, wy + lift, behind.z) - a.fwd * (spread * 0.25);
        let look = centre + a.fwd * 12.0 + Vec3::Y * 0.2;
        (pos, look)
    }

    /// The side view of the drop (the reference's cut).
    fn falls_view(&self) -> (Vec3, Vec3) {
        let lip = self.sim.course.at(self.sim.course.fall_s);
        let pool = self.sim.course.at(self.sim.course.fall_s + 10.0);
        let pos = pool.pos + pool.side * 9.6 + Vec3::Y * 1.6;
        let look = lip.pos + pool.fwd * 1.5 + Vec3::Y * -0.6;
        (pos, look)
    }

    pub fn snap_camera(&mut self) {
        let c = self.chase(None);
        self.cam = [self.chase(Some(0)), self.chase(Some(1)), c];
    }

    pub fn cams(&self, ctx: &Ctx) -> Cams {
        let fov = 52.0;
        let one = cam(self.cam[2].0, self.cam[2].1, fov);
        let share = self.split.share();
        if share > 0.0005 && ctx.split3d_available() && self.cut.is_none() {
            let e = share * 2.0;
            let mk = |k: usize| {
                cam(
                    self.cam[2].0.lerp(self.cam[k].0, e),
                    self.cam[2].1.lerp(self.cam[k].1, e),
                    fov,
                )
            };
            Cams::Two(mk(0), mk(1), share)
        } else {
            Cams::One(one)
        }
    }

    /// One frame; true when everyone is home.
    pub fn step(
        &mut self,
        ctx: &mut Ctx,
        w: &mut World,
        moves: &[Option<Moves>; 4],
        auto: bool,
        out: &mut Out,
    ) -> bool {
        let dt = ctx.dt().min(0.1);
        let mut ins = [PaddleIn::default(); 2];
        for k in 0..2 {
            let Some(slot) = self.slots[k] else { continue };
            if auto {
                ins[k] = self.bots[k].paddle(&self.sim, k, dt);
            } else if let Some(m) = moves[slot] {
                ins[k] = PaddleIn {
                    stroke: m.stroke,
                    turn: m.turn,
                };
            }
        }
        self.sim.step(dt, ins);
        let two = self.sim.two && self.two();
        let field = ctx.field();
        let events = self.sim.events.clone();
        for e in events {
            match e {
                Ev::Stroke(k, side) => {
                    out.sound("dip", 0.32);
                    let (p, rot) = self.canoe_pose(k);
                    let at = p + rot * Vec3::new(side * 0.75, 0.0, 0.9);
                    w.puffs.burst(
                        Vec3::new(at.x, p.y.max(0.0), at.z),
                        5,
                        1.4,
                        0.07,
                        0.5,
                        (self.sim.t * 977.0) as u32 + k as u32,
                        Vec3::ZERO,
                    );
                }
                Ev::Bump(k, _) => {
                    out.sound("bonk", 0.55);
                    out.sound("splash", 0.3);
                    let (p, rot) = self.canoe_pose(k);
                    w.puffs.burst(
                        p + rot * Vec3::new(0.0, 0.2, -1.6),
                        9,
                        2.0,
                        0.09,
                        0.6,
                        (self.sim.t * 331.0) as u32,
                        Vec3::ZERO,
                    );
                    let x = half_centre(field, k, two && self.split.share() > 0.2);
                    let x = if two && self.split.share() <= 0.2 {
                        if k == 0 {
                            -field.x * 0.2
                        } else {
                            field.x * 0.2
                        }
                    } else {
                        x
                    };
                    self.calls.pop(
                        ctx,
                        "Bump! Steer round it",
                        Vec2::new(x, field.y * 0.18),
                        cream(),
                        0.8,
                        1.6,
                    );
                }
                Ev::Passed(_) => {
                    out.sound("tick", 0.18);
                }
                Ev::Together => {
                    out.sound("sparkle", 0.4);
                    self.calls.pop(
                        ctx,
                        "Paddling together!",
                        Vec2::new(0.0, field.y * 0.22),
                        gold(),
                        0.9,
                        1.6,
                    );
                    out.moment("Paddle together!", false);
                }
                Ev::Rhythm(_) => {
                    out.sound("sparkle", 0.3);
                }
                Ev::Tip(k) => {
                    if k == self.lead() {
                        out.sound("whoosh", 0.5);
                    }
                }
                Ev::Splash(k) => {
                    out.sound("bigsplash", 0.7);
                    let (p, _) = self.canoe_pose(k);
                    w.puffs.burst(
                        p + Vec3::Y * 0.2,
                        26,
                        3.4,
                        0.16,
                        1.2,
                        (self.sim.t * 113.0) as u32 + k as u32,
                        Vec3::Y * 1.0,
                    );
                    if self.rainbow_k == 0.0 {
                        self.rainbow_k = 0.001;
                    }
                }
                Ev::Home(_) => {
                    out.sound("chime", 0.45);
                }
            }
        }
        // Speech at the real moments (lib.rs keeps it sparing).
        let lead = self.lead();
        let lead_c = self.sim.canoes[lead];
        let stretch = self.sim.course.at(lead_c.s).stretch;
        if two && stretch == Stretch::Calm {
            self.say_once(out, "Paddle together!", false, false);
        }
        if lead_c.s > self.sim.course.fall_s - 30.0 && lead_c.s < self.sim.course.fall_s {
            self.say_once(out, "Here comes the waterfall!", false, true);
        }
        if lead_c.s > self.sim.course.fall_s + 6.0 && lead_c.s < self.sim.course.fall_s + 20.0 {
            self.say_once(out, "What a ride!", true, true);
        }
        if lead_c.s > self.sim.course.len - 40.0 {
            self.say_once(out, "Home to camp!", false, true);
        }
        let near_falls = (-45.0..10.0).contains(&(lead_c.s - self.sim.course.fall_s));
        self.hud.tag(
            ctx,
            if near_falls {
                "The big falls"
            } else {
                stretch.tag()
            },
        );
        self.hud.count(
            ctx,
            &counted(self.sim.count, "rock", "rocks", "steered round", two),
        );
        self.hud.update(ctx, dt);
        self.calls.update(ctx, dt);
        // Gold wake sparkles while boosted.
        for k in 0..2 {
            let c = self.sim.canoes[k];
            if c.on && c.boost > 0.0 && (self.sim.t * 8.0).fract() < dt * 8.0 {
                let (p, rot) = self.canoe_pose(k);
                w.sparks.burst(
                    p + rot * Vec3::new(0.0, 0.1, 2.6),
                    3,
                    0.6,
                    0.05,
                    0.9,
                    (self.sim.t * 71.0) as u32 + k as u32,
                    Vec3::Y * 0.3,
                );
            }
        }
        self.update_visuals(ctx, w, dt);
        self.update_camera(dt);
        let s = self.cam_s();
        self.stream(ctx, w, s);
        self.sim.done()
    }

    fn say_once(&mut self, out: &mut Out, line: &'static str, bright: bool, key: bool) {
        if self.said.contains(&line) {
            return;
        }
        if key {
            self.said.push(line);
            out.key(line, bright);
        } else if out.line.is_none() {
            self.said.push(line);
            out.moment(line, bright);
        }
    }

    fn lead(&self) -> usize {
        if !self.sim.canoes[1].on
            || self.sim.canoes[0].on && self.sim.canoes[0].s >= self.sim.canoes[1].s
        {
            0
        } else {
            1
        }
    }

    fn cam_s(&self) -> f32 {
        let on: Vec<f32> = self
            .sim
            .canoes
            .iter()
            .filter(|c| c.on)
            .map(|c| c.s)
            .collect();
        if on.is_empty() {
            0.0
        } else {
            on.iter().sum::<f32>() / on.len() as f32
        }
    }

    fn update_visuals(&mut self, ctx: &mut Ctx, w: &mut World, dt: f32) {
        let t = self.sim.t;
        for k in 0..2 {
            let c = self.sim.canoes[k];
            if self.slots[k].is_none() || !c.on {
                continue;
            }
            let (p, rot) = self.canoe_pose(k);
            ctx.set_transform3d(
                self.canoes[k],
                Tf3 {
                    pos: p,
                    rot,
                    scale: Vec3::ONE,
                },
            );
            // The wake trails behind (upstream of) the canoe.
            let a = self.sim.course.at(c.s);
            let wake_len = 4.0 + c.v * 1.4;
            let fall_d = c.s - self.sim.course.fall_s;
            let show_wake = !(-0.5..4.0).contains(&fall_d);
            ctx.set_transform3d(
                self.wakes[k],
                Tf3 {
                    pos: Vec3::new(p.x, p.y.max(0.0) + 0.02, p.z) - a.fwd * (wake_len * 0.2 - 1.6),
                    rot: look_rotation(a.fwd, Vec3::Y),
                    scale: if show_wake {
                        Vec3::new(2.2, 1.0, wake_len)
                    } else {
                        Vec3::ZERO
                    },
                },
            );
            // The paddle between the avatar's hands, pointing on through
            // the lower hand to the blade.
            let slot = self.slots[k].unwrap();
            let hands = (ctx.avatar_hand(slot, false), ctx.avatar_hand(slot, true));
            let fwd = rot * Vec3::NEG_Z;
            let (top, dir) = match hands {
                // (One hand over the other: the paddle in the stroke.)
                (Some(l), Some(r)) if l.distance(r) > 0.12 && (l.y - r.y).abs() > 0.1 => {
                    let (hi, lo) = if l.y >= r.y { (l, r) } else { (r, l) };
                    (hi, (lo - hi).normalize())
                }
                // Resting: across the gunwales in front of the paddler.
                _ => (
                    p + rot * Vec3::new(0.42, 0.42, -0.2),
                    (rot * Vec3::new(0.06, -0.12, -1.0)).normalize(),
                ),
            };
            let d = self.paddle_dir[k]
                .lerp(dir, 1.0 - (-dt / 0.06).exp())
                .normalize_or(dir);
            self.paddle_dir[k] = d;
            let local = rot.inverse() * (top - p);
            self.paddle_top[k] = if self.paddle_top[k] == Vec3::ZERO {
                local
            } else {
                ease3(self.paddle_top[k], local, 0.06, dt)
            };
            let top = p + rot * self.paddle_top[k];
            // Local -Y along the shaft, the blade's face (local Z) towards the bow.
            let y_axis = -d;
            let z_axis = (fwd - y_axis * fwd.dot(y_axis)).normalize_or(Vec3::Z);
            let x_axis = y_axis.cross(z_axis);
            let prot = Quat::from_mat3(&dadtainment_sdk::scene3d::Mat3::from_cols(
                x_axis, y_axis, z_axis,
            ));
            ctx.set_transform3d(
                self.paddles[k],
                Tf3 {
                    pos: top,
                    rot: prot,
                    scale: Vec3::ONE,
                },
            );
        }
        // Dots behind each canoe go.
        for k in 0..2 {
            let line_owner = if self.sim.two { Some(k) } else { None };
            let s = match line_owner {
                Some(o) => self.sim.canoes[o].on.then_some(self.sim.canoes[o].s),
                None => self
                    .sim
                    .canoes
                    .iter()
                    .filter(|c| c.on)
                    .map(|c| c.s)
                    .reduce(f32::min),
            };
            let Some(s) = s else { continue };
            while self.dot_hidden[k] < self.dot_s[k].len()
                && self.dot_s[k][self.dot_hidden[k]] < s + 0.5
            {
                ctx.set_instances3d(
                    self.dots[k],
                    self.dot_hidden[k],
                    &[Tf3 {
                        scale: Vec3::ZERO,
                        ..Tf3::IDENTITY
                    }],
                );
                self.dot_hidden[k] += 1;
            }
        }
        // The kingfisher flies ahead over the next gap.
        let lead = self.lead();
        let c = self.sim.canoes[lead];
        let ahead = c.s + 11.0;
        let x = if self.sim.two {
            (self.sim.line_of(0).x(ahead) + self.sim.line_of(1).x(ahead)) * 0.5
        } else {
            self.sim.line_of(lead).x(ahead)
        };
        let mut want = self.sim.course.place(
            ahead.min(self.sim.course.len - 2.0),
            x,
            2.2 + 0.35 * (t * 1.9).sin(),
        );
        if ahead > self.sim.course.fall_s - 2.0 && ahead < self.sim.course.fall_s + 4.0 {
            want.y = world::UPPER_Y + 2.2;
        }
        self.bird_pos = if self.bird_pos == Vec3::ZERO {
            want
        } else {
            ease3(self.bird_pos, want, 0.5, dt)
        };
        let a = self.sim.course.at(ahead);
        ctx.set_transform3d(
            self.bird,
            Tf3 {
                pos: self.bird_pos,
                rot: look_rotation(a.fwd, Vec3::Y) * Quat::from_rotation_z(0.15 * (t * 1.3).sin()),
                scale: Vec3::splat(1.6),
            },
        );
        let flap = (t * 16.0).sin() * 0.8;
        ctx.set_transform3d(
            self.wings[0],
            Tf3 {
                pos: Vec3::new(0.04, 0.03, 0.0),
                rot: Quat::from_rotation_z(flap),
                scale: Vec3::ONE,
            },
        );
        ctx.set_transform3d(
            self.wings[1],
            Tf3 {
                pos: Vec3::new(-0.04, 0.03, 0.0),
                rot: Quat::from_rotation_z(PI - flap),
                scale: Vec3::ONE,
            },
        );
        // The rainbow fades in after the first splash, then away.
        if self.rainbow_k > 0.0 {
            self.rainbow_k += dt;
            let k = smoothstep(0.0, 1.5, self.rainbow_k)
                * (1.0 - smoothstep(14.0, 18.0, self.rainbow_k));
            ctx.set_params(w.mats.rainbow, 0, &[[k, 0.0, 0.0, 0.0]]);
        }
    }

    fn update_camera(&mut self, dt: f32) {
        let two = self.two() && self.sim.two;
        let gap = (self.sim.canoes[0].s - self.sim.canoes[1].s).abs();
        self.split.decide(two && self.cut.is_none(), gap, dt);
        // The falls' cut: to the side as the first canoe tips, until the
        // last has landed and settled; then easing back behind.
        let on: Vec<Canoe> = self.sim.canoes.iter().filter(|c| c.on).copied().collect();
        let first = on.iter().map(|c| c.s).fold(f32::MIN, f32::max) - self.sim.course.fall_s;
        let last = on.iter().map(|c| c.s).fold(f32::MAX, f32::min) - self.sim.course.fall_s;
        match self.cut {
            None if (-1.2..2.0).contains(&first) => {
                self.cut = Some(0.0);
                let v = self.falls_view();
                self.cam = [v; 3];
            }
            Some(t) => {
                let t2 = t + dt;
                self.cut = Some(t2);
                if last > 7.5 || t2 > 8.0 {
                    self.cut = None;
                    self.cut_back = 0.0;
                }
            }
            _ => {}
        }
        if self.cut.is_some() {
            return;
        }
        self.cut_back = (self.cut_back + dt / 2.6).min(1.0);
        let tau = if self.cut_back < 1.0 {
            0.25 + 0.6 * (1.0 - self.cut_back)
        } else {
            0.3
        };
        let wants = [self.chase(Some(0)), self.chase(Some(1)), self.chase(None)];
        for k in 0..3 {
            self.cam[k] = (
                ease3(self.cam[k].0, wants[k].0, tau, dt),
                ease3(self.cam[k].1, wants[k].1, tau * 0.8, dt),
            );
        }
    }

    /// Shows the stretches near the camera (the fog has the rest), and the
    /// camp once the lake is near.
    fn stream(&mut self, ctx: &mut Ctx, w: &mut World, s: f32) {
        let n = self.chunks.len();
        for c in 0..n {
            let (a, b) = (c as f32 * CHUNK, (c + 1) as f32 * CHUNK);
            let on = b > s - 20.0 && a < s + self.reach;
            if on != self.chunk_on[c] {
                self.chunk_on[c] = on;
                for n in &self.chunks[c] {
                    ctx.set_visible(*n, on);
                }
                for (n, share) in &self.chunk_forest[c] {
                    ctx.set_visible(*n, on && *share < self.forest_share + 0.05);
                }
            }
        }
        w.show_camp(ctx, s > self.camp_from);
    }

    pub fn summary(&self) -> (String, String) {
        let two = self.two();
        let d = counted(self.sim.count, "rock", "rocks", "steered round", two);
        (
            "What a trip!".to_string(),
            if d.is_empty() {
                "Down the river and over the falls, home to camp".to_string()
            } else {
                format!("{d}, over the falls and home to camp")
            },
        )
    }

    pub fn hide_hud(&mut self, ctx: &mut Ctx) {
        self.hud.hide(ctx);
        self.calls.clear(ctx);
    }

    /// The finish: the canoes at the landing, the camp ahead.
    pub fn finish_cam(&self) -> Camera3 {
        let s = self.sim.course.len - 1.0;
        let a = self.sim.course.at(s);
        let pos = a.pos - a.fwd * 7.0 + Vec3::Y * 2.6 + a.side * 1.5;
        cam(pos, world::FIRE + Vec3::Y * 1.0, 50.0)
    }

    pub fn celebrate(&mut self, ctx: &mut Ctx, w: &mut World, t: f32, dt: f32) {
        // Canoes keep bobbing at the landing; a few sparkles.
        self.sim.t += dt;
        self.update_visuals(ctx, w, dt);
        if (t * 1.2).fract() < dt * 1.2 {
            let s = self.sim.course.len - 1.0;
            let p = self.sim.course.place(s, (t * 2.3).sin() * 2.5, 1.6);
            w.sparks
                .burst(p, 10, 2.0, 0.05, 1.0, (t * 100.0) as u32, Vec3::ZERO);
        }
        self.calls.update(ctx, dt);
    }
}

/// Rock instances: sitting in the water, turned at random.
fn rock_tfs(course: &Course, rocks: &[Rock]) -> Vec<Tf3> {
    rocks
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let p = course.place(r.s, r.x, -0.12 * r.r);
            Tf3 {
                pos: p,
                rot: yaw(hash(i as u32 * 7 + 3) * TAU),
                scale: Vec3::new(r.r, r.r * (0.85 + hash(i as u32) * 0.3), r.r),
            }
        })
        .collect()
}

/// Foam rings and wakes round rocks: flat quads on the water, the wake
/// downstream.
fn foam_tfs(course: &Course, rocks: &[Rock]) -> Vec<Tf3> {
    rocks
        .iter()
        .map(|r| {
            let a = course.at(r.s);
            let size = Vec3::new(r.r * 6.0, 1.0, r.r * 7.5);
            let p = course.place(r.s, r.x, 0.025) + a.fwd * (0.2 * size.z);
            Tf3 {
                pos: p,
                rot: look_rotation(-a.fwd, Vec3::Y),
                scale: size,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ride(on: [bool; 2], lazy: bool, seed: u64) -> (f32, u32, u32) {
        let mut sim = Sim::new(Course::new(), on);
        let mut bots = [Bot::new(seed), Bot::new(seed + 5)];
        let dt = 1.0 / 30.0;
        let mut bumps = 0;
        while !sim.done() && sim.t < 400.0 {
            let mut ins = [PaddleIn::default(); 2];
            for k in 0..2 {
                if on[k] {
                    ins[k] = if lazy {
                        PaddleIn::default()
                    } else {
                        bots[k].paddle(&sim, k, dt)
                    };
                }
            }
            sim.step(dt, ins);
            bumps += sim
                .events
                .iter()
                .filter(|e| matches!(e, Ev::Bump(..)))
                .count() as u32;
        }
        (sim.t, sim.count, bumps)
    }

    #[test]
    fn the_trip_takes_about_two_minutes() {
        let (t, count, _) = ride([true, false], false, 1);
        println!("paddling: {t:.0} s, {count} rocks");
        assert!((95.0..150.0).contains(&t), "{t}");
        // Only steering (no strokes): the current still brings you home.
        let (t, _, bumps) = ride([true, false], true, 1);
        println!("drifting: {t:.0} s, {bumps} bumps");
        assert!(t < 200.0, "{t}");
    }

    #[test]
    fn every_rock_counts_and_bumps_are_few_for_a_steerer() {
        let (_, count, bumps) = ride([true, true], false, 4);
        let sim = Sim::new(Course::new(), [true, true]);
        let total = sim.rocks.iter().filter(|r| r.line.is_some()).count() as u32;
        println!("two: {count} of {total} rocks, {bumps} bumps");
        assert_eq!(count, total);
        assert!(bumps <= total / 4, "{bumps}");
    }

    #[test]
    fn lines_pass_rocks_with_room_and_stay_on_the_water() {
        for two in [false, true] {
            let course = Course::new();
            let (lines, rocks) = layout(&course, two);
            for r in rocks.iter().filter(|r| r.line.is_some()) {
                for k in 0..if two { 2 } else { 1 } {
                    let lx = lines[k].x(r.s);
                    let gap = (lx - r.x).abs() - r.r - BEAM;
                    if r.line == Some(k) {
                        assert!(gap > 0.5, "line {k} at {}: {gap}", r.s);
                    }
                }
                assert!(r.x.abs() < course.at(r.s).half - 1.0);
            }
            for s in (0..course.len as usize).step_by(5) {
                let a = course.at(s as f32);
                for l in &lines {
                    assert!(l.x(s as f32).abs() < a.half - 1.5, "{s}");
                }
            }
        }
    }

    #[test]
    fn the_falls_tip_softly_and_land_upright() {
        let mut lowest = 0.0f32;
        let mut d = -1.0;
        while d < 6.0 {
            let (y, pitch) = falls_profile(d);
            assert!(pitch.abs() < 0.45, "{d}: {pitch}");
            lowest = lowest.min(y);
            d += 0.05;
        }
        assert!((lowest + world::UPPER_Y).abs() < 0.25, "{lowest}");
        assert_eq!(falls_profile(5.0), (-world::UPPER_Y, 0.0));
    }
}
