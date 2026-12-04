//! Cookies, at each cook's own counter: the ingredients stand on the
//! counter round their bowl (flour, sugar, butter, eggs, milk, chocolate
//! chips). Pick each one up and hold it over the bowl: in it goes (the
//! flour puffs, the egg cracks, the chips sprinkle), and its picture on the
//! recipe card gets a tick. Then stir (big circles) until it's dough. Then
//! pick up the scoop, dip it in the bowl, and hold each scoop of dough over
//! a spot on the baking sheet. When everyone's sheet is full, into the
//! oven they go.
//!
//! The bowl and the sheet's spots are big, and things snap in once near.

use dadtainment_sdk::ui::{gold, z};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Shape, Tf, Vec2};

use crate::art;
use crate::grab::{self, BotHand, Hover, Reach, Ring};
use crate::pieces::{self, Ingredient, SCOOP_CUP, SHEET_SPOTS};
use crate::stations::{
    Arms, Flight, Kit, Lane, Library, Z_FLY, Z_SET, Z_TOOL, despawn_all, hint, pulse_glow,
    show_hint, spawn,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Add,
    Mix,
    Form,
    Oven,
    Done,
}

/// A cook's own part, before the oven.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Add,
    Mix,
    Scoop,
    /// Their sheet is full: waiting for the oven.
    Ready,
}

const ADD_SECS: f32 = 45.0;
const MIX_SECS: f32 = 22.0;
const SCOOP_SECS: f32 = 40.0;
const OVEN_SECS: f32 = 6.5;
/// Stirring needed (shoulder widths of hand travel).
const MIX_GOAL: f32 = 14.0;

// The station's own drawing (round the cook's middle).
const BOWL: Vec2 = Vec2::new(0.0, -120.0);
const BOWL_ASIDE: Vec2 = Vec2::new(-250.0, -112.0);
const BOWL_K: f32 = 0.62;
const SHEET_AT: Vec2 = Vec2::new(145.0, -100.0);
const SCOOP_REST: Vec2 = Vec2::new(0.0, 110.0);
const SCOOP_REST_ROT: f32 = 1.4;
const RECIPE: Vec2 = Vec2::new(0.0, 360.0);
/// Kind to small hands (every distance in the cook's own reach, grab.rs
/// `Reach`): picked up with a short hover over a big area (a ring fills),
/// put down with a shorter one over a bigger one; a scoop dipped anywhere
/// in the bowl comes out full at once; a ball of dough goes on the nearest
/// free spot within a generous reach.
const PICK_SECS: f32 = 0.35;
const PICK_R: f32 = 125.0;
const PUT_SECS: f32 = 0.15;
const BOWL_R: f32 = 230.0;
const DIP_R: f32 = 175.0;
const SPOT_R: f32 = 125.0;
const RECIPE_K: f32 = 0.6;
const METER: Vec2 = Vec2::new(0.0, -300.0);
/// Where each ingredient stands on the counter, round the bowl.
const ING_AT: [Vec2; 6] = [
    Vec2::new(-280.0, -15.0),
    Vec2::new(-290.0, 105.0),
    Vec2::new(-165.0, 140.0),
    Vec2::new(165.0, 140.0),
    Vec2::new(290.0, 105.0),
    Vec2::new(280.0, -15.0),
];
const ING_K: f32 = 0.82;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Thing {
    Rest,
    Hand(usize),
    In,
}

struct BakeLane {
    lane: Lane,
    reach: Reach,
    part: Part,
    t: f32,
    bowl: Node,
    layers: [Node; 6],
    batter: [Node; 3],
    spoon: Node,
    stage_shown: u32,
    things: [Thing; 6],
    nodes_ing: [Node; 6],
    ticks: [Node; 6],
    /// Ingredients' looks in the bowl, shown a moment after they go in.
    pending: Vec<(f32, usize)>,
    mixed: f32,
    stir_sound: f32,
    meter: Node,
    meter_fill: Node,
    sheet: Node,
    sheet_glow: Node,
    scoop: Node,
    scoop_state: Thing,
    scoop_left: bool,
    loaded: Node,
    has_dough: bool,
    spots: [bool; SHEET_SPOTS],
    balls: Vec<Node>,
    pick: Hover,
    put: Hover,
    ring: Ring,
    arms: Arms,
    hint: Node,
    bot: BotHand,
}

pub struct Bake {
    pub step: Step,
    t: f32,
    nodes: Vec<Node>,
    lanes: Vec<BakeLane>,
    oven: Vec<Node>,
    kitchen: Node,
    pub cookies: u32,
    meshes: Meshes,
}

#[derive(Clone, Copy)]
struct Meshes {
    ing: [MeshId; 6],
    scoop_r: MeshId,
    scoop_l: MeshId,
    dough: MeshId,
    puff: MeshId,
    chip: MeshId,
    shell_l: MeshId,
    shell_r: MeshId,
    yolk: MeshId,
    milk: MeshId,
    sugar: MeshId,
}

fn cup_off(hand: usize) -> Vec2 {
    if hand == 0 {
        Vec2::new(-SCOOP_CUP.x, SCOOP_CUP.y)
    } else {
        SCOOP_CUP
    }
}

fn falling(c: Color, width: f32, len: f32) -> Shape {
    let mut s = pieces::stream(c, width);
    s.transform(Vec2::ZERO, 0.0, Vec2::new(1.0, len));
    s
}

impl Bake {
    pub fn new(ctx: &mut Ctx, lib: &mut Library, lanes: &[Lane]) -> Self {
        let mut nodes = Vec::new();
        let set = lib.get(ctx, "counter_set", false, art::counter_scene);
        let kitchen = spawn(ctx, &mut nodes, set, None, Tf::at(0.0, 0.0, z::STAGE));
        let keys = ["ing_0", "ing_1", "ing_2", "ing_3", "ing_4", "ing_5"];
        let mut ing = [MeshId(0); 6];
        for (k, what) in Ingredient::ALL.into_iter().enumerate() {
            ing[k] = lib.get(ctx, keys[k], false, || what.art());
        }
        let meshes = Meshes {
            ing,
            scoop_r: lib.get(ctx, "scoop_r", false, || pieces::scoop(false)),
            scoop_l: lib.get(ctx, "scoop_l", false, || pieces::scoop(true)),
            dough: lib.get(ctx, "dough", false, pieces::dough_ball),
            puff: lib.get(ctx, "flour_puff", false, pieces::flour_puff),
            chip: lib.get(ctx, "falling_chip", false, pieces::falling_chip),
            shell_l: lib.get(ctx, "egg_half_l", false, || pieces::egg_half(false)),
            shell_r: lib.get(ctx, "egg_half_r", false, || pieces::egg_half(true)),
            yolk: lib.get(ctx, "yolk", false, pieces::yolk),
            milk: lib.get(ctx, "milk_stream", false, || {
                falling(Color::srgba(0.98, 0.98, 0.97, 0.95), 12.0, 120.0)
            }),
            sugar: lib.get(ctx, "sugar_stream", false, || {
                falling(Color::srgba(0.98, 0.98, 1.0, 0.85), 9.0, 120.0)
            }),
        };
        let back = lib.get(ctx, "mix_back", false, pieces::mixing_bowl_back);
        let front = lib.get(ctx, "mix_front", false, pieces::mixing_bowl_front);
        let spoon_m = lib.get(ctx, "spoon", false, pieces::spoon);
        let sheet_m = lib.get(ctx, "sheet", false, pieces::sheet);
        let strip_m = lib.get(ctx, "recipe_strip", false, pieces::recipe_strip);
        let tick_m = lib.get(ctx, "tick", false, pieces::tick);
        let glow = lib.glow(ctx);
        let meter_m = lib.get(ctx, "meter_small", false, || {
            let mut s = Shape::new();
            s.rounded_rect(
                Vec2::ZERO,
                Vec2::new(320.0, 30.0),
                15.0,
                Color::srgba(0.1, 0.06, 0.04, 0.6),
                Color::srgba(0.1, 0.06, 0.04, 0.6),
            );
            s
        });
        let fill_m = lib.get(ctx, "meter_fill", false, || {
            let mut s = Shape::new();
            s.rounded_rect(
                Vec2::new(0.5, 0.0),
                Vec2::new(1.0, 22.0),
                0.0,
                Color::srgb(1.0, 0.8, 0.35),
                Color::srgb(0.95, 0.6, 0.2),
            );
            s
        });
        let layer_keys = [
            "in_bowl_0",
            "in_bowl_1",
            "in_bowl_2",
            "in_bowl_3",
            "in_bowl_4",
            "in_bowl_5",
        ];
        let mut layer_m = [MeshId(0); 6];
        for (k, what) in Ingredient::ALL.into_iter().enumerate() {
            layer_m[k] = lib.get(ctx, layer_keys[k], false, || pieces::in_bowl(what));
        }
        let batter_keys = ["batter_1", "batter_2", "batter_3"];
        let mut batter_m = [MeshId(0); 3];
        for (s, key) in batter_keys.into_iter().enumerate() {
            batter_m[s] = lib.get(ctx, key, false, || pieces::batter(s as u32 + 1));
        }
        let mut out = Bake {
            step: Step::Add,
            t: 0.0,
            nodes,
            lanes: Vec::new(),
            oven: Vec::new(),
            kitchen,
            cookies: 0,
            meshes,
        };
        for &lane in lanes {
            let k = lane.k;
            let n = &mut out.nodes;
            let bowl = ctx.spawn_empty(None, Tf::at_v(lane.at(BOWL), Z_SET).scaled(k * BOWL_K));
            n.push(bowl);
            spawn(ctx, n, back, Some(bowl), Tf::IDENTITY);
            let layers = [0, 1, 2, 3, 4, 5].map(|i| {
                let node = spawn(
                    ctx,
                    n,
                    layer_m[i],
                    Some(bowl),
                    Tf::at(0.0, 0.0, 0.05 + 0.01 * i as f32),
                );
                ctx.set_visible(node, false);
                node
            });
            let batter = [0, 1, 2].map(|i| {
                let node = spawn(ctx, n, batter_m[i], Some(bowl), Tf::at(0.0, 0.0, 0.12));
                ctx.set_visible(node, false);
                node
            });
            let spoon = spawn(ctx, n, spoon_m, Some(bowl), Tf::at(0.0, 0.0, 0.3));
            ctx.set_visible(spoon, false);
            spawn(ctx, n, front, Some(bowl), Tf::at(0.0, 0.0, 0.2));
            let strip = spawn(
                ctx,
                n,
                strip_m,
                None,
                Tf::at_v(lane.at(RECIPE), z::HUD - 2.0).scaled(k * RECIPE_K),
            );
            let ticks = [0, 1, 2, 3, 4, 5].map(|i| {
                let node = spawn(
                    ctx,
                    n,
                    tick_m,
                    Some(strip),
                    Tf::at_v(pieces::recipe_at(i) + Vec2::new(30.0, 26.0), 0.2),
                );
                ctx.set_visible(node, false);
                node
            });
            let nodes_ing = [0, 1, 2, 3, 4, 5].map(|i| {
                spawn(
                    ctx,
                    n,
                    meshes.ing[i],
                    None,
                    Tf::at_v(lane.at(ING_AT[i]), Z_SET + 1.0).scaled(k * ING_K),
                )
            });
            let meter = spawn(
                ctx,
                n,
                meter_m,
                None,
                Tf::at_v(lane.at(METER), z::HUD - 1.0).scaled(k),
            );
            let meter_fill = spawn(
                ctx,
                n,
                fill_m,
                None,
                Tf::at_v(lane.at(METER - Vec2::new(150.0, 0.0)), z::HUD - 0.9)
                    .scaled_xy(Vec2::new(0.0, k)),
            );
            ctx.set_visible(meter, false);
            ctx.set_visible(meter_fill, false);
            let sheet_glow = spawn(ctx, n, glow, None, Tf::at(0.0, -3000.0, Z_SET - 2.5));
            ctx.set_visible(sheet_glow, false);
            let sheet = spawn(
                ctx,
                n,
                sheet_m,
                None,
                Tf::at_v(lane.at(SHEET_AT), Z_SET - 2.0).scaled(k),
            );
            ctx.set_visible(sheet, false);
            let scoop = spawn(
                ctx,
                n,
                meshes.scoop_r,
                None,
                Tf::at_v(lane.at(SCOOP_REST), Z_SET + 1.0)
                    .scaled(k)
                    .rotated(SCOOP_REST_ROT),
            );
            ctx.set_visible(scoop, false);
            let loaded = spawn(
                ctx,
                n,
                meshes.dough,
                None,
                Tf::at(0.0, -3000.0, Z_TOOL + 0.5).scaled(k * 0.55),
            );
            ctx.set_visible(loaded, false);
            let ring = Ring::spawn(ctx, lib, lane.slot, n);
            let arms = Arms::spawn(ctx, lib, lane.slot, n);
            let h = hint(ctx, n, "FILL THE BOWL!", lane.slot);
            let bot = BotHand::spawn(ctx, n, lane.x);
            out.lanes.push(BakeLane {
                lane,
                reach: Reach::default(),
                part: Part::Add,
                t: 0.0,
                bowl,
                layers,
                batter,
                spoon,
                stage_shown: 99,
                things: [Thing::Rest; 6],
                nodes_ing,
                ticks,
                pending: Vec::new(),
                mixed: 0.0,
                stir_sound: 0.0,
                meter,
                meter_fill,
                sheet,
                sheet_glow,
                scoop,
                scoop_state: Thing::Rest,
                scoop_left: false,
                loaded,
                has_dough: false,
                spots: [false; SHEET_SPOTS],
                balls: Vec::new(),
                pick: Hover::default(),
                put: Hover::default(),
                ring,
                arms,
                hint: h,
                bot,
            });
        }
        out
    }

    pub fn update(&mut self, ctx: &mut Ctx, kit: &mut Kit, lib: &mut Library, live: bool) {
        let dt = ctx.dt();
        self.t += dt;
        if !live {
            if !matches!(self.step, Step::Oven | Step::Done) {
                for l in &self.lanes {
                    l.ring.show(ctx, None);
                    ctx.set_visible(l.hint, false);
                }
            }
            return;
        }
        match self.step {
            Step::Add | Step::Mix | Step::Form => {
                let m = self.meshes;
                for l in &mut self.lanes {
                    if l.update(ctx, kit, &m) {
                        self.cookies += 1;
                    }
                }
                // Steps for the HUD: the slowest cook's.
                self.step = if self.lanes.iter().any(|l| l.part == Part::Add) {
                    Step::Add
                } else if self.lanes.iter().any(|l| l.part == Part::Mix) {
                    Step::Mix
                } else {
                    Step::Form
                };
                let ready = self.lanes.iter().all(|l| l.part == Part::Ready);
                let since = self
                    .lanes
                    .iter()
                    .map(|l| if l.part == Part::Ready { l.t } else { 0.0 })
                    .fold(f32::MAX, f32::min);
                if ready && since > 1.2 {
                    self.into_oven(ctx, kit, lib);
                }
            }
            Step::Oven => {
                let per_row = (self.cookies as usize).div_ceil(2).max(1);
                if self.t > 3.0 && self.t - dt <= 3.0 {
                    let m = lib.get(ctx, "cookie_baked", false, || {
                        pieces::oven_cookie(Vec2::new(52.0, 21.0), 7, true)
                    });
                    for (i, n) in self.oven.iter().enumerate() {
                        ctx.set_mesh(*n, m);
                        let (c, r) = art::oven_cookie_spot(i, per_row);
                        ctx.set_transform(
                            *n,
                            Tf::at_v(c, Z_SET + 1.0).scaled_xy(r / Vec2::new(52.0, 21.0) * 1.06),
                        );
                    }
                }
                if self.t > 4.6 && self.t - dt <= 4.6 {
                    ctx.sound("ding.wav", 0.7);
                    kit.announcer
                        .say(ctx, "Cookies are ready!", gold(), 96.0, 330.0, 2.0);
                }
                if self.t > OVEN_SECS {
                    self.step = Step::Done;
                }
            }
            Step::Done => {}
        }
    }

    fn into_oven(&mut self, ctx: &mut Ctx, kit: &mut Kit, lib: &mut Library) {
        self.step = Step::Oven;
        self.t = 0.0;
        kit.clear(ctx);
        ctx.set_visible(self.kitchen, false);
        for l in &mut self.lanes {
            despawn_all(ctx, &mut l.balls);
        }
        // Everything on the counters goes; the oven fills the screen.
        let keep = self.kitchen;
        for n in self
            .nodes
            .drain(..)
            .filter(|&n| n != keep)
            .collect::<Vec<_>>()
        {
            ctx.despawn(n);
        }
        self.nodes.push(keep);
        let oven = lib.get(ctx, "oven_set", false, || art::oven_scene(false));
        self.nodes
            .push(ctx.spawn_mesh(oven, None, Tf::at(0.0, 0.0, z::STAGE + 0.5)));
        let glass = lib.get(ctx, "oven_glass", false, art::oven_glass);
        self.nodes
            .push(ctx.spawn_mesh(glass, None, Tf::at(0.0, 0.0, Z_SET + 3.0)));
        let dough = lib.get(ctx, "cookie_dough", false, || {
            pieces::oven_cookie(Vec2::new(52.0, 21.0), 7, false)
        });
        let per_row = (self.cookies as usize).div_ceil(2).max(1);
        for i in 0..self.cookies as usize {
            let (c, r) = art::oven_cookie_spot(i, per_row);
            self.oven.push(ctx.spawn_mesh(
                dough,
                None,
                Tf::at_v(c, Z_SET + 1.0).scaled_xy(r / Vec2::new(52.0, 21.0)),
            ));
        }
        kit.announcer
            .say(ctx, "Into the oven!", gold(), 90.0, 330.0, 1.6);
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        for l in &mut self.lanes {
            despawn_all(ctx, &mut l.balls);
        }
        despawn_all(ctx, &mut self.oven);
        despawn_all(ctx, &mut self.nodes);
    }
}

impl BakeLane {
    fn w(&self, p: Vec2) -> Vec2 {
        self.lane.at(p)
    }

    /// Where the cook's hands reach (from their own body: grab.rs
    /// `Reach`), in the station's own drawing.
    fn hands(&mut self, kit: &Kit, dt: f32) -> [Option<Vec2>; 2] {
        let raw = [0, 1].map(|h| {
            kit.motion
                .hand(self.lane.slot, h)
                .map(|p| self.lane.local(p))
        });
        self.reach.hands(raw, dt)
    }

    fn holding(&self, hand: usize) -> bool {
        self.things.contains(&Thing::Hand(hand)) || self.scoop_state == Thing::Hand(hand)
    }

    fn show_batter(&mut self, ctx: &mut Ctx, stage: u32) {
        if stage != self.stage_shown {
            for (k, n) in self.batter.iter().enumerate() {
                ctx.set_visible(*n, k as u32 + 1 == stage);
            }
            self.stage_shown = stage;
        }
    }

    fn set_part(&mut self, ctx: &mut Ctx, part: Part) {
        self.part = part;
        self.t = 0.0;
        self.pick.reset();
        self.put.reset();
        let text = match part {
            Part::Add => "FILL THE BOWL!",
            Part::Mix => "STIR!",
            Part::Scoop => "SCOOP!",
            Part::Ready => "READY!",
        };
        ctx.set_text(self.hint, text);
    }

    /// One frame of this cook's baking. True when a ball of dough went on
    /// their sheet.
    fn update(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes) -> bool {
        let dt = ctx.dt();
        let k = self.lane.k;
        let slot = self.lane.slot;
        self.t += dt;
        self.reach.track(ctx.player(slot), &self.lane);
        let hands = self.hands(kit, dt);
        self.arms.show(ctx, &self.lane, &self.reach, hands);
        let mut ring: Option<(Vec2, f32, f32)> = None;
        let mut bot: Option<(Vec2, Option<usize>)> = None;
        let mut placed = false;
        // What went in shows in the bowl a moment later (as it lands).
        let now = ctx.time();
        let mut i = 0;
        while i < self.pending.len() {
            if now >= self.pending[i].0 {
                let (_, what) = self.pending.remove(i);
                if self.part == Part::Add {
                    ctx.set_visible(self.layers[what], true);
                }
            } else {
                i += 1;
            }
        }
        let free = [0, 1].map(|h| if self.holding(h) { None } else { hands[h] });
        match self.part {
            Part::Add => {
                // Picking one up.
                let targets: Vec<(usize, Vec2)> = (0..6)
                    .filter(|&i| self.things[i] == Thing::Rest)
                    .map(|i| (i, ING_AT[i]))
                    .collect();
                let hits = grab::hits(free, &targets, PICK_R);
                if let Some((what, hand)) = self.pick.step(dt, PICK_SECS, &hits) {
                    self.things[what] = Thing::Hand(hand);
                    ctx.sound("core:catch", 0.4);
                }
                if let Some((what, p)) = self.pick.progress(PICK_SECS) {
                    ring = Some((self.w(ING_AT[what]), 95.0 * k, p));
                }
                // Carrying it, and into the bowl.
                let mut dropped = None;
                for what in 0..6 {
                    if let Thing::Hand(h) = self.things[what] {
                        match hands[h] {
                            Some(p) => {
                                ctx.set_transform(
                                    self.nodes_ing[what],
                                    Tf::at_v(self.w(p), Z_TOOL).scaled(k * ING_K),
                                );
                                let mouth = BOWL + Vec2::new(0.0, 60.0);
                                let on = grab::hits([Some(p), None], &[(0, mouth)], BOWL_R);
                                if self.put.step(dt, PUT_SECS, &on).is_some() {
                                    dropped = Some((what, p));
                                } else if let Some((_, pr)) = self.put.progress(PUT_SECS) {
                                    ring =
                                        Some((self.w(BOWL + Vec2::new(0.0, 60.0)), 120.0 * k, pr));
                                }
                                if ctx.autoplay() {
                                    bot = Some((mouth + Vec2::new(0.0, 30.0), Some(h)));
                                }
                            }
                            None => dropped = Some((what, ING_AT[what])),
                        }
                    }
                }
                if let Some((what, from)) = dropped {
                    self.put_in(ctx, kit, m, what, from);
                }
                if ctx.autoplay() && bot.is_none() {
                    if let Some(i) = (0..6).find(|&i| self.things[i] == Thing::Rest) {
                        bot = Some((ING_AT[i], None));
                    }
                }
                let all = self.things.iter().all(|t| *t == Thing::In);
                if !all && self.t > ADD_SECS {
                    // The rest goes in by itself.
                    for what in 0..6 {
                        if self.things[what] != Thing::In {
                            self.put_in(ctx, kit, m, what, ING_AT[what]);
                        }
                    }
                }
                if self.things.iter().all(|t| *t == Thing::In) && self.pending.is_empty() {
                    self.set_part(ctx, Part::Mix);
                    kit.announcer
                        .say(ctx, "Everything's in!", gold(), 80.0, 200.0, 1.4);
                    for l in self.layers {
                        ctx.set_visible(l, false);
                    }
                    self.show_batter(ctx, 1);
                    ctx.set_visible(self.spoon, true);
                    ctx.set_visible(self.meter, true);
                    ctx.set_visible(self.meter_fill, true);
                }
            }
            Part::Mix => {
                let stir = kit.motion.stirred(ctx, slot);
                self.mixed += stir;
                self.stir_sound += stir;
                if self.stir_sound > 3.0 {
                    self.stir_sound = 0.0;
                    ctx.sound("stir.wav", 0.4);
                }
                let f = (self.mixed / MIX_GOAL).min(1.0);
                ctx.set_transform(
                    self.meter_fill,
                    Tf::at_v(self.w(METER - Vec2::new(150.0, 0.0)), z::HUD - 0.9)
                        .scaled_xy(Vec2::new(300.0 * f * k, k)),
                );
                self.show_batter(
                    ctx,
                    if f < 0.45 {
                        1
                    } else if f < 0.9 {
                        2
                    } else {
                        3
                    },
                );
                let a = self.mixed * 0.9;
                let r = Vec2::new(150.0, 40.0);
                ctx.set_transform(
                    self.spoon,
                    Tf::at(a.cos() * r.x, a.sin() * r.y + 10.0, 0.3).rotated(0.25 * a.sin()),
                );
                if f >= 1.0 || self.t > MIX_SECS {
                    self.show_batter(ctx, 3);
                    self.set_part(ctx, Part::Scoop);
                    ctx.set_visible(self.spoon, false);
                    ctx.set_visible(self.meter, false);
                    ctx.set_visible(self.meter_fill, false);
                    ctx.set_visible(self.sheet, true);
                    ctx.set_visible(self.scoop, true);
                    kit.announcer
                        .say(ctx, "Cookie dough!", gold(), 80.0, 200.0, 1.4);
                    ctx.sound("ding.wav", 0.4);
                }
            }
            Part::Scoop => {
                // The bowl slides aside for the sheet.
                let u = (self.t / 0.6).min(1.0);
                let e = u * u * (3.0 - 2.0 * u);
                ctx.set_transform(
                    self.bowl,
                    Tf::at_v(self.w(BOWL.lerp(BOWL_ASIDE, e)), Z_SET)
                        .scaled(k * BOWL_K * (1.0 - 0.12 * e)),
                );
                if u < 1.0 {
                    return false;
                }
                let spot_at = |i: usize| SHEET_AT + pieces::sheet_spot(i).0;
                match self.scoop_state {
                    Thing::Rest => {
                        // The scoop jumps into a hand that's seen (the
                        // one nearer the bowl); else hover over it.
                        let near = (0..2)
                            .filter_map(|h| free[h].map(|p| (h, p.distance(BOWL_ASIDE))))
                            .min_by(|a, b| a.1.total_cmp(&b.1));
                        let hits = grab::hits(free, &[(0, SCOOP_REST)], PICK_R);
                        let got = near
                            .map(|n| n.0)
                            .or_else(|| self.pick.step(dt, PICK_SECS, &hits).map(|g| g.1));
                        if let Some(hand) = got {
                            self.scoop_state = Thing::Hand(hand);
                            self.scoop_left = hand == 0;
                            ctx.set_mesh(
                                self.scoop,
                                if self.scoop_left {
                                    m.scoop_l
                                } else {
                                    m.scoop_r
                                },
                            );
                            ctx.sound("core:catch", 0.4);
                        } else if let Some((_, p)) = self.pick.progress(PICK_SECS) {
                            ring = Some((self.w(SCOOP_REST), 80.0 * k, p));
                        }
                        bot = Some((SCOOP_REST, None));
                    }
                    Thing::Hand(h) => match hands[h] {
                        Some(grip) => {
                            let cup = grip + cup_off(h);
                            ctx.set_transform(self.scoop, Tf::at_v(self.w(grip), Z_TOOL).scaled(k));
                            if self.has_dough {
                                ctx.set_transform(
                                    self.loaded,
                                    Tf::at_v(self.w(cup + Vec2::new(0.0, 12.0)), Z_TOOL + 0.5)
                                        .scaled(k * 0.55),
                                );
                                // Over a free spot: it drops on.
                                let targets: Vec<(usize, Vec2)> = (0..SHEET_SPOTS)
                                    .filter(|&i| !self.spots[i])
                                    .map(|i| (i, spot_at(i)))
                                    .collect();
                                let on = grab::hits([Some(cup), None], &targets, SPOT_R);
                                if let Some((spot, _)) = self.put.step(dt, PUT_SECS, &on) {
                                    self.drop_ball(ctx, kit, m, cup, spot);
                                    placed = true;
                                } else if let Some((spot, p)) = self.put.progress(PUT_SECS) {
                                    ring = Some((self.w(spot_at(spot)), 70.0 * k, p));
                                }
                                if let Some(&(spot, at)) = targets.first() {
                                    let _ = spot;
                                    bot = Some((at - cup_off(h) + Vec2::new(0.0, 10.0), Some(h)));
                                }
                            } else {
                                // Dipped anywhere in the bowl: a scoop of
                                // dough, at once.
                                let inside = BOWL_ASIDE + Vec2::new(0.0, 6.0);
                                if cup.distance(inside) < DIP_R {
                                    self.has_dough = true;
                                    self.put.reset();
                                    ctx.set_visible(self.loaded, true);
                                    ctx.sound("plop.wav", 0.35);
                                }
                                bot = Some((inside - cup_off(h), Some(h)));
                            }
                        }
                        None => {
                            self.scoop_state = Thing::Rest;
                            ctx.set_mesh(self.scoop, m.scoop_r);
                            ctx.set_transform(
                                self.scoop,
                                Tf::at_v(self.w(SCOOP_REST), Z_SET + 1.0)
                                    .scaled(k)
                                    .rotated(SCOOP_REST_ROT),
                            );
                        }
                    },
                    Thing::In => {}
                }
                let full = self.spots.iter().all(|s| *s);
                if !full && self.t > SCOOP_SECS {
                    // The rest of the dough goes on by itself.
                    for spot in 0..SHEET_SPOTS {
                        if !self.spots[spot] {
                            self.drop_ball(ctx, kit, m, BOWL_ASIDE + Vec2::new(0.0, 60.0), spot);
                            placed = true;
                            break;
                        }
                    }
                }
                if self.spots.iter().all(|s| *s) {
                    self.set_part(ctx, Part::Ready);
                    ctx.set_visible(self.scoop, false);
                    ctx.set_visible(self.loaded, false);
                    ctx.sound("ding.wav", 0.4);
                }
            }
            Part::Ready => {
                pulse_glow(
                    ctx,
                    self.sheet_glow,
                    self.w(SHEET_AT),
                    Vec2::new(1.6, 1.4) * k,
                    Z_SET - 2.5,
                );
            }
        }
        let hint_on = match self.part {
            Part::Ready => true,
            _ => self.t < 4.0,
        };
        let hint_at = match self.part {
            Part::Ready => SHEET_AT + Vec2::new(0.0, 170.0),
            _ => Vec2::new(0.0, 330.0),
        };
        show_hint(ctx, self.hint, self.w(hint_at), hint_on);
        self.ring.show(ctx, ring);
        match bot {
            // (The bot's hand goes where its own reach takes it there.)
            Some((p, h)) => self
                .bot
                .reach(ctx, slot, self.w(self.reach.unassist(p)), h, None),
            None => self.bot.idle(ctx),
        }
        placed
    }

    /// Into the bowl it goes, the way that thing goes in.
    fn put_in(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, what: usize, from: Vec2) {
        let k = self.lane.k;
        self.things[what] = Thing::In;
        self.put.reset();
        ctx.set_visible(self.nodes_ing[what], false);
        ctx.set_visible(self.ticks[what], true);
        let top = BOWL + Vec2::new(0.0, 130.0);
        let tip = if from.x > BOWL.x { 1.3 } else { -1.3 };
        // Over the bowl, tipped in, and down.
        kit.fly(
            ctx,
            Flight {
                scale: (k * ING_K, k * ING_K),
                rot: (0.0, tip),
                ..Flight::new(m.ing[what], self.w(from), self.w(top), 0.3)
            },
        );
        kit.fly(
            ctx,
            Flight {
                scale: (k * ING_K, k * 0.25),
                rot: (tip, tip),
                delay: 0.3,
                ..Flight::new(
                    m.ing[what],
                    self.w(top),
                    self.w(BOWL + Vec2::new(0.0, 30.0)),
                    0.3,
                )
            },
        );
        let mouth = self.w(BOWL + Vec2::new(0.0, 40.0));
        let pour_from = self.w(top + Vec2::new(0.0, -10.0));
        let in_at = 0.65;
        match Ingredient::ALL[what] {
            Ingredient::Flour => {
                for (j, (dx, rise)) in [(-70.0, 130.0), (0.0, 170.0), (70.0, 120.0)]
                    .into_iter()
                    .enumerate()
                {
                    kit.fly(
                        ctx,
                        Flight {
                            scale: (0.3 * k, 1.3 * k),
                            delay: 0.45 + 0.08 * j as f32,
                            z: Z_FLY + 1.0,
                            linear: true,
                            ..Flight::new(m.puff, mouth, mouth + Vec2::new(dx, rise) * k, 0.9)
                        },
                    );
                }
                ctx.sound("pour.wav", 0.5);
            }
            Ingredient::Sugar => {
                kit.fly(
                    ctx,
                    Flight {
                        scale: (k, k),
                        delay: 0.35,
                        ..Flight::new(m.sugar, pour_from, pour_from, 0.5)
                    },
                );
                ctx.sound("pour.wav", 0.5);
            }
            Ingredient::Milk => {
                kit.fly(
                    ctx,
                    Flight {
                        scale: (k, k),
                        delay: 0.35,
                        ..Flight::new(m.milk, pour_from, pour_from, 0.6)
                    },
                );
                ctx.sound("pour.wav", 0.5);
            }
            Ingredient::Butter => {
                ctx.sound("plop.wav", 0.6);
            }
            Ingredient::Eggs => {
                // Cracked on the rim: two halves of shell, the yolk drops.
                let crack = self.w(top);
                kit.fly(
                    ctx,
                    Flight {
                        scale: (k, 0.6 * k),
                        rot: (0.0, -0.9),
                        delay: 0.32,
                        z: Z_FLY + 1.0,
                        ..Flight::new(m.shell_l, crack, crack + Vec2::new(-80.0, 30.0) * k, 0.45)
                    },
                );
                kit.fly(
                    ctx,
                    Flight {
                        scale: (k, 0.6 * k),
                        rot: (0.0, 0.9),
                        delay: 0.32,
                        z: Z_FLY + 1.0,
                        ..Flight::new(m.shell_r, crack, crack + Vec2::new(80.0, 30.0) * k, 0.45)
                    },
                );
                kit.fly(
                    ctx,
                    Flight {
                        scale: (k, k),
                        delay: 0.35,
                        linear: true,
                        ..Flight::new(m.yolk, crack, mouth, 0.3)
                    },
                );
                ctx.sound("chop.wav", 0.3);
                ctx.sound("plop.wav", 0.5);
            }
            Ingredient::Chips => {
                for j in 0..9 {
                    let x = (j as f32 - 4.0) * 16.0;
                    kit.fly(
                        ctx,
                        Flight {
                            scale: (k, k),
                            delay: 0.35 + 0.05 * j as f32,
                            linear: true,
                            ..Flight::new(
                                m.chip,
                                pour_from + Vec2::new(x * 0.4, 0.0) * k,
                                mouth + Vec2::new(x * 2.5, -10.0) * k,
                                0.3,
                            )
                        },
                    );
                }
                ctx.sound("pour.wav", 0.4);
            }
        }
        self.pending.push((ctx.time() + in_at, what));
        ctx.sound("core:pop", 0.3);
        let left = self.things.iter().filter(|t| **t != Thing::In).count();
        if left > 0 && left % 2 == 0 {
            kit.announcer.say(
                ctx,
                ["Yum!", "In it goes!", "Nice!"][left / 2 % 3],
                gold(),
                60.0,
                200.0,
                0.9,
            );
        }
    }

    /// A ball of dough from the scoop onto spot `spot`.
    fn drop_ball(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, cup: Vec2, spot: usize) {
        let k = self.lane.k;
        let (at, s) = pieces::sheet_spot(spot);
        let to = SHEET_AT + at;
        let node = kit.fly(
            ctx,
            Flight {
                arc: 30.0 * k,
                scale: (0.55 * k, 0.62 * s * k),
                keep: true,
                z: Z_SET + 1.0 - spot as f32 * 0.01,
                ..Flight::new(
                    m.dough,
                    self.w(cup + Vec2::new(0.0, 12.0)),
                    self.w(to),
                    0.22,
                )
            },
        );
        self.balls.push(node);
        self.spots[spot] = true;
        self.has_dough = false;
        self.put.reset();
        ctx.set_visible(self.loaded, false);
        ctx.sound("plop.wav", 0.6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the hand goes: each ingredient, over the bowl, the scoop,
    /// dipping it (scoop in either hand), and each spot on the sheet.
    fn grab_points() -> Vec<(&'static str, Vec2)> {
        let mut v: Vec<(&'static str, Vec2)> = ING_AT.iter().map(|&p| ("ingredient", p)).collect();
        v.push(("over the bowl", BOWL + Vec2::new(0.0, 60.0)));
        v.push(("scoop", SCOOP_REST));
        for h in [0, 1] {
            v.push(("dipping", BOWL_ASIDE + Vec2::new(0.0, 6.0) - cup_off(h)));
            for i in 0..SHEET_SPOTS {
                v.push((
                    "sheet spot",
                    SHEET_AT + pieces::sheet_spot(i).0 - cup_off(h),
                ));
            }
        }
        v
    }

    #[test]
    fn everything_is_within_easy_reach() {
        crate::grab::tests::check_reach(&grab_points());
    }

    #[test]
    fn hands_at_rest_pick_nothing_up() {
        let reach = Reach::of(Vec2::new(0.0, 170.0), 224.0);
        for x in [-67.0, 67.0] {
            let p = reach.assist(Vec2::new(x, -75.0));
            for (i, at) in ING_AT.iter().enumerate() {
                assert!(
                    p.distance(*at) > PICK_R,
                    "a resting hand is on ingredient {i}"
                );
            }
            assert!(p.distance(SCOOP_REST) > PICK_R);
        }
    }

    #[test]
    fn near_misses_still_count() {
        // A hand a little off still lands: the bowl, a sheet spot, the
        // dip; and the ingredients' pick-up areas don't overlap.
        assert!(BOWL_R >= 200.0 && SPOT_R >= 110.0 && DIP_R >= 150.0);
        for (i, a) in ING_AT.iter().enumerate() {
            for b in &ING_AT[i + 1..] {
                assert!(
                    a.distance(*b) > PICK_R * 0.9,
                    "two ingredients share a pick-up area"
                );
            }
        }
    }
}
