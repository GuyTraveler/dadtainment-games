//! Decorating the big tree, together: calm, creative and satisfying.
//!
//! - **Pick up** the next decoration from the box at your side: hold a
//!   hand over it (hover and hold, 0.4 s). It is low and to the side,
//!   within a child's reach.
//! - **Hang it** by reaching: your hand's place (within your own comfortable
//!   reach, waist to head height, arm's length either side) maps onto your
//!   part of the tree (alone: all of it; two: your half), shown by a glow
//!   in your colour; hold still a moment and it's hung there.
//! - **Three stages**: fairy lights (each one lights more of the tree,
//!   bottom up), baubles, then tinsel, candy canes and bells. Each stage
//!   ends with the tree glowing a little brighter.
//! - **The finale**: the star floats down; both arms up together (everyone
//!   at once) and it rises to the top, every light switches on, a magical
//!   glow and a flurry of snow. Nobody needs to reach the top of the tree,
//!   and nothing asks for one arm raised alone.
//! - **Gentle help**: a decoration nobody picks up comes to the hand by
//!   itself after a while, one held a long time hangs itself, and the star
//!   goes up by itself if the arms don't come.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Mesh3, Pbr, Quat, Tf3, Vec3};
use dadtainment_sdk::ui::{PLAYER_COLORS, cream, gold, z};
use dadtainment_sdk::{Color, Ctx, Node, Tf, Vec2};

use crate::art::{self, Deco, TREE_TOP, tree_radius};
use crate::body::Moves;
use crate::common::*;
use crate::mesh::*;
use crate::world::{Piece, Set, TREE_AT, World};

/// The decorations' band on the tree (m above the ground).
pub const Y0: f32 = 1.0;
pub const Y1: f32 = 6.3;
/// The reach that maps onto the tree (torso lengths from the shoulders):
/// arm's length either side, waist to about head height.
pub const REACH_X: f32 = 1.05;
pub const REACH_LO: f32 = -0.85;
pub const REACH_HI: f32 = 0.7;
/// The box's pick-up spot in the reach (low, out to the side) and how
/// close the hand must be (TL).
pub const PICK_AT: Vec2 = Vec2::new(0.85, -0.72);
pub const PICK_R: f32 = 0.38;
const PICK_HOLD: f32 = 0.4;
/// Hold still this long (moving less than STILL TL) to hang it.
const PLACE_HOLD: f32 = 0.55;
const STILL: f32 = 0.09;
/// Gentle help (s).
const HELP_PICK: f32 = 12.0;
const HELP_PLACE: f32 = 11.0;
const HELP_STAR: f32 = 22.0;
/// Where the players stand (z) and their x (alone, two).
pub const STAND_Z: f32 = -5.4;
/// Decorations hung in a round at most (three stages of eight, two).
pub const ITEMS: usize = 24;

pub fn stand_x(side: usize, two: bool) -> f32 {
    if !two {
        0.0
    } else if side == 0 {
        -2.0
    } else {
        2.0
    }
}

/// Which way a side's box is (screen x sign): alone on the right; two:
/// each on their outside.
pub fn box_sign(side: usize, two: bool) -> f32 {
    if two && side == 0 { -1.0 } else { 1.0 }
}

/// The three stages' decorations.
pub fn deco_for(stage: usize, n: u32) -> Deco {
    match stage {
        0 => Deco::Lights,
        1 => Deco::Bauble(n),
        _ => match n % 3 {
            0 => Deco::Tinsel,
            1 => Deco::Cane,
            _ => Deco::Bell,
        },
    }
}

pub const STAGE_WORDS: [&str; 3] = [
    "Hang the fairy lights!",
    "Now the shiny baubles!",
    "Tinsel, candy canes and bells!",
];
pub const STAGE_DONE: [&str; 3] = [
    "The tree is starting to glow!",
    "So shiny!",
    "What a beautiful tree!",
];
pub const STAR_ASK: &str = "Hands up together to put the star on top!";

/// The camera: behind the decorators, the whole tree in view (a little
/// further back and higher for the finale).
pub fn camera(finale: bool) -> dadtainment_sdk::scene3d::Camera3 {
    let k = if finale { 1.0 } else { 0.0 };
    cam(
        Vec3::new(0.0, 2.6 + k * 0.4, -0.3 + k * 0.8),
        Vec3::new(0.0, 3.5 + k * 0.6, TREE_AT.z),
        56.0,
    )
}

/// A hand's reach (TL) to a point on the tree's front (local to the tree),
/// for a side.
pub fn reach_to_tree(hand: Vec2, side: usize, two: bool) -> Option<Vec3> {
    let ux = (hand.x / REACH_X).clamp(-1.0, 1.0);
    let u = if !two {
        ux
    } else if side == 0 {
        -0.5 + ux * 0.5
    } else {
        0.5 + ux * 0.5
    };
    let v = (hand.y - REACH_LO) / (REACH_HI - REACH_LO);
    if !(-0.08..=1.08).contains(&v) {
        return None;
    }
    let y = Y0 + v.clamp(0.0, 1.0) * (Y1 - Y0);
    let r = tree_radius(y);
    let x = u * r * 0.9;
    let zf = (r * r - x * x).max(0.0).sqrt() * 0.92 + 0.05;
    Some(Vec3::new(x, y, zf))
}

/// Whether a hand is over the box's spot.
pub fn at_box(hand: Vec2, side: usize, two: bool) -> bool {
    let spot = Vec2::new(PICK_AT.x * box_sign(side, two), PICK_AT.y);
    hand.distance(spot) < PICK_R
}

/// The hand that's doing something: the one held out or up (a resting
/// hand hangs low by the hip).
pub fn active_hand(hands: &[Option<Vec2>; 2]) -> Option<Vec2> {
    let score = |h: Vec2| h.y + h.x.abs() * 0.6;
    hands
        .iter()
        .flatten()
        .copied()
        .filter(|h| score(*h) > -0.62)
        .max_by(|a, b| score(*a).total_cmp(&score(*b)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// Waiting to pick up (since when).
    Empty,
    /// Holding a decoration.
    Holding(Deco),
}

#[derive(Clone, Debug)]
pub struct Side {
    pub on: bool,
    pub hold: Hold,
    pub since: f32,
    /// The cursor (smoothed hand) and where it maps.
    pub hand: Option<Vec2>,
    pub at_tree: Option<Vec3>,
    pub over_box: bool,
    dwell: f32,
    anchor: Vec2,
    pub hung: u32,
    pub arms_up_at: f32,
}

impl Side {
    fn new(on: bool) -> Side {
        Side {
            on,
            hold: Hold::Empty,
            since: 0.0,
            hand: None,
            at_tree: None,
            over_box: false,
            dwell: 0.0,
            anchor: Vec2::ZERO,
            hung: 0,
            arms_up_at: -10.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hung {
    pub deco: Deco,
    pub at: Vec3,
    /// Who hung it (a later "who hung what" picture).
    #[allow(dead_code)]
    pub side: usize,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Picked {
        side: usize,
        helped: bool,
    },
    Hung {
        side: usize,
        index: usize,
        helped: bool,
    },
    StageDone {
        stage: usize,
    },
    StageStart {
        stage: usize,
    },
    StarDown,
    StarUp,
    Lit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Decorating,
    /// The star floats in front, waiting for arms up (since when).
    Star(f32),
    /// The star rising (since when).
    Rising(f32),
    Done,
}

pub struct Sim {
    pub sides: [Side; 2],
    pub hung: Vec<Hung>,
    pub stage: usize,
    pub per_stage: u32,
    in_stage: u32,
    pub phase: Phase,
    pub t: f32,
    pub events: Vec<Ev>,
    /// Pause between stages (the glow-up moment).
    pause: f32,
}

/// Each side's input.
#[derive(Clone, Copy, Debug, Default)]
pub struct DecIn {
    pub hands: [Option<Vec2>; 2],
    pub arms_up: bool,
}

impl Sim {
    pub fn new(two: bool) -> Sim {
        let mut s = Sim {
            sides: [Side::new(true), Side::new(two)],
            hung: Vec::new(),
            stage: 0,
            per_stage: 0,
            in_stage: 0,
            phase: Phase::Decorating,
            t: 0.0,
            events: Vec::new(),
            pause: 0.0,
        };
        s.per_stage = s.stage_size();
        s
    }

    pub fn two(&self) -> bool {
        self.sides[1].on
    }

    fn stage_size(&self) -> u32 {
        if self.two() { 8 } else { 5 }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn total(&self) -> u32 {
        self.per_stage * 3
    }

    /// Someone joins or leaves (decorations stay where they hang).
    pub fn seat(&mut self, k: usize, on: bool) {
        if self.sides[k].on != on {
            self.sides[k] = Side::new(on);
            self.sides[k].since = self.t;
            // The stage's size follows the players, never below what's hung.
            self.per_stage = self.stage_size().max(self.in_stage + 1);
        }
    }

    /// How much of the tree's light is on: lit below this height.
    pub fn lit_height(&self) -> f32 {
        let lights = self.hung.iter().filter(|h| h.deco == Deco::Lights).count() as f32;
        let k = (lights / self.per_stage.max(1) as f32).min(1.0);
        let base = Y0 - 0.5 + k * (TREE_TOP - Y0) * 0.7;
        match self.stage {
            0 => base,
            1 => base.max(Y0 + (TREE_TOP - Y0) * 0.85),
            _ => TREE_TOP + 1.0,
        }
    }

    pub fn step(&mut self, dt: f32, ins: [DecIn; 2]) {
        self.events.clear();
        self.t += dt;
        let t = self.t;
        let two = self.two();
        match self.phase {
            Phase::Decorating => {
                if self.pause > 0.0 {
                    self.pause -= dt;
                    if self.pause <= 0.0 {
                        if self.stage >= 3 {
                            self.phase = Phase::Star(t);
                            self.events.push(Ev::StarDown);
                        } else {
                            self.events.push(Ev::StageStart { stage: self.stage });
                        }
                    }
                }
                for k in 0..2 {
                    if !self.sides[k].on {
                        continue;
                    }
                    self.side_step(k, ins[k], dt, two);
                }
            }
            Phase::Star(since) => {
                for k in 0..2 {
                    if ins[k].arms_up {
                        self.sides[k].arms_up_at = t;
                    }
                }
                let all = self
                    .sides
                    .iter()
                    .filter(|s| s.on)
                    .all(|s| t - s.arms_up_at < 1.0);
                if all || t - since > HELP_STAR {
                    self.phase = Phase::Rising(t);
                    self.events.push(Ev::StarUp);
                }
            }
            Phase::Rising(since) => {
                if t - since > 2.2 {
                    self.phase = Phase::Done;
                    self.events.push(Ev::Lit);
                }
            }
            Phase::Done => {}
        }
    }

    fn side_step(&mut self, k: usize, i: DecIn, dt: f32, two: bool) {
        let t = self.t;
        let stage = self.stage.min(2);
        let between = self.pause > 0.0 || self.stage >= 3;
        let s = &mut self.sides[k];
        // The cursor: the active hand, eased a little.
        let hand = active_hand(&i.hands);
        s.hand = match (hand, s.hand) {
            (Some(h), Some(p)) => Some(p + (h - p) * (1.0 - (-dt / 0.08).exp())),
            (h, _) => h,
        };
        s.over_box = s.hand.is_some_and(|h| at_box(h, k, two));
        s.at_tree = s
            .hand
            .filter(|_| !s.over_box)
            .and_then(|h| reach_to_tree(h, k, two));
        let moved = s.hand.map_or(1.0, |h| h.distance(s.anchor));
        if moved > STILL {
            s.anchor = s.hand.unwrap_or(Vec2::ZERO);
            s.dwell = 0.0;
        } else {
            s.dwell += dt;
        }
        if between {
            return;
        }
        // Enough of this stage taken already (the others are hanging the
        // last ones): wait for the next.
        let taken = self.in_stage
            + self
                .sides
                .iter()
                .filter(|x| x.on && matches!(x.hold, Hold::Holding(_)))
                .count() as u32;
        let s = &mut self.sides[k];
        match s.hold {
            Hold::Empty => {
                if taken >= self.per_stage {
                    s.since = t;
                    return;
                }
                let n = self.hung.len() as u32 + k as u32 * 7;
                if s.over_box && s.dwell >= PICK_HOLD {
                    s.hold = Hold::Holding(deco_for(stage, n));
                    s.since = t;
                    s.dwell = 0.0;
                    self.events.push(Ev::Picked {
                        side: k,
                        helped: false,
                    });
                } else if t - s.since > HELP_PICK {
                    s.hold = Hold::Holding(deco_for(stage, n));
                    s.since = t;
                    self.events.push(Ev::Picked {
                        side: k,
                        helped: true,
                    });
                }
            }
            Hold::Holding(deco) => {
                let place = if s.dwell >= PLACE_HOLD {
                    s.at_tree
                } else {
                    None
                };
                let helped = place.is_none() && t - s.since > HELP_PLACE;
                let spot = place.or_else(|| helped.then(|| self.free_spot(k, two)));
                if let Some(mut at) = spot {
                    // Not right on top of another.
                    for _ in 0..4 {
                        if self.hung.iter().any(|h| h.at.distance(at) < 0.32) {
                            at = self.nudge(at);
                        }
                    }
                    let s = &mut self.sides[k];
                    s.hold = Hold::Empty;
                    s.since = t;
                    s.hung += 1;
                    s.dwell = 0.0;
                    self.hung.push(Hung {
                        deco,
                        at,
                        side: k,
                        spin: (self.hung.len() as f32 * 2.4).sin() * 0.5,
                    });
                    self.in_stage += 1;
                    self.events.push(Ev::Hung {
                        side: k,
                        index: self.hung.len() - 1,
                        helped,
                    });
                    if self.in_stage >= self.per_stage {
                        self.events.push(Ev::StageDone { stage: self.stage });
                        self.stage += 1;
                        self.in_stage = 0;
                        self.pause = if self.stage >= 3 { 3.0 } else { 2.6 };
                    }
                }
            }
        }
    }

    /// A free spot on a side's part of the tree (gentle help).
    fn free_spot(&self, k: usize, two: bool) -> Vec3 {
        let mut best = (f32::MIN, Vec3::ZERO);
        for i in 0..24 {
            let u = (hash(i * 3 + self.hung.len() as u32 * 11) - 0.5) * 2.0;
            let v = hash(i * 5 + 1 + self.hung.len() as u32 * 7) * 0.9 + 0.05;
            let hand = Vec2::new(u * REACH_X, REACH_LO + v * (REACH_HI - REACH_LO));
            if let Some(p) = reach_to_tree(hand, k, two) {
                let d = self
                    .hung
                    .iter()
                    .map(|h| h.at.distance(p))
                    .fold(9.0, f32::min);
                if d > best.0 {
                    best = (d, p);
                }
            }
        }
        best.1
    }

    fn nudge(&self, at: Vec3) -> Vec3 {
        let y = (at.y + 0.35).min(Y1);
        let r = tree_radius(y);
        let x = at.x.clamp(-r * 0.9, r * 0.9);
        Vec3::new(x, y, (r * r - x * x).max(0.0).sqrt() * 0.92 + 0.05)
    }
}

/// A bot decorator (autoplay and the tests): reaches to the box, then to a
/// spot on its part of the tree, holds still, hangs it; arms up for the
/// star.
#[derive(Clone, Debug)]
pub struct Bot {
    rng: Rng,
    hand: Vec2,
    goal: Vec2,
    wait: f32,
    up_at: Option<f32>,
    /// How fast the hand moves (TL/s) and how long it dawdles (s).
    speed: f32,
    dawdle: (f32, f32),
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot {
            rng: Rng::new(seed),
            hand: Vec2::new(0.4, -1.0),
            goal: Vec2::new(0.4, -1.0),
            wait: 0.0,
            up_at: None,
            speed: 1.6,
            dawdle: (0.5, 1.6),
        }
    }

    /// A small child's pace: slower hands, looking about between.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn child(seed: u64) -> Bot {
        Bot {
            speed: 0.8,
            dawdle: (2.0, 4.5),
            ..Bot::new(seed)
        }
    }

    pub fn play(&mut self, sim: &Sim, k: usize, dt: f32) -> DecIn {
        let two = sim.two();
        let s = &sim.sides[k];
        let mut arms_up = false;
        match sim.phase {
            Phase::Star(since) => {
                let at = *self.up_at.get_or_insert(since + self.rng.range(1.0, 3.0));
                arms_up = sim.t >= at;
                self.goal = Vec2::new(0.3, -1.0);
            }
            _ => {
                self.up_at = None;
                if self.wait > 0.0 {
                    self.wait -= dt;
                } else {
                    let want = match s.hold {
                        Hold::Empty => Vec2::new(PICK_AT.x * box_sign(k, two), PICK_AT.y),
                        Hold::Holding(_) => {
                            if self
                                .goal
                                .distance(Vec2::new(PICK_AT.x * box_sign(k, two), PICK_AT.y))
                                < 0.5
                                || self.goal.y < -0.95
                            {
                                Vec2::new(
                                    self.rng.range(-0.9, 0.9),
                                    self.rng.range(REACH_LO + 0.1, REACH_HI - 0.05),
                                )
                            } else {
                                self.goal
                            }
                        }
                    };
                    if want != self.goal {
                        self.goal = want;
                        self.wait = self.rng.range(self.dawdle.0, self.dawdle.1);
                    }
                }
            }
        }
        // The hand moves to its goal at a child's pace.
        let d = self.goal - self.hand;
        let step = self.speed * dt;
        self.hand += if d.length() > step {
            d.normalize() * step
        } else {
            d
        };
        let jitter = Vec2::new(self.rng.gauss(0.005), self.rng.gauss(0.005));
        let hands = if box_sign(k, two) > 0.0 {
            [Some(Vec2::new(-0.35, -1.0)), Some(self.hand + jitter)]
        } else {
            [Some(self.hand + jitter), Some(Vec2::new(0.35, -1.0))]
        };
        DecIn { hands, arms_up }
    }
}

// ---- the stage ------------------------------------------------------------------

pub struct Stage {
    pub sim: Sim,
    pub slots: [Option<usize>; 2],
    items: Vec<Node>,
    held: [Node; 2],
    held_deco: [Option<Deco>; 2],
    cursors: [Node; 2],
    boxes: [Node; 2],
    deco_meshes: Vec<(Deco, dadtainment_sdk::MeshId)>,
    calls: Calls,
    prompt: Node,
    prompt_text: String,
    bots: [Bot; 2],
    reach: [BotHands; 2],
    star_y: f32,
    done_at: f32,
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn pieces() -> Vec<Piece> {
    // A third of each kind, all 24 of the pool hung, plus the two in hand.
    let kinds = [
        Deco::Lights,
        Deco::Bauble(0),
        Deco::Tinsel,
        Deco::Cane,
        Deco::Bell,
    ];
    let mean = kinds
        .iter()
        .map(|d| tris(&art::deco_mesh(*d)))
        .sum::<usize>()
        / kinds.len();
    vec![
        Piece {
            name: "decorations",
            set: Set::Decorating,
            centre: TREE_AT + Vec3::Y * 3.5,
            radius: 4.0,
            tris: mean * (ITEMS + 2),
        },
        Piece {
            name: "boxes",
            set: Set::Decorating,
            centre: TREE_AT + Vec3::new(0.0, 0.5, 3.0),
            radius: 5.0,
            tris: tris(&crate_mesh()) * 2,
        },
    ]
}

/// The decorations box: a wooden crate, things peeking out.
pub fn crate_mesh() -> Mesh3 {
    let wood = lin(0.55, 0.34, 0.18);
    let mut m = cube(Vec3::new(1.0, 0.5, 0.7), wood);
    for (k, y) in [(0, 0.12f32), (1, -0.1)] {
        add(
            &mut m,
            &cube(Vec3::new(1.02, 0.06, 0.72), shade(wood, 0.75)),
            at(0.0, y, 0.0),
        );
        let _ = k;
    }
    add(
        &mut m,
        &cube(Vec3::new(0.9, 0.04, 0.6), lin(0.15, 0.08, 0.05)),
        at(0.0, 0.24, 0.0),
    );
    for i in 0..5u32 {
        let d = if i % 2 == 0 {
            Deco::Bauble(i)
        } else {
            Deco::Bell
        };
        add(
            &mut m,
            &art::deco_mesh(d),
            at(-0.32 + i as f32 * 0.16, 0.28, (hash(i) - 0.5) * 0.3),
        );
    }
    add(
        &mut m,
        &cube(Vec3::new(0.08, 0.52, 0.72), lin(0.8, 0.08, 0.1)),
        Tf3::IDENTITY,
    );
    m
}

use dadtainment_sdk::shade;

impl Stage {
    pub fn spawn(ctx: &mut Ctx, w: &World) -> Stage {
        let kinds = [
            Deco::Lights,
            Deco::Bauble(0),
            Deco::Bauble(1),
            Deco::Bauble(2),
            Deco::Bauble(3),
            Deco::Bauble(4),
            Deco::Tinsel,
            Deco::Cane,
            Deco::Bell,
        ];
        let deco_meshes: Vec<_> = kinds
            .iter()
            .map(|d| (*d, ctx.mesh3d(&art::deco_mesh(*d))))
            .collect();
        let first = deco_meshes[0].1;
        let items = (0..ITEMS)
            .map(|_| {
                ctx.spawn3d_with(
                    Some(first),
                    Some(w.mats.gloss),
                    None,
                    Tf3::at(0.0, -50.0, 0.0),
                    op::NODEF_VISIBLE,
                    1,
                )
            })
            .collect();
        let held = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(first),
                Some(w.mats.gloss),
                None,
                Tf3::at(0.0, -50.0, 0.0),
                op::NODEF_VISIBLE,
                1,
            )
        });
        let glow = ball(Vec3::splat(0.13), 10, 7, Color::WHITE);
        let gm = ctx.mesh3d(&glow);
        let cursors = [0usize, 1].map(|k| {
            let mat = ctx.material3d(&Pbr::glow(PLAYER_COLORS[k], 3.0));
            ctx.spawn3d_with(
                Some(gm),
                Some(mat),
                None,
                Tf3::at(0.0, -50.0, 0.0),
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            )
        });
        let cm = ctx.mesh3d(&crate_mesh());
        let boxes = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(cm),
                Some(w.mats.gloss),
                None,
                Tf3::at(0.0, -50.0, 0.0),
                op::NODEF_DEFAULT,
                1,
            )
        });
        let calls = Calls::spawn(ctx, 5);
        let prompt = ctx.spawn_text("", 50.0, cream(), 5.0, None, Tf::at(0.0, -3000.0, z::HUD));
        let mut s = Stage {
            sim: Sim::new(false),
            slots: [None, None],
            items,
            held,
            held_deco: [None, None],
            cursors,
            boxes,
            deco_meshes,
            calls,
            prompt,
            prompt_text: String::new(),
            bots: [Bot::new(3), Bot::new(8)],
            star_y: TREE_TOP + 0.45,
            done_at: 0.0,
            reach: [BotHands::spawn(ctx), BotHands::spawn(ctx)],
        };
        s.show(ctx, false);
        s
    }

    fn mesh_of(&self, d: Deco) -> dadtainment_sdk::MeshId {
        let want = match d {
            Deco::Bauble(k) => Deco::Bauble(k % 5),
            other => other,
        };
        self.deco_meshes
            .iter()
            .find(|(k, _)| *k == want)
            .map_or(self.deco_meshes[0].1, |(_, m)| *m)
    }

    fn mat_of(w: &World, d: Deco) -> dadtainment_sdk::scene3d::MaterialId {
        match d {
            Deco::Bell | Deco::Tinsel => w.mats.gold,
            _ => w.mats.gloss,
        }
    }

    pub fn show(&mut self, ctx: &mut Ctx, on: bool) {
        for n in self
            .items
            .iter()
            .chain(self.held.iter())
            .chain(self.cursors.iter())
            .chain(self.boxes.iter())
        {
            ctx.set_visible(*n, on);
        }
        if !on {
            ctx.set_transform(self.prompt, Tf::at(0.0, -3000.0, z::HUD));
            self.calls.clear(ctx);
        }
    }

    pub fn start(&mut self, ctx: &mut Ctx, w: &mut World, slots: &[usize]) {
        self.slots = [slots.first().copied(), slots.get(1).copied()];
        self.sim = Sim::new(self.slots[1].is_some());
        self.bots = [Bot::new(3), Bot::new(8)];
        self.held_deco = [None, None];
        self.prompt_text.clear();
        for n in &self.items {
            ctx.set_transform3d(*n, Tf3::at(0.0, -50.0, 0.0));
        }
        self.show(ctx, true);
        w.tree_done(ctx, false);
        w.tree.star_shown = false;
        w.tree.lit = self.sim.lit_height();
        w.tree.on = 0.6;
        w.tree.pulse = 0.0;
        w.warmth = 0.0;
        self.star_y = TREE_TOP + 0.45;
        self.layout_boxes(ctx);
        self.set_prompt(ctx, STAGE_WORDS[0]);
    }

    fn layout_boxes(&self, ctx: &mut Ctx) {
        let two = self.sim.two();
        for k in 0..2 {
            if self.slots[k].is_some() {
                let x = stand_x(k, two) + box_sign(k, two) * 1.25;
                ctx.set_transform3d(
                    self.boxes[k],
                    Tf3 {
                        pos: Vec3::new(x, 0.25, STAND_Z - 0.6),
                        rot: Quat::from_rotation_y(box_sign(k, two) * -0.3),
                        scale: Vec3::ONE,
                    },
                );
                ctx.set_visible(self.boxes[k], true);
            } else {
                ctx.set_visible(self.boxes[k], false);
                ctx.set_transform3d(self.cursors[k], Tf3::at(0.0, -50.0, 0.0));
                ctx.set_transform3d(self.held[k], Tf3::at(0.0, -50.0, 0.0));
            }
        }
    }

    pub fn reseat(&mut self, ctx: &mut Ctx, slots: &[usize]) {
        let new = [slots.first().copied(), slots.get(1).copied()];
        for k in 0..2 {
            if new[k].is_some() != self.slots[k].is_some() {
                self.sim.seat(k, new[k].is_some());
            }
        }
        self.slots = new;
        self.layout_boxes(ctx);
    }

    pub fn place_avatars(&self, ctx: &mut Ctx) {
        let two = self.sim.two();
        for k in 0..2 {
            if let Some(slot) = self.slots[k] {
                ctx.avatar3d_place(
                    slot,
                    Vec3::new(stand_x(k, two), 0.0, STAND_Z),
                    Quat::IDENTITY,
                    1.0,
                    0.0,
                );
            }
        }
    }

    pub fn camera(&self) -> dadtainment_sdk::scene3d::Camera3 {
        camera(matches!(self.sim.phase, Phase::Rising(_) | Phase::Done))
    }

    fn set_prompt(&mut self, ctx: &mut Ctx, text: &str) {
        if self.prompt_text != text {
            self.prompt_text = text.to_string();
            ctx.set_text(self.prompt, text);
            let y = ctx.field().y * 0.5 - 70.0;
            ctx.set_transform(self.prompt, Tf::at(0.0, y, z::HUD));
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
        let mut ins = [DecIn::default(); 2];
        for k in 0..2 {
            let Some(slot) = self.slots[k] else { continue };
            ins[k] = if auto {
                self.bots[k].play(&self.sim, k, dt)
            } else {
                moves[slot].map_or(DecIn::default(), |m| DecIn {
                    hands: m.hands,
                    arms_up: m.arms_up,
                })
            };
            if auto {
                // (The desktop's simulated player shows the bot's reach.)
                let hands = if ins[k].arms_up {
                    [Some(Vec2::new(-0.55, 1.35)), Some(Vec2::new(0.55, 1.35))]
                } else {
                    ins[k].hands
                };
                self.reach[k].reach(ctx, slot, hands);
            }
        }
        self.sim.step(dt, ins);
        let t = self.sim.t;
        let field = ctx.field();
        let two = self.sim.two();
        for e in self.sim.events.clone() {
            match e {
                Ev::Picked { side, helped } => {
                    out.sound("pick.wav", 0.5);
                    if helped {
                        self.pop(ctx, side, "Here you go!", cream());
                    }
                }
                Ev::Hung { side, index, .. } => {
                    let h = self.sim.hung[index];
                    let n = self.items[index.min(self.items.len() - 1)];
                    ctx.set_mesh3d(n, Some(self.mesh_of(h.deco)), Some(Self::mat_of(w, h.deco)));
                    w.sparks
                        .burst(TREE_AT + h.at, 8, 1.4, 0.05, 0.8, index as u32 * 13 + 1);
                    out.sound(
                        if h.deco == Deco::Lights {
                            "lights.wav"
                        } else {
                            "ting.wav"
                        },
                        0.5,
                    );
                    let words = [
                        "Lovely!",
                        "Perfect spot!",
                        "Beautiful!",
                        "So pretty!",
                        "Sparkly!",
                    ];
                    self.pop(ctx, side, words[index % words.len()], gold());
                }
                Ev::StageDone { stage } => {
                    out.sound("glow.wav", 0.6);
                    // (Shown, not said: the next stage's words follow.)
                    for k in 0..6 {
                        let y = Y0 + k as f32 * 1.0;
                        w.sparks.burst(
                            TREE_AT + Vec3::new(0.0, y, tree_radius(y) * 0.8),
                            6,
                            1.6,
                            0.05,
                            1.0,
                            k * 31 + stage as u32,
                        );
                    }
                    self.calls.pop(
                        ctx,
                        STAGE_DONE[stage.min(2)],
                        Vec2::new(0.0, 200.0),
                        gold(),
                        1.1,
                        2.2,
                    );
                }
                Ev::StageStart { stage } => {
                    out.moment(STAGE_WORDS[stage.min(2)], false);
                    self.set_prompt(ctx, STAGE_WORDS[stage.min(2)]);
                }
                Ev::StarDown => {
                    out.key(STAR_ASK, false);
                    out.sound("shimmer.wav", 0.5);
                    w.tree.star_shown = true;
                    self.star_y = 3.0;
                    self.set_prompt(ctx, "Hands up together for the star!");
                }
                Ev::StarUp => {
                    out.sound("rise.wav", 0.6);
                    self.set_prompt(ctx, "");
                }
                Ev::Lit => {
                    out.sound("finale.wav", 0.8);
                    out.key("Hooray! The tree is lit!", true);
                    w.tree.pulse = 1.5;
                    w.more_snow(1.0);
                    w.warmth = 1.0;
                    for k in 0..10 {
                        let a = k as f32 * 0.63;
                        w.sparks.burst(
                            TREE_AT + Vec3::new(a.cos() * 0.6, TREE_TOP + 0.4, a.sin() * 0.6),
                            10,
                            3.0,
                            0.07,
                            1.4,
                            k * 7 + 3,
                        );
                    }
                    self.calls.pop(
                        ctx,
                        "What a beautiful tree!",
                        Vec2::new(0.0, 230.0),
                        gold(),
                        1.2,
                        3.0,
                    );
                    self.done_at = t;
                }
            }
        }
        // The star: floating low in front, then rising to the top.
        match self.sim.phase {
            Phase::Star(_) => {
                self.star_y = ease(self.star_y, 3.2 + (t * 1.5).sin() * 0.12, 0.6, dt);
                w.tree.star_y = self.star_y;
                w.tree.star_front = 3.2;
            }
            Phase::Rising(since) => {
                let u = smooth((t - since) / 2.2);
                w.tree.star_y = 3.2 + (TREE_TOP + 0.45 - 3.2) * u;
                w.tree.star_front = 3.2 * (1.0 - u);
                if (t * 8.0).fract() < dt * 8.0 {
                    w.sparks.burst(
                        TREE_AT + Vec3::new(0.0, w.tree.star_y, 0.5),
                        3,
                        1.0,
                        0.05,
                        0.6,
                        (t * 100.0) as u32,
                    );
                }
            }
            Phase::Done => {
                w.tree.star_y = TREE_TOP + 0.45;
                w.tree.star_front = 0.0;
            }
            Phase::Decorating => {}
        }
        let lit = self.sim.lit_height();
        w.tree.lit = ease(w.tree.lit, lit, 0.8, dt);
        w.tree.on = ease(
            w.tree.on,
            if self.sim.phase == Phase::Done {
                1.0
            } else {
                0.62
            },
            0.5,
            dt,
        );
        w.tree.pulse = (w.tree.pulse - dt * 0.6).max(0.0);
        self.draw(ctx, w, two, t, dt);
        let _ = field;
        self.sim.phase == Phase::Done && t - self.done_at > 5.0
    }

    fn pop(&mut self, ctx: &mut Ctx, side: usize, text: &str, color: Color) {
        let x = half_centre(ctx.field(), side, self.sim.two()) * 0.8;
        self.calls
            .pop(ctx, text, Vec2::new(x, -120.0), color, 0.85, 1.1);
    }

    fn draw(&mut self, ctx: &mut Ctx, w: &World, two: bool, t: f32, dt: f32) {
        for (i, h) in self.sim.hung.iter().enumerate() {
            if let Some(n) = self.items.get(i) {
                let face = Quat::from_rotation_y(h.spin + (h.at.x * 0.3));
                let sway = (t * 1.2 + i as f32).sin() * 0.04;
                ctx.set_transform3d(
                    *n,
                    Tf3 {
                        pos: TREE_AT + h.at,
                        rot: face * Quat::from_rotation_z(sway),
                        scale: Vec3::ONE,
                    },
                );
            }
        }
        for k in 0..2 {
            let s = &self.sim.sides[k];
            if self.slots[k].is_none() || !s.on {
                continue;
            }
            let box_at = Vec3::new(
                stand_x(k, two) + box_sign(k, two) * 1.25,
                0.95,
                STAND_Z - 0.6,
            );
            let cursor = if s.over_box {
                Some(box_at)
            } else {
                s.at_tree.map(|p| TREE_AT + p + Vec3::Z * 0.25)
            };
            let pulse = 1.0 + 0.15 * (t * 5.0).sin();
            match cursor.filter(|_| matches!(self.sim.phase, Phase::Decorating)) {
                Some(p) => ctx.set_transform3d(
                    self.cursors[k],
                    Tf3 {
                        pos: p,
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(pulse * (0.6 + 0.4 * (s.dwell_frac()))),
                    },
                ),
                None => ctx.set_transform3d(self.cursors[k], Tf3::at(0.0, -50.0, 0.0)),
            }
            // The decoration in hand hangs at the cursor (or waits, bobbing,
            // over the box).
            match s.hold {
                Hold::Holding(d) => {
                    if self.held_deco[k] != Some(d) {
                        self.held_deco[k] = Some(d);
                        ctx.set_mesh3d(
                            self.held[k],
                            Some(self.mesh_of(d)),
                            Some(Self::mat_of(w, d)),
                        );
                    }
                    let p = cursor.unwrap_or(box_at + Vec3::Y * 0.4) + Vec3::new(0.0, -0.22, 0.05);
                    ctx.set_transform3d(
                        self.held[k],
                        Tf3 {
                            pos: p,
                            rot: Quat::from_rotation_y((t * 1.3).sin() * 0.4),
                            scale: Vec3::splat(1.1),
                        },
                    );
                }
                Hold::Empty => {
                    let next = deco_for(
                        self.sim.stage.min(2),
                        self.sim.hung.len() as u32 + k as u32 * 7,
                    );
                    if self.held_deco[k] != Some(next) {
                        self.held_deco[k] = Some(next);
                        ctx.set_mesh3d(
                            self.held[k],
                            Some(self.mesh_of(next)),
                            Some(Self::mat_of(w, next)),
                        );
                    }
                    let shown = matches!(self.sim.phase, Phase::Decorating) && self.sim.stage < 3;
                    let p = if shown {
                        box_at + Vec3::Y * (0.35 + (t * 2.0 + k as f32).sin() * 0.06)
                    } else {
                        Vec3::new(0.0, -50.0, 0.0)
                    };
                    ctx.set_transform3d(
                        self.held[k],
                        Tf3 {
                            pos: p,
                            rot: Quat::from_rotation_y(t * 0.8),
                            scale: Vec3::ONE,
                        },
                    );
                }
            }
        }
        self.calls.update(ctx, dt);
    }

    pub fn summary(&self) -> (String, String) {
        let n = self.sim.hung.len();
        (
            "What a beautiful tree!".to_string(),
            format!("{n} decorations hung together"),
        )
    }

    pub fn celebrate(&mut self, ctx: &mut Ctx, w: &mut World, t: f32, dt: f32) {
        w.tree.on = 1.0;
        w.tree.lit = TREE_TOP + 1.0;
        if (t * 1.2).fract() < dt * 1.2 {
            let a = t * 2.3;
            let y = 1.5 + (t * 1.7).sin().abs() * 5.0;
            w.sparks.burst(
                TREE_AT + Vec3::new(a.cos() * tree_radius(y), y, a.sin().abs() * tree_radius(y)),
                6,
                1.5,
                0.05,
                1.0,
                (t * 90.0) as u32,
            );
        }
        self.calls.update(ctx, dt);
    }

    /// The tree as it ends (other mini-games show it decorated).
    pub fn leave(&mut self, ctx: &mut Ctx, w: &mut World) {
        self.show(ctx, false);
        w.tree_done(ctx, true);
        w.tree.star_shown = true;
        w.tree.star_y = TREE_TOP + 0.45;
        w.tree.star_front = 0.0;
        w.tree.lit = 99.0;
        w.tree.on = 1.0;
    }
}

impl Side {
    fn dwell_frac(&self) -> f32 {
        let need = match self.hold {
            Hold::Empty => PICK_HOLD,
            Hold::Holding(_) => PLACE_HOLD,
        };
        (self.dwell / need).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Reader;
    use dadtainment_sdk::gestures::Gesture;

    const DT: f32 = 1.0 / 30.0;

    fn run(two: bool, seed: u64) -> Sim {
        let mut sim = Sim::new(two);
        let mut bots = [Bot::new(seed), Bot::new(seed + 5)];
        while sim.phase != Phase::Done {
            let ins = [
                bots[0].play(&sim, 0, DT),
                if two {
                    bots[1].play(&sim, 1, DT)
                } else {
                    DecIn::default()
                },
            ];
            sim.step(DT, ins);
            assert!(sim.t < 400.0);
        }
        sim
    }

    #[test]
    fn bots_decorate_the_whole_tree_in_about_two_minutes() {
        for two in [false, true] {
            for seed in [1, 2] {
                let sim = run(two, seed);
                println!(
                    "{} decorator(s): {:.0} s, {} hung",
                    if two { 2 } else { 1 },
                    sim.t,
                    sim.hung.len()
                );
                assert_eq!(sim.hung.len() as u32, sim.total());
                assert!((35.0..=180.0).contains(&sim.t), "{}", sim.t);
                if two {
                    assert!(
                        sim.sides[0].hung >= 4 && sim.sides[1].hung >= 4,
                        "both decorate"
                    );
                }
            }
        }
    }

    #[test]
    fn everyone_reaches_their_own_part_of_the_tree() {
        // Two: Red's reach covers the left half, Blue's the right.
        for (side, sign) in [(0usize, -1.0f32), (1, 1.0)] {
            for hx in [-1.0f32, 0.0, 1.0] {
                for hy in [REACH_LO, 0.0, REACH_HI] {
                    let p = reach_to_tree(Vec2::new(hx, hy), side, true).unwrap();
                    assert!(p.x * sign >= -0.01, "side {side}: {p:?}");
                    assert!(p.y >= Y0 - 1e-3 && p.y <= Y1 + 1e-3);
                }
            }
        }
        // Waist to head height covers the whole band; nothing needs an arm
        // raised high (the top is the star, with both arms).
        assert!((reach_to_tree(Vec2::new(0.0, REACH_HI), 0, false).unwrap().y - Y1).abs() < 1e-3);
        assert!(REACH_HI < 0.8, "within a child's comfortable reach");
    }

    #[test]
    fn a_hand_resting_by_the_hip_does_nothing() {
        assert!(
            active_hand(&[Some(Vec2::new(-0.35, -1.0)), Some(Vec2::new(0.35, -1.0))]).is_none()
        );
        let mut sim = Sim::new(false);
        for _ in 0..(HELP_PICK * 0.9 / DT) as usize {
            sim.step(
                DT,
                [
                    DecIn {
                        hands: [Some(Vec2::new(-0.35, -1.0)), Some(Vec2::new(0.35, -1.0))],
                        arms_up: false,
                    },
                    DecIn::default(),
                ],
            );
        }
        assert_eq!(sim.sides[0].hold, Hold::Empty);
        assert!(sim.hung.is_empty());
    }

    #[test]
    fn help_comes_for_a_child_who_does_not_reach() {
        let mut sim = Sim::new(false);
        let mut t = 0.0;
        while sim.hung.is_empty() && t < 40.0 {
            sim.step(DT, [DecIn::default(), DecIn::default()]);
            t += DT;
        }
        assert!(
            !sim.hung.is_empty(),
            "a decoration comes to hand and hangs itself"
        );
    }

    #[test]
    fn the_star_waits_for_everyone_s_arms() {
        let mut sim = Sim::new(true);
        sim.stage = 3;
        sim.phase = Phase::Star(0.0);
        for _ in 0..60 {
            sim.step(
                DT,
                [
                    DecIn {
                        arms_up: true,
                        ..DecIn::default()
                    },
                    DecIn::default(),
                ],
            );
        }
        assert!(
            matches!(sim.phase, Phase::Star(_)),
            "one pair of arms is not everyone"
        );
        for _ in 0..10 {
            sim.step(
                DT,
                [
                    DecIn {
                        arms_up: true,
                        ..DecIn::default()
                    },
                    DecIn {
                        arms_up: true,
                        ..DecIn::default()
                    },
                ],
            );
        }
        assert!(matches!(sim.phase, Phase::Rising(_)));
    }

    #[test]
    fn noisy_reaching_picks_up_and_hangs() {
        // A child at the back of the room (a 40-50 px torso, 2-3 px of
        // jitter) reaches out low to the box, then up to the tree, through
        // the body reader.
        use crate::body::testkit::Poser;
        for (torso, jitter, seed) in [(40.0, 2.0, 1u64), (50.0, 3.0, 2), (90.0, 2.0, 3)] {
            let mut poser = Poser::new(seed, torso, jitter);
            let mut reader = Reader::new();
            reader.listen(&[Gesture::ArmsUp]);
            let mut sim = Sim::new(false);
            let rest = [Vec2::new(-0.35, -1.0), Vec2::new(0.35, -1.0)];
            let path = |t: f32| -> Vec2 {
                let lerp = |a: Vec2, b: Vec2, u: f32| a + (b - a) * smooth(u);
                let box_at = Vec2::new(0.85, -0.72);
                let tree_at = Vec2::new(0.3, 0.1);
                if t < 1.5 {
                    rest[1]
                } else if t < 2.2 {
                    lerp(rest[1], box_at, (t - 1.5) / 0.7)
                } else if t < 3.4 {
                    box_at
                } else if t < 4.2 {
                    lerp(box_at, tree_at, (t - 3.4) / 0.8)
                } else {
                    tree_at
                }
            };
            let (mut picked, mut hung) = (false, false);
            let mut t = 0.0;
            while t < 6.5 {
                let b = poser.pose([rest[0], path(t)], 0.0);
                let m = reader.read(Some(&b), DT);
                sim.step(
                    DT,
                    [
                        DecIn {
                            hands: m.hands,
                            arms_up: m.arms_up,
                        },
                        DecIn::default(),
                    ],
                );
                picked |= sim
                    .events
                    .iter()
                    .any(|e| matches!(e, Ev::Picked { helped: false, .. }));
                hung |= sim
                    .events
                    .iter()
                    .any(|e| matches!(e, Ev::Hung { helped: false, .. }));
                t += DT;
            }
            assert!(
                picked,
                "{torso} px, {jitter} px jitter: a hand held low at the side picks up from the box"
            );
            assert!(
                hung,
                "{torso} px, {jitter} px jitter: a hand held still on the tree hangs it"
            );
        }
    }

    #[test]
    fn a_small_child_s_pace_takes_two_to_three_minutes() {
        for two in [false, true] {
            let mut sim = Sim::new(two);
            let mut bots = [Bot::child(4), Bot::child(9)];
            while sim.phase != Phase::Done {
                let ins = [
                    bots[0].play(&sim, 0, DT),
                    if two {
                        bots[1].play(&sim, 1, DT)
                    } else {
                        DecIn::default()
                    },
                ];
                sim.step(DT, ins);
                assert!(sim.t < 400.0);
            }
            println!(
                "a small child's pace, {} decorator(s): {:.0} s",
                if two { 2 } else { 1 },
                sim.t
            );
            assert!((90.0..=200.0).contains(&sim.t), "{}", sim.t);
        }
    }
}
