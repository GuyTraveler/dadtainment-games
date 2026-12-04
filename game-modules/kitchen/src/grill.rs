//! Burgers and corn, in two close-up phases. Every cook makes three
//! burgers and three ears of corn (the strip over their station fills in
//! as they go).
//!
//! 1. **The grill.** The tongs are already in the cook's hand (whichever
//!    hand they hold up). Pick a raw patty or a cob off the platter and
//!    hold it over the grate: on it goes, sizzling. A patty's edge browns as
//!    its underside sears; when it glows, hold the tongs on it: it flips
//!    with a flare-up of flame. Corn is turned twice (CORN_TURNS) as it glows.
//!    Done, each goes onto its plate (patties right, corn below them).
//! 2. **The dressing table** (dress.rs), once everyone's grilling is done:
//!    "Time to dress them up!", and the scene changes to a picnic table.
//!    Build each burger on its bun and butter and salt each cob.
//!
//! Every grab point is within easy reach of the cook's spot, read from
//! their own body (grab.rs `Reach`). Nothing burns: food waits, glowing,
//! until it's turned. If a phase goes on very long, it kindly finishes
//! what's left, one thing at a time.

use dadtainment_sdk::ui::{gold, player_light, player_name, z};
use dadtainment_sdk::{Ctx, MeshId, Node, Tf, Vec2};

use crate::art;
use crate::dress::Dress;
use crate::grab::{self, BotHand, DROP_SECS, Hover, Reach, Ring};
use crate::pieces::{self, TONGS_TIP};
use crate::stations::{
    Arms, Flight, Kit, Lane, Library, Z_FLY, Z_FOOD, Z_SET, Z_TOOL, despawn_all, hint, prompt,
    pulse_glow, show_hint, spawn,
};

// The station's own drawing (round the cook's middle).
const PATTY_SLOTS: [Vec2; 2] = [Vec2::new(-112.0, -45.0), Vec2::new(112.0, -45.0)];
const CORN_SLOT: Vec2 = Vec2::new(0.0, -165.0);
/// The tongs' hook (where they hang while no hand is seen).
const TONGS_REST: Vec2 = Vec2::new(-300.0, 215.0);
/// Raw food on the left shelf; what's grilled on the right.
/// (Laid out round the cook: nothing further out than a forearm past the
/// shoulders, in their reach; the shelves' inner halves.)
const PLATTER: Vec2 = Vec2::new(-292.0, -40.0);
const PLATTER_PATTY: [Vec2; 2] = [Vec2::new(-310.0, -34.0), Vec2::new(-262.0, -30.0)];
const PLATTER_CORN: Vec2 = Vec2::new(-292.0, -62.0);
const PATTY_PLATE: Vec2 = Vec2::new(305.0, 10.0);
const CORN_PLATE: Vec2 = Vec2::new(305.0, -112.0);
const PATTY_K: f32 = 0.62;
const CORN_K: f32 = 0.8;
/// Each cook's three-and-three, on a strip over their station.
pub const PROGRESS: Vec2 = Vec2::new(0.0, 330.0);
const PROGRESS_K: f32 = 0.7;
/// The cook's line under their station.
pub const PROMPT: Vec2 = Vec2::new(0.0, -350.0);

/// Burgers and corn each cook makes.
pub const PER_COOK: u32 = 3;
/// Holding the tongs on something this long flips it, turns it or picks
/// it up.
const TONGS_SECS: f32 = 0.35;
/// How near the tongs' jaws must be to pick something up, and to put it
/// down.
const PICK_R: f32 = 100.0;
const DROP_R: f32 = 120.0;
const PATTY_SIDE_SECS: [f32; 2] = [4.5, 3.5];
const CORN_SIDE_SECS: f32 = 2.2;
const CORN_TURNS: u32 = 2;
/// A flick of the tongs' hand (up) this near something ready flips or
/// turns it at once.
const FLICK_R: f32 = 200.0;
const TURN_SECS: f32 = 0.6;
/// A hand out of sight this long: the tongs go to the other hand (or back
/// on their hook).
const LOST_SECS: f32 = 0.6;
/// The other hand held up this long, while the tongs' hand hangs down:
/// they change hands.
const SWAP_SECS: f32 = 0.8;
/// After this long in a phase, it helps: one thing finished every
/// `HELP_EVERY` seconds until everyone's done.
pub const HELP_SECS: [f32; 2] = [120.0, 90.0];
pub const HELP_EVERY: f32 = 1.5;
/// Everyone's grilling done: the dressing table comes this long after;
/// everyone's dressing done: the station ends this long after.
const MOVE_SECS: f32 = 1.8;
const END_SECS: f32 = 2.5;
/// Autoplay: the second cook's bot starts this much later.
pub const BOT_LATE: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Food {
    Patty,
    Corn,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cook {
    Cooking,
    /// Ready to flip or turn (it waits).
    Ready,
    Turning,
    /// Ready to come off.
    Done,
}

/// What the tongs carry.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Carry {
    RawPatty,
    RawCorn,
    Patty,
    Corn,
}

/// Something on the grate.
#[derive(Clone, Copy, PartialEq, Debug)]
struct OnGrill {
    food: Food,
    cook: Cook,
    t: f32,
    /// A patty's sides done, or the corn's turns.
    turns: u32,
}

struct Slot {
    at: Vec2,
    item: Option<OnGrill>,
    node: Node,
    sear: Node,
    glow: Node,
    smoke: Node,
    flare: Node,
    flare_t: f32,
}

/// A cook's three-and-three over their station: pale until made, each
/// filling in (with a pop) as it's done. The grill's are grilled patties
/// and cobs; the dressing table's burgers and dressed cobs.
pub struct Strip {
    icons: [Node; 6],
    pops: [f32; 6],
    full: [MeshId; 2],
}

impl Strip {
    fn at(i: usize) -> (Vec2, f32) {
        let x = [-262.0, -170.0, -78.0, 78.0, 170.0, 262.0][i];
        if i < 3 {
            (Vec2::new(x, -6.0), 0.55)
        } else {
            (Vec2::new(x, -2.0), 0.34)
        }
    }

    /// Starts again, pale (`ghost`) until made (`full`): patties, then
    /// corn.
    pub fn reset(&mut self, ctx: &mut Ctx, ghost: [MeshId; 2], full: [MeshId; 2]) {
        self.full = full;
        for (i, n) in self.icons.iter().enumerate() {
            ctx.set_mesh(*n, ghost[(i >= 3) as usize]);
            let (p, s) = Strip::at(i);
            ctx.set_transform(*n, Tf::at_v(p, 0.1).scaled(s));
        }
        self.pops = [9.0; 6];
    }

    /// Icon `i` (0..3 the patties or burgers, 3..6 the corn) fills in.
    pub fn fill(&mut self, ctx: &mut Ctx, i: usize) {
        if i < 6 {
            self.pops[i] = 0.0;
            ctx.sound("core:pop", 0.3);
        }
    }

    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        for i in 0..6 {
            if self.pops[i] >= 0.4 {
                continue;
            }
            if self.pops[i] == 0.0 {
                ctx.set_mesh(self.icons[i], self.full[(i >= 3) as usize]);
            }
            self.pops[i] += dt;
            let u = (self.pops[i] / 0.4).min(1.0);
            let (p, s) = Strip::at(i);
            ctx.set_transform(
                self.icons[i],
                Tf::at_v(p, 0.1).scaled(s * (1.0 + 0.4 * (std::f32::consts::PI * u).sin())),
            );
        }
    }
}

struct GrillLane {
    lane: Lane,
    reach: Reach,
    slots: [Slot; 3],
    tongs: Node,
    tongs_hand: Option<usize>,
    /// Seconds the tongs' hand has been out of sight; the other hand held
    /// up.
    lost: f32,
    swap: f32,
    /// Where the tongs were last drawn (they wait there while their hand
    /// is briefly lost).
    grip: Vec2,
    carry: Option<Carry>,
    carried: Node,
    platter_patties: [Node; 2],
    platter_corn: Node,
    /// What's on the platter (patty spots, the corn), and raw food coming
    /// back onto it (seconds to go).
    platter: [bool; 3],
    refill: [f32; 3],
    patties_used: u32,
    corn_used: u32,
    /// Grilled and on their plates.
    patties: u32,
    corn: u32,
    plated: Vec<Node>,
    pick: Hover,
    put: Hover,
    ring: Ring,
    arms: Arms,
    hint: Node,
    hint_text: &'static str,
    prompt: Node,
    prompt_text: String,
    bot: BotHand,
    bot_wait: f32,
    sizzle: f32,
    help_t: f32,
    /// Done, and the grill tidied up.
    tidied: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Grill,
    /// Everyone's grilling is done: on to the table in a moment.
    Moving(f32),
    Dress,
}

pub struct Grill {
    phase: Phase,
    lanes: Vec<GrillLane>,
    dress: Option<Dress>,
    /// The grill's scene (gone at the table); the strips, kept.
    nodes: Vec<Node>,
    keep: Vec<Node>,
    strips: Vec<Strip>,
    lane_list: Vec<Lane>,
    /// Burgers and corn finished at the table.
    pub burgers: u32,
    pub corn: u32,
    /// Seconds into this phase (cooking).
    t: f32,
    helping: bool,
    /// Seconds since everyone finished.
    all_done: f32,
    meshes: Meshes,
}

#[derive(Clone, Copy)]
struct Meshes {
    raw: MeshId,
    cooked: MeshId,
    corn: [MeshId; 4],
}

impl Grill {
    pub fn new(ctx: &mut Ctx, lib: &mut Library, lanes: &[Lane]) -> Self {
        let mut nodes = Vec::new();
        let set = lib.get(ctx, "yard", false, art::yard);
        spawn(ctx, &mut nodes, set, None, Tf::at(0.0, 0.0, z::STAGE));
        let cart = lib.get(ctx, "grill_cart", false, art::grill_cart);
        let platter = lib.get(ctx, "platter_grill", false, || pieces::platter(82.0));
        let plate = lib.get(ctx, "plate_grill", false, || pieces::plate(68.0));
        let tongs = lib.get(ctx, "tongs", false, pieces::tongs);
        let sear = lib.get(ctx, "patty_sear", false, pieces::patty_sear);
        let smoke = lib.get(ctx, "smoke_puff", false, pieces::smoke_puff);
        let flare = lib.get(ctx, "flare", false, pieces::flare);
        let strip_m = lib.get(ctx, "grill_strip", false, pieces::progress_strip);
        let glow = lib.glow(ctx);
        let corn_keys = ["corn_0", "corn_1", "corn_2", "corn_3"];
        let mut corn = [MeshId(0); 4];
        for (level, key) in corn_keys.into_iter().enumerate() {
            corn[level] = lib.get(ctx, key, false, || pieces::corn_level(level as u32));
        }
        let meshes = Meshes {
            raw: lib.get(ctx, "patty_raw", false, pieces::patty_raw),
            cooked: lib.get(ctx, "patty_cooked", false, pieces::patty_cooked),
            corn,
        };
        let ghosts = [
            lib.get(ctx, "patty_ghost", false, || {
                pieces::ghost(pieces::patty_cooked())
            }),
            lib.get(ctx, "corn_ghost", false, || {
                pieces::ghost(pieces::corn_level(3))
            }),
        ];
        let mut out = Grill {
            phase: Phase::Grill,
            lanes: Vec::new(),
            dress: None,
            nodes,
            keep: Vec::new(),
            strips: Vec::new(),
            lane_list: lanes.to_vec(),
            burgers: 0,
            corn: 0,
            t: 0.0,
            helping: false,
            all_done: 0.0,
            meshes,
        };
        for &lane in lanes {
            let k = lane.k;
            let n = &mut out.nodes;
            let at = |p: Vec2| lane.at(p);
            spawn(
                ctx,
                n,
                cart,
                None,
                Tf::at_v(at(Vec2::ZERO), z::STAGE + 0.5).scaled(k),
            );
            let accent = lib.accent(
                ctx,
                ["grill_accent_0", "grill_accent_1"],
                lane.slot,
                art::grill_accent,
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
                platter,
                None,
                Tf::at_v(at(PLATTER), Z_SET).scaled(k),
            );
            spawn(
                ctx,
                n,
                plate,
                None,
                Tf::at_v(at(PATTY_PLATE), Z_SET).scaled(k),
            );
            spawn(
                ctx,
                n,
                plate,
                None,
                Tf::at_v(at(CORN_PLATE), Z_SET).scaled(k),
            );
            let slots = [PATTY_SLOTS[0], PATTY_SLOTS[1], CORN_SLOT].map(|p| {
                let g = spawn(ctx, n, glow, None, Tf::at(0.0, -3000.0, Z_FOOD - 0.5));
                let node = spawn(
                    ctx,
                    n,
                    meshes.raw,
                    None,
                    Tf::at_v(at(p), Z_FOOD).scaled(k * PATTY_K),
                );
                let s = spawn(ctx, n, sear, Some(node), Tf::at(0.0, 0.0, 0.1));
                let sm = spawn(ctx, n, smoke, None, Tf::at(0.0, -3000.0, Z_FLY - 1.0));
                let f = spawn(ctx, n, flare, None, Tf::at(0.0, -3000.0, Z_FLY - 0.5));
                for x in [g, node, s, sm, f] {
                    ctx.set_visible(x, false);
                }
                Slot {
                    at: p,
                    item: None,
                    node,
                    sear: s,
                    glow: g,
                    smoke: sm,
                    flare: f,
                    flare_t: 9.0,
                }
            });
            let platter_patties = PLATTER_PATTY.map(|p| {
                spawn(
                    ctx,
                    n,
                    meshes.raw,
                    None,
                    Tf::at_v(at(p), Z_SET + 0.6).scaled(k * 0.42),
                )
            });
            let platter_corn = spawn(
                ctx,
                n,
                meshes.corn[0],
                None,
                Tf::at_v(at(PLATTER_CORN), Z_SET + 0.7).scaled(k * 0.4),
            );
            let tongs_node = spawn(
                ctx,
                n,
                tongs,
                None,
                Tf::at_v(at(TONGS_REST), Z_SET + 1.0).scaled(k),
            );
            let carried = spawn(ctx, n, meshes.raw, None, Tf::at(0.0, -3000.0, Z_TOOL - 0.5));
            ctx.set_visible(carried, false);
            let ring = Ring::spawn(ctx, lib, lane.slot, n);
            let arms = Arms::spawn(ctx, lib, lane.slot, n);
            let h = hint(ctx, n, "FLIP!", lane.slot);
            let pr = prompt(ctx, n, lane.slot);
            let bot = BotHand::spawn(ctx, n, lane.x);
            // The strip stays through both phases.
            let strip_node = spawn(
                ctx,
                &mut out.keep,
                strip_m,
                None,
                Tf::at_v(at(PROGRESS), z::HUD - 2.0).scaled(k * PROGRESS_K),
            );
            let icons = [0, 1, 2, 3, 4, 5].map(|i| {
                spawn(
                    ctx,
                    &mut out.keep,
                    ghosts[(i >= 3) as usize],
                    Some(strip_node),
                    Tf::IDENTITY,
                )
            });
            let mut strip = Strip {
                icons,
                pops: [9.0; 6],
                full: [meshes.cooked, meshes.corn[3]],
            };
            strip.reset(ctx, ghosts, [meshes.cooked, meshes.corn[3]]);
            out.strips.push(strip);
            out.lanes.push(GrillLane {
                lane,
                reach: Reach::default(),
                slots,
                tongs: tongs_node,
                tongs_hand: None,
                lost: 0.0,
                swap: 0.0,
                grip: TONGS_REST,
                carry: None,
                carried,
                platter_patties,
                platter_corn,
                platter: [true; 3],
                refill: [0.0; 3],
                patties_used: 0,
                corn_used: 0,
                patties: 0,
                corn: 0,
                plated: Vec::new(),
                pick: Hover::default(),
                put: Hover::default(),
                ring,
                arms,
                hint: h,
                hint_text: "FLIP!",
                prompt: pr,
                prompt_text: String::new(),
                bot,
                bot_wait: 0.0,
                sizzle: 0.0,
                help_t: 0.0,
                tidied: false,
            });
        }
        out
    }

    /// Everyone's three burgers and three corn are made and dressed (and a
    /// moment to enjoy it has passed).
    pub fn finished(&self) -> bool {
        self.all_done > END_SECS
    }

    pub fn update(&mut self, ctx: &mut Ctx, kit: &mut Kit, lib: &mut Library, live: bool) {
        let dt = ctx.dt();
        for s in &mut self.strips {
            s.update(ctx, dt);
        }
        if live {
            self.t += dt;
        }
        match self.phase {
            Phase::Grill => {
                let m = self.meshes;
                let going: Vec<usize> = self
                    .lanes
                    .iter()
                    .filter(|l| !l.done())
                    .map(|l| l.lane.slot)
                    .collect();
                if live && !self.helping && !going.is_empty() && self.t > HELP_SECS[0] {
                    self.helping = true;
                    kit.announcer
                        .say(ctx, "Let's finish up together!", gold(), 70.0, 330.0, 1.6);
                }
                for (l, strip) in self.lanes.iter_mut().zip(self.strips.iter_mut()) {
                    let was_done = l.done();
                    // A cook who's finished cheers the other on.
                    let cheer = going.iter().copied().find(|&s| s != l.lane.slot);
                    l.update(ctx, kit, &m, strip, live, self.helping, cheer);
                    if !was_done && l.done() {
                        ctx.sound("ding.wav", 0.5);
                        ctx.log(&format!(
                            "kitchen: {} has grilled everything at {:.1}",
                            player_name(l.lane.slot),
                            ctx.time()
                        ));
                    }
                }
                if live && self.lanes.iter().all(|l| l.done()) {
                    kit.announcer.say(
                        ctx,
                        "All grilled! Time to dress them up!",
                        gold(),
                        80.0,
                        330.0,
                        2.2,
                    );
                    ctx.sound("core:fanfare", 0.4);
                    self.phase = Phase::Moving(0.0);
                }
            }
            Phase::Moving(t) => {
                // (The grills tidy up: the tongs back on their hooks.)
                let m = self.meshes;
                for (l, strip) in self.lanes.iter_mut().zip(self.strips.iter_mut()) {
                    l.update(ctx, kit, &m, strip, live, false, None);
                }
                self.phase = Phase::Moving(t + dt);
                if t + dt > MOVE_SECS {
                    self.to_table(ctx, kit, lib);
                }
            }
            Phase::Dress => {
                let Some(d) = self.dress.as_mut() else { return };
                if live && !self.helping && !d.all_done() && self.t > HELP_SECS[1] {
                    self.helping = true;
                    kit.announcer
                        .say(ctx, "Let's finish up together!", gold(), 70.0, 330.0, 1.6);
                }
                let (b, c) = d.update(ctx, kit, &mut self.strips, live, self.helping);
                self.burgers += b;
                self.corn += c;
                if b > 0 && self.burgers % 2 == 1 {
                    kit.announcer.say(
                        ctx,
                        ["Burger time!", "Looks delicious!", "What a burger!"]
                            [(self.burgers / 2) as usize % 3],
                        gold(),
                        70.0,
                        330.0,
                        1.2,
                    );
                }
                if d.all_done() {
                    if self.all_done == 0.0 {
                        kit.announcer.say(
                            ctx,
                            "Burgers and corn for everyone!",
                            gold(),
                            80.0,
                            330.0,
                            2.0,
                        );
                    }
                    self.all_done += dt;
                }
            }
        }
    }

    /// Everyone's grilling is done: the grill goes and the picnic table
    /// comes, with what each cook grilled on it.
    fn to_table(&mut self, ctx: &mut Ctx, kit: &mut Kit, lib: &mut Library) {
        for l in &mut self.lanes {
            despawn_all(ctx, &mut l.plated);
        }
        self.lanes.clear();
        despawn_all(ctx, &mut self.nodes);
        kit.clear(ctx);
        let dress = Dress::new(ctx, lib, &self.lane_list, &mut self.nodes);
        for s in &mut self.strips {
            s.reset(ctx, dress.ghosts, dress.full);
        }
        self.dress = Some(dress);
        self.phase = Phase::Dress;
        self.t = 0.0;
        self.helping = false;
        ctx.sound("ding.wav", 0.6);
        kit.announcer
            .say(ctx, "Time to dress them up!", gold(), 90.0, 330.0, 2.0);
        ctx.log(&format!(
            "kitchen: to the dressing table at {:.1}",
            ctx.time()
        ));
    }

    /// (Tests:) where the first cook's hand should be now (world), and
    /// whether the station is helping.
    #[cfg(test)]
    pub fn goal(&self) -> Option<(Vec2, Option<usize>)> {
        match self.phase {
            Phase::Grill => self.lanes.first().and_then(|l| l.bot.goal),
            Phase::Moving(_) => None,
            Phase::Dress => self.dress.as_ref().and_then(|d| d.goal(0)),
        }
    }

    #[cfg(test)]
    pub fn helping(&self) -> bool {
        self.helping
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        for l in &mut self.lanes {
            despawn_all(ctx, &mut l.plated);
        }
        if let Some(d) = self.dress.as_mut() {
            d.clear(ctx);
        }
        despawn_all(ctx, &mut self.nodes);
        despawn_all(ctx, &mut self.keep);
    }
}

impl GrillLane {
    fn w(&self, p: Vec2) -> Vec2 {
        self.lane.at(p)
    }

    fn done(&self) -> bool {
        self.patties >= PER_COOK && self.corn >= PER_COOK
    }

    fn slot_scale(&self, food: Food) -> f32 {
        self.lane.k * if food == Food::Patty { PATTY_K } else { CORN_K }
    }

    fn platter_node(&self, i: usize) -> Node {
        if i < 2 {
            self.platter_patties[i]
        } else {
            self.platter_corn
        }
    }

    /// Raw patties not yet taken off the platter (some may be on it).
    fn patties_to_come(&self) -> u32 {
        PER_COOK.saturating_sub(self.patties_used)
    }

    /// Takes raw food off the platter (spot `i`): another comes only if
    /// it's still needed.
    fn take_raw(&mut self, ctx: &mut Ctx, i: usize) {
        self.platter[i] = false;
        ctx.set_visible(self.platter_node(i), false);
        if i < 2 {
            self.patties_used += 1;
            let on = self.platter[..2].iter().filter(|p| **p).count() as u32;
            if self.patties_to_come() > on {
                self.refill[i] = 1.2;
            }
        } else {
            self.corn_used += 1;
            if self.corn_used < PER_COOK {
                self.refill[2] = 1.2;
            }
        }
    }

    /// Raw food back on the platter (the tongs lost it on the way).
    fn untake_raw(&mut self, corn: bool) {
        if corn {
            self.corn_used = self.corn_used.saturating_sub(1);
            self.refill[2] = 0.01;
        } else {
            self.patties_used = self.patties_used.saturating_sub(1);
            if let Some(i) = (0..2).find(|&i| !self.platter[i] && self.refill[i] <= 0.0) {
                self.refill[i] = 0.01;
            }
        }
    }

    /// One frame of this cook's grill (`help`: it finishes things for
    /// them; `cheer`: someone still grilling, once they're done).
    #[allow(clippy::too_many_arguments)]
    fn update(
        &mut self,
        ctx: &mut Ctx,
        kit: &mut Kit,
        m: &Meshes,
        strip: &mut Strip,
        live: bool,
        help: bool,
        cheer: Option<usize>,
    ) {
        let dt = ctx.dt();
        let k = self.lane.k;
        let slot = self.lane.slot;
        if live {
            self.reach.track(ctx.player(slot), &self.lane);
        }
        let raw = if live {
            [0, 1].map(|h| kit.motion.hand(slot, h).map(|p| self.lane.local(p)))
        } else {
            [None, None]
        };
        let hands = self.reach.hands(raw, dt);
        self.arms.show(ctx, &self.lane, &self.reach, hands);
        let mut ring: Option<(Vec2, f32, f32)> = None;
        let mut bot: Option<(Vec2, Option<usize>)> = None;

        self.cook(ctx, m, dt);
        // The platter fills up again (while more is needed).
        for i in 0..3 {
            if self.refill[i] > 0.0 {
                self.refill[i] -= dt;
                if self.refill[i] <= 0.0 {
                    self.platter[i] = true;
                    ctx.set_visible(self.platter_node(i), true);
                    ctx.sound("core:pop", 0.2);
                }
            }
        }

        if self.done() {
            if !self.tidied {
                self.tidied = true;
                self.tongs_hand = None;
                // All done: the tongs back on their hook, the grate tidied.
                self.drop_carry(ctx, kit, m, strip);
                ctx.set_transform(
                    self.tongs,
                    Tf::at_v(self.w(TONGS_REST), Z_SET + 1.0).scaled(k),
                );
                for i in 0..3 {
                    self.clear_slot(ctx, i);
                    ctx.set_visible(self.platter_node(i), false);
                }
            }
            let text = match cheer {
                Some(other) => format!("All grilled! Cheer on {}!", player_name(other)),
                None => String::from("All grilled!"),
            };
            self.set_prompt(ctx, &text, live);
            ctx.set_visible(self.hint, false);
            self.ring.show(ctx, None);
            if live {
                self.bot.idle(ctx);
            }
            return;
        }

        if help && live {
            self.help_t += dt;
            if self.help_t > HELP_EVERY {
                self.help_t = 0.0;
                self.help_out(ctx, kit, m, strip);
            }
        }

        // ---- the tongs: in the hand that's held up.
        let other = |h: usize| 1 - h;
        match self.tongs_hand {
            None => {
                let h = if hands[1].is_some() {
                    Some(1)
                } else if hands[0].is_some() {
                    Some(0)
                } else {
                    None
                };
                if let Some(h) = h {
                    self.tongs_hand = Some(h);
                    self.lost = 0.0;
                    ctx.sound("core:catch", 0.3);
                }
            }
            Some(h) => {
                if hands[h].is_none() {
                    self.lost += dt;
                    if self.lost > LOST_SECS {
                        self.lost = 0.0;
                        if hands[other(h)].is_some() {
                            self.tongs_hand = Some(other(h));
                        } else if live {
                            // Out of sight: back on their hook (and what
                            // they held back where it came from).
                            self.tongs_hand = None;
                            self.drop_carry(ctx, kit, m, strip);
                            self.grip = TONGS_REST;
                            ctx.set_transform(
                                self.tongs,
                                Tf::at_v(self.w(TONGS_REST), Z_SET + 1.0).scaled(k),
                            );
                        }
                    }
                } else {
                    self.lost = 0.0;
                    // The other hand up while this one hangs down: over
                    // they go.
                    let low = |p: Option<Vec2>| p.is_none_or(|p| self.reach.height(p) < -0.85);
                    let up = raw[other(h)].is_some_and(|p| self.reach.height(p) > -0.55);
                    self.swap = if up && low(raw[h]) {
                        self.swap + dt
                    } else {
                        0.0
                    };
                    if self.swap > SWAP_SECS {
                        self.swap = 0.0;
                        self.tongs_hand = Some(other(h));
                    }
                }
            }
        }
        if let Some(h) = self.tongs_hand {
            if let Some(grip) = hands[h] {
                self.grip = grip;
            }
            let grip = self.grip;
            let tip = grip + TONGS_TIP;
            ctx.set_transform(self.tongs, Tf::at_v(self.w(grip), Z_TOOL).scaled(k));
            if hands[h].is_some() {
                let goal = match self.carry {
                    None => self.with_tongs(ctx, kit, m, h, tip, dt, &mut ring),
                    Some(c) => self.carrying(ctx, kit, m, strip, c, tip, dt, &mut ring),
                };
                bot = Some((
                    goal.map_or(Vec2::new(0.0, 130.0), |g| g - TONGS_TIP),
                    Some(h),
                ));
            } else if let Some(c) = self.carry {
                self.hold_carried(ctx, c, tip);
            }
        }

        // ---- the hint (what to do next) and the cook's line.
        let (text, at) = self.next_hint();
        if let Some(text) = text.filter(|t| *t != self.hint_text) {
            ctx.set_text(self.hint, text);
            self.hint_text = text;
        }
        let mut p = self.w(at);
        // (Kept on screen at the station's outer ends.)
        let edge = ctx.field().x * 0.5 - 200.0;
        p.x = p.x.clamp(-edge, edge);
        show_hint(ctx, self.hint, p, live && text.is_some());
        let line = match self.carry {
            Some(Carry::RawPatty | Carry::RawCorn) => "Onto the grill!",
            Some(Carry::Patty) => "Onto the patty plate!",
            Some(Carry::Corn) => "Onto the corn plate!",
            None if self.patties_used == 0 && self.corn_used == 0 => {
                "Patties and corn onto the grill!"
            }
            None => "",
        };
        self.set_prompt(ctx, line, live);
        self.ring.show(ctx, if live { ring } else { None });
        if live {
            // (The second cook's bot starts a few seconds later: the two
            // finish at different times, as people do.)
            if slot == 1 && self.bot_wait < BOT_LATE {
                self.bot_wait += dt;
                bot = None;
            }
            match bot {
                // (The bot's hand goes where its own reach takes the tongs
                // there.)
                Some((p, h)) => self
                    .bot
                    .reach(ctx, slot, self.w(self.reach.unassist(p)), h, None),
                None => self.bot.idle(ctx),
            }
        }
    }

    fn set_prompt(&mut self, ctx: &mut Ctx, text: &str, live: bool) {
        if text != self.prompt_text {
            ctx.set_text(self.prompt, text);
            self.prompt_text = text.to_string();
        }
        let on = live && !text.is_empty();
        ctx.set_visible(self.prompt, on);
        if on {
            ctx.set_transform(self.prompt, Tf::at_v(self.w(PROMPT), z::HUD));
        }
    }

    /// The tongs empty: flip or turn what's ready, take off what's done,
    /// take raw food. Gives where a bot should hold them.
    #[allow(clippy::too_many_arguments)]
    fn with_tongs(
        &mut self,
        ctx: &mut Ctx,
        kit: &mut Kit,
        m: &Meshes,
        hand: usize,
        tip: Vec2,
        dt: f32,
        ring: &mut Option<(Vec2, f32, f32)>,
    ) -> Option<Vec2> {
        let k = self.lane.k;
        // A flick of the wrist anywhere near something ready flips or
        // turns it at once (the nearest).
        let ready = (0..3)
            .filter(|&i| self.slots[i].item.is_some_and(|it| it.cook == Cook::Ready))
            .min_by(|&a, &b| {
                self.slots[a]
                    .at
                    .distance(tip)
                    .total_cmp(&self.slots[b].at.distance(tip))
            });
        if let Some(i) = ready.filter(|&i| self.slots[i].at.distance(tip) < FLICK_R) {
            if kit.motion.flicked(self.lane.slot, hand) {
                self.turn(ctx, kit, i);
                self.pick.reset();
                return Some(self.slots[i].at);
            }
        }
        // (target id, where): 0..3 the grate's slots, 10/11 the platter's
        // patties, 12 its corn.
        let mut targets: Vec<(usize, Vec2)> = Vec::new();
        for (i, s) in self.slots.iter().enumerate() {
            if s.item
                .is_some_and(|it| matches!(it.cook, Cook::Ready | Cook::Done))
            {
                targets.push((i, s.at));
            }
        }
        let patty_room = self.slots[..2].iter().any(|s| s.item.is_none());
        for i in 0..2 {
            if patty_room && self.platter[i] {
                targets.push((10 + i, PLATTER_PATTY[i]));
            }
        }
        if self.slots[2].item.is_none() && self.platter[2] {
            targets.push((12, PLATTER_CORN));
        }
        let hits = grab::hits([Some(tip), None], &targets, PICK_R);
        if let Some((what, _)) = self.pick.step(dt, TONGS_SECS, &hits) {
            match what {
                0..=2 => {
                    let it = self.slots[what].item.unwrap();
                    if it.cook == Cook::Ready {
                        self.turn(ctx, kit, what);
                    } else {
                        // Off the grill, in the tongs.
                        self.clear_slot(ctx, what);
                        self.take(
                            ctx,
                            m,
                            if it.food == Food::Patty {
                                Carry::Patty
                            } else {
                                Carry::Corn
                            },
                        );
                    }
                }
                10 | 11 => {
                    self.take_raw(ctx, what - 10);
                    self.take(ctx, m, Carry::RawPatty);
                }
                _ => {
                    self.take_raw(ctx, 2);
                    self.take(ctx, m, Carry::RawCorn);
                }
            }
        } else if let Some((what, p)) = self.pick.progress(TONGS_SECS) {
            if let Some(&(_, at)) = targets.iter().find(|t| t.0 == what) {
                *ring = Some((self.w(at), 80.0 * k, p));
            }
        }
        // A bot does the most pressing thing first.
        let order = |id: usize| match id {
            0..=2 if self.slots[id].item.is_some_and(|it| it.cook == Cook::Ready) => 0,
            0..=2 => 1,
            10 | 11 => 2,
            _ => 3,
        };
        targets
            .iter()
            .min_by_key(|t| (order(t.0), t.0))
            .map(|t| t.1)
    }

    fn take(&mut self, ctx: &mut Ctx, m: &Meshes, c: Carry) {
        self.carry = Some(c);
        self.put.reset();
        let mesh = match c {
            Carry::RawPatty => m.raw,
            Carry::Patty => m.cooked,
            Carry::RawCorn => m.corn[0],
            Carry::Corn => m.corn[3],
        };
        ctx.set_mesh(self.carried, mesh);
        ctx.set_visible(self.carried, true);
        ctx.sound("core:catch", 0.35);
    }

    fn hold_carried(&self, ctx: &mut Ctx, c: Carry, tip: Vec2) {
        let k = self.lane.k;
        let scale = match c {
            Carry::RawPatty | Carry::Patty => k * PATTY_K,
            Carry::RawCorn | Carry::Corn => k * CORN_K,
        };
        ctx.set_transform(
            self.carried,
            Tf::at_v(self.w(tip + Vec2::new(0.0, -8.0)), Z_TOOL - 0.5).scaled(scale),
        );
    }

    /// Something in the tongs: held over where it goes, it goes there.
    #[allow(clippy::too_many_arguments)]
    fn carrying(
        &mut self,
        ctx: &mut Ctx,
        kit: &mut Kit,
        m: &Meshes,
        strip: &mut Strip,
        c: Carry,
        tip: Vec2,
        dt: f32,
        ring: &mut Option<(Vec2, f32, f32)>,
    ) -> Option<Vec2> {
        let k = self.lane.k;
        self.hold_carried(ctx, c, tip);
        let targets: Vec<(usize, Vec2)> = match c {
            Carry::RawPatty => (0..2)
                .filter(|&i| self.slots[i].item.is_none())
                .map(|i| (i, self.slots[i].at))
                .collect(),
            Carry::RawCorn => vec![(2, CORN_SLOT)],
            Carry::Patty => vec![(3, PATTY_PLATE)],
            Carry::Corn => vec![(4, CORN_PLATE)],
        };
        let hits = grab::hits([Some(tip), None], &targets, DROP_R);
        if let Some((to, _)) = self.put.step(dt, DROP_SECS, &hits) {
            self.carry = None;
            ctx.set_visible(self.carried, false);
            match c {
                Carry::RawPatty | Carry::RawCorn => {
                    let food = if c == Carry::RawPatty {
                        Food::Patty
                    } else {
                        Food::Corn
                    };
                    self.put_on_grate(ctx, m, to, food, Cook::Cooking, 0);
                    ctx.sound("sizzle.wav", 0.5);
                }
                Carry::Patty => self.plate(ctx, kit, m, strip, Food::Patty, tip),
                Carry::Corn => self.plate(ctx, kit, m, strip, Food::Corn, tip),
            }
        } else if let Some((to, p)) = self.put.progress(DROP_SECS) {
            if let Some(&(_, at)) = targets.iter().find(|t| t.0 == to) {
                *ring = Some((self.w(at), 90.0 * k, p));
            }
        }
        targets.first().map(|t| t.1)
    }

    fn put_on_grate(
        &mut self,
        ctx: &mut Ctx,
        m: &Meshes,
        to: usize,
        food: Food,
        cook: Cook,
        turns: u32,
    ) {
        let scale = self.slot_scale(food);
        let s = &mut self.slots[to];
        s.item = Some(OnGrill {
            food,
            cook,
            t: 0.0,
            turns,
        });
        let mesh = match (food, turns) {
            (Food::Patty, 0) => m.raw,
            (Food::Patty, _) => m.cooked,
            (Food::Corn, t) => m.corn[t.min(3) as usize],
        };
        let (node, at) = (s.node, s.at);
        ctx.set_mesh(node, mesh);
        ctx.set_visible(node, true);
        ctx.set_transform(node, Tf::at_v(self.lane.at(at), Z_FOOD).scaled(scale));
    }

    /// Grilled: onto its plate (from `from`), and its icon fills in.
    fn plate(
        &mut self,
        ctx: &mut Ctx,
        kit: &mut Kit,
        m: &Meshes,
        strip: &mut Strip,
        food: Food,
        from: Vec2,
    ) {
        let k = self.lane.k;
        let (mesh, to, scale, i) = match food {
            Food::Patty => {
                let n = self.patties as f32;
                (
                    m.cooked,
                    PATTY_PLATE + Vec2::new(-26.0 + 26.0 * n, 8.0 + 6.0 * n),
                    k * 0.5,
                    self.patties as usize,
                )
            }
            Food::Corn => {
                let n = self.corn as f32;
                (
                    m.corn[3],
                    CORN_PLATE + Vec2::new(0.0, 6.0 + 12.0 * n),
                    k * 0.5,
                    3 + self.corn as usize,
                )
            }
        };
        let node = kit.fly(
            ctx,
            Flight {
                arc: 40.0 * k,
                scale: (k * PATTY_K, scale),
                keep: true,
                z: Z_SET + 1.5 + self.plated.len() as f32 * 0.02,
                ..Flight::new(mesh, self.w(from), self.w(to), 0.3)
            },
        );
        self.plated.push(node);
        match food {
            Food::Patty => self.patties += 1,
            Food::Corn => self.corn += 1,
        }
        strip.fill(ctx, i);
        ctx.sound("core:pop2", 0.45);
        ctx.log(&format!(
            "kitchen: {} plates a grilled {:?} at {:.1}",
            player_name(self.lane.slot),
            food,
            ctx.time()
        ));
    }

    /// Lost the tongs mid-carry: what they held goes where it belongs.
    fn drop_carry(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, strip: &mut Strip) {
        let Some(c) = self.carry.take() else { return };
        ctx.set_visible(self.carried, false);
        self.put.reset();
        let from = self.grip + TONGS_TIP;
        match c {
            Carry::RawPatty => self.untake_raw(false),
            Carry::RawCorn => self.untake_raw(true),
            Carry::Patty => self.plate(ctx, kit, m, strip, Food::Patty, from),
            Carry::Corn => self.plate(ctx, kit, m, strip, Food::Corn, from),
        }
    }

    /// After a long while: the grill finishes one thing for this cook.
    fn help_out(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, strip: &mut Strip) {
        if self.carry.is_some() {
            self.drop_carry(ctx, kit, m, strip);
        } else if self.corn < PER_COOK {
            if self.slots[2].item.is_some() {
                self.clear_slot(ctx, 2);
            }
            self.corn_used = self.corn_used.max(self.corn + 1);
            self.plate(ctx, kit, m, strip, Food::Corn, CORN_SLOT);
        } else if self.patties < PER_COOK {
            let from = match (0..2).find(|&i| self.slots[i].item.is_some()) {
                Some(i) => {
                    self.clear_slot(ctx, i);
                    PATTY_SLOTS[i]
                }
                None => PLATTER,
            };
            self.patties_used = self.patties_used.max(self.patties + 1);
            self.plate(ctx, kit, m, strip, Food::Patty, from);
        }
    }

    /// Takes what's on a spot of the grate away.
    fn clear_slot(&mut self, ctx: &mut Ctx, i: usize) {
        let s = &mut self.slots[i];
        s.item = None;
        for x in [s.node, s.glow, s.smoke] {
            ctx.set_visible(x, false);
        }
    }

    /// Flipping a patty (a flare-up of flame) or turning the corn.
    fn turn(&mut self, ctx: &mut Ctx, kit: &mut Kit, i: usize) {
        let s = &mut self.slots[i];
        if let Some(it) = &mut s.item {
            it.cook = Cook::Turning;
            it.t = 0.0;
            ctx.set_visible(s.glow, false);
            ctx.log(&format!(
                "kitchen: {} turns {:?} at {:.1}",
                player_name(self.lane.slot),
                it.food,
                ctx.time()
            ));
            if it.food == Food::Patty {
                s.flare_t = 0.0;
                ctx.set_visible(s.flare, true);
                ctx.sound("flip.wav", 0.6);
                ctx.sound("sizzle.wav", 0.6);
                if kit.rand() < 0.4 {
                    let words = ["Sizzle!", "Great flip!", "Grill marks!"];
                    let w = words[(kit.rand() * 3.0) as usize % 3];
                    kit.announcer
                        .say(ctx, w, player_light(self.lane.slot), 60.0, 330.0, 0.9);
                }
            } else {
                ctx.sound("flip.wav", 0.35);
                ctx.sound("sizzle.wav", 0.3);
            }
        }
    }

    /// Everything on the grate cooks: smoke, the sear showing round a
    /// patty, glowing when ready, the flip's flare-up.
    fn cook(&mut self, ctx: &mut Ctx, m: &Meshes, dt: f32) {
        let k = self.lane.k;
        let now = ctx.time();
        let mut any = false;
        for (i, s) in self.slots.iter_mut().enumerate() {
            // The flare-up after a flip.
            if s.flare_t < 0.8 {
                s.flare_t += dt;
                let u = (s.flare_t / 0.8).min(1.0);
                // Up fast, dying down slower.
                let grow =
                    (std::f32::consts::PI * u.sqrt()).sin() * (1.0 + 0.08 * (now * 30.0).sin());
                ctx.set_transform(
                    s.flare,
                    Tf::at_v(self.lane.at(s.at + Vec2::new(0.0, -20.0)), Z_FLY - 0.5)
                        .scaled_xy(Vec2::new(k * (0.95 + 0.2 * grow), k * 1.6 * grow.max(0.01))),
                );
                if u >= 1.0 {
                    ctx.set_visible(s.flare, false);
                }
            }
            let Some(mut it) = s.item else {
                continue;
            };
            any = true;
            it.t += dt;
            let scale = k * if it.food == Food::Patty {
                PATTY_K
            } else {
                CORN_K
            };
            let pos = self.lane.at(s.at);
            match it.cook {
                Cook::Cooking => {
                    let side = if it.food == Food::Patty {
                        PATTY_SIDE_SECS[it.turns.min(1) as usize]
                    } else {
                        CORN_SIDE_SECS
                    };
                    if it.food == Food::Patty {
                        ctx.set_visible(s.sear, it.turns == 0 && it.t > side * 0.45);
                    }
                    if it.t > side {
                        it.t = 0.0;
                        let finished = match it.food {
                            Food::Patty => it.turns >= 1,
                            Food::Corn => it.turns >= CORN_TURNS,
                        };
                        it.cook = if finished { Cook::Done } else { Cook::Ready };
                        ctx.sound("core:tick", 0.3);
                    }
                }
                Cook::Ready | Cook::Done => {
                    let size = if it.food == Food::Patty {
                        Vec2::new(0.9, 1.0)
                    } else {
                        Vec2::new(1.3, 0.8)
                    };
                    pulse_glow(ctx, s.glow, pos, size * k, Z_FOOD - 0.5);
                }
                Cook::Turning => {
                    let u = (it.t / TURN_SECS).min(1.0);
                    let a = std::f32::consts::PI * u;
                    let lift = if it.food == Food::Patty { 110.0 } else { 40.0 };
                    let squash = a.cos().abs().max(0.08);
                    ctx.set_transform(
                        s.node,
                        Tf::at_v(pos + Vec2::new(0.0, lift * a.sin() * k), Z_FLY)
                            .scaled_xy(Vec2::new(scale, scale * squash))
                            .rotated(0.2 * (2.0 * a).sin()),
                    );
                    if u > 0.5 && it.t - dt <= TURN_SECS * 0.5 {
                        it.turns += 1;
                        match it.food {
                            Food::Patty => {
                                ctx.set_mesh(s.node, m.cooked);
                                ctx.set_visible(s.sear, false);
                            }
                            Food::Corn => ctx.set_mesh(
                                s.node,
                                m.corn[(it.turns * 3 / CORN_TURNS).min(3) as usize],
                            ),
                        }
                    }
                    if u >= 1.0 {
                        ctx.set_transform(s.node, Tf::at_v(pos, Z_FOOD).scaled(scale));
                        it.cook = Cook::Cooking;
                        it.t = 0.0;
                        ctx.sound("plop.wav", 0.3);
                    }
                }
            }
            // Smoke curling up while it's on.
            let p = (now * 0.5 + i as f32 * 0.33).fract();
            ctx.set_visible(s.smoke, true);
            ctx.set_transform(
                s.smoke,
                Tf::at_v(
                    pos + Vec2::new(20.0 * (now + i as f32).sin(), (30.0 + 220.0 * p) * k),
                    Z_FLY - 1.0,
                )
                .scaled(k * (0.6 + 1.0 * p)),
            );
            if it.cook != Cook::Ready && it.cook != Cook::Done {
                ctx.set_visible(s.glow, false);
            }
            s.item = Some(it);
        }
        if any {
            self.sizzle += dt;
            if self.sizzle > 2.2 {
                self.sizzle = 0.0;
                ctx.sound("sizzle.wav", 0.2);
            }
        }
    }

    fn next_hint(&self) -> (Option<&'static str>, Vec2) {
        let up = Vec2::new(0.0, 120.0);
        if self.carry.is_some() {
            return (None, Vec2::ZERO);
        }
        for s in &self.slots {
            if let Some(it) = s.item {
                match it.cook {
                    Cook::Ready => {
                        return (
                            Some(if it.food == Food::Patty {
                                "FLIP!"
                            } else {
                                "TURN!"
                            }),
                            s.at + up,
                        );
                    }
                    Cook::Done => return (Some("DONE!"), s.at + up),
                    _ => {}
                }
            }
        }
        (None, Vec2::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every grab point, as the tongs' hand must reach it (the jaws are
    /// below the hand).
    fn grab_points() -> Vec<(&'static str, Vec2)> {
        let mut v = vec![
            ("patty plate", PATTY_PLATE),
            ("corn plate", CORN_PLATE),
            ("corn slot", CORN_SLOT),
            ("platter corn", PLATTER_CORN),
        ];
        for p in PATTY_SLOTS {
            v.push(("patty slot", p));
        }
        for p in PLATTER_PATTY {
            v.push(("platter patty", p));
        }
        v.into_iter().map(|(n, p)| (n, p - TONGS_TIP)).collect()
    }

    #[test]
    fn everything_is_within_easy_reach() {
        crate::grab::tests::check_reach(&grab_points());
        for (_, reach) in crate::grab::tests::cooks() {
            for (_, at) in grab_points() {
                // (Back and forth: the hand there reaches it.)
                assert!(reach.assist(reach.unassist(at)).distance(at) < 0.5);
            }
        }
    }

    /// A small child at living-room distance (torso 120 world units),
    /// alone, plays a whole Burgers round (grill, then the dressing table)
    /// with imprecise, jittery hands seen by a 27 Hz camera: each reach
    /// aims a little off (up to a fifth of a torso), shakes, and moves at a
    /// child's pace. They finish, unhelped, in a reasonable time.
    #[test]
    fn a_jittery_child_finishes_the_burgers() {
        use dadtainment_sdk::landmark as lm;
        use dadtainment_sdk::protocol::{Input, LANDMARKS, Writer};

        let mut ctx = Ctx::default();
        let mut lib = Library::default();
        let mut kit = Kit::new();
        let lane = Lane {
            slot: 0,
            x: 0.0,
            k: 1.35,
        };
        let mut grill = Grill::new(&mut ctx, &mut lib, &[lane]);
        let torso = 120.0;
        let shoulders = Vec2::new(0.0, 20.0);
        let half = 0.34 * torso;
        let rest = [
            shoulders + Vec2::new(-half, -torso * 0.95),
            shoulders + Vec2::new(half, -torso * 0.95),
        ];
        let mut wrist = rest;
        let mut seed = 7u32;
        let mut rand = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        let (dt, pose_dt) = (1.0 / 60.0, 1.0 / 27.0);
        let (mut time, mut next_pose) = (0.0f32, 0.0f32);
        let mut aim: Option<(Vec2, Vec2)> = None;
        let mut helped = false;
        while !grill.finished() && time < 240.0 {
            time += dt;
            if time >= next_pose {
                next_pose += pose_dt;
                // Where the station wants the hand (the child's intention),
                // missed a little; the other hand hangs down.
                let goal = grill.goal();
                let mut want = rest;
                if let Some((at, hand)) = goal {
                    let h = hand.unwrap_or(if at.x >= shoulders.x { 1 } else { 0 });
                    let miss = match aim {
                        Some((a, m)) if a.distance(at) < 30.0 => m,
                        _ => {
                            let a = rand() * std::f32::consts::TAU;
                            Vec2::from_angle(a) * rand() * 0.2 * torso
                        }
                    };
                    aim = Some((at, miss));
                    want[h] = at + miss;
                }
                for h in 0..2 {
                    let step = want[h] - wrist[h];
                    let max = 2.5 * torso * pose_dt;
                    wrist[h] += step.clamp_length_max(max);
                    wrist[h] += Vec2::new(rand() - 0.5, rand() - 0.5) * 0.08 * torso;
                }
            }
            let mut joints = [[0.0f32; 3]; LANDMARKS];
            let mut put = |i: usize, p: Vec2| joints[i] = [p.x, p.y, 1.0];
            put(lm::NOSE, shoulders + Vec2::new(0.0, 0.45 * torso));
            put(lm::LEFT_SHOULDER, shoulders - Vec2::new(half, 0.0));
            put(lm::RIGHT_SHOULDER, shoulders + Vec2::new(half, 0.0));
            put(lm::LEFT_HIP, shoulders + Vec2::new(-0.25 * torso, -torso));
            put(lm::RIGHT_HIP, shoulders + Vec2::new(0.25 * torso, -torso));
            put(
                lm::LEFT_ELBOW,
                (shoulders - Vec2::new(half, 0.0) + wrist[0]) * 0.5,
            );
            put(
                lm::RIGHT_ELBOW,
                (shoulders + Vec2::new(half, 0.0) + wrist[1]) * 0.5,
            );
            put(lm::LEFT_WRIST, wrist[0]);
            put(lm::RIGHT_WRIST, wrist[1]);
            let mut input = Input {
                time,
                dt,
                field: [1920.0, 1080.0],
                ..Default::default()
            };
            input.players[0] = Some(joints);
            let mut w = Writer::default();
            input.encode(&mut w);
            assert!(ctx.begin_frame(&w.buf));
            kit.motion.track(&ctx);
            grill.update(&mut ctx, &mut kit, &mut lib, true);
            kit.step(&mut ctx);
            helped |= grill.helping();
        }
        assert!(
            grill.finished(),
            "the child didn't finish in {time:.0} s ({} burgers, {} corn)",
            grill.burgers,
            grill.corn
        );
        assert!(!helped, "the station had to help");
        assert!(time < 180.0, "it took {time:.0} s");
        eprintln!("a jittery small child finished the burgers in {time:.0} s");
    }

    #[test]
    fn hands_at_rest_touch_nothing() {
        let reach = Reach::of(Vec2::new(0.0, 170.0), 224.0);
        for x in [-67.0, 67.0] {
            let tip = reach.assist(Vec2::new(x, -75.0)) + TONGS_TIP;
            for (name, at) in grab_points() {
                assert!(
                    tip.distance(at + TONGS_TIP) > PICK_R,
                    "a resting hand is on the {name}"
                );
            }
        }
    }
}
