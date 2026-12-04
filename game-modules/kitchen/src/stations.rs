//! What the stations share (the kit: moves, things in flight, the
//! announcer; the mesh library; each cook's lane), and the cutting board.
//! The stove, the baking and the grill have their own files.
//!
//! Every cook has a complete station of their own, right in front of where
//! they stand: one cook gets one, bigger, in the middle of the screen; two
//! get one each, in their own half. Nothing is shared that one could take
//! from the other. Nothing burns, spills or is lost: food waits until it's
//! flipped or turned, and every move helps.

use dadtainment_sdk::ui::{Announcer, gold, player_light, z};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Shape, Tf, Vec2};

use crate::art;
use crate::motion::{Motion, Move};
use crate::pieces::{self, Veg};

pub use crate::bake::{Bake, Step};
pub use crate::grill::Grill;
pub use crate::stove::Stove;

/// The stations' things standing on the counter, hob or grill (the pan,
/// plates, the bowl, the jug in its place): part of the stage, behind the
/// cooks (who are seen from behind, see-through, reaching in).
pub const Z_SET: f32 = z::STAGE + 3.0;
/// What the hands work with, over the cooks: food being cooked, things
/// held.
pub const Z_FOOD: f32 = 30.0;
pub const Z_TOOL: f32 = 36.0;
pub const Z_FLY: f32 = 38.0;

/// Something moving between two places by itself (served food, a puff of
/// flour, a dough ball dropping onto the tray).
#[derive(Clone, Copy)]
pub struct Flight {
    pub mesh: MeshId,
    pub from: Vec2,
    pub to: Vec2,
    pub dur: f32,
    /// Height of the arc on the way.
    pub arc: f32,
    pub scale: (f32, f32),
    pub rot: (f32, f32),
    pub z: f32,
    /// Seconds before it shows and sets off.
    pub delay: f32,
    /// Stays where it lands (a pancake on the stack), else goes.
    pub keep: bool,
    /// Moves at a steady pace (falling, rising), not eased.
    pub linear: bool,
}

impl Flight {
    pub fn new(mesh: MeshId, from: Vec2, to: Vec2, dur: f32) -> Flight {
        Flight {
            mesh,
            from,
            to,
            dur,
            arc: 0.0,
            scale: (1.0, 1.0),
            rot: (0.0, 0.0),
            z: Z_FLY,
            delay: 0.0,
            keep: false,
            linear: false,
        }
    }
}

struct Fly {
    node: Node,
    f: Flight,
    t: f32,
}

/// What the stations share: the moves, things in flight, the announcer.
pub struct Kit {
    pub motion: Motion,
    pub announcer: Announcer,
    flights: Vec<Fly>,
    seed: u32,
}

impl Kit {
    pub fn new() -> Self {
        Kit {
            motion: Motion::default(),
            announcer: Announcer::default(),
            flights: Vec::new(),
            seed: 12345,
        }
    }

    pub fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Sends something on its way (its node, for a kept one: its owner
    /// holds on to it).
    pub fn fly(&mut self, ctx: &mut Ctx, f: Flight) -> Node {
        let node = ctx.spawn_mesh(
            f.mesh,
            None,
            Tf::at_v(f.from, f.z).scaled(f.scale.0).rotated(f.rot.0),
        );
        if f.delay > 0.0 {
            ctx.set_visible(node, false);
        }
        self.flights.push(Fly {
            node,
            f,
            t: -f.delay,
        });
        node
    }

    /// Moves what's in flight (a kept one stays where it lands).
    pub fn step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.flights.retain_mut(|fl| {
            let before = fl.t;
            fl.t += dt;
            if fl.t < 0.0 {
                return true;
            }
            if before < 0.0 {
                ctx.set_visible(fl.node, true);
            }
            let f = &fl.f;
            let u = (fl.t / f.dur).clamp(0.0, 1.0);
            let e = if f.linear { u } else { u * u * (3.0 - 2.0 * u) };
            let pos =
                f.from.lerp(f.to, e) + Vec2::new(0.0, f.arc * (std::f32::consts::PI * u).sin());
            let s = f.scale.0 + (f.scale.1 - f.scale.0) * e;
            let r = f.rot.0 + (f.rot.1 - f.rot.0) * e;
            ctx.set_transform(fl.node, Tf::at_v(pos, f.z).scaled(s).rotated(r));
            if u >= 1.0 {
                if !f.keep {
                    ctx.despawn(fl.node);
                }
                false
            } else {
                true
            }
        });
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        for f in self.flights.drain(..) {
            ctx.despawn(f.node);
        }
        self.announcer.clear(ctx);
    }
}

/// The meshes, built once (the first time they're needed).
#[derive(Default)]
pub struct Library {
    meshes: Vec<(&'static str, MeshId)>,
}

impl Library {
    pub fn get(
        &mut self,
        ctx: &mut Ctx,
        key: &'static str,
        opaque: bool,
        make: impl FnOnce() -> Shape,
    ) -> MeshId {
        if let Some((_, m)) = self.meshes.iter().find(|(k, _)| *k == key) {
            return *m;
        }
        let m = ctx.mesh(&make(), opaque);
        self.meshes.push((key, m));
        m
    }

    fn veg(&mut self, ctx: &mut Ctx, v: Veg) -> MeshId {
        match v {
            Veg::Lettuce => self.get(ctx, "veg_lettuce", false, || v.whole()),
            Veg::Tomato => self.get(ctx, "veg_tomato", false, || v.whole()),
            Veg::Cucumber => self.get(ctx, "veg_cucumber", false, || v.whole()),
            Veg::Carrot => self.get(ctx, "veg_carrot", false, || v.whole()),
        }
    }

    fn slice(&mut self, ctx: &mut Ctx, v: Veg) -> MeshId {
        match v {
            Veg::Lettuce => self.get(ctx, "slice_lettuce", false, || v.slice(3)),
            Veg::Tomato => self.get(ctx, "slice_tomato", false, || v.slice(3)),
            Veg::Cucumber => self.get(ctx, "slice_cucumber", false, || v.slice(3)),
            Veg::Carrot => self.get(ctx, "slice_carrot", false, || v.slice(3)),
        }
    }

    /// A soft gold glow under food that's ready (unit size: scaled).
    pub fn glow(&mut self, ctx: &mut Ctx) -> MeshId {
        self.get(ctx, "ready_glow", false, || {
            let mut s = Shape::new();
            s.glow(
                Vec2::ZERO,
                Vec2::new(150.0, 75.0),
                Color::srgba(1.0, 0.85, 0.35, 0.55),
                Color::srgba(1.0, 0.7, 0.2, 0.0),
            );
            s
        })
    }

    /// A player's colour accent on their own station (a stripe, a ring:
    /// `make` gets the colour), one mesh per player.
    pub fn accent(
        &mut self,
        ctx: &mut Ctx,
        keys: [&'static str; 2],
        slot: usize,
        make: impl FnOnce(Color) -> Shape,
    ) -> MeshId {
        let c = dadtainment_sdk::ui::PLAYER_COLORS[slot % 2];
        self.get(ctx, keys[slot % 2], false, || make(c))
    }
}

/// A cook's station: whose it is, where its middle is and how big it's
/// drawn (one cook: one big station in the middle; two: one each, in
/// their own half).
#[derive(Clone, Copy, Debug)]
pub struct Lane {
    pub slot: usize,
    pub x: f32,
    pub k: f32,
}

impl Lane {
    /// A point of the station's own drawing, on screen.
    pub fn at(&self, local: Vec2) -> Vec2 {
        Vec2::new(self.x, 0.0) + local * self.k
    }

    /// A point on screen, in the station's own drawing.
    pub fn local(&self, world: Vec2) -> Vec2 {
        (world - Vec2::new(self.x, 0.0)) / self.k
    }
}

/// A bobbing word over a player's food ("FLIP!").
pub fn hint(ctx: &mut Ctx, nodes: &mut Vec<Node>, text: &str, slot: usize) -> Node {
    let n = ctx.spawn_text(
        text,
        58.0,
        player_light(slot),
        7.0,
        None,
        Tf::at(0.0, -2000.0, z::HUD),
    );
    ctx.set_visible(n, false);
    nodes.push(n);
    n
}

/// A line under a player's station saying what to do ("Hold over the pan
/// to pour!"), in their colour; hidden until shown.
pub fn prompt(ctx: &mut Ctx, nodes: &mut Vec<Node>, slot: usize) -> Node {
    let n = ctx.spawn_text(
        "",
        40.0,
        player_light(slot),
        6.0,
        None,
        Tf::at(0.0, -2000.0, z::HUD),
    );
    ctx.set_visible(n, false);
    nodes.push(n);
    n
}

/// The cook's hands and forearms over their work, solid in their colour
/// where their reach is (grab.rs `Reach`), while their whole body is drawn
/// faint (`Ctx::player_dim`): the body never covers the work, the hands
/// plainly do it. Under what they hold.
pub struct Arms {
    nodes: [Node; 2],
}

const Z_ARMS: f32 = 28.0;

impl Arms {
    pub fn spawn(ctx: &mut Ctx, lib: &mut Library, slot: usize, nodes: &mut Vec<Node>) -> Arms {
        let mesh = lib.accent(ctx, ["arm_0", "arm_1"], slot, |c| {
            let mut s = Shape::new();
            let sleeve = dadtainment_sdk::mix(c, Color::WHITE, 0.15);
            let skin = dadtainment_sdk::mix(c, Color::WHITE, 0.45);
            // The forearm back towards the shoulder (-x), the hand at the
            // origin: a mitten with a thumb.
            crate::paint::tube(
                &mut s,
                &[Vec2::new(-170.0, 0.0), Vec2::new(-26.0, 0.0)],
                6,
                |t| 40.0 - 8.0 * t,
                |_, side| crate::paint::cyl(sleeve, side, 0.3).with_alpha(0.92),
            );
            s.ellipse(
                Vec2::new(8.0, 0.0),
                Vec2::new(36.0, 28.0),
                skin.with_alpha(0.95),
            );
            s.ellipse(
                Vec2::new(-6.0, 26.0),
                Vec2::new(16.0, 10.0),
                skin.with_alpha(0.95),
            );
            for k in 0..3 {
                s.ellipse(
                    Vec2::new(38.0, -14.0 + 14.0 * k as f32),
                    Vec2::new(10.0, 7.0),
                    skin.with_alpha(0.95),
                );
            }
            s
        });
        let nodes_ = [0, 1].map(|_| {
            let n = ctx.spawn_mesh(mesh, None, Tf::at(0.0, -3000.0, Z_ARMS));
            ctx.set_visible(n, false);
            nodes.push(n);
            n
        });
        Arms { nodes: nodes_ }
    }

    /// Draws each hand where it reaches (station drawing; None: hidden),
    /// its forearm back towards its shoulder.
    pub fn show(
        &self,
        ctx: &mut Ctx,
        lane: &Lane,
        reach: &crate::grab::Reach,
        hands: [Option<Vec2>; 2],
    ) {
        for (h, node) in self.nodes.iter().enumerate() {
            match hands[h] {
                Some(p) => {
                    let d = p - reach.shoulder(h);
                    ctx.set_visible(*node, true);
                    ctx.set_transform(
                        *node,
                        Tf::at_v(lane.at(p), Z_ARMS)
                            .scaled(lane.k * 0.8)
                            .rotated(d.y.atan2(d.x)),
                    );
                }
                None => ctx.set_visible(*node, false),
            }
        }
    }
}

pub fn show_hint(ctx: &mut Ctx, node: Node, at: Vec2, on: bool) {
    ctx.set_visible(node, on);
    if on {
        let bob = (ctx.time() * 6.0).sin() * 10.0;
        let pulse = 1.0 + 0.06 * (ctx.time() * 9.0).sin();
        ctx.set_transform(
            node,
            Tf::at_v(at + Vec2::new(0.0, bob), z::HUD).scaled(pulse),
        );
    }
}

pub fn spawn(
    ctx: &mut Ctx,
    nodes: &mut Vec<Node>,
    mesh: MeshId,
    parent: Option<Node>,
    tf: Tf,
) -> Node {
    let n = ctx.spawn_mesh(mesh, parent, tf);
    nodes.push(n);
    n
}

pub fn despawn_all(ctx: &mut Ctx, nodes: &mut Vec<Node>) {
    for n in nodes.drain(..).rev() {
        ctx.despawn(n);
    }
}

/// A pulsing glow under something ready (or to pick up next).
pub fn pulse_glow(ctx: &mut Ctx, node: Node, at: Vec2, size: Vec2, z: f32) {
    let pulse = 1.0 + 0.08 * (ctx.time() * 8.0).sin();
    ctx.set_visible(node, true);
    ctx.set_transform(node, Tf::at_v(at, z).scaled_xy(size * pulse));
}

// ---- the board -------------------------------------------------------------

const CHOP_Y: f32 = -235.0;
const SALAD_BOWL: Vec2 = Vec2::new(0.0, 70.0);

struct ChopLane {
    lane: Lane,
    veg: Veg,
    /// How many have come to this cook's board (lettuce, tomato,
    /// cucumber, carrot, round again).
    next: usize,
    whole: Node,
    knife: Node,
    cuts: u32,
    since: f32,
    pile: Vec<Node>,
    refill: f32,
    hint: Node,
    heap: Node,
    count: u32,
}

pub struct Chop {
    lanes: Vec<ChopLane>,
    nodes: Vec<Node>,
    pub count: u32,
    goal: u32,
}

impl Chop {
    pub fn new(ctx: &mut Ctx, lib: &mut Library, lanes: &[Lane]) -> Self {
        let mut nodes = Vec::new();
        let set = lib.get(ctx, "chop_set", false, || art::kitchen(30.0, -430.0));
        spawn(ctx, &mut nodes, set, None, Tf::at(0.0, 0.0, z::STAGE));
        let board = lib.get(ctx, "board", false, art::board);
        let back = lib.get(ctx, "salad_back", false, pieces::salad_bowl_back);
        let heap_mesh = lib.get(ctx, "salad_heap", false, pieces::salad_heap);
        let front = lib.get(ctx, "salad_front", false, pieces::salad_bowl_front);
        let knife = lib.get(ctx, "knife", false, pieces::chopping_knife);
        let mut out = Chop {
            lanes: Vec::new(),
            nodes,
            count: 0,
            goal: 5 + 4 * lanes.len() as u32,
        };
        for &lane in lanes {
            let k = lane.k;
            // Each cook's own board, and their own salad bowl behind it.
            spawn(
                ctx,
                &mut out.nodes,
                board,
                None,
                Tf::at_v(lane.at(Vec2::ZERO), z::STAGE + 0.5).scaled(k),
            );
            let bowl = lane.at(SALAD_BOWL);
            spawn(
                ctx,
                &mut out.nodes,
                back,
                None,
                Tf::at_v(bowl, Z_SET).scaled(k),
            );
            let heap = spawn(
                ctx,
                &mut out.nodes,
                heap_mesh,
                None,
                Tf::at_v(bowl, Z_SET + 0.1).scaled(0.0),
            );
            spawn(
                ctx,
                &mut out.nodes,
                front,
                None,
                Tf::at_v(bowl, Z_SET + 0.2).scaled(k),
            );
            // (Every cook starts with a head of lettuce.)
            let veg = Veg::ALL[0];
            let m = lib.veg(ctx, veg);
            let whole = spawn(
                ctx,
                &mut out.nodes,
                m,
                None,
                Tf::at_v(lane.at(Vec2::new(0.0, CHOP_Y)), Z_FOOD).scaled(k),
            );
            let kn = spawn(
                ctx,
                &mut out.nodes,
                knife,
                None,
                Tf::at_v(lane.at(Vec2::new(0.0, CHOP_Y + 160.0)), Z_TOOL).scaled(k * 0.75),
            );
            let h = hint(ctx, &mut out.nodes, "CHOP!", lane.slot);
            out.lanes.push(ChopLane {
                lane,
                veg,
                next: 0,
                whole,
                knife: kn,
                cuts: 0,
                since: 10.0,
                pile: Vec::new(),
                refill: 0.0,
                hint: h,
                heap,
                count: 0,
            });
        }
        out
    }

    pub fn update(&mut self, ctx: &mut Ctx, kit: &mut Kit, lib: &mut Library, live: bool) {
        let dt = ctx.dt();
        let per_lane_goal = (self.goal as f32 / self.lanes.len().max(1) as f32).max(1.0);
        for i in 0..self.lanes.len() {
            let l = &mut self.lanes[i];
            let k = l.lane.k;
            l.since += dt;
            let len = l.veg.length() * k;
            let mid = l.lane.at(Vec2::new(0.0, CHOP_Y));
            let left = mid.x - len * 0.5;
            let frac = l.cuts as f32 / l.veg.slices() as f32;
            let width = len * (1.0 - 0.85 * frac);
            let cut_x = left + width;
            if l.refill > 0.0 {
                l.refill -= dt;
                if l.refill <= 0.0 {
                    let l = &mut self.lanes[i];
                    l.next += 1;
                    let veg = Veg::ALL[l.next % Veg::ALL.len()];
                    l.veg = veg;
                    l.cuts = 0;
                    let m = lib.veg(ctx, veg);
                    ctx.set_mesh(l.whole, m);
                    ctx.set_transform(l.whole, Tf::at_v(mid, Z_FOOD).scaled(k));
                    ctx.set_visible(l.whole, true);
                    ctx.sound("plop.wav", 0.4);
                }
                continue;
            }
            // The knife: hovering over the cut, down in a flash on a chop.
            let lift = if l.since < 0.07 {
                1.0 - l.since / 0.07
            } else if l.since < 0.3 {
                (l.since - 0.07) / 0.23
            } else {
                1.0
            };
            let bob = (ctx.time() * 2.0 + i as f32).sin() * 6.0 * lift;
            ctx.set_transform(
                l.knife,
                Tf::at(
                    cut_x + 40.0 * k,
                    mid.y + 6.0 * k + (150.0 * lift + bob) * k,
                    Z_TOOL,
                )
                .scaled(k * 0.75),
            );
            let slot = l.lane.slot;
            show_hint(
                ctx,
                l.hint,
                mid + Vec2::new(0.0, 300.0 * k),
                live && l.cuts == 0 && l.since > 2.0,
            );
            if !live || !kit.motion.did(ctx, slot, Move::Chop) {
                continue;
            }
            let l = &mut self.lanes[i];
            l.since = 0.0;
            l.cuts += 1;
            ctx.sound("chop.wav", 0.6);
            let frac = l.cuts as f32 / l.veg.slices() as f32;
            let width = len * (1.0 - 0.85 * frac);
            ctx.set_transform(
                l.whole,
                Tf::at(left + width * 0.5, mid.y, Z_FOOD)
                    .scaled_xy(Vec2::new(k * (1.0 - 0.85 * frac), k)),
            );
            let slice = lib.slice(ctx, l.veg);
            let n = l.pile.len() as f32;
            let at = Vec2::new(
                left + width + 34.0 * k + n * 16.0 * k,
                mid.y - 30.0 * k + (n * 1.7).sin() * 14.0 * k,
            );
            let s = ctx.spawn_mesh(slice, None, Tf::at_v(at, Z_FOOD + 0.2 + n * 0.01).scaled(k));
            let l = &mut self.lanes[i];
            l.pile.push(s);
            if l.cuts >= l.veg.slices() {
                // All chopped: into this cook's salad bowl.
                ctx.set_visible(l.whole, false);
                let pile: Vec<Node> = l.pile.drain(..).collect();
                l.refill = 0.9;
                let bowl = l.lane.at(SALAD_BOWL);
                for (j, node) in pile.into_iter().enumerate() {
                    ctx.despawn(node);
                    let from = Vec2::new(
                        left + width + 34.0 * k + j as f32 * 16.0 * k,
                        mid.y - 30.0 * k,
                    );
                    let to = bowl + Vec2::new((j as f32 - 2.0) * 30.0 * k, 10.0 * k);
                    kit.fly(
                        ctx,
                        Flight {
                            arc: 160.0 * k,
                            scale: (k, 0.7 * k),
                            ..Flight::new(slice, from, to, 0.55 + 0.05 * j as f32)
                        },
                    );
                }
                l.count += 1;
                let grow = 0.35 + 0.65 * (l.count as f32 / per_lane_goal).min(1.0);
                ctx.set_transform(l.heap, Tf::at_v(bowl, Z_SET + 0.1).scaled(grow * k));
                self.count += 1;
                ctx.sound("core:pop", 0.5);
                if self.count % 4 == 0 {
                    let words = ["Crunchy!", "Fresh!", "Yum!", "So colourful!"];
                    kit.announcer.say(
                        ctx,
                        words[(self.count / 4) as usize % 4],
                        gold(),
                        70.0,
                        330.0,
                        1.2,
                    );
                }
            }
        }
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        for l in &mut self.lanes {
            despawn_all(ctx, &mut l.pile);
        }
        despawn_all(ctx, &mut self.nodes);
    }
}
