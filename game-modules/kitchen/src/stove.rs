//! Pancakes, close up, on each cook's own flat-top griddle with four places
//! for batter. Pick up the batter jug and hold it over the griddle: it
//! tips by itself over the nearest free place and pours as long as it's
//! held there (a ring round that place fills as the pancake grows); full,
//! it moves on to the next free place by itself, so holding it over the
//! griddle fills all four. Each pancake cooks on its own: bubbles rise and
//! pop, the edge sets, it steams, then glows when it's ready, and the
//! spatula (standing in its crock at the cook's side) jumps into a free
//! hand. Slide it under and flick up, or just hold it under a moment: the
//! pancake flips in the air and lands golden side up. When the second side
//! is done, slide under again, carry it to the plate, and it goes on the
//! stack.
//!
//! Everything is within easy reach of the cook's spot, read from their own
//! body (grab.rs `Reach`). Nothing burns: a pancake waits, glowing, as long
//! as it takes.

use dadtainment_sdk::ui::{gold, player_light, player_name, z};
use dadtainment_sdk::{Ctx, MeshId, Node, Tf, Vec2};

use crate::art::{self, GRIDDLE_SPOTS};
use crate::grab::{self, BotHand, DROP_SECS, GRAB_REACH, GRAB_SECS, Hover, Reach, Ring};
use crate::pieces::{self, CAKE_R, JUG_SPOUT, SPATULA_BLADE};
use crate::stations::{
    Arms, Flight, Kit, Lane, Library, Z_FLY, Z_FOOD, Z_SET, Z_TOOL, despawn_all, hint, prompt,
    pulse_glow, show_hint, spawn,
};

// The station's own drawing (round the cook's middle).
const PLATE: Vec2 = Vec2::new(318.0, -80.0);
const PLATE_RX: f32 = 80.0;
/// The crock at the cook's side, at mid height; the spatula's grip rests
/// in it, blade up.
const CROCK: Vec2 = Vec2::new(-305.0, -60.0);
const SPATULA_GRIP: Vec2 = Vec2::new(-305.0, 8.0);
/// Turns the held spatula's blade straight up (standing in the crock).
const SPATULA_UP: f32 = 3.416;
/// Where the jug's handle is as it stands on the counter.
const JUG_REST: Vec2 = Vec2::new(285.0, 110.0);
/// The cook's line under their griddle.
const PROMPT: Vec2 = Vec2::new(0.0, -372.0);
/// How big a place's pancake is drawn (a full one).
const CAKE_K: f32 = 0.95;

/// The jug, held over the griddle, tips by itself this far (radians: the
/// spout comes round under the hand) and pours.
const MAX_TILT: f32 = 1.85;
/// Tipped this far, batter streams out.
const POUR_TILT: f32 = 0.8;
/// "Over the griddle": the hand this near its middle across, and higher
/// than this; the jug is drawn at least `POUR_HEIGHT` over the place it
/// pours on.
const OVER_X: f32 = 290.0;
const OVER_Y: f32 = -150.0;
const POUR_HEIGHT: f32 = 230.0;
/// A pancake's worth of batter, poured in this long.
const POUR_SECS: f32 = 1.8;
/// A full place: the pour moves on after this pause.
const NEXT_SECS: f32 = 0.35;
/// The jug goes back by itself after this long away from the griddle
/// (once something's poured), or with nowhere left to pour.
const IDLE_RETURN_SECS: f32 = 1.6;
const FIRST_SECS: f32 = 4.2;
const SECOND_SECS: f32 = 2.8;
const FLIP_SECS: f32 = 0.85;
/// Holding the blade under a ready pancake this long flips it too (for
/// anyone whose flick the camera misses).
const FLIP_HOLD_SECS: f32 = 1.0;
/// Nothing to flip or lift this long: the spatula goes back in its crock.
const SPATULA_IDLE_SECS: f32 = 2.5;
const BUBBLES: usize = 7;
/// A blade under the pancake this recently still flips it (a flick up
/// takes the blade out from under in the same move).
const UNDER_GRACE: f32 = 0.3;
/// How far past a ready pancake's edge the blade still counts as under it.
const UNDER_SLACK: f32 = 60.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cake {
    /// Waiting for batter (or being poured).
    Empty,
    /// First side cooking.
    First,
    /// Ready to flip (it waits: nothing burns).
    Flip,
    Flipping,
    /// Second side cooking.
    Second,
    /// Ready for the plate.
    Done,
    /// On the spatula, on its way to the plate.
    Lifted,
}

/// A tool: in its place, in a hand, or going back by itself (from where
/// its grip was, its tilt then, time on the way).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Held {
    Rest,
    Hand(usize),
    Back(Vec2, f32, f32),
}

struct Bubble {
    node: Node,
    at: f32,
    popped: bool,
}

/// One of the griddle's four places.
struct Spot {
    home: Vec2,
    k: f32,
    cake: Cake,
    t: f32,
    /// The pancake: its middle (station drawing), size (0..1) and batter.
    at: Vec2,
    size: f32,
    amount: f32,
    node: Node,
    batter: Node,
    edge: Node,
    golden: Node,
    bubbles: Vec<Bubble>,
    glow: Node,
    steam: Node,
}

struct PanLane {
    lane: Lane,
    reach: Reach,
    spots: Vec<Spot>,
    /// The place being poured on, and the pause after one's full.
    pouring_on: Option<usize>,
    next_t: f32,
    poured_any: bool,
    idle: f32,
    sizzle: f32,
    jug: Node,
    jug_shadow: Node,
    jug_state: Held,
    jug_left: bool,
    tilt: f32,
    stream: Node,
    pour_sound: f32,
    spatula: Node,
    spat_state: Held,
    spat_left: bool,
    spat_idle: f32,
    /// The place the blade is under, how long ago it was last under one,
    /// and how long it's been held under a ready one.
    under: Option<usize>,
    under_ago: f32,
    under_t: f32,
    lifted: Option<usize>,
    stack: Vec<Node>,
    butter: Node,
    pick: Hover,
    put: Hover,
    ring: Ring,
    arms: Arms,
    hint: Node,
    hint_text: &'static str,
    prompt: Node,
    prompt_text: &'static str,
    bot: BotHand,
    /// A bot's pour, as a share of a full pancake (some pour more).
    bot_pour: f32,
    bot_under: f32,
}

pub struct Stove {
    lanes: Vec<PanLane>,
    nodes: Vec<Node>,
    pub count: u32,
    meshes: Meshes,
}

#[derive(Clone, Copy)]
struct Meshes {
    jug_r: MeshId,
    jug_l: MeshId,
    spat_r: MeshId,
    spat_l: MeshId,
    bubble: MeshId,
    popped: MeshId,
    stacked: MeshId,
}

fn rot(v: Vec2, a: f32) -> Vec2 {
    Vec2::from_angle(a).rotate(v)
}

/// The spatula's blade from the hand holding it.
fn blade_off(hand: usize) -> Vec2 {
    if hand == 0 {
        Vec2::new(-SPATULA_BLADE.x, SPATULA_BLADE.y)
    } else {
        SPATULA_BLADE
    }
}

impl Stove {
    pub fn new(ctx: &mut Ctx, lib: &mut Library, lanes: &[Lane]) -> Self {
        let mut nodes = Vec::new();
        let set = lib.get(ctx, "counter_set", false, art::counter_scene);
        spawn(ctx, &mut nodes, set, None, Tf::at(0.0, 0.0, z::STAGE));
        let griddle = lib.get(ctx, "griddle", false, art::griddle);
        let plate = lib.get(ctx, "plate_griddle", false, || pieces::plate(PLATE_RX));
        let crock_back = lib.get(ctx, "crock_back", false, pieces::crock_back);
        let crock_front = lib.get(ctx, "crock_front", false, pieces::crock_front);
        let jug_shadow = lib.get(ctx, "jug_shadow", false, pieces::jug_shadow);
        let batter = lib.get(ctx, "cake_batter", false, pieces::cake_batter);
        let edge = lib.get(ctx, "cake_edge", false, pieces::cake_set_edge);
        let golden = lib.get(ctx, "cake_golden", false, pieces::cake_golden);
        let stream = lib.get(ctx, "batter_stream", false, pieces::batter_stream);
        let wisp = lib.get(ctx, "steam_wisp", false, pieces::steam_wisp);
        let butter = lib.get(ctx, "butter", false, pieces::butter_pat);
        let glow = lib.glow(ctx);
        let meshes = Meshes {
            jug_r: lib.get(ctx, "jug_r", false, || pieces::jug(false)),
            jug_l: lib.get(ctx, "jug_l", false, || pieces::jug(true)),
            spat_r: lib.get(ctx, "spatula_r", false, || pieces::spatula(false)),
            spat_l: lib.get(ctx, "spatula_l", false, || pieces::spatula(true)),
            bubble: lib.get(ctx, "cake_bubble", false, pieces::cake_bubble),
            popped: lib.get(ctx, "cake_popped", false, pieces::cake_popped),
            stacked: lib.get(ctx, "stacked_cake", false, pieces::stacked_pancake),
        };
        let mut out = Stove {
            lanes: Vec::new(),
            nodes,
            count: 0,
            meshes,
        };
        for &lane in lanes {
            let k = lane.k;
            let n = &mut out.nodes;
            let at = |p: Vec2| lane.at(p);
            // The cook's own griddle, in their colour.
            spawn(
                ctx,
                n,
                griddle,
                None,
                Tf::at_v(at(Vec2::ZERO), z::STAGE + 0.5).scaled(k),
            );
            let accent = lib.accent(
                ctx,
                ["griddle_accent_0", "griddle_accent_1"],
                lane.slot,
                art::griddle_accent,
            );
            spawn(
                ctx,
                n,
                accent,
                None,
                Tf::at_v(at(Vec2::ZERO), z::STAGE + 0.6).scaled(k),
            );
            spawn(
                ctx,
                n,
                plate,
                None,
                Tf::at_v(at(PLATE), Z_SET + 1.0).scaled(k),
            );
            spawn(
                ctx,
                n,
                crock_back,
                None,
                Tf::at_v(at(CROCK), Z_SET + 0.5).scaled(k),
            );
            spawn(
                ctx,
                n,
                crock_front,
                None,
                Tf::at_v(at(CROCK), Z_SET + 1.6).scaled(k),
            );
            let jug_shadow = spawn(
                ctx,
                n,
                jug_shadow,
                None,
                Tf::at_v(at(JUG_REST), Z_SET + 0.4).scaled_xy(Vec2::new(-k, k)),
            );
            let spots = GRIDDLE_SPOTS
                .iter()
                .map(|&(home, sk)| {
                    let g = spawn(ctx, n, glow, None, Tf::at(0.0, -3000.0, Z_FOOD - 0.3));
                    ctx.set_visible(g, false);
                    let node = ctx.spawn_empty(None, Tf::at_v(at(home), Z_FOOD));
                    n.push(node);
                    let b = spawn(ctx, n, batter, Some(node), Tf::IDENTITY);
                    let e = spawn(ctx, n, edge, Some(node), Tf::at(0.0, 0.0, 0.05));
                    let gd = spawn(ctx, n, golden, Some(node), Tf::at(0.0, 0.0, 0.3));
                    for x in [b, e, gd] {
                        ctx.set_visible(x, false);
                    }
                    let bubbles = (0..BUBBLES)
                        .map(|j| {
                            let node = spawn(
                                ctx,
                                n,
                                meshes.bubble,
                                Some(node),
                                Tf::at(0.0, 0.0, 0.1 + j as f32 * 0.01).scaled(1.5),
                            );
                            ctx.set_visible(node, false);
                            Bubble {
                                node,
                                at: 0.0,
                                popped: false,
                            }
                        })
                        .collect();
                    let steam = spawn(ctx, n, wisp, None, Tf::at(0.0, -3000.0, Z_FLY - 1.0));
                    ctx.set_visible(steam, false);
                    Spot {
                        home,
                        k: sk,
                        cake: Cake::Empty,
                        t: 0.0,
                        at: home,
                        size: 0.0,
                        amount: 0.0,
                        node,
                        batter: b,
                        edge: e,
                        golden: gd,
                        bubbles,
                        glow: g,
                        steam,
                    }
                })
                .collect();
            let stream = spawn(ctx, n, stream, None, Tf::at(0.0, -3000.0, Z_TOOL + 0.5));
            ctx.set_visible(stream, false);
            // (At rest the jug's handle faces the cook, its body out to
            // the side, clear of the griddle.)
            let jug = spawn(
                ctx,
                n,
                meshes.jug_r,
                None,
                Tf::at_v(at(JUG_REST), Z_SET + 0.6).scaled(k),
            );
            let spatula = spawn(
                ctx,
                n,
                meshes.spat_r,
                None,
                Tf::at_v(at(SPATULA_GRIP), Z_SET + 1.0)
                    .scaled(k)
                    .rotated(SPATULA_UP),
            );
            let butter = spawn(
                ctx,
                n,
                butter,
                None,
                Tf::at(0.0, -3000.0, Z_FOOD + 4.0).scaled(k * 0.7),
            );
            ctx.set_visible(butter, false);
            let ring = Ring::spawn(ctx, lib, lane.slot, n);
            let arms = Arms::spawn(ctx, lib, lane.slot, n);
            let h = hint(ctx, n, "POUR!", lane.slot);
            let pr = prompt(ctx, n, lane.slot);
            let bot = BotHand::spawn(ctx, n, lane.x);
            out.lanes.push(PanLane {
                lane,
                reach: Reach::default(),
                spots,
                pouring_on: None,
                next_t: 0.0,
                poured_any: false,
                idle: 0.0,
                sizzle: 0.0,
                jug,
                jug_shadow,
                jug_state: Held::Rest,
                jug_left: false,
                tilt: 0.0,
                stream,
                pour_sound: 0.0,
                spatula,
                spat_state: Held::Rest,
                spat_left: false,
                spat_idle: 0.0,
                under: None,
                under_ago: 10.0,
                under_t: 0.0,
                lifted: None,
                stack: Vec::new(),
                butter,
                pick: Hover::default(),
                put: Hover::default(),
                ring,
                arms,
                hint: h,
                hint_text: "POUR!",
                prompt: pr,
                prompt_text: "",
                bot,
                bot_pour: 0.8,
                bot_under: 0.0,
            });
        }
        out
    }

    pub fn update(&mut self, ctx: &mut Ctx, kit: &mut Kit, _lib: &mut Library, live: bool) {
        let m = self.meshes;
        for i in 0..self.lanes.len() {
            if self.lanes[i].update(ctx, kit, &m, live) {
                self.count += 1;
                if self.count % 3 == 0 {
                    let words = ["Stack it up!", "Golden!", "Yum, pancakes!", "Flip-tastic!"];
                    kit.announcer.say(
                        ctx,
                        words[(self.count / 3) as usize % 4],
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
            despawn_all(ctx, &mut l.stack);
        }
        despawn_all(ctx, &mut self.nodes);
    }
}

impl Spot {
    fn cake_r(&self) -> Vec2 {
        CAKE_R * CAKE_K * self.k * self.size.max(0.45)
    }

    fn show(&self, ctx: &mut Ctx, batter: bool, edge: bool, golden: bool) {
        ctx.set_visible(self.batter, batter);
        ctx.set_visible(self.edge, edge);
        ctx.set_visible(self.golden, golden);
    }

    fn place(&self, ctx: &mut Ctx, lane: &Lane, at: Vec2, z: f32, squash: f32, spin: f32) {
        let s = self.size.max(0.45) * CAKE_K * self.k * lane.k;
        ctx.set_transform(
            self.node,
            Tf::at_v(lane.at(at), z)
                .scaled_xy(Vec2::new(s, s * squash))
                .rotated(spin),
        );
    }

    /// Empty again (served).
    fn reset(&mut self, ctx: &mut Ctx) {
        self.show(ctx, false, false, false);
        for b in &self.bubbles {
            ctx.set_visible(b.node, false);
        }
        ctx.set_visible(self.glow, false);
        ctx.set_visible(self.steam, false);
        self.cake = Cake::Empty;
        self.t = 0.0;
        self.amount = 0.0;
        self.size = 0.0;
        self.at = self.home;
    }
}

impl PanLane {
    fn w(&self, p: Vec2) -> Vec2 {
        self.lane.at(p)
    }

    /// Where the cook's hands reach, in the station's own drawing.
    fn hands(&mut self, kit: &Kit, dt: f32) -> [Option<Vec2>; 2] {
        let raw = [0, 1].map(|h| {
            kit.motion
                .hand(self.lane.slot, h)
                .map(|p| self.lane.local(p))
        });
        self.reach.hands(raw, dt)
    }

    fn holding(&self, hand: usize) -> bool {
        self.jug_state == Held::Hand(hand) || self.spat_state == Held::Hand(hand)
    }

    fn jug_rot(&self) -> f32 {
        if self.jug_left { self.tilt } else { -self.tilt }
    }

    fn jug_spout(&self, grip: Vec2) -> Vec2 {
        let spout = if self.jug_left {
            Vec2::new(-JUG_SPOUT.x, JUG_SPOUT.y)
        } else {
            JUG_SPOUT
        };
        grip + rot(spout, self.jug_rot())
    }

    /// The spatula blade's middle as it stands in the crock.
    fn blade_rest(&self) -> Vec2 {
        SPATULA_GRIP + rot(SPATULA_BLADE, SPATULA_UP)
    }

    /// Where the next pancake lands on this cook's plate.
    fn stack_top(&self) -> Vec2 {
        PLATE + Vec2::new(0.0, 6.0 + self.stack.len().min(10) as f32 * 9.0)
    }

    fn any(&self, cake: Cake) -> bool {
        self.spots.iter().any(|s| s.cake == cake)
    }

    /// The place to pour on for a hand at `grip`: the one being poured on
    /// while it isn't full, else the nearest empty one.
    fn pour_target(&self, grip: Vec2) -> Option<usize> {
        if let Some(i) = self.pouring_on {
            if self.spots[i].cake == Cake::Empty && self.spots[i].amount < 1.0 {
                return Some(i);
            }
        }
        let spout = grip - Vec2::new(0.0, POUR_HEIGHT);
        (0..self.spots.len())
            .filter(|&i| self.spots[i].cake == Cake::Empty && self.spots[i].amount == 0.0)
            .min_by(|&a, &b| {
                self.spots[a]
                    .home
                    .distance(spout)
                    .total_cmp(&self.spots[b].home.distance(spout))
            })
    }

    /// One frame of this cook's griddle. True when a pancake went on the
    /// plate.
    fn update(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, live: bool) -> bool {
        let dt = ctx.dt();
        let k = self.lane.k;
        let slot = self.lane.slot;
        if live {
            self.reach.track(ctx.player(slot), &self.lane);
        }
        let hands = if live {
            self.hands(kit, dt)
        } else {
            [None, None]
        };
        self.arms.show(ctx, &self.lane, &self.reach, hands);
        let mut plated = false;
        let mut ring: Option<(Vec2, f32, f32)> = None;
        // Where a bot's hand goes (and which).
        let mut bot: Option<(Vec2, Option<usize>)> = None;
        let ready = self.any(Cake::Flip) || self.any(Cake::Done) || self.lifted.is_some();

        // ---- the spatula jumps into a free hand once a pancake's ready
        // (the one nearer the griddle).
        if self.spat_state == Held::Rest && ready {
            let near = (0..2)
                .filter(|&h| !self.holding(h))
                .filter_map(|h| hands[h].map(|p| (h, p.distance(Vec2::new(0.0, -90.0)))))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((h, _)) = near {
                self.spat_state = Held::Hand(h);
                self.spat_left = h == 0;
                self.spat_idle = 0.0;
                ctx.set_mesh(
                    self.spatula,
                    if self.spat_left { m.spat_l } else { m.spat_r },
                );
                ctx.sound("core:catch", 0.4);
            }
        }

        // ---- picking up: the jug (while there's room), and the spatula
        // if no hand was free for it.
        let free = [0, 1].map(|h| if self.holding(h) { None } else { hands[h] });
        let mut targets = Vec::new();
        if self.any(Cake::Empty) && self.jug_state == Held::Rest {
            targets.push((0, JUG_REST));
        }
        if self.spat_state == Held::Rest && ready {
            targets.push((1, self.blade_rest()));
        }
        let hits = grab::hits(free, &targets, GRAB_REACH + 15.0);
        if let Some((what, hand)) = self.pick.step(dt, GRAB_SECS, &hits) {
            ctx.sound("core:catch", 0.4);
            if what == 0 {
                self.jug_state = Held::Hand(hand);
                self.poured_any = false;
                self.idle = 0.0;
                self.bot_pour = 0.6 + 0.4 * kit.rand();
                ctx.set_visible(self.jug_shadow, false);
            } else {
                self.spat_state = Held::Hand(hand);
                self.spat_left = hand == 0;
                self.spat_idle = 0.0;
                ctx.set_mesh(
                    self.spatula,
                    if self.spat_left { m.spat_l } else { m.spat_r },
                );
            }
        }
        if let Some((what, p)) = self.pick.progress(GRAB_SECS) {
            let at = targets
                .iter()
                .find(|t| t.0 == what)
                .map_or(JUG_REST, |t| t.1);
            ring = Some((self.w(at), 75.0 * k, p));
        }

        // ---- the jug.
        let mut pouring = false;
        match self.jug_state {
            Held::Hand(h) => match hands[h] {
                Some(grip) => {
                    if self.next_t > 0.0 {
                        self.next_t -= dt;
                    }
                    let over = grip.x.abs() < OVER_X && grip.y > OVER_Y && self.next_t <= 0.0;
                    let target = if over { self.pour_target(grip) } else { None };
                    // Moving on from a place poured on: it starts cooking.
                    if let Some(i) = self.pouring_on {
                        if target != Some(i) {
                            self.start_cooking(ctx, kit, i);
                        }
                    }
                    self.pouring_on = target;
                    // It faces the griddle's middle; over it, it tips by
                    // itself.
                    if self.jug_left && grip.x < -40.0 {
                        self.jug_left = false;
                        ctx.set_mesh(self.jug, m.jug_r);
                    } else if !self.jug_left && grip.x > 40.0 {
                        self.jug_left = true;
                        ctx.set_mesh(self.jug, m.jug_l);
                    }
                    let want = if target.is_some() { MAX_TILT } else { 0.0 };
                    self.tilt += (want - self.tilt) * (dt * 7.0).min(1.0);
                    let lift = self.tilt / MAX_TILT;
                    // (Over its place as it tips, so the stream falls from
                    // the spout onto it.)
                    let mut at = grip;
                    if let Some(i) = target {
                        let s = &self.spots[i];
                        let spout_dx = self.jug_spout(Vec2::ZERO).x;
                        at.x += (s.home.x - spout_dx - grip.x) * lift;
                        at.y = at.y.max(s.home.y + POUR_HEIGHT * lift);
                    }
                    ctx.set_transform(
                        self.jug,
                        Tf::at_v(self.w(at), Z_TOOL + 1.0)
                            .scaled(k)
                            .rotated(self.jug_rot()),
                    );
                    if let Some(i) = target {
                        if self.tilt > POUR_TILT {
                            let spout = self.jug_spout(at);
                            self.pour(ctx, i, spout, dt);
                            pouring = true;
                        }
                        let s = &self.spots[i];
                        ring = Some((self.w(s.home), 130.0 * k * s.k, s.amount.max(0.03)));
                    } else if self.poured_any {
                        self.idle += dt;
                    }
                    // Back on the counter: held over its place, nowhere
                    // left to pour, or away from the griddle a while.
                    let home = grab::hits([Some(grip), None], &[(0, JUG_REST)], GRAB_REACH);
                    let back = self.poured_any && self.put.step(dt, DROP_SECS, &home).is_some();
                    let full = !self.any(Cake::Empty)
                        || (self.pouring_on.is_none()
                            && self
                                .spots
                                .iter()
                                .all(|s| s.cake != Cake::Empty || s.amount > 0.0));
                    if back || (full && self.next_t <= 0.0) || self.idle > IDLE_RETURN_SECS {
                        if let Some(i) = self.pouring_on.take() {
                            self.start_cooking(ctx, kit, i);
                        }
                        self.jug_state = Held::Back(at, self.tilt, 0.0);
                        self.put.reset();
                    }
                    if ctx.autoplay() {
                        // Over each empty place until its pour's in, then
                        // the next; nothing left: the jug back.
                        let goal = match target.or_else(|| self.pour_target(Vec2::new(0.0, 100.0)))
                        {
                            Some(i) if self.spots[i].amount < self.bot_pour => {
                                self.spots[i].home + Vec2::new(30.0, POUR_HEIGHT)
                            }
                            Some(i) => {
                                // Poured enough here: on to another.
                                let next = (0..self.spots.len()).find(|&j| {
                                    j != i
                                        && self.spots[j].cake == Cake::Empty
                                        && self.spots[j].amount == 0.0
                                });
                                next.map_or(JUG_REST + Vec2::new(0.0, 6.0), |j| {
                                    self.spots[j].home + Vec2::new(30.0, POUR_HEIGHT)
                                })
                            }
                            None => JUG_REST + Vec2::new(0.0, 6.0),
                        };
                        bot = Some((goal, Some(h)));
                    }
                }
                None => {
                    if let Some(i) = self.pouring_on.take() {
                        self.start_cooking(ctx, kit, i);
                    }
                    self.jug_state = Held::Back(JUG_REST + Vec2::new(0.0, 120.0), 0.0, 0.0);
                }
            },
            Held::Back(from, tilt, t) => {
                let u = ((t + dt) / 0.5).min(1.0);
                let e = u * u * (3.0 - 2.0 * u);
                let p = from.lerp(JUG_REST, e)
                    + Vec2::new(0.0, 60.0 * (std::f32::consts::PI * u).sin());
                self.tilt = tilt * (1.0 - e);
                ctx.set_transform(
                    self.jug,
                    Tf::at_v(self.w(p), Z_TOOL + 1.0)
                        .scaled(k)
                        .rotated(self.jug_rot()),
                );
                self.jug_state = Held::Back(from, tilt, t + dt);
                if u >= 1.0 {
                    self.jug_state = Held::Rest;
                    self.jug_left = false;
                    self.tilt = 0.0;
                    ctx.set_mesh(self.jug, m.jug_r);
                    ctx.set_transform(self.jug, Tf::at_v(self.w(JUG_REST), Z_SET + 0.6).scaled(k));
                    ctx.set_visible(self.jug_shadow, true);
                    ctx.sound("plop.wav", 0.25);
                }
            }
            Held::Rest => {}
        }
        if !pouring {
            ctx.set_visible(self.stream, false);
        }

        // ---- the spatula.
        let mut grip_now = None;
        match self.spat_state {
            Held::Hand(h) => match hands[h] {
                Some(grip) => {
                    grip_now = Some(grip);
                    let b = grip + blade_off(h);
                    // Anywhere near a ready pancake counts as under it (the
                    // nearest): no careful sliding needed.
                    let under = (0..self.spots.len())
                        .filter(|&i| {
                            let s = &self.spots[i];
                            matches!(s.cake, Cake::Flip | Cake::Done)
                                && ((b - s.at) / (s.cake_r() + Vec2::splat(UNDER_SLACK))).length()
                                    < 1.0
                        })
                        .min_by(|&a, &c| {
                            self.spots[a]
                                .at
                                .distance(b)
                                .total_cmp(&self.spots[c].at.distance(b))
                        });
                    if under != self.under {
                        self.under_t = 0.0;
                    }
                    if under.is_some() {
                        self.under = under;
                        self.under_ago = 0.0;
                    } else {
                        self.under_ago += dt;
                        if self.under_ago > UNDER_GRACE {
                            self.under = None;
                        }
                    }
                    // Under a pancake (or carrying it), the blade is drawn
                    // beneath it.
                    let z = if under.is_some() || self.lifted.is_some() {
                        Z_FOOD - 0.3
                    } else {
                        Z_TOOL
                    };
                    ctx.set_transform(self.spatula, Tf::at_v(self.w(grip), z).scaled(k));
                    self.spat_idle = if ready { 0.0 } else { self.spat_idle + dt };
                    if self.spat_idle > SPATULA_IDLE_SECS {
                        self.spatula_back(ctx, m, grip);
                    }
                }
                None => {
                    if let Some(i) = self.lifted.take() {
                        // Lost sight of the hand: it goes on the plate.
                        plated = true;
                        self.serve(ctx, kit, m, i);
                    }
                    self.spatula_back(ctx, m, SPATULA_GRIP + Vec2::new(0.0, 100.0));
                }
            },
            Held::Back(from, _, t) => {
                let u = ((t + dt) / 0.5).min(1.0);
                let e = u * u * (3.0 - 2.0 * u);
                let p = from.lerp(SPATULA_GRIP, e)
                    + Vec2::new(0.0, 70.0 * (std::f32::consts::PI * u).sin());
                ctx.set_transform(
                    self.spatula,
                    Tf::at_v(self.w(p), Z_TOOL)
                        .scaled(k)
                        .rotated(SPATULA_UP * e),
                );
                self.spat_state = Held::Back(from, 0.0, t + dt);
                if u >= 1.0 {
                    self.spat_state = Held::Rest;
                    ctx.set_transform(
                        self.spatula,
                        Tf::at_v(self.w(SPATULA_GRIP), Z_SET + 1.0)
                            .scaled(k)
                            .rotated(SPATULA_UP),
                    );
                }
            }
            Held::Rest => {}
        }
        let spat_hand = match self.spat_state {
            Held::Hand(h) => Some(h),
            _ => None,
        };

        // ---- flipping and lifting with the spatula.
        if let (Some(h), Some(i)) = (spat_hand, self.under) {
            if self.lifted.is_none() {
                match self.spots[i].cake {
                    Cake::Flip => {
                        // Slide under and flick up, or hold it under a
                        // moment (a ring fills round the pancake). (In
                        // autoplay the second cook's bot only holds, so
                        // both ways are played.)
                        if self.under_ago == 0.0 {
                            self.under_t += dt;
                        }
                        let flick = self.under_ago < UNDER_GRACE
                            && kit.motion.flicked(slot, h)
                            && !(ctx.autoplay() && slot == 1);
                        if flick || self.under_t >= FLIP_HOLD_SECS {
                            let s = &mut self.spots[i];
                            s.cake = Cake::Flipping;
                            s.t = 0.0;
                            ctx.set_visible(s.glow, false);
                            self.under_t = 0.0;
                            self.under = None;
                            ctx.log(&format!(
                                "kitchen: {} flips ({}) at {:.1}",
                                player_name(slot),
                                if flick { "flick" } else { "hold" },
                                ctx.time()
                            ));
                            ctx.sound("flip.wav", 0.6);
                        } else if self.under_t > 0.05 {
                            ring = Some((
                                self.w(self.spots[i].at),
                                90.0 * k,
                                self.under_t / FLIP_HOLD_SECS,
                            ));
                        }
                    }
                    Cake::Done => {
                        // Slide under and hold a moment: it's on the
                        // spatula.
                        let on = if self.under_ago == 0.0 {
                            vec![(0, 0, 0.0)]
                        } else {
                            Vec::new()
                        };
                        if self.put.step(dt, DROP_SECS, &on).is_some() {
                            self.lifted = Some(i);
                            self.spots[i].cake = Cake::Lifted;
                            ctx.set_visible(self.spots[i].glow, false);
                            ctx.set_visible(self.spots[i].steam, false);
                            self.put.reset();
                            ctx.sound("core:pop", 0.35);
                        } else if let Some((_, p)) = self.put.progress(DROP_SECS) {
                            ring = Some((self.w(self.spots[i].at), 80.0 * k, p));
                        }
                    }
                    _ => {}
                }
            }
        }
        if let (Some(i), Some(h), Some(grip)) = (self.lifted, spat_hand, grip_now) {
            let b = grip + blade_off(h);
            let top = self.stack_top();
            self.spots[i].at = b + Vec2::new(0.0, 8.0);
            let s = &self.spots[i];
            s.place(ctx, &self.lane, s.at, Z_TOOL + 0.5, 1.0, 0.0);
            let on = grab::hits([Some(b), None], &[(0, top)], PLATE_RX * 1.6);
            if self.put.step(dt, DROP_SECS, &on).is_some() {
                self.lifted = None;
                plated = true;
                self.serve(ctx, kit, m, i);
            } else if let Some((_, p)) = self.put.progress(DROP_SECS) {
                ring = Some((self.w(top), 90.0 * k, p));
            }
            if ctx.autoplay() {
                bot = Some((top - blade_off(h), Some(h)));
            }
        }

        // ---- the pancakes cook.
        self.cook(ctx, kit, m, dt);

        // ---- a bot: what the spatula does (the jug's part is above).
        if ctx.autoplay() && live {
            if let (Some(h), true) = (spat_hand, self.lifted.is_none()) {
                let want = (0..self.spots.len())
                    .find(|&i| self.spots[i].cake == Cake::Flip)
                    .or_else(|| (0..self.spots.len()).find(|&i| self.spots[i].cake == Cake::Done));
                if let Some(i) = want {
                    let under = self.spots[i].at - blade_off(h);
                    self.bot_under = if self.under == Some(i) && self.under_ago == 0.0 {
                        self.bot_under + dt
                    } else {
                        0.0
                    };
                    // (The first cook's bot flicks; the second's holds the
                    // blade under.)
                    let flick =
                        self.spots[i].cake == Cake::Flip && self.bot_under > 0.4 && slot == 0;
                    bot = Some((
                        if flick {
                            under + Vec2::new(0.0, 320.0)
                        } else {
                            under
                        },
                        Some(h),
                    ));
                }
            }
            if bot.is_none() && self.jug_state == Held::Rest && self.any(Cake::Empty) {
                bot = Some((JUG_REST, None));
            }
        }

        // ---- hints and the cook's line.
        let (text, at) = if self.jug_state == Held::Rest && self.any(Cake::Empty) && !ready {
            (Some("POUR!"), JUG_REST + Vec2::new(-90.0, 170.0))
        } else if let Some(s) = self.spots.iter().find(|s| s.cake == Cake::Flip) {
            (Some("FLIP!"), s.at + Vec2::new(0.0, 150.0))
        } else if let Some(s) = self.spots.iter().find(|s| s.cake == Cake::Done) {
            (Some("PLATE!"), s.at + Vec2::new(0.0, 150.0))
        } else {
            (None, Vec2::ZERO)
        };
        if let Some(text) = text.filter(|t| *t != self.hint_text) {
            ctx.set_text(self.hint, text);
            self.hint_text = text;
        }
        show_hint(ctx, self.hint, self.w(at), live && text.is_some());
        let line = if self.lifted.is_some() {
            "Onto your plate!"
        } else if spat_hand.is_some() && self.any(Cake::Flip) {
            "Flick up, or hold it under!"
        } else if spat_hand.is_some() && self.any(Cake::Done) {
            "Slide under to lift it!"
        } else if let Held::Hand(_) = self.jug_state {
            if self.pouring_on.is_some() {
                "Keep holding to pour!"
            } else {
                "Hold over the griddle to pour!"
            }
        } else if self.jug_state == Held::Rest && self.any(Cake::Empty) {
            "Pick up the jug!"
        } else {
            ""
        };
        if line != self.prompt_text {
            ctx.set_text(self.prompt, line);
            self.prompt_text = line;
        }
        let on = live && !line.is_empty();
        ctx.set_visible(self.prompt, on);
        if on {
            ctx.set_transform(self.prompt, Tf::at_v(self.w(PROMPT), z::HUD));
        }
        self.ring.show(ctx, if live { ring } else { None });
        if live && ctx.autoplay() {
            match bot {
                // (The bot's hand goes where its own reach takes it there.)
                Some((p, h)) => self
                    .bot
                    .reach(ctx, slot, self.w(self.reach.unassist(p)), h, None),
                None => self.bot.idle(ctx),
            }
        }
        plated
    }

    /// Batter streaming from the spout onto place `i`, the pancake growing
    /// there (a little towards where it falls).
    fn pour(&mut self, ctx: &mut Ctx, i: usize, spout: Vec2, dt: f32) {
        let k = self.lane.k;
        self.idle = 0.0;
        self.poured_any = true;
        let s = &mut self.spots[i];
        let land = Vec2::new(spout.x, s.home.y);
        let flow = dt / POUR_SECS;
        if s.amount == 0.0 {
            s.at = s.home;
            s.show(ctx, true, false, false);
            ctx.sound("pour.wav", 0.5);
            ctx.sound("sizzle.wav", 0.3);
            self.pour_sound = 0.0;
            ctx.log(&format!(
                "kitchen: {} pours at {:.1}",
                player_name(self.lane.slot),
                ctx.time()
            ));
        }
        s.amount = (s.amount + flow).min(1.0);
        s.size = 0.45 + 0.55 * s.amount.sqrt();
        // It spreads a little towards where the batter falls, staying in
        // its place.
        let room = (106.0 * s.k - CAKE_R.x * CAKE_K * s.k * s.size).max(0.0);
        s.at.x += ((land.x - s.at.x) * flow * 2.0).clamp(-4.0, 4.0);
        s.at.x = s.at.x.clamp(s.home.x - room, s.home.x + room);
        let at = s.at;
        s.place(ctx, &self.lane, at, Z_FOOD, 1.0, 0.0);
        let full = s.amount >= 1.0;
        self.pour_sound += dt;
        if self.pour_sound > 1.4 {
            self.pour_sound = 0.0;
            ctx.sound("pour.wav", 0.35);
        }
        let fall = (spout.y - at.y).max(10.0) * k;
        ctx.set_visible(self.stream, true);
        ctx.set_transform(
            self.stream,
            Tf::at_v(self.w(Vec2::new(spout.x, spout.y)), Z_TOOL + 0.5)
                .scaled_xy(Vec2::new(k, fall)),
        );
        if full {
            // Full: it cooks, and the pour moves on after a moment.
            self.next_t = NEXT_SECS;
        }
    }

    fn start_cooking(&mut self, ctx: &mut Ctx, kit: &mut Kit, i: usize) {
        let s = &mut self.spots[i];
        if s.cake != Cake::Empty || s.amount <= 0.0 {
            return;
        }
        ctx.log(&format!(
            "kitchen: {} poured {:.0}% of a pancake at {:.1}",
            player_name(self.lane.slot),
            s.amount * 100.0,
            ctx.time()
        ));
        s.cake = Cake::First;
        s.t = 0.0;
        // Bubbles come up all over it as it cooks, then pop.
        let n = s.bubbles.len();
        for (j, b) in s.bubbles.iter_mut().enumerate() {
            let a = kit.rand() * std::f32::consts::TAU;
            let r = 0.15 + 0.62 * kit.rand().sqrt();
            let p = Vec2::new(a.cos() * CAKE_R.x, a.sin() * CAKE_R.y) * r;
            b.at = 0.9 + 2.6 * (j as f32 + kit.rand()) / n as f32;
            b.popped = false;
            ctx.set_transform(
                b.node,
                Tf::at_v(p, 0.1 + j as f32 * 0.01).scaled(1.3 + 0.6 * kit.rand()),
            );
            ctx.set_visible(b.node, false);
        }
    }

    /// Every pancake cooks: bubbles rise and pop, the edge sets, steam
    /// rises, it glows when ready; the flip's arc.
    fn cook(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, dt: f32) {
        let k = self.lane.k;
        let now = ctx.time();
        let slot = self.lane.slot;
        let mut any = false;
        for (j, s) in self.spots.iter_mut().enumerate() {
            match s.cake {
                Cake::Empty | Cake::Lifted => continue,
                _ => {}
            }
            any = true;
            s.t += dt;
            match s.cake {
                Cake::First => {
                    for b in &mut s.bubbles {
                        if s.t > b.at && !b.popped {
                            if s.t > b.at + 0.7 {
                                b.popped = true;
                                ctx.set_mesh(b.node, m.popped);
                            } else {
                                ctx.set_mesh(b.node, m.bubble);
                                ctx.set_visible(b.node, true);
                            }
                        }
                    }
                    if s.t > FIRST_SECS * 0.55 {
                        ctx.set_visible(s.edge, true);
                    }
                    if s.t > FIRST_SECS {
                        s.cake = Cake::Flip;
                        s.t = 0.0;
                        ctx.sound("core:tick", 0.35);
                    }
                }
                Cake::Flip | Cake::Done => {
                    let r = s.size.max(0.45) * s.k;
                    pulse_glow(
                        ctx,
                        s.glow,
                        self.lane.at(s.at),
                        Vec2::splat(k * r * 0.8),
                        Z_FOOD - 0.3,
                    );
                }
                Cake::Flipping => {
                    // Up in an arc, turning over, and down golden side up.
                    let u = (s.t / FLIP_SECS).min(1.0);
                    let a = std::f32::consts::PI * u;
                    let squash = a.cos().abs().max(0.08);
                    if u > 0.5 {
                        s.show(ctx, false, false, true);
                        for b in &s.bubbles {
                            ctx.set_visible(b.node, false);
                        }
                    }
                    s.place(
                        ctx,
                        &self.lane,
                        s.at + Vec2::new(0.0, 240.0 * a.sin()),
                        Z_FLY,
                        squash,
                        0.25 * (2.0 * a).sin(),
                    );
                    if u >= 1.0 {
                        s.place(ctx, &self.lane, s.at, Z_FOOD, 1.0, 0.0);
                        s.cake = Cake::Second;
                        s.t = 0.0;
                        ctx.sound("plop.wav", 0.5);
                        ctx.sound("sizzle.wav", 0.4);
                        if kit.rand() < 0.35 {
                            let words = ["Great flip!", "Golden!", "Nice one!", "Flip-tastic!"];
                            let w = words[(kit.rand() * 4.0) as usize % 4];
                            kit.announcer
                                .say(ctx, w, player_light(slot), 64.0, 330.0, 1.0);
                        }
                    }
                }
                Cake::Second => {
                    if s.t > SECOND_SECS {
                        s.cake = Cake::Done;
                        s.t = 0.0;
                        ctx.sound("core:tick", 0.35);
                    }
                }
                _ => {}
            }
            if !matches!(s.cake, Cake::Flip | Cake::Done) {
                ctx.set_visible(s.glow, false);
            }
            // A wisp of steam rising off it.
            let p = (now * 0.45 + j as f32 * 0.27).fract();
            let at = s.at + Vec2::new(14.0 * (now * 1.3 + j as f32).sin(), 20.0 + 150.0 * p);
            ctx.set_visible(s.steam, true);
            ctx.set_transform(
                s.steam,
                Tf::at_v(self.lane.at(at), Z_FLY - 1.0).scaled(k * (0.5 + 0.8 * p)),
            );
        }
        if any {
            self.sizzle += dt;
            if self.sizzle > 2.4 {
                self.sizzle = 0.0;
                ctx.sound("sizzle.wav", 0.18);
            }
        }
    }

    /// The spatula goes back in its crock by itself, from `grip`.
    fn spatula_back(&mut self, ctx: &mut Ctx, m: &Meshes, grip: Vec2) {
        self.spat_state = Held::Back(grip, 0.0, 0.0);
        self.spat_left = false;
        self.under = None;
        ctx.set_mesh(self.spatula, m.spat_r);
    }

    /// Onto the plate: the pancake from place `i` slides onto this cook's
    /// stack (butter on top), and the place is free again.
    fn serve(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, i: usize) {
        let k = self.lane.k;
        let top = self.stack_top();
        let s = &self.spots[i];
        let n = self.stack.len().min(10) as f32;
        let f = Flight {
            arc: 30.0 * k,
            scale: (k * 0.8 * s.size.max(0.45), k * 0.72),
            keep: true,
            z: Z_SET + 2.0 + n * 0.05,
            ..Flight::new(m.stacked, self.w(s.at), self.w(top), 0.3)
        };
        let node = kit.fly(ctx, f);
        self.stack.push(node);
        ctx.set_visible(self.butter, true);
        ctx.set_transform(
            self.butter,
            Tf::at_v(self.w(top + Vec2::new(0.0, 14.0)), Z_SET + 2.8).scaled(k * 0.65),
        );
        ctx.sound("core:pop2", 0.45);
        self.spots[i].reset(ctx);
        self.put.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::GRIDDLE;

    #[test]
    fn everything_is_within_easy_reach() {
        // Where the hand goes: the jug, pouring over each place, the
        // spatula in its crock, under each pancake, over the plate (either
        // hand).
        let mut points = vec![("jug", JUG_REST), ("crock", SPATULA_GRIP), ("plate", PLATE)];
        for (c, _) in GRIDDLE_SPOTS {
            points.push(("pouring", c + Vec2::new(0.0, POUR_HEIGHT * 0.5)));
            for h in [0, 1] {
                points.push(("under a pancake", c - blade_off(h)));
            }
        }
        for h in [0, 1] {
            // (Its drop area is wide: a hand stopping short, nearer the
            // body by half of it, still lands it.)
            points.push((
                "over the plate",
                PLATE + Vec2::new(-PLATE_RX * 0.8, 60.0) - blade_off(h),
            ));
        }
        crate::grab::tests::check_reach(&points);
    }

    #[test]
    fn hands_at_rest_never_pour() {
        let reach = Reach::of(Vec2::new(0.0, 170.0), 224.0);
        for x in [-67.0, 67.0] {
            let p = reach.assist(Vec2::new(x, -75.0));
            assert!(p.y <= OVER_Y, "a hand hanging down pours");
        }
    }

    #[test]
    fn the_places_are_on_the_griddle() {
        for (c, k) in GRIDDLE_SPOTS {
            let r = CAKE_R * CAKE_K * k;
            assert!(
                c.x.abs() + r.x < GRIDDLE[1].x - 20.0
                    && c.y - r.y > GRIDDLE[0].y
                    && c.y + r.y < GRIDDLE[2].y
            );
        }
    }
}
