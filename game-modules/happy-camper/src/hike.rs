//! Trail Hike: up the trail behind the camp to the lookout flag at midday
//! A walk, not a run:
//!
//! - **March in place to walk** (Lost Temple's stepping reader): the pace
//!   follows the march, calm and capped. Nothing ever moves you along but
//!   your own marching.
//! - **The body turn steers** you across the trail and picks your way at
//!   the fork round the big rocks. With two, each child takes their own
//!   branch: the screen splits while the paths are apart and joins again
//!   where they meet.
//! - **On the way**: a fallen log and a creek's stepping stones to cross
//!   with high knees (each child's own step lets them over), and a low
//!   branch to duck under. Each waits for you (and lets you through after a
//!   long wait, never stuck).
//! - **Spotting stops**: the dog sits and barks, the view turns to an
//!   animal (a deer, a woodpecker drumming, the eagle at the top); hands to
//!   your eyes for binoculars zooms in and spots it ("You spotted a
//!   deer!"), and the animal answers (the deer trots off, the woodpecker
//!   drums, the eagle calls and swoops).
//! - **The summit**: the whole valley, the lake and the camp below.
//!
//! Each spot counts for both.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Tf3, Vec3, look_rotation};
use dadtainment_sdk::ui::{cream, gold};
use dadtainment_sdk::{Ctx, Node, Vec2};

use crate::art;
use crate::body::Moves;
use crate::common::*;
use crate::hud::{Demo, Hud, Move, counted};
use crate::mesh::*;
use crate::world::{self, LOOKOUT, Tod, World, terrain_h};

use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Walking pace at a steady march (m/s), and the most.
const PACE: f32 = 1.2;
const PACE_MAX: f32 = 1.45;
/// The trail's half width (m) for walking across it.
const HALF: f32 = 1.2;
/// Steering across the trail (m/s at a full turn).
const STEER: f32 = 1.2;
/// The fork: where it is (m along), how far apart the two ways go.
const FORK: f32 = 52.0;
const FORK_WIDE: f32 = 5.0;
/// A turn held this long (s) in the fork's approach picks the way.
const FORK_HOLD: f32 = 0.4;
/// An obstacle lets someone through anyway after this long (s).
const ASSIST: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Log,
    Branch,
    Creek,
    Deer,
    Woodpecker,
    Eagle,
}

impl Kind {
    pub fn animal(self) -> bool {
        matches!(self, Kind::Deer | Kind::Woodpecker | Kind::Eagle)
    }
    pub fn spotted(self) -> &'static str {
        match self {
            Kind::Deer => "You spotted a deer!",
            Kind::Woodpecker => "You spotted a woodpecker!",
            Kind::Eagle => "You spotted an eagle!",
            _ => "",
        }
    }
    /// A walker passes it by their own move (the rest are shared stops).
    fn own_move(self) -> bool {
        matches!(self, Kind::Log | Kind::Branch | Kind::Creek)
    }
}

/// Things along the trail: (metres along, kind); the eagle is at the end.
pub const STOPS: [(f32, Kind); 6] = [
    (16.0, Kind::Log),
    (34.0, Kind::Deer),
    (68.0, Kind::Branch),
    (80.0, Kind::Creek),
    (92.0, Kind::Woodpecker),
    (0.0, Kind::Eagle),
];

/// The trail: from behind the camp up to the lookout, winding up the hill,
/// sampled every metre, with its ground height.
pub struct Trail {
    pts: Vec<Vec3>,
    pub len: f32,
}

impl Trail {
    pub fn new() -> Trail {
        let raw = world::trail_point;
        let mut pts = Vec::new();
        let mut acc = 0.0;
        let mut prev = raw(0.0);
        pts.push(prev);
        let mut u = 0.0f32;
        while u < 1.0 {
            u += 0.0005;
            let p = raw(u.min(1.0));
            acc += p.distance(prev);
            prev = p;
            if acc >= pts.len() as f32 {
                pts.push(p);
            }
        }
        let pts: Vec<Vec3> = pts
            .iter()
            .map(|p| Vec3::new(p.x, terrain_h(p.x, p.y), p.y))
            .collect();
        let len = (pts.len() - 1) as f32;
        Trail { pts, len }
    }

    /// The point `x` m across at `s` (on the ground), and the way ahead.
    pub fn at(&self, s: f32, x: f32) -> (Vec3, Vec3) {
        let s = s.clamp(0.0, self.len - 0.01);
        let i = s.floor() as usize;
        let k = s - i as f32;
        let (a, b) = (self.pts[i], self.pts[(i + 1).min(self.pts.len() - 1)]);
        let c = a.lerp(b, k);
        let fwd = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(Vec3::NEG_Z);
        let side = fwd.cross(Vec3::Y).normalize();
        let p = c + side * x;
        (Vec3::new(p.x, terrain_h(p.x, p.z), p.z), fwd)
    }

    /// How far the fork splits the trail at `s` (m either side).
    pub fn fork(&self, s: f32) -> f32 {
        FORK_WIDE * (1.0 - smooth(((s - FORK).abs() - 5.0) / 5.0))
    }

    pub fn stop_s(&self, i: usize) -> f32 {
        if STOPS[i].1 == Kind::Eagle {
            self.len - 2.0
        } else {
            STOPS[i].0
        }
    }
}

impl Default for Trail {
    fn default() -> Self {
        Trail::new()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Walker {
    pub on: bool,
    pub s: f32,
    pub x: f32,
    pub v: f32,
    /// Which way at the fork (-1 left, 1 right; 0 not yet chosen).
    pub branch: f32,
    /// How long a turn toward one way has been held in the approach.
    pub lean: f32,
    /// Crossed the current obstacle by their own move.
    pub did: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HikeIn {
    pub walk: f32,
    pub turn: f32,
    pub duck: bool,
    pub binoculars: bool,
    pub knee: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Wait(Kind),
    Over(usize, Kind),
    Spot(Kind),
    ForkAhead,
    Chose(usize, f32),
    Summit,
}

pub struct Sim {
    pub trail: Trail,
    pub walkers: [Walker; 2],
    pub t: f32,
    /// The stop being waited at (index into STOPS), and how long a spot is held.
    pub at_stop: Option<usize>,
    pub hold: f32,
    pub done: Vec<usize>,
    pub spotted: u32,
    pub summit: Option<f32>,
    pub events: Vec<Ev>,
    waited: f32,
    fork_told: bool,
}

impl Sim {
    pub fn new(on: [bool; 2]) -> Sim {
        let trail = Trail::new();
        let two = on[0] && on[1];
        let w = |k: usize| Walker {
            on: on[k],
            s: 0.5,
            x: if two {
                if k == 0 { -0.6 } else { 0.6 }
            } else {
                0.0
            },
            ..Walker::default()
        };
        Sim {
            trail,
            walkers: [w(0), w(1)],
            t: 0.0,
            at_stop: None,
            hold: 0.0,
            done: Vec::new(),
            spotted: 0,
            summit: None,
            events: Vec::new(),
            waited: 0.0,
            fork_told: false,
        }
    }

    pub fn two(&self) -> bool {
        self.walkers[0].on && self.walkers[1].on
    }

    pub fn seat(&mut self, k: usize, on: bool) {
        let o = self.walkers[1 - k];
        self.walkers[k].on = on;
        if on {
            self.walkers[k].s = if o.on {
                o.s
            } else {
                self.walkers[k].s.max(0.5)
            };
            self.walkers[k].x = if k == 0 { -0.6 } else { 0.6 };
            self.walkers[k].branch = o.branch;
        }
    }

    pub fn over(&self) -> bool {
        self.summit.is_some_and(|t| self.t - t > 6.0)
    }

    /// The two are on different ways round the fork just now.
    pub fn apart(&self) -> bool {
        self.two()
            && self.walkers[0].branch != self.walkers[1].branch
            && (0..2).any(|k| self.trail.fork(self.walkers[k].s) > 1.5)
    }

    pub fn step(&mut self, dt: f32, ins: [HikeIn; 2]) {
        self.t += dt;
        self.events.clear();
        let on: Vec<usize> = (0..2).filter(|&k| self.walkers[k].on).collect();
        if on.is_empty() {
            return;
        }
        let two = on.len() == 2;
        let lead = on
            .iter()
            .map(|&k| self.walkers[k].s)
            .fold(f32::MIN, f32::max);
        let back = on
            .iter()
            .map(|&k| self.walkers[k].s)
            .fold(f32::MAX, f32::min);
        if !self.fork_told && lead >= FORK - 16.0 {
            self.fork_told = true;
            self.events.push(Ev::ForkAhead);
        }
        if self.at_stop.is_none() {
            for i in 0..STOPS.len() {
                if self.done.contains(&i) {
                    continue;
                }
                if lead >= self.trail.stop_s(i) - 1.5 {
                    self.at_stop = Some(i);
                    self.hold = 0.0;
                    self.waited = 0.0;
                    for w in &mut self.walkers {
                        w.did = false;
                    }
                    self.events.push(Ev::Wait(STOPS[i].1));
                    break;
                }
            }
        }
        // At a stop: an obstacle lets each walker over by their own move
        // (a high knee, a duck); an animal waits to be spotted together.
        let mut gate = [f32::MAX; 2];
        if let Some(i) = self.at_stop {
            let (s, kind) = (self.trail.stop_s(i), STOPS[i].1);
            self.waited += dt;
            if kind.own_move() {
                for &k in &on {
                    let w = &mut self.walkers[k];
                    let made = match kind {
                        Kind::Branch => ins[k].duck,
                        _ => ins[k].knee,
                    };
                    if !w.did && w.s >= s - 2.5 && (made || self.waited > ASSIST) {
                        w.did = true;
                        self.events.push(Ev::Over(k, kind));
                    }
                    if !w.did {
                        gate[k] = s - 1.0;
                    }
                }
                if on.iter().all(|&k| self.walkers[k].s > s + 1.2) {
                    self.done.push(i);
                    self.at_stop = None;
                }
            } else {
                let gathered = back >= s - 3.5;
                let ok = on.iter().any(|&k| ins[k].binoculars);
                self.hold = if ok && gathered {
                    self.hold + dt
                } else {
                    (self.hold - dt * 0.5).max(0.0)
                };
                if self.hold >= 1.0 {
                    self.done.push(i);
                    self.at_stop = None;
                    self.spotted += 1;
                    self.events.push(Ev::Spot(kind));
                    if kind == Kind::Eagle {
                        self.summit = Some(self.t);
                        self.events.push(Ev::Summit);
                    }
                } else {
                    gate = [s - 1.0; 2];
                }
            }
        }
        for &k in &on {
            let i = ins[k];
            let w = &mut self.walkers[k];
            let want = if i.walk > 0.15 {
                (i.walk / 0.8).min(PACE_MAX / PACE) * PACE
            } else {
                0.0
            };
            w.v = ease(w.v, want, 0.5, dt);
            w.s = (w.s + w.v * dt).min(gate[k]).min(self.trail.len - 1.0);
            // Steering across the trail with the body turn.
            let turn = if i.turn.abs() < 0.12 { 0.0 } else { i.turn };
            w.x = (w.x + turn * STEER * dt).clamp(-HALF, HALF);
            // The fork: a turn held a moment in its approach picks the way
            // ("This way!"); never turned, each takes their own colour's
            // side (Red left, Blue right). The choice holds.
            if (FORK - 18.0..FORK - 7.0).contains(&w.s) {
                if turn.abs() > 0.25 {
                    let side = turn.signum();
                    w.lean = if w.lean.signum() == side {
                        w.lean + side * dt
                    } else {
                        side * dt
                    };
                    if w.lean.abs() >= FORK_HOLD && w.branch != side {
                        w.branch = side;
                        self.events.push(Ev::Chose(k, side));
                    }
                } else {
                    w.lean = 0.0;
                }
            }
            if w.branch == 0.0 && w.s >= FORK - 7.0 {
                w.branch = if two {
                    if k == 0 { -1.0 } else { 1.0 }
                } else {
                    -1.0
                };
            }
        }
        // Two walkers on one path keep a little room between them (Red on
        // the left), whoever steers.
        if two && self.walkers[0].branch == self.walkers[1].branch
            || two && self.trail.fork(lead) < 0.5
        {
            let (a, b) = (self.walkers[0].x, self.walkers[1].x);
            let gap = 1.1;
            if b - a < gap && (self.walkers[0].s - self.walkers[1].s).abs() < 2.0 {
                let mid = ((a + b) * 0.5).clamp(-HALF + gap * 0.5, HALF - gap * 0.5);
                self.walkers[0].x = mid - gap * 0.5;
                self.walkers[1].x = mid + gap * 0.5;
            }
        }
    }

    /// Where walker k stands (on their way round the fork).
    pub fn spot(&self, k: usize) -> (Vec3, Vec3) {
        let w = self.walkers[k];
        let off = self.trail.fork(w.s) * if w.branch == 0.0 { 0.0 } else { w.branch };
        self.trail.at(w.s, w.x + off)
    }
}

/// The desktop's simulated hikers.
pub struct Bot {
    t: f32,
    rng: Rng,
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot {
            t: 0.0,
            rng: Rng::new(seed),
        }
    }
    pub fn play(&mut self, sim: &Sim, k: usize, dt: f32) -> HikeIn {
        self.t += dt;
        let mut i = HikeIn {
            walk: 0.85,
            turn: (self.t * 0.5).sin() * 0.2,
            ..HikeIn::default()
        };
        // (At the fork's approach: Red goes left, Blue right.)
        let s = sim.walkers[k].s;
        if (FORK - 16.0..FORK - 9.0).contains(&s) {
            i.turn = if k == 0 { -0.5 } else { 0.5 };
        }
        if let Some(st) = sim.at_stop {
            match STOPS[st].1 {
                Kind::Branch => i.duck = self.rng.chance(0.5),
                Kind::Log | Kind::Creek => i.knee = self.rng.chance(dt * 2.0),
                _ => {
                    i.walk = 0.0;
                    i.binoculars = sim.hold > 0.0 || self.rng.chance(dt * 0.8);
                }
            }
        }
        i
    }
}

pub struct Stage {
    pub sim: Sim,
    pub slots: [Option<usize>; 2],
    nodes: Vec<Node>,
    dog: Node,
    dog_pos: Vec3,
    deer: Node,
    deer_home: (Vec3, Vec3),
    deer_gone: f32,
    pecker: Node,
    pecker_home: (Vec3, Quat),
    eagle: Node,
    eagle_swoop: f32,
    calls: Calls,
    hud: Hud,
    demo: Demo,
    bots: [Bot; 2],
    /// The cameras: [0] Red's, [1] Blue's, [2] both (pos, look).
    cam: [(Vec3, Vec3); 3],
    fov: f32,
    share: f32,
    said: Vec<&'static str>,
    tag: &'static str,
    step_t: f32,
    marched: bool,
    peck_t: f32,
}

/// A friendly dog (facing -Z): a low-poly body, head, floppy ears, a tail.
fn dog() -> Mesh3 {
    let fur = lin(0.62, 0.42, 0.22);
    let pale = lin(0.9, 0.82, 0.68);
    let ear = lin(0.38, 0.24, 0.12);
    let mut m = Mesh3::new();
    add(
        &mut m,
        &ball(Vec3::new(0.16, 0.15, 0.32), 8, 5, fur),
        Tf3::at(0.0, 0.42, 0.0),
    );
    add(
        &mut m,
        &ball(Vec3::new(0.12, 0.12, 0.13), 8, 5, fur),
        Tf3::at(0.0, 0.62, -0.32),
    );
    add(
        &mut m,
        &ball(Vec3::new(0.06, 0.05, 0.09), 6, 4, pale),
        Tf3::at(0.0, 0.57, -0.45),
    );
    add(
        &mut m,
        &ball(Vec3::splat(0.025), 5, 3, lin(0.05, 0.04, 0.04)),
        Tf3::at(0.0, 0.6, -0.54),
    );
    // (Floppy ears hanging down the sides of the head: a dog, not a cat.)
    for x in [-0.12f32, 0.12] {
        add(
            &mut m,
            &ball(Vec3::new(0.025, 0.09, 0.06), 5, 3, ear),
            Tf3 {
                pos: Vec3::new(x, 0.6, -0.3),
                rot: Quat::from_rotation_z(x.signum() * 0.25),
                scale: Vec3::ONE,
            },
        );
    }
    for (x, z) in [(-0.09f32, -0.2f32), (0.09, -0.2), (-0.09, 0.2), (0.09, 0.2)] {
        add(&mut m, &tube(0.035, 0.32, 5, fur), Tf3::at(x, 0.0, z));
    }
    add(
        &mut m,
        &sweep(
            &[
                Vec3::new(0.0, 0.48, 0.3),
                Vec3::new(0.0, 0.62, 0.42),
                Vec3::new(0.0, 0.7, 0.45),
            ],
            &|t| 0.03 * (1.0 - t * 0.5),
            5,
            &|_, _| fur,
        ),
        Tf3::IDENTITY,
    );
    facet(&m)
}

/// A woodpecker on a trunk (black, white, a red cap), beak along +Z.
fn woodpecker() -> Mesh3 {
    let mut m = Mesh3::new();
    let body = paint(
        ball(Vec3::new(0.06, 0.12, 0.06), 8, 5, lin(0.1, 0.1, 0.1)),
        |p, _, c| {
            if p.z > 0.02 && p.y < 0.03 {
                lin(0.95, 0.95, 0.92)
            } else {
                c
            }
        },
    );
    add(&mut m, &body, Tf3::IDENTITY);
    add(
        &mut m,
        &ball(Vec3::splat(0.05), 6, 4, lin(0.12, 0.12, 0.12)),
        Tf3::at(0.0, 0.14, 0.02),
    );
    add(
        &mut m,
        &ball(Vec3::new(0.035, 0.02, 0.035), 5, 3, lin(0.85, 0.08, 0.06)),
        Tf3::at(0.0, 0.185, 0.0),
    );
    add(
        &mut m,
        &lathe(&[(0.01, 0.0), (0.0, 0.07)], 5, |_, _| lin(0.3, 0.3, 0.3)),
        Tf3 {
            pos: Vec3::new(0.0, 0.14, 0.06),
            rot: Quat::from_rotation_x(FRAC_PI_2),
            scale: Vec3::ONE,
        },
    );
    facet(&m)
}

/// An eagle soaring (wings spread along X).
fn eagle() -> Mesh3 {
    let brown = lin(0.32, 0.2, 0.12);
    let mut m = Mesh3::new();
    add(
        &mut m,
        &ball(Vec3::new(0.16, 0.14, 0.45), 8, 5, brown),
        Tf3::IDENTITY,
    );
    add(
        &mut m,
        &ball(Vec3::splat(0.12), 8, 5, lin(0.95, 0.94, 0.9)),
        Tf3::at(0.0, 0.06, -0.45),
    );
    add(
        &mut m,
        &lathe(&[(0.04, 0.0), (0.0, 0.1)], 5, |_, _| lin(0.95, 0.75, 0.2)),
        Tf3 {
            pos: Vec3::new(0.0, 0.04, -0.56),
            rot: Quat::from_rotation_x(-FRAC_PI_2),
            scale: Vec3::ONE,
        },
    );
    for side in [-1.0f32, 1.0] {
        let mut w = Mesh3::new();
        let a = w.vertex(
            Vec3::new(side * 0.12, 0.0, -0.2),
            Vec3::Y,
            None,
            Some(brown),
        );
        let b = w.vertex(
            Vec3::new(side * 1.3, 0.08, 0.05),
            Vec3::Y,
            None,
            Some(lin(0.22, 0.14, 0.08)),
        );
        let c = w.vertex(
            Vec3::new(side * 0.12, 0.0, 0.25),
            Vec3::Y,
            None,
            Some(brown),
        );
        w.tri(a, b, c);
        w.tri(a, c, b);
        add(&mut m, &w, Tf3::IDENTITY);
    }
    add(
        &mut m,
        &ball(Vec3::new(0.18, 0.03, 0.2), 6, 3, lin(0.95, 0.94, 0.9)),
        Tf3::at(0.0, 0.0, 0.52),
    );
    facet(&m)
}

impl Stage {
    pub fn spawn(ctx: &mut Ctx, w: &mut World) -> Stage {
        let sim = Sim::new([true, false]);
        let mut nodes = Vec::new();
        // The trail: a strip of trodden earth (both ways round the fork).
        let mut path = Mesh3::new();
        let n = sim.trail.len as usize;
        for branch in [-1.0f32, 1.0] {
            let base = path.pos.len() as u32;
            for i in 0..=n {
                let s = i as f32;
                for x in [-1.5f32, 0.0, 1.5] {
                    let (p, _) = sim.trail.at(s, x + sim.trail.fork(s) * branch);
                    let c = dadtainment_sdk::mix(
                        lin(0.5, 0.4, 0.28),
                        lin(0.42, 0.48, 0.26),
                        (x.abs() / 1.5) * 0.6 + 0.2 * vnoise(s * 0.5, x),
                    );
                    // (The land's mesh is coarser than its height function:
                    // the path keeps above whatever it draws here.)
                    let y = [
                        (0.0f32, 0.0f32),
                        (1.5, 0.0),
                        (-1.5, 0.0),
                        (0.0, 1.5),
                        (0.0, -1.5),
                    ]
                    .iter()
                    .map(|(dx, dz)| terrain_h(p.x + dx, p.z + dz))
                    .fold(p.y, f32::max);
                    path.vertex(
                        Vec3::new(p.x, y.min(p.y + 0.3) + 0.05, p.z),
                        Vec3::Y,
                        None,
                        Some(c),
                    );
                }
            }
            for i in 0..n as u32 {
                for j in 0..2u32 {
                    let a = base + i * 3 + j;
                    let b = base + (i + 1) * 3 + j;
                    path.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
                }
            }
        }
        path.compute_normals();
        let m = ctx.mesh3d(&path);
        nodes.push(ctx.spawn3d_with(
            Some(m),
            Some(w.mats.vcol),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        ));
        let mut props = Mesh3::new();
        // The fork's outcrop between the two ways, with a signpost at each
        // way in (an arrow for each side).
        let (fp, fwd) = sim.trail.at(FORK, 0.0);
        let side = fwd.cross(Vec3::Y).normalize();
        for (i, o) in [
            (0u32, Vec3::ZERO),
            (1, fwd * 2.4 + side * 0.6),
            (2, -fwd * 2.2 - side * 0.5),
            (3, fwd * 4.5),
        ] {
            add(
                &mut props,
                &art::boulder(1.5 - i as f32 * 0.25, 20 + i),
                Tf3::at_v(fp + o + Vec3::Y * 0.1),
            );
        }
        let (sp, sf) = sim.trail.at(FORK - 8.5, 0.0);
        let sside = sf.cross(Vec3::Y).normalize();
        add(
            &mut props,
            &tube(0.05, 1.3, 6, art::bark_brown()),
            Tf3::at_v(sp + sside * 0.0 + Vec3::Y * -0.1),
        );
        for s in [-1.0f32, 1.0] {
            let arrow = cube(Vec3::new(0.55, 0.14, 0.04), lin(0.86, 0.72, 0.5));
            add(
                &mut props,
                &arrow,
                Tf3 {
                    pos: sp
                        + sside * (s * 0.3)
                        + Vec3::Y * (1.05 + if s > 0.0 { 0.0 } else { 0.18 }),
                    rot: look_rotation(sf, Vec3::Y) * Quat::from_rotation_z(0.0),
                    scale: Vec3::ONE,
                },
            );
        }
        // The fallen log across the trail.
        let (lp, lf) = sim.trail.at(STOPS[0].0, 0.0);
        add(
            &mut props,
            &art::log(3.4, 0.2, 9),
            Tf3 {
                pos: lp,
                rot: look_rotation(lf, Vec3::Y),
                scale: Vec3::ONE,
            },
        );
        // The low branch.
        let (bp, bf) = sim.trail.at(STOPS[2].0, 0.0);
        let bside = bf.cross(Vec3::Y).normalize();
        add(
            &mut props,
            &sweep(
                &[
                    bp - bside * 2.6 + Vec3::Y * 1.3,
                    bp + Vec3::Y * 1.25,
                    bp + bside * 2.6 + Vec3::Y * 1.45,
                ],
                &|t| 0.07 * (1.0 - t * 0.5),
                6,
                &|_, _| art::bark_brown(),
            ),
            Tf3::IDENTITY,
        );
        for i in 0..5u32 {
            let p = bp + bside * (-1.9 + i as f32 * 0.95) + Vec3::Y * (1.15 + hash(i) * 0.15);
            add(
                &mut props,
                &ball(Vec3::new(0.32, 0.12, 0.25), 6, 3, art::pine_light()),
                Tf3::at_v(p),
            );
        }
        // The creek: a band of water across the trail, four stepping stones.
        let (cp, cf) = sim.trail.at(STOPS[3].0, 0.0);
        let cside = cf.cross(Vec3::Y).normalize();
        for j in 0..4 {
            let p =
                cp + cf * (-1.5 + j as f32 * 1.0) + cside * (if j % 2 == 0 { -0.25 } else { 0.25 });
            add(
                &mut props,
                &paint(art::boulder(0.42, 60 + j), |_, n, c| {
                    if n.y > 0.6 { lin(0.55, 0.55, 0.5) } else { c }
                }),
                Tf3 {
                    pos: p + Vec3::Y * 0.02,
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(1.0, 0.45, 1.0),
                },
            );
        }
        for i in 0..40u32 {
            let s = hash(i * 7 + 1) * sim.trail.len;
            let x = (4.0 + hash(i * 3) * 5.0) * if i % 2 == 0 { 1.0 } else { -1.0 };
            let (p, _) = sim.trail.at(s, x);
            // (Clear of the trail's switchbacks, the fork and the creek, so
            // nothing stands between the camera and the walkers.)
            if (s - FORK).abs() < 12.0
                || (s - STOPS[3].0).abs() < 4.0
                || world::trail_dist(p.x, p.z) < 5.0
            {
                continue;
            }
            add(
                &mut props,
                &art::pine(6.0 + hash(i + 50) * 5.0, i),
                Tf3::at_v(p - Vec3::Y * 0.1),
            );
        }
        let m = ctx.mesh3d(&props);
        nodes.push(ctx.spawn3d_with(
            Some(m),
            Some(w.mats.vcol),
            None,
            Tf3::IDENTITY,
            op::NODEF_DEFAULT,
            1,
        ));
        // The creek's water (flowing across the trail).
        let mut water = Mesh3::new();
        for (j, along) in [-2.2f32, 2.2].iter().enumerate() {
            for x in [-6.0f32, 6.0] {
                let p = cp + cf * *along + cside * x;
                water.vertex(
                    Vec3::new(p.x, cp.y - 0.02, p.z),
                    Vec3::Y,
                    Some(Vec2::new(*along, x)),
                    Some(dadtainment_sdk::Color::WHITE.with_alpha(0.15)),
                );
            }
            let _ = j;
        }
        water.idx.extend([0, 1, 2, 1, 3, 2]);
        let wm = ctx.mesh3d(&water);
        nodes.push(ctx.spawn3d_with(
            Some(wm),
            Some(w.mats.water),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        ));
        let dm = ctx.mesh3d(&dog());
        let dog = ctx.spawn3d_with(
            Some(dm),
            Some(w.mats.vcol),
            None,
            Tf3::at(0.0, -100.0, 0.0),
            op::NODEF_DEFAULT,
            1,
        );
        let deer_m = ctx.mesh3d(&art::deer());
        let (dp, df) = sim.trail.at(STOPS[1].0 + 9.0, -7.0);
        let deer_dir = -df.cross(Vec3::Y);
        let deer = ctx.spawn3d_with(
            Some(deer_m),
            Some(w.mats.vcol),
            None,
            Tf3 {
                pos: dp,
                rot: look_rotation(deer_dir, Vec3::Y),
                scale: Vec3::ONE,
            },
            op::NODEF_DEFAULT,
            1,
        );
        // The woodpecker on a tree trunk beside the trail, facing the trunk.
        let wp = ctx.mesh3d(&woodpecker());
        let (tp, _) = sim.trail.at(STOPS[4].0 + 4.0, 3.4);
        let tm = ctx.mesh3d(&art::pine(9.0, 77));
        nodes.push(ctx.spawn3d_with(
            Some(tm),
            Some(w.mats.vcol),
            None,
            Tf3::at_v(tp),
            op::NODEF_DEFAULT,
            1,
        ));
        let to_trail = (sim.trail.at(STOPS[4].0 + 4.0, 0.0).0 - tp).normalize_or(Vec3::Z);
        let pecker_home = (
            tp + Vec3::Y * 1.7 + to_trail * 0.33,
            look_rotation(to_trail, Vec3::Y),
        );
        let pecker = ctx.spawn3d_with(
            Some(wp),
            Some(w.mats.vcol),
            None,
            Tf3 {
                pos: pecker_home.0,
                rot: pecker_home.1,
                scale: Vec3::splat(1.4),
            },
            op::NODEF_DEFAULT,
            1,
        );
        let em = ctx.mesh3d(&eagle());
        let eagle = ctx.spawn3d_with(
            Some(em),
            Some(w.mats.vcol),
            None,
            Tf3::at(0.0, -100.0, 0.0),
            op::NODEF_VISIBLE,
            1,
        );
        nodes.extend([dog, deer, pecker, eagle]);
        let mut st = Stage {
            sim,
            slots: [None; 2],
            nodes,
            dog,
            dog_pos: Vec3::ZERO,
            deer,
            deer_home: (dp, deer_dir),
            deer_gone: 0.0,
            pecker,
            pecker_home,
            eagle,
            eagle_swoop: 0.0,
            calls: Calls::spawn(ctx, 4),
            hud: Hud::spawn(ctx),
            demo: Demo::spawn(ctx),
            bots: [Bot::new(3), Bot::new(4)],
            cam: [(Vec3::ZERO, Vec3::ZERO); 3],
            fov: 54.0,
            share: 0.0,
            said: Vec::new(),
            tag: "",
            step_t: 0.0,
            marched: false,
            peck_t: 0.0,
        };
        st.show(ctx, false);
        st
    }

    pub fn show(&mut self, ctx: &mut Ctx, on: bool) {
        for n in &self.nodes {
            ctx.set_visible(*n, on);
        }
        if !on {
            self.hud.hide(ctx);
            self.calls.clear(ctx);
            self.demo.hide(ctx);
        }
    }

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
        let trail = std::mem::take(&mut self.sim.trail);
        self.sim = Sim::new([slots[0].is_some(), slots[1].is_some()]);
        self.sim.trail = trail;
        self.said.clear();
        self.show(ctx, true);
        w.show_camp(ctx, true);
        w.fire.level = 0.0;
        w.fire.ember = 0.0;
        w.light_to(Tod::midday(), 0.0);
        self.dog_pos = Vec3::ZERO;
        self.deer_gone = 0.0;
        self.eagle_swoop = 0.0;
        self.share = 0.0;
        self.marched = false;
        let c = self.camera_for(None);
        self.cam = [self.camera_for(Some(0)), self.camera_for(Some(1)), c];
        self.hud.tag(ctx, "The trail");
        self.hud.count(ctx, "");
        ctx.set_transform3d(
            self.deer,
            Tf3 {
                pos: self.deer_home.0,
                rot: look_rotation(self.deer_home.1, Vec3::Y),
                scale: Vec3::ONE,
            },
        );
    }

    pub fn reseat(&mut self, _ctx: &mut Ctx, seats: &[usize]) {
        for k in 0..2 {
            if let Some(s) = self.slots[k] {
                if !seats.contains(&s) {
                    self.slots[k] = None;
                    self.sim.seat(k, false);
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
            self.sim.seat(k, true);
        }
    }

    pub fn two(&self) -> bool {
        self.slots.iter().filter(|s| s.is_some()).count() == 2
    }

    /// Behind and above one walker (or both); at an animal, turned to it;
    /// at the summit, out over the valley.
    fn camera_for(&self, only: Option<usize>) -> (Vec3, Vec3) {
        let ks: Vec<usize> = (0..2)
            .filter(|&k| self.sim.walkers[k].on && only.is_none_or(|o| o == k))
            .collect();
        if ks.is_empty() {
            return self.cam[2];
        }
        let n = ks.len() as f32;
        let mut p = Vec3::ZERO;
        let mut fwd = Vec3::ZERO;
        for &k in &ks {
            let (q, f) = self.sim.spot(k);
            p += q / n;
            fwd += f;
        }
        let fwd = fwd.normalize_or(Vec3::NEG_Z);
        if let Some(i) = self.sim.at_stop {
            if let Some(target) = self.animal_at(STOPS[i].1) {
                return (p - fwd * 3.6 + Vec3::Y * 2.2, target);
            }
        }
        if self.sim.summit.is_some() {
            return (
                p - fwd * 3.0 + Vec3::Y * 3.0,
                world::CAMP + Vec3::new(0.0, 0.0, 40.0),
            );
        }
        (p - fwd * 4.6 + Vec3::Y * 2.5, p + fwd * 6.0 + Vec3::Y * 0.9)
    }

    fn animal_at(&self, kind: Kind) -> Option<Vec3> {
        match kind {
            Kind::Deer => Some(self.deer_home.0 + Vec3::Y * 0.8),
            Kind::Woodpecker => Some(self.pecker_home.0),
            Kind::Eagle => Some(self.eagle_pos(self.sim.t)),
            _ => None,
        }
    }

    fn eagle_pos(&self, t: f32) -> Vec3 {
        let top = Vec3::new(LOOKOUT.x, terrain_h(LOOKOUT.x, LOOKOUT.z), LOOKOUT.z);
        let a = t * 0.25;
        let low = smooth(self.eagle_swoop) * 5.0 * (1.0 - smooth(self.eagle_swoop - 1.0));
        top + Vec3::new(
            a.cos() * 9.0,
            9.0 + (t * 0.4).sin() - low,
            a.sin() * 9.0 - 6.0,
        )
    }

    /// The view: one camera, or (two on different ways round the fork) a
    /// split, each half behind its own walker, joining again after.
    pub fn cams(&self, ctx: &Ctx) -> Cams {
        let one = cam(self.cam[2].0, self.cam[2].1, self.fov);
        if self.share > 0.0005 && ctx.split3d_available() {
            let e = self.share * 2.0;
            let mk = |k: usize| {
                cam(
                    self.cam[2].0.lerp(self.cam[k].0, e),
                    self.cam[2].1.lerp(self.cam[k].1, e),
                    self.fov,
                )
            };
            Cams::Two(mk(0), mk(1), self.share)
        } else {
            Cams::One(one)
        }
    }

    pub fn place_avatars(&self, ctx: &mut Ctx) {
        for k in 0..2 {
            if let Some(slot) = self.slots[k] {
                let (p, fwd) = self.sim.spot(k);
                let s = self.sim.walkers[k].s;
                // A step up over the log, a hop from stone to stone (never
                // through them).
                let log = (1.0 - smooth((s - STOPS[0].0).abs() / 0.8)) * 0.34;
                let dc = s - STOPS[3].0;
                let creek = if dc.abs() < 2.0 {
                    0.14 + 0.1 * ((dc + 1.5) * PI).sin().abs()
                } else {
                    0.0
                };
                ctx.avatar3d_place(
                    slot,
                    p + Vec3::Y * log.max(creek),
                    look_rotation(fwd, Vec3::Y),
                    1.0,
                    0.0,
                );
            }
        }
    }

    pub fn step(
        &mut self,
        ctx: &mut Ctx,
        w: &mut World,
        moves: &[Option<Moves>; 4],
        auto: bool,
        out: &mut Out,
    ) -> bool {
        let dt = ctx.dt().min(0.1);
        let mut ins = [HikeIn::default(); 2];
        for k in 0..2 {
            let Some(slot) = self.slots[k] else { continue };
            if auto {
                ins[k] = self.bots[k].play(&self.sim, k, dt);
            } else if let Some(m) = moves[slot] {
                ins[k] = HikeIn {
                    walk: m.walk,
                    turn: m.turn,
                    duck: m.duck,
                    binoculars: m.binoculars,
                    knee: m.knee_up,
                };
            }
        }
        self.sim.step(dt, ins);
        let field = ctx.field();
        let two = self.two();
        let x_of = |k: usize| {
            if two {
                if k == 0 {
                    -field.x * 0.22
                } else {
                    field.x * 0.22
                }
            } else {
                0.0
            }
        };
        for e in self.sim.events.clone() {
            match e {
                Ev::ForkAhead => {
                    self.calls.pop(
                        ctx,
                        "A fork ahead! Turn your body to pick a way",
                        Vec2::new(0.0, field.y * 0.2),
                        cream(),
                        0.9,
                        3.0,
                    );
                    out.sound("tick", 0.35);
                }
                Ev::Chose(k, side) => {
                    self.calls.pop(
                        ctx,
                        if side < 0.0 {
                            "This way! Left"
                        } else {
                            "This way! Right"
                        },
                        Vec2::new(x_of(k), field.y * 0.14),
                        gold(),
                        0.85,
                        1.5,
                    );
                    out.sound("tick", 0.4);
                }
                Ev::Wait(kind) => {
                    let (words, tag) = match kind {
                        Kind::Log => ("Knees up high, step over the log!", "A fallen log"),
                        Kind::Creek => ("Knees up high, across the stones!", "The creek"),
                        Kind::Branch => ("Duck under the branch!", "A low branch"),
                        Kind::Deer => ("Hands to your eyes: binoculars!", "Spotting stop"),
                        Kind::Woodpecker => ("Binoculars! Up in the tree", "Spotting stop"),
                        Kind::Eagle => ("Binoculars! Up in the sky", "The lookout"),
                    };
                    self.tag = tag;
                    self.calls
                        .pop(ctx, words, Vec2::new(0.0, field.y * 0.2), cream(), 0.9, 2.6);
                    if kind == Kind::Deer {
                        self.say_once(out, "Binoculars up!");
                    }
                    if kind.animal() {
                        out.sound("bark", 0.4);
                    } else {
                        out.sound("tick", 0.35);
                    }
                }
                Ev::Over(k, kind) => {
                    let (snd, words) = match kind {
                        Kind::Log => ("knock", "Over!"),
                        Kind::Creek => ("stone", "Across!"),
                        _ => ("whoosh", "Under!"),
                    };
                    out.sound(snd, 0.4);
                    self.calls.pop(
                        ctx,
                        words,
                        Vec2::new(x_of(k), field.y * 0.14),
                        gold(),
                        0.85,
                        1.1,
                    );
                }
                Ev::Spot(kind) => {
                    out.sound("sparkle", 0.5);
                    out.sound(
                        match kind {
                            Kind::Woodpecker => "peck",
                            Kind::Eagle => "cry",
                            _ => "bark",
                        },
                        0.5,
                    );
                    self.calls.pop(
                        ctx,
                        kind.spotted(),
                        Vec2::new(0.0, field.y * 0.22),
                        gold(),
                        1.0,
                        2.2,
                    );
                    match kind {
                        Kind::Deer => self.deer_gone = 0.001,
                        Kind::Eagle => self.eagle_swoop = 0.001,
                        _ => self.peck_t = 2.0,
                    }
                    self.tag = if kind == Kind::Eagle {
                        "The lookout"
                    } else {
                        "The trail"
                    };
                }
                Ev::Summit => {
                    out.key("Look at that view!", true);
                    out.sound("chime", 0.5);
                    out.sound("whoosh", 0.25);
                }
            }
        }
        if self.sim.t < 4.0 {
            self.tag = "The trail";
        }
        // Back to the trail's tag when an obstacle's done.
        if self.sim.at_stop.is_none() && !matches!(self.tag, "The trail" | "The lookout") {
            self.tag = "The trail";
        }
        // Footsteps with the march.
        let v = self
            .sim
            .walkers
            .iter()
            .filter(|w| w.on)
            .map(|w| w.v)
            .fold(0.0, f32::max);
        if v > 0.3 {
            self.marched = true;
            self.step_t -= dt * v / PACE;
            if self.step_t <= 0.0 {
                self.step_t = 0.55;
                out.sound("step", 0.22);
            }
        }
        // The little figure: march (until walking), knees up, duck,
        // binoculars, at their moments.
        let mv = match self.sim.at_stop.map(|i| STOPS[i].1) {
            Some(Kind::Log) | Some(Kind::Creek) => Some(Move::Step),
            Some(Kind::Branch) => Some(Move::Crouch),
            Some(_) => Some(Move::Look),
            None if !self.marched && self.sim.t > 1.5 => Some(Move::March),
            None => None,
        };
        self.demo.show(mv);
        self.demo.update(ctx, dt);
        self.hud.tag(ctx, self.tag);
        self.hud.count(
            ctx,
            &counted(self.sim.spotted, "animal", "animals", "spotted", two),
        );
        self.hud.update(ctx, dt);
        self.calls.update(ctx, dt);
        // Binoculars: the view zooms in and the edges darken while held.
        let looking = self.sim.at_stop.is_some_and(|i| STOPS[i].1.animal()) && self.sim.hold > 0.0;
        self.fov = ease(self.fov, if looking { 26.0 } else { 54.0 }, 0.35, dt);
        w.look_vignette = ease(w.look_vignette, if looking { 0.55 } else { 0.0 }, 0.25, dt);
        // The split while apart at the fork; joined again after.
        let want = if self.sim.apart() { 0.5 } else { 0.0 };
        self.share += (want - self.share).clamp(-dt / 0.9 * 0.5, dt / 0.9 * 0.5);
        let wants = [
            self.camera_for(Some(0)),
            self.camera_for(Some(1)),
            self.camera_for(None),
        ];
        for k in 0..3 {
            self.cam[k] = if self.cam[k].0 == Vec3::ZERO {
                wants[k]
            } else {
                (
                    ease3(self.cam[k].0, wants[k].0, 0.6, dt),
                    ease3(self.cam[k].1, wants[k].1, 0.7, dt),
                )
            };
        }
        self.update_props(ctx, dt, out);
        self.sim.over()
    }

    fn say_once(&mut self, out: &mut Out, line: &'static str) {
        if !self.said.contains(&line) {
            self.said.push(line);
            out.key(line, false);
        }
    }

    fn update_props(&mut self, ctx: &mut Ctx, dt: f32, out: &mut Out) {
        let t = self.sim.t;
        // The dog walks a few metres ahead (and sits at stops).
        let lead = self
            .sim
            .walkers
            .iter()
            .filter(|w| w.on)
            .map(|w| w.s)
            .fold(0.0, f32::max);
        let ahead = if self.sim.at_stop.is_some() {
            lead + 1.8
        } else {
            lead + 3.5
        };
        let (p, fwd) = self.sim.trail.at(
            ahead.min(self.sim.trail.len - 0.5),
            0.6 + self.sim.trail.fork(ahead) * -1.0,
        );
        self.dog_pos = if self.dog_pos == Vec3::ZERO {
            p
        } else {
            ease3(self.dog_pos, p, 0.6, dt)
        };
        let trot = if self.sim.at_stop.is_none() {
            (t * 9.0).sin().abs() * 0.04
        } else {
            0.0
        };
        ctx.set_transform3d(
            self.dog,
            Tf3 {
                pos: Vec3::new(
                    self.dog_pos.x,
                    terrain_h(self.dog_pos.x, self.dog_pos.z) + trot,
                    self.dog_pos.z,
                ),
                rot: look_rotation(fwd, Vec3::Y),
                scale: Vec3::ONE,
            },
        );
        // The deer: grazing (a gentle nod), then trotting off once spotted.
        let (dp, dd) = self.deer_home;
        if self.deer_gone > 0.0 {
            self.deer_gone += dt;
        }
        let run = smooth((self.deer_gone - 0.8) / 2.5);
        let away = dd.cross(Vec3::Y).normalize();
        let pos = dp + away * run * 9.0 + Vec3::Y * ((t * 8.0).sin().abs() * 0.08 * run);
        let nod = if self.deer_gone > 0.0 {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_x((t * 0.7).sin() * 0.04)
        };
        let turn = if self.deer_gone > 0.6 {
            look_rotation(
                dd.lerp(away, smooth((self.deer_gone - 0.4) / 0.5))
                    .normalize(),
                Vec3::Y,
            )
        } else {
            look_rotation(dd, Vec3::Y)
        };
        ctx.set_transform3d(
            self.deer,
            Tf3 {
                pos: Vec3::new(
                    pos.x,
                    terrain_h(pos.x, pos.z) + pos.y - dp.y.min(pos.y) * 0.0,
                    pos.z,
                ),
                rot: turn * nod,
                scale: Vec3::splat(if self.deer_gone > 6.0 { 0.0 } else { 1.0 }),
            },
        );
        // The woodpecker drums in bursts, more after it's spotted.
        self.peck_t -= dt;
        let near = self
            .sim
            .at_stop
            .is_some_and(|i| STOPS[i].1 == Kind::Woodpecker);
        if near && self.peck_t <= -3.0 {
            self.peck_t = 1.0;
            out.sound("peck", 0.35);
        }
        let pecking = self.peck_t > 0.0;
        let tilt = if pecking {
            (t * 22.0).sin().max(0.0) * 0.35
        } else {
            0.0
        };
        ctx.set_transform3d(
            self.pecker,
            Tf3 {
                pos: self.pecker_home.0,
                rot: self.pecker_home.1 * Quat::from_rotation_x(tilt),
                scale: Vec3::splat(1.4),
            },
        );
        // The eagle circles high; spotted, it swoops lower and calls.
        if self.eagle_swoop > 0.0 {
            self.eagle_swoop += dt * 0.5;
        }
        let e = self.eagle_pos(t);
        let tangent = (self.eagle_pos(t + 0.1) - e).normalize_or(Vec3::Z);
        ctx.set_transform3d(
            self.eagle,
            Tf3 {
                pos: e,
                rot: look_rotation(tangent, Vec3::Y) * Quat::from_rotation_z(0.25),
                scale: Vec3::splat(1.3),
            },
        );
        let _ = TAU;
    }

    pub fn summary(&self) -> (String, String) {
        (
            "What a view!".to_string(),
            counted(self.sim.spotted, "animal", "animals", "spotted", self.two()),
        )
    }

    pub fn hide_hud(&mut self, ctx: &mut Ctx) {
        self.hud.hide(ctx);
        self.calls.clear(ctx);
        self.demo.hide(ctx);
    }

    pub fn celebrate(&mut self, ctx: &mut Ctx, w: &mut World, _t: f32, dt: f32) {
        self.sim.t += dt;
        let mut out = Out::default();
        self.update_props(ctx, dt, &mut out);
        self.calls.update(ctx, dt);
        w.look_vignette = ease(w.look_vignette, 0.0, 0.25, dt);
        self.fov = ease(self.fov, 54.0, 0.35, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(on: [bool; 2], seed: u64) -> Sim {
        let mut sim = Sim::new(on);
        let mut bots = [Bot::new(seed), Bot::new(seed + 1)];
        let dt = 1.0 / 30.0;
        while !sim.over() && sim.t < 400.0 {
            let mut ins = [HikeIn::default(); 2];
            for k in 0..2 {
                if on[k] {
                    ins[k] = bots[k].play(&sim, k, dt);
                }
            }
            sim.step(dt, ins);
        }
        sim
    }

    #[test]
    fn the_hike_takes_about_two_minutes_and_spots_three() {
        for on in [[true, false], [true, true]] {
            let sim = walk(on, 1);
            println!("{on:?}: {:.0} s over {:.0} m", sim.t, sim.trail.len);
            assert_eq!(sim.spotted, 3);
            assert!((85.0..200.0).contains(&sim.t), "{}", sim.t);
        }
    }

    #[test]
    fn two_take_their_own_ways_and_meet_again() {
        let mut sim = Sim::new([true, true]);
        let mut bots = [Bot::new(1), Bot::new(2)];
        let dt = 1.0 / 30.0;
        let mut was_apart = false;
        while !sim.over() && sim.t < 400.0 {
            let ins = [bots[0].play(&sim, 0, dt), bots[1].play(&sim, 1, dt)];
            sim.step(dt, ins);
            was_apart |= sim.apart();
        }
        assert!(was_apart);
        assert!(!sim.apart());
        assert_eq!((sim.walkers[0].branch, sim.walkers[1].branch), (-1.0, 1.0));
    }

    #[test]
    fn standing_still_never_moves_you_and_obstacles_wait_their_turn() {
        let mut sim = Sim::new([true, false]);
        for _ in 0..300 {
            sim.step(1.0 / 30.0, [HikeIn::default(); 2]);
        }
        assert!(sim.walkers[0].s < 0.6);
        // Marching without lifting the knees: the log waits (then lets you
        // over after the long wait, never stuck).
        let mut sim = Sim::new([true, false]);
        let march = HikeIn {
            walk: 0.8,
            ..HikeIn::default()
        };
        let mut waited = 0.0;
        while sim.t < 40.0 {
            sim.step(1.0 / 30.0, [march, HikeIn::default()]);
            if sim.at_stop == Some(0) {
                waited += 1.0 / 30.0;
                if waited < ASSIST - 0.5 {
                    assert!(
                        sim.walkers[0].s <= STOPS[0].0 - 0.99,
                        "{}",
                        sim.walkers[0].s
                    );
                }
            }
        }
        assert!(waited > 0.0 && sim.walkers[0].s > STOPS[0].0 + 1.0);
    }
}
