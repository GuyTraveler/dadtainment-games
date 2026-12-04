//! Lakeside Fishing: from the end of the dock at dawn, a skill exercise
//! in three moves:
//!
//! - **Cast**: an overhand cast, the hand wound up by the head and thrown
//!   forward (body.rs); the body turn aims it along the water. The cast
//!   always lands in good water.
//! - **Wait**: the float bobs. A bite always comes within a few seconds.
//! - **Strike and reel**: a bite tugs the float under; lift your hands to
//!   strike, then reel with busy hands (small circles). A fish never gets
//!   away: if it pulls, it just swims round, and the reeling brings it in.
//!
//! Each player has their own float and line (Red left, Blue right). About
//! two minutes in, the **big fish** bites, and both players' reeling brings
//! it in together. Every fish is shown off, then let go with a splash; the
//! shared basket counts them ("5 fish together").

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Camera3, Quat, Tf3, Vec3};
use dadtainment_sdk::ui::{PLAYER_COLORS, cream, gold};
use dadtainment_sdk::{Color, Ctx, Node, Vec2};

use crate::art;
use crate::body::Moves;
use crate::common::*;
use crate::hud::{Hud, counted};
use crate::mesh::*;
use crate::world::{self, DOCK, Tod, World};

use std::f32::consts::{FRAC_PI_2, PI};

/// The round's length (s), and when the big fish may bite.
pub const ROUND: f32 = 140.0;
pub const BIG_FROM: f32 = 85.0;
/// The dock's deck height and its end (players stand there, facing +Z).
const DECK_Y: f32 = 0.53;
const END_Z: f32 = -427.6;
/// The water's height (the lake).
const WATER: f32 = -0.02;
/// A bite comes this long after the float lands (s, at random between).
const BITE_MIN: f32 = 5.0;
const BITE_MAX: f32 = 11.0;
/// Reeling: progress per second at full busy hands, and always a little.
const REEL: f32 = 0.2;
const REEL_ASSIST: f32 = 0.03;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line {
    /// Ready to cast (s since).
    Ready(f32),
    /// The float flying out (s since).
    Flying(f32),
    /// Floating, a bite due at this time.
    Waiting(f32),
    /// A bite: the float tugging (s since).
    Bite(f32),
    /// Hooked and reeling: progress 0..1.
    Reeling(f32),
    /// Landed and shown off (s since).
    Caught(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Angler {
    pub on: bool,
    pub line: Line,
    /// Where the float is (and where it landed).
    pub float: Vec3,
    pub target: Vec3,
    pub big: bool,
    pub fish: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FishIn {
    pub cast: Option<f32>,
    pub turn: f32,
    pub lift: bool,
    pub roll: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Cast(usize),
    Land(usize),
    Bite(usize, bool),
    Hooked(usize),
    Caught(usize, bool),
    Release(usize),
}

pub struct Sim {
    pub anglers: [Angler; 2],
    pub t: f32,
    pub count: u32,
    pub big_done: bool,
    big_on: Option<usize>,
    rng: Rng,
    pub events: Vec<Ev>,
}

/// Where player k stands (alone: the middle of the dock's end).
pub fn stand(k: usize, two: bool) -> Vec3 {
    // (Facing out over the lake, +Z: Red on the left of the screen is +X.)
    let x = if two {
        if k == 0 { 0.55 } else { -0.55 }
    } else {
        0.0
    };
    Vec3::new(DOCK.x + x, DECK_Y, END_Z)
}

impl Sim {
    pub fn new(on: [bool; 2], seed: u64) -> Sim {
        let a = |o: bool| Angler {
            on: o,
            line: Line::Ready(0.0),
            float: Vec3::ZERO,
            target: Vec3::ZERO,
            big: false,
            fish: 0,
        };
        Sim {
            anglers: [a(on[0]), a(on[1])],
            t: 0.0,
            count: 0,
            big_done: false,
            big_on: None,
            rng: Rng::new(seed),
            events: Vec::new(),
        }
    }

    pub fn two(&self) -> bool {
        self.anglers[0].on && self.anglers[1].on
    }

    pub fn seat(&mut self, k: usize, on: bool) {
        self.anglers[k].on = on;
        if on {
            self.anglers[k].line = Line::Ready(0.0);
        }
        if !on && self.big_on == Some(k) {
            self.big_on = None;
        }
    }

    pub fn over(&self) -> bool {
        let busy = self
            .anglers
            .iter()
            .any(|a| a.on && matches!(a.line, Line::Reeling(_) | Line::Caught(_) | Line::Bite(_)));
        self.t > ROUND && (!busy || self.t > ROUND + 20.0)
    }

    pub fn step(&mut self, dt: f32, ins: [FishIn; 2]) {
        self.t += dt;
        self.events.clear();
        let two = self.two();
        // Both players reel the big fish.
        let both_reel = ins[0].roll.max(0.0) + ins[1].roll.max(0.0);
        for k in 0..2 {
            if !self.anglers[k].on {
                continue;
            }
            let i = ins[k];
            let mut a = self.anglers[k];
            a.line = match a.line {
                Line::Ready(s) => {
                    if let Some(p) = i.cast.filter(|_| self.t > 1.0) {
                        // Good water ahead, aimed by the body turn, out of
                        // the other's way.
                        let lane = if two {
                            if k == 0 { 1.6 } else { -1.6 }
                        } else {
                            0.0
                        };
                        let ang = (i.turn * 0.45).clamp(-0.4, 0.4);
                        let dist = 6.5 + p * 4.0;
                        let base = stand(k, two);
                        // (A turn to the player's right aims to the screen's
                        // right, which is -X facing out over the lake.)
                        let mut x = base.x + lane - ang.sin() * dist;
                        if two {
                            // (Each in their own water: Red's half is +X.)
                            let mid = DOCK.x;
                            x = if k == 0 {
                                x.max(mid + 0.8)
                            } else {
                                x.min(mid - 0.8)
                            };
                        }
                        a.target = Vec3::new(x, WATER, base.z + ang.cos() * dist);
                        a.float = base + Vec3::Y * 1.5;
                        self.events.push(Ev::Cast(k));
                        Line::Flying(0.0)
                    } else {
                        Line::Ready(s + dt)
                    }
                }
                Line::Flying(s) if s + dt >= 0.9 => {
                    self.events.push(Ev::Land(k));
                    a.float = a.target;
                    Line::Waiting(self.t + BITE_MIN + self.rng.f() * (BITE_MAX - BITE_MIN))
                }
                Line::Flying(s) => Line::Flying(s + dt),
                Line::Waiting(due) if self.t >= due => {
                    let big = !self.big_done && self.big_on.is_none() && self.t > BIG_FROM;
                    if big {
                        self.big_on = Some(k);
                    }
                    a.big = big;
                    self.events.push(Ev::Bite(k, big));
                    Line::Bite(0.0)
                }
                Line::Bite(s) => {
                    // Lift to strike; a slow one gets a gentle hook anyway
                    // (the fish keeps nibbling until it's on).
                    if i.lift || s > 6.0 {
                        self.events.push(Ev::Hooked(k));
                        Line::Reeling(0.0)
                    } else {
                        Line::Bite(s + dt)
                    }
                }
                Line::Reeling(p) => {
                    let pull = if a.big {
                        (if two { both_reel * 0.55 } else { i.roll }) * REEL * 0.55
                            + REEL_ASSIST * 0.6
                    } else {
                        i.roll * REEL + REEL_ASSIST
                    };
                    let p2 = p + pull * dt;
                    if p2 >= 1.0 {
                        self.count += 1;
                        a.fish += 1;
                        if a.big {
                            self.big_done = true;
                            self.big_on = None;
                        }
                        self.events.push(Ev::Caught(k, a.big));
                        Line::Caught(0.0)
                    } else {
                        Line::Reeling(p2)
                    }
                }
                Line::Caught(s) if s + dt >= 3.2 => {
                    self.events.push(Ev::Release(k));
                    a.big = false;
                    Line::Ready(0.0)
                }
                Line::Caught(s) => Line::Caught(s + dt),
                l => l,
            };
            // The float: flying in an arc, bobbing, tugged, drawn in.
            let base = stand(k, two);
            match a.line {
                Line::Flying(s) => {
                    let u = (s / 0.9).clamp(0.0, 1.0);
                    let from = base + Vec3::new(0.0, 2.2, 0.6);
                    a.float = from.lerp(a.target, u) + Vec3::Y * (u * PI).sin() * 2.0;
                }
                Line::Waiting(_) | Line::Bite(_) => a.float = a.target,
                Line::Reeling(p) => {
                    let near = base + Vec3::new(0.0, 0.0, 1.2);
                    let side = (self.t * if a.big { 1.1 } else { 1.7 } + k as f32).sin()
                        * (1.0 - p)
                        * if a.big { 2.4 } else { 1.4 };
                    a.float = a.target.lerp(Vec3::new(near.x, WATER, near.z), smooth(p))
                        + Vec3::new(side, 0.0, 0.0);
                }
                _ => {}
            }
            self.anglers[k] = a;
        }
    }
}

/// The desktop's simulated anglers.
pub struct Bot {
    rng: Rng,
    t: f32,
    wait: f32,
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot {
            rng: Rng::new(seed),
            t: 0.0,
            wait: 0.0,
        }
    }
    pub fn play(&mut self, sim: &Sim, k: usize, dt: f32) -> FishIn {
        self.t += dt;
        let a = sim.anglers[k];
        let mut i = FishIn {
            turn: (self.t * 0.3 + k as f32).sin() * 0.4,
            ..FishIn::default()
        };
        match a.line {
            Line::Ready(s) if s > 1.5 + self.wait => {
                i.cast = Some(0.5 + self.rng.f() * 0.5);
                self.wait = self.rng.f() * 2.0;
            }
            Line::Bite(s) if s > 0.8 => i.lift = true,
            Line::Reeling(_) => i.roll = 0.5 + 0.3 * (self.t * 2.0).sin(),
            _ => {}
        }
        i
    }
}

pub struct Stage {
    pub sim: Sim,
    pub slots: [Option<usize>; 2],
    rods: [Node; 2],
    lines: [Node; 2],
    floats: [Node; 2],
    fish: [Node; 2],
    big_fish: Node,
    calls: Calls,
    hud: Hud,
    bots: [Bot; 2],
    cam: (Vec3, Vec3),
    told: Vec<(usize, &'static str)>,
    round: u64,
    tips: [Vec3; 2],
    rod_right: [bool; 2],
    rod_dir: [Vec3; 2],
    reel_t: f32,
    kinds: [dadtainment_sdk::MeshId; 3],
    gloss: dadtainment_sdk::scene3d::MaterialId,
    said: Vec<&'static str>,
}

/// A fish (head towards +X), low-poly: a green-brown back, a silver
/// belly, a pink stripe; the tail fin.
pub fn fish_mesh(big: bool) -> dadtainment_sdk::scene3d::Mesh3 {
    fish_kind(if big { 3 } else { 0 })
}

/// The lake's fish: 0 a rainbow trout, 1 a golden perch, 2 a sunfish,
/// 3 the big one.
pub fn fish_kind(kind: u32) -> dadtainment_sdk::scene3d::Mesh3 {
    let big = kind == 3;
    let (back, belly, stripe) = match kind {
        3 => (
            lin(0.22, 0.28, 0.2),
            lin(0.85, 0.82, 0.7),
            lin(0.75, 0.55, 0.3),
        ),
        1 => (
            lin(0.42, 0.45, 0.16),
            lin(0.95, 0.85, 0.5),
            lin(0.2, 0.25, 0.1),
        ),
        2 => (
            lin(0.2, 0.35, 0.45),
            lin(0.98, 0.6, 0.2),
            lin(0.3, 0.6, 0.7),
        ),
        _ => (
            lin(0.3, 0.38, 0.22),
            lin(0.9, 0.9, 0.86),
            lin(0.9, 0.45, 0.5),
        ),
    };
    let mut b = ball(Vec3::new(0.24, 0.07, 0.045), 10, 6, back);
    b = paint(b, |p, _, c| {
        if p.y < -0.015 {
            belly
        } else if p.y < 0.012 {
            stripe
        } else {
            c
        }
    });
    let mut m = dadtainment_sdk::scene3d::Mesh3::new();
    add(&mut m, &b, Tf3::IDENTITY);
    let mut tail = dadtainment_sdk::scene3d::Mesh3::new();
    let a = tail.vertex(Vec3::new(-0.2, 0.0, 0.0), Vec3::Z, None, Some(back));
    let c = tail.vertex(Vec3::new(-0.32, 0.08, 0.0), Vec3::Z, None, Some(back));
    let d = tail.vertex(Vec3::new(-0.32, -0.08, 0.0), Vec3::Z, None, Some(back));
    tail.tri(a, c, d);
    tail.tri(a, d, c);
    add(&mut m, &tail, Tf3::IDENTITY);
    add(
        &mut m,
        &ball(Vec3::splat(0.012), 5, 3, lin(0.05, 0.05, 0.05)),
        Tf3::at(0.17, 0.02, 0.035),
    );
    add(
        &mut m,
        &ball(Vec3::splat(0.012), 5, 3, lin(0.05, 0.05, 0.05)),
        Tf3::at(0.17, 0.02, -0.035),
    );
    let s = if big { 2.0 } else { 1.0 };
    let mut out = dadtainment_sdk::scene3d::Mesh3::new();
    add(
        &mut out,
        &facet(&m),
        Tf3 {
            scale: Vec3::splat(s),
            ..Tf3::IDENTITY
        },
    );
    out
}

impl Stage {
    pub fn spawn(ctx: &mut Ctx, w: &mut World) -> Stage {
        let rod_m = ctx.mesh3d(&lathe(
            &[(0.016, 0.0), (0.012, 0.4), (0.004, 1.9), (0.0, 1.92)],
            6,
            |t, _| {
                if t < 0.2 {
                    lin(0.25, 0.18, 0.12)
                } else {
                    lin(0.55, 0.42, 0.28)
                }
            },
        ));
        let line_m = ctx.mesh3d(&art::stick(0.0035, lin(0.95, 0.95, 0.9)));
        let rods = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(rod_m),
                Some(w.mats.vcol),
                None,
                Tf3::at(0.0, -100.0, 0.0),
                op::NODEF_DEFAULT,
                1,
            )
        });
        let lines = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(line_m),
                Some(w.mats.vcol),
                None,
                Tf3::at(0.0, -100.0, 0.0),
                op::NODEF_VISIBLE,
                1,
            )
        });
        let floats = [0, 1].map(|k| {
            let mut f = ball(Vec3::splat(0.17), 10, 6, Color::WHITE);
            let top = dadtainment_sdk::mix(PLAYER_COLORS[k], Color::WHITE, 0.1);
            f = paint(f, |p, _, c| if p.y > 0.0 { top } else { c });
            let m = ctx.mesh3d(&f);
            ctx.spawn3d_with(
                Some(m),
                Some(w.mats.gloss),
                None,
                Tf3::at(0.0, -100.0, 0.0),
                op::NODEF_DEFAULT,
                1,
            )
        });
        let kinds = [0, 1, 2].map(|k| ctx.mesh3d(&fish_kind(k)));
        let fm = kinds[0];
        let fish = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(fm),
                Some(w.mats.gloss),
                None,
                Tf3::at(0.0, -100.0, 0.0),
                op::NODEF_DEFAULT,
                1,
            )
        });
        let bm = ctx.mesh3d(&fish_mesh(true));
        let big_fish = ctx.spawn3d_with(
            Some(bm),
            Some(w.mats.gloss),
            None,
            Tf3::at(0.0, -100.0, 0.0),
            op::NODEF_DEFAULT,
            1,
        );
        let mut st = Stage {
            sim: Sim::new([true, false], 1),
            slots: [None; 2],
            rods,
            lines,
            floats,
            fish,
            big_fish,
            calls: Calls::spawn(ctx, 4),
            hud: Hud::spawn(ctx),
            bots: [Bot::new(4), Bot::new(9)],
            cam: (Vec3::ZERO, Vec3::Z),
            told: Vec::new(),
            round: 0,
            tips: [Vec3::ZERO; 2],
            rod_right: [true; 2],
            rod_dir: [Vec3::ZERO; 2],
            reel_t: 0.0,
            said: Vec::new(),
            kinds,
            gloss: w.mats.gloss,
        };
        st.show(ctx, false);
        st
    }

    pub fn show(&mut self, ctx: &mut Ctx, on: bool) {
        for k in 0..2 {
            for n in [self.rods[k], self.lines[k], self.floats[k], self.fish[k]] {
                ctx.set_visible(n, on && self.slots[k].is_some());
            }
        }
        ctx.set_visible(self.big_fish, on);
        if !on {
            self.hud.hide(ctx);
            self.calls.clear(ctx);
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
        self.round += 1;
        self.sim = Sim::new(
            [slots[0].is_some(), slots[1].is_some()],
            self.round * 13 + 1,
        );
        self.told.clear();
        self.said.clear();
        self.show(ctx, true);
        w.show_camp(ctx, true);
        w.fire.level = 0.0;
        w.fire.ember = 0.0;
        // Dawn, then a golden evening next time, turn about.
        w.light_to(
            if self.round % 2 == 1 {
                Tod::dawn()
            } else {
                Tod::evening()
            },
            0.0,
        );
        self.cam = self.camera_for();
        self.hud.tag(ctx, "Lakeside Fishing");
        self.hud.count(ctx, "");
    }

    pub fn reseat(&mut self, ctx: &mut Ctx, seats: &[usize]) {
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
        self.show(ctx, true);
    }

    pub fn two(&self) -> bool {
        self.slots.iter().filter(|s| s.is_some()).count() == 2
    }

    fn camera_for(&self) -> (Vec3, Vec3) {
        let x = if self.two() {
            DOCK.x
        } else {
            stand(if self.slots[0].is_some() { 0 } else { 1 }, false).x
        };
        (
            Vec3::new(x, DECK_Y + 2.3, END_Z - 3.6),
            Vec3::new(x, 0.2, END_Z + 9.0),
        )
    }

    pub fn camera(&self) -> Camera3 {
        cam(self.cam.0, self.cam.1, 52.0)
    }

    pub fn place_avatars(&self, ctx: &mut Ctx) {
        let two = self.two();
        for k in 0..2 {
            if let Some(slot) = self.slots[k] {
                ctx.avatar3d_place(slot, stand(k, two), Quat::from_rotation_y(PI), 1.0, 0.2);
            }
        }
    }

    fn tell(&mut self, ctx: &mut Ctx, k: usize, text: &'static str, x: f32, y: f32) {
        if self.told.contains(&(k, text)) {
            return;
        }
        self.told.push((k, text));
        self.calls
            .pop(ctx, text, Vec2::new(x, y), cream(), 0.85, 2.0);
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
        let mut ins = [FishIn::default(); 2];
        for k in 0..2 {
            let Some(slot) = self.slots[k] else { continue };
            if auto {
                ins[k] = self.bots[k].play(&self.sim, k, dt);
            } else if let Some(m) = moves[slot] {
                ins[k] = FishIn {
                    cast: m.cast,
                    turn: m.turn,
                    lift: m.lift,
                    roll: m.roll,
                };
            }
        }
        self.sim.step(dt, ins);
        let two = self.two();
        let field = ctx.field();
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
                Ev::Cast(_) => out.sound("whoosh", 0.35),
                Ev::Land(k) => {
                    out.sound("splash", 0.3);
                    let p = self.sim.anglers[k].float;
                    w.puffs
                        .burst(p, 6, 1.2, 0.06, 0.5, (self.sim.t * 91.0) as u32, Vec3::ZERO);
                }
                Ev::Bite(k, big) => {
                    out.sound("splash", 0.4);
                    if big {
                        out.key("It's a big one! Reel together!", false);
                        self.calls.pop(
                            ctx,
                            if two {
                                "A big one! Reel together!"
                            } else {
                                "A big one! Keep reeling!"
                            },
                            Vec2::new(0.0, field.y * 0.22),
                            gold(),
                            1.1,
                            2.6,
                        );
                    } else {
                        if !self.said.contains(&"A bite!") {
                            self.said.push("A bite!");
                            out.key("A bite!", true);
                        }
                        self.tell(ctx, k, "A bite! Lift your hands!", x_of(k), field.y * 0.18);
                    }
                }
                Ev::Hooked(k) => {
                    out.sound("tick", 0.4);
                    self.tell(
                        ctx,
                        k,
                        "Reel it in! Roll your hands",
                        x_of(k),
                        field.y * 0.18,
                    );
                }
                Ev::Caught(k, big) => {
                    out.sound("bigsplash", 0.5);
                    out.sound("sparkle", 0.5);
                    if !self.said.contains(&"What a catch!") {
                        self.said.push("What a catch!");
                        out.moment("What a catch!", true);
                    }
                    self.calls.pop(
                        ctx,
                        if big { "What a big fish!" } else { "A fish!" },
                        Vec2::new(if big { 0.0 } else { x_of(k) }, field.y * 0.22),
                        gold(),
                        1.0,
                        1.6,
                    );
                    if let Some(s) = self.slots[k] {
                        ctx.avatar_mood(s, dadtainment_sdk::scene3d::Mood::Joy, 0.3);
                    }
                }
                Ev::Release(k) => {
                    out.sound("splash", 0.45);
                    let p = stand(k, two) + Vec3::new(0.0, 0.0, 1.5);
                    w.puffs.burst(
                        Vec3::new(p.x, WATER, p.z),
                        10,
                        1.8,
                        0.08,
                        0.6,
                        (self.sim.t * 37.0) as u32,
                        Vec3::ZERO,
                    );
                    if let Some(s) = self.slots[k] {
                        ctx.avatar_mood(s, dadtainment_sdk::scene3d::Mood::Auto, 0.5);
                    }
                }
            }
        }
        // The reel's ratchet while someone reels.
        let reeling = (0..2)
            .any(|k| matches!(self.sim.anglers[k].line, Line::Reeling(_)) && ins[k].roll > 0.2);
        self.reel_t -= dt;
        if reeling && self.reel_t <= 0.0 {
            self.reel_t = 0.32;
            out.sound("reel", 0.25);
        }
        // A hint for anyone who hasn't cast yet.
        for k in 0..2 {
            if let Line::Ready(s) = self.sim.anglers[k].line {
                if s > 7.0 && self.slots[k].is_some() {
                    self.tell(
                        ctx,
                        k,
                        "Hand up by your head, then cast!",
                        x_of(k),
                        field.y * 0.18,
                    );
                }
            }
        }
        self.hud
            .count(ctx, &counted(self.sim.count, "fish", "fish", "", two));
        self.hud.update(ctx, dt);
        self.calls.update(ctx, dt);
        let (cp, cl) = self.camera_for();
        self.cam = if self.cam.0 == Vec3::ZERO {
            (cp, cl)
        } else {
            (
                ease3(self.cam.0, cp, 0.6, dt),
                ease3(self.cam.1, cl, 0.6, dt),
            )
        };
        self.update_props(ctx, w, dt);
        self.sim.over()
    }

    fn update_props(&mut self, ctx: &mut Ctx, w: &mut World, dt: f32) {
        let away = Tf3::at(0.0, -100.0, 0.0);
        let t = self.sim.t;
        let two = self.two();
        let mut big_shown = false;
        for k in 0..2 {
            let Some(slot) = self.slots[k] else { continue };
            let a = self.sim.anglers[k];
            // The rod in the hand nearest the casting arm (the higher),
            // out along the forearm and up over the water.
            // (The hand is chosen while getting ready to cast, with a margin,
            // and kept from the cast until the next one: the rod never hops
            // between hands.)
            let (lh, rh) = (ctx.avatar_hand(slot, false), ctx.avatar_hand(slot, true));
            if let (Line::Ready(_), Some(l), Some(r)) = (a.line, lh, rh) {
                if self.rod_right[k] && l.y > r.y + 0.15 {
                    self.rod_right[k] = false;
                } else if !self.rod_right[k] && r.y > l.y + 0.15 {
                    self.rod_right[k] = true;
                }
            }
            let hand = match (lh, rh, self.rod_right[k]) {
                (_, Some(r), true) => (r, true),
                (Some(l), _, false) => (l, false),
                (Some(l), None, true) => (l, false),
                (None, Some(r), false) => (r, true),
                _ => (stand(k, two) + Vec3::new(0.2, 1.0, 0.3), true),
            };
            let el = ctx
                .avatar_joint(
                    slot,
                    if hand.1 {
                        op::JOINT_RIGHT_ELBOW
                    } else {
                        op::JOINT_LEFT_ELBOW
                    },
                )
                .unwrap_or(hand.0 - Vec3::new(0.0, 0.1, 0.2));
            let fore = (hand.0 - el).normalize_or(Vec3::Z);
            let mut dir = (fore * 0.5 + Vec3::new(0.0, 0.55, 1.0).normalize() * 0.8).normalize();
            if let Line::Reeling(_) = a.line {
                // Bent towards the fish a little.
                dir = (dir + (a.float - hand.0).normalize() * 0.25).normalize();
            }
            let dir = if self.rod_dir[k] == Vec3::ZERO {
                dir
            } else {
                self.rod_dir[k]
                    .lerp(dir, 1.0 - (-dt / 0.08).exp())
                    .normalize_or(dir)
            };
            self.rod_dir[k] = dir;
            let rot = Quat::from_rotation_arc(Vec3::Y, dir);
            ctx.set_transform3d(
                self.rods[k],
                Tf3 {
                    pos: hand.0,
                    rot,
                    scale: Vec3::ONE,
                },
            );
            let tip = hand.0 + dir * 1.9;
            self.tips[k] = tip;
            // The float and the line to it.
            let float = match a.line {
                Line::Ready(_) | Line::Caught(_) => None,
                Line::Waiting(_) => Some(a.float + Vec3::Y * (0.012 * (t * 2.2 + k as f32).sin())),
                Line::Bite(s) => Some(a.float + Vec3::Y * (-0.16 * ((s * 6.0).sin()).max(0.0))),
                _ => Some(a.float),
            };
            match float {
                Some(f) => {
                    ctx.set_transform3d(self.floats[k], Tf3::at_v(f));
                    let d = f - tip;
                    ctx.set_transform3d(
                        self.lines[k],
                        Tf3 {
                            pos: tip,
                            rot: Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::NEG_Y)),
                            scale: Vec3::new(1.0, d.length(), 1.0),
                        },
                    );
                }
                None => {
                    ctx.set_transform3d(self.floats[k], away);
                    ctx.set_transform3d(self.lines[k], away);
                }
            }
            // Bite rings and the fish's splashes while reeling.
            if matches!(a.line, Line::Bite(_)) && (t * 1.6).fract() < 0.03 {
                w.puffs.burst(
                    a.float,
                    3,
                    0.8,
                    0.04,
                    0.4,
                    (t * 17.0) as u32 + k as u32,
                    Vec3::ZERO,
                );
            }
            if let Line::Reeling(_) = a.line {
                if (t * if a.big { 1.4 } else { 0.9 }).fract() < 0.03 {
                    w.puffs.burst(
                        a.float,
                        if a.big { 8 } else { 4 },
                        1.3,
                        0.06,
                        0.5,
                        (t * 23.0) as u32 + k as u32,
                        Vec3::ZERO,
                    );
                }
            }
            // The catch, held up to show (then let go).
            let fish_node = if a.big { self.big_fish } else { self.fish[k] };
            // Which fish it is (a trout, a perch, a sunfish, turn about).
            if !a.big && matches!(a.line, Line::Bite(_)) {
                ctx.set_mesh3d(
                    fish_node,
                    Some(self.kinds[(a.fish as usize + k) % 3]),
                    Some(self.gloss),
                );
            }
            // While reeling, now and then the fish leaps out by the float.
            if let Line::Reeling(_) = a.line {
                let ph = (t * if a.big { 0.4 } else { 0.3 } + k as f32 * 0.5).fract();
                if ph < 0.16 {
                    let u = ph / 0.16;
                    let p = a.float
                        + Vec3::new(
                            0.0,
                            (u * PI).sin() * if a.big { 0.7 } else { 0.45 } - 0.05,
                            0.25,
                        );
                    ctx.set_transform3d(
                        fish_node,
                        Tf3 {
                            pos: p,
                            rot: Quat::from_rotation_y(FRAC_PI_2)
                                * Quat::from_rotation_z((0.5 - u) * 1.6),
                            scale: Vec3::ONE,
                        },
                    );
                    if (u - 0.5).abs() < 0.04 {
                        w.puffs
                            .burst(a.float, 6, 1.2, 0.05, 0.5, (t * 19.0) as u32, Vec3::ZERO);
                    }
                    if a.big {
                        big_shown = true;
                    }
                    continue;
                }
            }
            if let Line::Caught(s) = a.line {
                // (Held up beside the player, where the camera behind sees it.)
                // (In the rod hand, a little out to its side and lifted.)
                let out = if hand.1 { -1.0 } else { 1.0 };
                // (Lifted above the shoulder, its side to the camera behind.)
                let held = hand.0 + Vec3::new(out * 0.18, 0.42, -0.1);
                let from = Vec3::new(a.float.x, WATER, a.float.z);
                let u = smooth(s / 0.6);
                let p = if s < 2.6 {
                    from.lerp(held, u) + Vec3::Y * (u * PI).sin() * 0.6
                } else {
                    held.lerp(held + Vec3::new(0.0, -1.4, 1.3), smooth((s - 2.6) / 0.6))
                };
                let wiggle = (t * 9.0).sin() * 0.25;
                ctx.set_transform3d(
                    fish_node,
                    Tf3 {
                        pos: p,
                        rot: Quat::from_rotation_y(if out > 0.0 { 0.0 } else { PI } + wiggle * 0.5)
                            * Quat::from_rotation_z(0.3),
                        scale: Vec3::ONE,
                    },
                );
                if a.big {
                    big_shown = true;
                }
                if !a.big {
                    continue;
                }
            } else if !a.big {
                ctx.set_transform3d(self.fish[k], away);
            }
        }
        if !big_shown {
            ctx.set_transform3d(self.big_fish, away);
        }
    }

    pub fn summary(&self) -> (String, String) {
        let two = self.two();
        let mut d = counted(self.sim.count, "fish", "fish", "caught", two);
        if self.sim.big_done {
            d.push_str("  -  and the big one!");
        }
        ("What a catch!".to_string(), d)
    }

    pub fn hide_hud(&mut self, ctx: &mut Ctx) {
        self.hud.hide(ctx);
        self.calls.clear(ctx);
    }

    pub fn celebrate(&mut self, ctx: &mut Ctx, w: &mut World, t: f32, dt: f32) {
        self.calls.update(ctx, dt);
        if (t * 1.2).fract() < dt * 1.2 {
            let p = Vec3::new(DOCK.x + (t * 2.3).sin() * 3.0, 1.5, END_Z + 4.0);
            w.sparks
                .burst(p, 8, 1.6, 0.04, 0.9, (t * 100.0) as u32, Vec3::ZERO);
        }
        let _ = world::LAKE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(on: [bool; 2]) -> Sim {
        let mut sim = Sim::new(on, 3);
        let mut bots = [Bot::new(1), Bot::new(2)];
        let dt = 1.0 / 30.0;
        while !sim.over() && sim.t < 400.0 {
            let mut ins = [FishIn::default(); 2];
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
    fn a_round_lands_fish_and_the_big_one() {
        for on in [[true, false], [true, true]] {
            let sim = play(on);
            println!("{on:?}: {} fish in {:.0} s", sim.count, sim.t);
            assert!(sim.count >= 4, "{}", sim.count);
            assert!(sim.big_done);
            assert!(sim.t < ROUND + 25.0);
        }
    }

    #[test]
    fn a_fish_never_gets_away() {
        // Nobody strikes or reels: the fish still comes in, slowly.
        let mut sim = Sim::new([true, false], 5);
        let dt = 1.0 / 30.0;
        let mut cast = true;
        while sim.count == 0 && sim.t < 120.0 {
            let i = FishIn {
                cast: if cast && sim.t > 1.5 { Some(0.6) } else { None },
                ..FishIn::default()
            };
            if matches!(sim.anglers[0].line, Line::Flying(_)) {
                cast = false;
            }
            sim.step(dt, [i, FishIn::default()]);
        }
        assert_eq!(sim.count, 1);
    }
}
