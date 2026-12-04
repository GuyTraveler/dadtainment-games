//! The burgers' second phase: the dressing table, close up, once
//! everyone's grilling is done. Each cook's grilled patties wait on a plate
//! and a grilled cob on its dish:
//! - **Burgers:** pick up a patty (hold a hand over it) and put it on the
//!   bun, then toppings from their board in any order (cheese, which melts,
//!   lettuce, tomato); the top bun finishes it. A hand lingering over the
//!   burger picks nothing up until it's moved away, so the top bun only
//!   goes on when it's fetched.
//! - **Corn:** take the butter knife from the dish and hold it over the cob
//!   (it's buttered, glistening), then the salt shaker over it (salt
//!   falls); done, it joins the burgers on the serving platter.
//!
//! Three of each per cook, then it's done. Everything is within easy reach
//! of the cook's spot (grab.rs `Reach`), and things are picked up with the
//! same hover as everywhere (a ring in the cook's colour fills).

use dadtainment_sdk::ui::{player_name, z};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Shape, Tf, Vec2, mix};

use crate::art;
use crate::grab::{self, BotHand, DROP_SECS, Hover, Reach, Ring};
use crate::grill::{BOT_LATE, HELP_EVERY, PER_COOK, PROMPT, Strip};
use crate::paint::soft_line;
use crate::pieces::{self, BUTTER_TIP, SALT_HOLES};
use crate::stations::{
    Arms, Flight, Kit, Lane, Library, Z_FLY, Z_FOOD, Z_SET, Z_TOOL, despawn_all, hint, prompt,
    show_hint, spawn,
};

// The station's own drawing (round the cook's middle).
const BUN_AT: Vec2 = Vec2::new(-165.0, -150.0);
const CORN_AT: Vec2 = Vec2::new(175.0, -150.0);
const PATTY_PLATE: Vec2 = Vec2::new(-290.0, -15.0);
const TOPPINGS_BOARD: Vec2 = Vec2::new(-175.0, 105.0);
/// The toppings (cheese, lettuce, tomato, the top bun) in a row on their
/// board, the top bun furthest from the burger.
const TOPPING_AT: [Vec2; 4] = [
    Vec2::new(-128.0, 100.0),
    Vec2::new(-40.0, 112.0),
    Vec2::new(-215.0, 95.0),
    Vec2::new(-305.0, 118.0),
];
const TOPPING_K: f32 = 0.8;
const BUTTER_AT: Vec2 = Vec2::new(240.0, 100.0);
const SALT_AT: Vec2 = Vec2::new(290.0, 0.0);
/// Where what's finished goes (nothing's picked up there).
/// (Between the burger and the corn, at the work's own height.)
const DONE_AT: Vec2 = Vec2::new(5.0, -30.0);
/// Hover to pick up, and how near (kind: big and quick).
const PICK_SECS: f32 = 0.4;
const PICK_R: f32 = 105.0;
const BURGER_R: f32 = 100.0;
/// The knife or shaker over the cob: how near, and the salt's shake.
const CORN_R: f32 = 130.0;
const SALT_SECS: f32 = 0.45;
/// After something goes on the burger, picking up waits this long (or
/// until that hand moves off it).
const AWAY_SECS: f32 = 0.6;
/// Over the cob, the shaker is held this high (its holes below the hand,
/// turned over).
const SALT_OVER: Vec2 = Vec2::new(0.0, 120.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Thing {
    Patty,
    Topping(usize),
    Butter,
    Salt,
}

#[derive(Clone, Copy)]
struct Meshes {
    cooked: MeshId,
    toppings: [MeshId; 4],
    melted: MeshId,
    burger: MeshId,
    corn: [MeshId; 3],
    knife: MeshId,
    shaker: MeshId,
    salt: MeshId,
}

struct DressLane {
    lane: Lane,
    reach: Reach,
    held: Option<(Thing, usize)>,
    held_node: Node,
    bun: Node,
    bun_wait: f32,
    layers: Vec<Node>,
    height: f32,
    patty_on: bool,
    toppings: [bool; 4],
    /// The hand that put something on the burger has moved away from it
    /// since (until then nothing is picked up: no top bun by accident);
    /// which hand last carried something.
    away: bool,
    last_hand: usize,
    since_drop: f32,
    melt: Option<(Node, f32)>,
    finish: f32,
    patties: [Node; 3],
    cob: Node,
    /// 0 plain, 1 buttered, 2 salted (on its way to the platter).
    corn_state: u8,
    corn_t: f32,
    salt_t: f32,
    shaker: Node,
    burgers: u32,
    corn: u32,
    served: Vec<Node>,
    pick: Hover,
    put: Hover,
    ring: Ring,
    arms: Arms,
    hint: Node,
    prompt: Node,
    prompt_text: String,
    bot: BotHand,
    bot_wait: f32,
    help_t: f32,
}

pub struct Dress {
    lanes: Vec<DressLane>,
    /// The strip's icons here: pale, and made (burgers, dressed corn).
    pub ghosts: [MeshId; 2],
    pub full: [MeshId; 2],
    meshes: Meshes,
}

impl Dress {
    /// Sets out the table (its nodes go in `nodes`, the station's scene).
    pub fn new(ctx: &mut Ctx, lib: &mut Library, lanes: &[Lane], nodes: &mut Vec<Node>) -> Dress {
        let table = lib.get(ctx, "picnic_table", false, art::picnic_table);
        spawn(ctx, nodes, table, None, Tf::at(0.0, 0.0, z::STAGE));
        let board = lib.get(ctx, "bun_board", false, || {
            pieces::board_small(pieces::BUN_BOARD)
        });
        let top_board = lib.get(ctx, "dress_board", false, || {
            pieces::board_small(Vec2::new(380.0, 120.0))
        });
        let plate = lib.get(ctx, "plate_serve", false, || pieces::plate(82.0));
        let platter = lib.get(ctx, "platter", false, || pieces::platter(100.0));
        let dish = lib.get(ctx, "butter_dish", false, pieces::butter_dish);
        let meshes = Meshes {
            cooked: lib.get(ctx, "patty_cooked", false, pieces::patty_cooked),
            toppings: [
                lib.get(ctx, "cheese", false, || pieces::cheese(false)),
                lib.get(ctx, "lettuce", false, pieces::lettuce),
                lib.get(ctx, "burger_tomato", false, pieces::burger_tomato),
                lib.get(ctx, "bun_top", false, pieces::bun_top),
            ],
            melted: lib.get(ctx, "cheese_melted", false, || pieces::cheese(true)),
            burger: lib.get(ctx, "burger", false, pieces::burger),
            corn: [
                lib.get(ctx, "corn_3", false, || pieces::corn_level(3)),
                lib.get(ctx, "corn_buttered", false, || pieces::corn_dressed(false)),
                lib.get(ctx, "corn_salted", false, || pieces::corn_dressed(true)),
            ],
            knife: lib.get(ctx, "butter_knife", false, pieces::butter_knife),
            shaker: lib.get(ctx, "salt_shaker", false, pieces::salt_shaker),
            salt: lib.get(ctx, "salt_fall", false, pieces::salt_fall),
        };
        let bun_m = lib.get(ctx, "bun_bottom", false, pieces::bun_bottom);
        let ghosts = [
            lib.get(ctx, "burger_ghost", false, || {
                pieces::ghost(pieces::burger())
            }),
            lib.get(ctx, "corn_dressed_ghost", false, || {
                pieces::ghost(pieces::corn_level(3))
            }),
        ];
        let full = [meshes.burger, meshes.corn[2]];
        let mut out = Dress {
            lanes: Vec::new(),
            ghosts,
            full,
            meshes,
        };
        for &lane in lanes {
            let k = lane.k;
            let at = |p: Vec2| lane.at(p);
            // The cook's place at the table, in their colour.
            let accent = lib.accent(
                ctx,
                ["dress_accent_0", "dress_accent_1"],
                lane.slot,
                |c: Color| {
                    let mut s = Shape::new();
                    let (a, b) = (Vec2::new(-420.0, -300.0), Vec2::new(420.0, -300.0));
                    soft_line(&mut s, &[a, b], 8.0, 14.0, c.with_alpha(0.5));
                    soft_line(&mut s, &[a, b], 3.0, 2.0, mix(c, Color::WHITE, 0.45));
                    s
                },
            );
            spawn(
                ctx,
                nodes,
                accent,
                None,
                Tf::at_v(at(Vec2::ZERO), z::STAGE + 0.5).scaled(k),
            );
            spawn(
                ctx,
                nodes,
                board,
                None,
                Tf::at_v(at(BUN_AT + Vec2::new(0.0, -8.0)), Z_SET).scaled(k * 1.2),
            );
            spawn(
                ctx,
                nodes,
                platter,
                None,
                Tf::at_v(at(CORN_AT + Vec2::new(0.0, -8.0)), Z_SET).scaled(k * 1.1),
            );
            spawn(
                ctx,
                nodes,
                plate,
                None,
                Tf::at_v(at(PATTY_PLATE), Z_SET).scaled(k),
            );
            spawn(
                ctx,
                nodes,
                top_board,
                None,
                Tf::at_v(at(TOPPINGS_BOARD), Z_SET).scaled(k),
            );
            spawn(
                ctx,
                nodes,
                platter,
                None,
                Tf::at_v(at(DONE_AT), Z_SET).scaled(k * 0.9),
            );
            spawn(
                ctx,
                nodes,
                dish,
                None,
                Tf::at_v(at(BUTTER_AT), Z_SET + 0.5).scaled(k),
            );
            for (j, &p) in TOPPING_AT.iter().enumerate() {
                spawn(
                    ctx,
                    nodes,
                    meshes.toppings[j],
                    None,
                    Tf::at_v(at(p), Z_SET + 1.0 - p.y * 0.001).scaled(k * TOPPING_K),
                );
            }
            let patties = [0, 1, 2].map(|i| {
                spawn(
                    ctx,
                    nodes,
                    meshes.cooked,
                    None,
                    Tf::at_v(
                        at(PATTY_PLATE + Vec2::new(-24.0 + 24.0 * i as f32, 8.0 + 8.0 * i as f32)),
                        Z_SET + 1.0 + i as f32 * 0.02,
                    )
                    .scaled(k * 0.48),
                )
            });
            let bun = spawn(
                ctx,
                nodes,
                bun_m,
                None,
                Tf::at_v(at(BUN_AT), Z_SET + 1.2).scaled(k * 1.05),
            );
            let cob = spawn(
                ctx,
                nodes,
                meshes.corn[0],
                None,
                Tf::at_v(at(CORN_AT), Z_FOOD).scaled(k * 0.75),
            );
            let shaker = spawn(
                ctx,
                nodes,
                meshes.shaker,
                None,
                Tf::at_v(at(SALT_AT), Z_SET + 1.5).scaled(k),
            );
            let held_node = spawn(
                ctx,
                nodes,
                meshes.cooked,
                None,
                Tf::at(0.0, -3000.0, Z_TOOL),
            );
            ctx.set_visible(held_node, false);
            let ring = Ring::spawn(ctx, lib, lane.slot, nodes);
            let arms = Arms::spawn(ctx, lib, lane.slot, nodes);
            let h = hint(ctx, nodes, "TOPPINGS!", lane.slot);
            let pr = prompt(ctx, nodes, lane.slot);
            let bot = BotHand::spawn(ctx, nodes, lane.x);
            out.lanes.push(DressLane {
                lane,
                reach: Reach::default(),
                held: None,
                held_node,
                bun,
                bun_wait: 0.0,
                layers: Vec::new(),
                height: 0.0,
                patty_on: false,
                toppings: [false; 4],
                away: true,
                last_hand: 1,
                since_drop: 0.0,
                melt: None,
                finish: 0.0,
                patties,
                cob,
                corn_state: 0,
                corn_t: 0.0,
                salt_t: 0.0,
                shaker,
                burgers: 0,
                corn: 0,
                served: Vec::new(),
                pick: Hover::default(),
                put: Hover::default(),
                ring,
                arms,
                hint: h,
                prompt: pr,
                prompt_text: String::new(),
                bot,
                bot_wait: 0.0,
                help_t: 0.0,
            });
        }
        out
    }

    /// (Tests:) where cook `i`'s hand should be now (world).
    #[cfg(test)]
    pub fn goal(&self, i: usize) -> Option<(Vec2, Option<usize>)> {
        self.lanes.get(i).and_then(|l| l.bot.goal)
    }

    pub fn all_done(&self) -> bool {
        self.lanes.iter().all(|l| l.done())
    }

    /// One frame of the table: the burgers and corn finished this frame.
    pub fn update(
        &mut self,
        ctx: &mut Ctx,
        kit: &mut Kit,
        strips: &mut [Strip],
        live: bool,
        help: bool,
    ) -> (u32, u32) {
        let m = self.meshes;
        let going: Vec<usize> = self
            .lanes
            .iter()
            .filter(|l| !l.done())
            .map(|l| l.lane.slot)
            .collect();
        let mut made = (0, 0);
        for (l, strip) in self.lanes.iter_mut().zip(strips.iter_mut()) {
            let before = (l.burgers, l.corn, l.done());
            let cheer = going.iter().copied().find(|&s| s != l.lane.slot);
            l.update(ctx, kit, &m, strip, live, help, cheer);
            made.0 += l.burgers - before.0;
            made.1 += l.corn - before.1;
            if !before.2 && l.done() {
                ctx.sound("ding.wav", 0.5);
                ctx.sound("core:cheer", 0.35);
                ctx.log(&format!(
                    "kitchen: {} finishes the burgers at {:.1}",
                    player_name(l.lane.slot),
                    ctx.time()
                ));
            }
        }
        made
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        for l in &mut self.lanes {
            despawn_all(ctx, &mut l.layers);
            despawn_all(ctx, &mut l.served);
        }
    }
}

impl DressLane {
    fn w(&self, p: Vec2) -> Vec2 {
        self.lane.at(p)
    }

    fn done(&self) -> bool {
        self.burgers >= PER_COOK && self.corn >= PER_COOK
    }

    fn burger_top(&self) -> Vec2 {
        BUN_AT + Vec2::new(0.0, 18.0 + self.height)
    }

    /// Patties still on their plate.
    fn patties_left(&self) -> u32 {
        PER_COOK - self.burgers - self.patty_on as u32
    }

    /// A bun is out, waiting for a patty.
    fn bun_free(&self) -> bool {
        !self.patty_on && self.bun_wait <= 0.0 && self.burgers < PER_COOK
    }

    fn cob_here(&self) -> bool {
        self.corn < PER_COOK && self.corn_t <= 0.0
    }

    /// Where something held is drawn, and its size, from the hand.
    fn show_held(&self, ctx: &mut Ctx, m: &Meshes, thing: Thing, hand: Vec2) {
        let k = self.lane.k;
        let (mesh, scale, rot) = match thing {
            Thing::Patty => (m.cooked, k * 0.55, 0.0),
            Thing::Topping(j) => (m.toppings[j], k * 0.8, 0.0),
            Thing::Butter => (m.knife, k, 0.0),
            // Turned over above the cob, shaking.
            Thing::Salt => (
                m.shaker,
                k,
                if self.salt_t > 0.0 {
                    std::f32::consts::PI + 0.25 * (ctx.time() * 30.0).sin()
                } else {
                    0.0
                },
            ),
        };
        ctx.set_mesh(self.held_node, mesh);
        ctx.set_visible(self.held_node, true);
        ctx.set_transform(
            self.held_node,
            Tf::at_v(self.w(hand), Z_TOOL).scaled(scale).rotated(rot),
        );
    }

    /// What can be picked up now, and where.
    fn pickups(&self) -> Vec<(usize, Vec2)> {
        let mut v = Vec::new();
        if self.bun_free() && self.patties_left() > 0 {
            v.push((0, PATTY_PLATE));
        }
        if self.patty_on && self.finish <= 0.0 && self.away {
            for j in 0..4 {
                if !self.toppings[j] {
                    v.push((10 + j, TOPPING_AT[j]));
                }
            }
        }
        if self.cob_here() && self.corn_state == 0 {
            v.push((20, BUTTER_AT));
        }
        if self.cob_here() && self.corn_state == 1 {
            v.push((21, SALT_AT));
        }
        v
    }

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

        // A new bun; the cheese melts; a finished burger goes to the
        // platter; a dressed cob does, and the next comes.
        if self.bun_wait > 0.0 {
            self.bun_wait -= dt;
            if self.bun_wait <= 0.0 && self.burgers < PER_COOK {
                ctx.set_visible(self.bun, true);
            }
        }
        if let Some((node, t)) = self.melt {
            if t + dt > 0.8 {
                ctx.set_mesh(node, m.melted);
                self.melt = None;
            } else {
                self.melt = Some((node, t + dt));
            }
        }
        if self.finish > 0.0 {
            self.finish -= dt;
            if self.finish <= 0.0 {
                self.serve_burger(ctx, kit, m, strip);
            }
        }
        if self.corn_t > 0.0 {
            self.corn_t -= dt;
            if self.corn_t <= 0.0 && self.corn < PER_COOK {
                self.corn_state = 0;
                ctx.set_mesh(self.cob, m.corn[0]);
                ctx.set_visible(self.cob, true);
                ctx.sound("plop.wav", 0.3);
            }
        }
        // Free again once that hand has left the burger, or after a moment
        // (a hand resting by it mustn't stop the cook; the top bun is far
        // enough away that lingering can't fetch it).
        self.since_drop += dt;
        if !self.away
            && (self.since_drop > AWAY_SECS
                || hands[self.last_hand]
                    .is_none_or(|p| p.distance(self.burger_top()) > BURGER_R + 20.0))
        {
            self.away = true;
        }

        if self.done() {
            if self.held.take().is_some() {
                ctx.set_visible(self.held_node, false);
            }
            let text = match cheer {
                Some(other) => format!("All done! Cheer on {}!", player_name(other)),
                None => String::from("All done!"),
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

        match self.held {
            None => {
                let targets = self.pickups();
                let hits = grab::hits(hands, &targets, PICK_R);
                if let Some((what, hand)) = self.pick.step(dt, PICK_SECS, &hits) {
                    let thing = match what {
                        0 => Thing::Patty,
                        10..=13 => Thing::Topping(what - 10),
                        20 => Thing::Butter,
                        _ => Thing::Salt,
                    };
                    self.held = Some((thing, hand));
                    self.last_hand = hand;
                    self.put.reset();
                    if thing == Thing::Patty {
                        ctx.set_visible(self.patties[self.patties_left() as usize - 1], false);
                    }
                    if thing == Thing::Salt {
                        ctx.set_visible(self.shaker, false);
                    }
                    ctx.sound("core:catch", 0.4);
                } else if let Some((what, p)) = self.pick.progress(PICK_SECS) {
                    if let Some(&(_, at)) = targets.iter().find(|t| t.0 == what) {
                        ring = Some((self.w(at), 85.0 * k, p));
                    }
                }
                // A bot dresses each burger fully, and corn in between.
                let order = |id: usize| match id {
                    10..=12 => 0,
                    13 => 1,
                    20 | 21 => 2,
                    _ => 3,
                };
                if let Some(t) = targets.iter().min_by_key(|t| (order(t.0), t.0)) {
                    bot = Some((t.1, None));
                }
            }
            Some((thing, h)) => match hands[h] {
                None => {
                    // Out of sight: it goes back where it came from.
                    self.put_back(ctx, thing);
                }
                Some(hand) => {
                    self.show_held(ctx, m, thing, hand);
                    let goal = self.carrying(ctx, kit, m, strip, thing, hand, dt, &mut ring);
                    bot = Some((goal, Some(h)));
                }
            },
        }

        // ---- the hint, the cook's line, the ring, the bot.
        let (text, at) = if self.held.is_none() && self.patty_on && self.finish <= 0.0 {
            (true, TOPPINGS_BOARD + Vec2::new(0.0, 130.0))
        } else {
            (false, Vec2::ZERO)
        };
        show_hint(ctx, self.hint, self.w(at), live && text);
        let line = match self.held {
            Some((Thing::Patty, _)) => "Onto the bun!",
            Some((Thing::Topping(3), _)) => "Top it off!",
            Some((Thing::Topping(_), _)) => "Onto the burger!",
            Some((Thing::Butter, _)) => "Butter the corn!",
            Some((Thing::Salt, _)) => "Hold it over the corn!",
            None if self.patty_on && self.finish <= 0.0 => "Add toppings, then the top bun!",
            None if self.cob_here() && self.corn_state == 0 => "Butter the corn, then salt it!",
            None if self.cob_here() && self.corn_state == 1 => "Now a little salt!",
            None if self.bun_free() => "Put a patty on the bun!",
            None => "",
        };
        self.set_prompt(ctx, line, live);
        self.ring.show(ctx, if live { ring } else { None });
        if live {
            if slot == 1 && self.bot_wait < BOT_LATE {
                self.bot_wait += dt;
                bot = None;
            }
            match bot {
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

    /// Something in hand: held where it goes, it goes there. Gives where
    /// a bot holds it.
    #[allow(clippy::too_many_arguments)]
    fn carrying(
        &mut self,
        ctx: &mut Ctx,
        kit: &mut Kit,
        m: &Meshes,
        strip: &mut Strip,
        thing: Thing,
        hand: Vec2,
        dt: f32,
        ring: &mut Option<(Vec2, f32, f32)>,
    ) -> Vec2 {
        let k = self.lane.k;
        match thing {
            Thing::Patty | Thing::Topping(_) => {
                let top = self.burger_top();
                let on = grab::hits([Some(hand), None], &[(0, top)], BURGER_R);
                if self.put.step(dt, DROP_SECS, &on).is_some() {
                    self.held = None;
                    ctx.set_visible(self.held_node, false);
                    match thing {
                        Thing::Patty => {
                            self.add_layer(ctx, m.cooked, k * 0.6, 16.0, None);
                        }
                        Thing::Topping(j) => self.add_topping(ctx, m, j),
                        _ => {}
                    }
                } else if let Some((_, p)) = self.put.progress(DROP_SECS) {
                    *ring = Some((self.w(top), 90.0 * k, p));
                }
                top
            }
            Thing::Butter => {
                let tip = hand + BUTTER_TIP;
                let on = grab::hits([Some(tip), None], &[(0, CORN_AT)], CORN_R);
                if self.put.step(dt, DROP_SECS + 0.1, &on).is_some() {
                    self.held = None;
                    ctx.set_visible(self.held_node, false);
                    self.corn_state = 1;
                    ctx.set_mesh(self.cob, m.corn[1]);
                    ctx.sound("plop.wav", 0.4);
                    kit.fly(
                        ctx,
                        Flight {
                            arc: 60.0 * k,
                            scale: (k, k),
                            ..Flight::new(
                                m.knife,
                                self.w(hand),
                                self.w(BUTTER_AT + Vec2::new(30.0, 60.0)),
                                0.35,
                            )
                        },
                    );
                } else if let Some((_, p)) = self.put.progress(DROP_SECS + 0.1) {
                    *ring = Some((self.w(CORN_AT), 110.0 * k, p));
                }
                CORN_AT - BUTTER_TIP
            }
            Thing::Salt => {
                let over = CORN_AT + SALT_OVER;
                let near = hand.distance(over) < CORN_R + 20.0;
                self.salt_t = if near {
                    self.salt_t + dt
                } else {
                    (self.salt_t - dt).max(0.0)
                };
                if near && (ctx.time() * 8.0).fract() < dt * 8.0 {
                    // Salt falls from the holes (turned over, below the
                    // hand).
                    let holes = hand - SALT_HOLES;
                    kit.fly(
                        ctx,
                        Flight {
                            scale: (k, k),
                            linear: true,
                            z: Z_FLY,
                            ..Flight::new(
                                m.salt,
                                self.w(holes),
                                self.w(Vec2::new(holes.x, CORN_AT.y + 10.0)),
                                0.3,
                            )
                        },
                    );
                    ctx.sound("pour.wav", 0.15);
                }
                if self.salt_t >= SALT_SECS {
                    self.salt_t = 0.0;
                    self.held = None;
                    ctx.set_visible(self.held_node, false);
                    ctx.set_visible(self.shaker, true);
                    self.corn_state = 2;
                    ctx.set_mesh(self.cob, m.corn[2]);
                    self.corn_done(ctx, kit, m, strip);
                } else if self.salt_t > 0.02 {
                    *ring = Some((self.w(CORN_AT), 110.0 * k, self.salt_t / SALT_SECS));
                }
                over
            }
        }
    }

    /// Put back where it came from (the hand was lost).
    fn put_back(&mut self, ctx: &mut Ctx, thing: Thing) {
        self.held = None;
        self.salt_t = 0.0;
        ctx.set_visible(self.held_node, false);
        match thing {
            Thing::Patty => ctx.set_visible(self.patties[self.patties_left() as usize - 1], true),
            Thing::Salt => ctx.set_visible(self.shaker, true),
            _ => {}
        }
    }

    fn add_topping(&mut self, ctx: &mut Ctx, m: &Meshes, j: usize) {
        let k = self.lane.k;
        let (s, h) = [
            (k * 0.74, 7.0),
            (k * 0.9, 6.0),
            (k * 0.9, 7.0),
            (k * 1.0, 0.0),
        ][j];
        self.toppings[j] = true;
        let node = self.add_layer(ctx, m.toppings[j], s, h, Some(j));
        if j == 0 {
            self.melt = Some((node, 0.0));
        }
        if j == 3 {
            self.finish = 0.6;
            ctx.sound("core:pop2", 0.5);
        }
    }

    /// A patty, cheese, lettuce... onto the burger being built.
    fn add_layer(
        &mut self,
        ctx: &mut Ctx,
        mesh: MeshId,
        scale: f32,
        thick: f32,
        topping: Option<usize>,
    ) -> Node {
        if topping.is_none() {
            self.patty_on = true;
        }
        // The hand must move away (or a moment pass) before it picks
        // anything up again.
        self.away = false;
        self.since_drop = 0.0;
        self.pick.reset();
        let at = BUN_AT + Vec2::new(0.0, 16.0 + self.height);
        let node = ctx.spawn_mesh(
            mesh,
            None,
            Tf::at_v(self.w(at), Z_FOOD + 0.1 + self.layers.len() as f32 * 0.05).scaled(scale),
        );
        self.layers.push(node);
        self.height += thick * 1.15;
        ctx.sound("plop.wav", 0.45);
        node
    }

    /// The finished burger onto the platter; a new bun (while more are to
    /// come).
    fn serve_burger(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, strip: &mut Strip) {
        let k = self.lane.k;
        ctx.log(&format!(
            "kitchen: {} serves a burger at {:.1}",
            player_name(self.lane.slot),
            ctx.time()
        ));
        despawn_all(ctx, &mut self.layers);
        self.melt = None;
        self.height = 0.0;
        self.patty_on = false;
        self.toppings = [false; 4];
        ctx.set_visible(self.bun, false);
        self.burgers += 1;
        strip.fill(ctx, self.burgers as usize - 1);
        self.bun_wait = 0.7;
        let n = self.served.len() as f32;
        let to = DONE_AT + Vec2::new(-50.0 + 50.0 * (n % 3.0), 10.0 + 8.0 * n);
        let node = kit.fly(
            ctx,
            Flight {
                arc: 120.0 * k,
                scale: (k * 1.1, k * 0.8),
                keep: true,
                z: Z_SET + 1.5 + n * 0.02,
                ..Flight::new(
                    m.burger,
                    self.w(BUN_AT + Vec2::new(0.0, 30.0)),
                    self.w(to),
                    0.7,
                )
            },
        );
        self.served.push(node);
        ctx.sound("core:combo", 0.3);
    }

    /// A dressed cob onto the platter (the next comes after a moment).
    fn corn_done(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, strip: &mut Strip) {
        let k = self.lane.k;
        self.corn_t = 0.9;
        self.corn += 1;
        strip.fill(ctx, 2 + self.corn as usize);
        ctx.log(&format!(
            "kitchen: {} dresses a cob at {:.1}",
            player_name(self.lane.slot),
            ctx.time()
        ));
        let n = self.served.len() as f32;
        let to = DONE_AT + Vec2::new(-30.0 + 60.0 * (self.corn % 2) as f32, -14.0 + 8.0 * n);
        let node = kit.fly(
            ctx,
            Flight {
                delay: 0.35,
                arc: 80.0 * k,
                scale: (k * 0.75, k * 0.45),
                keep: true,
                z: Z_SET + 1.4 + n * 0.02,
                ..Flight::new(m.corn[2], self.w(CORN_AT), self.w(to), 0.5)
            },
        );
        self.served.push(node);
        ctx.set_visible(self.cob, false);
        ctx.sound("core:pop2", 0.45);
    }

    /// After a long while: the table finishes one thing for this cook.
    fn help_out(&mut self, ctx: &mut Ctx, kit: &mut Kit, m: &Meshes, strip: &mut Strip) {
        if let Some((thing, _)) = self.held {
            self.put_back(ctx, thing);
        }
        if self.patty_on {
            if self.finish <= 0.0 {
                self.add_topping(ctx, m, 3);
            }
        } else if self.cob_here() {
            self.corn_state = 2;
            ctx.set_mesh(self.cob, m.corn[2]);
            self.corn_done(ctx, kit, m, strip);
        } else if self.bun_free() && self.patties_left() > 0 {
            ctx.set_visible(self.patties[self.patties_left() as usize - 1], false);
            let k = self.lane.k;
            self.add_layer(ctx, m.cooked, k * 0.6, 16.0, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grab_points() -> Vec<(&'static str, Vec2)> {
        let mut v = vec![
            ("patty plate", PATTY_PLATE),
            ("burger", BUN_AT + Vec2::new(0.0, 60.0)),
            ("butter", BUTTER_AT),
            ("salt", SALT_AT),
            ("buttering", CORN_AT - BUTTER_TIP),
            ("salting", CORN_AT + SALT_OVER),
            ("serving platter", DONE_AT),
            ("toppings board", TOPPINGS_BOARD),
        ];
        for (j, p) in TOPPING_AT.into_iter().enumerate() {
            v.push((["cheese", "lettuce", "tomato", "top bun"][j], p));
        }
        v
    }

    #[test]
    fn everything_is_within_easy_reach() {
        crate::grab::tests::check_reach(&grab_points());
    }

    #[test]
    fn toppings_are_apart_from_the_burger() {
        let top = BUN_AT + Vec2::new(0.0, 18.0 + 40.0);
        for p in TOPPING_AT {
            assert!(
                p.distance(top) > BURGER_R,
                "a topping is in the burger's drop zone"
            );
        }
        // A hand lingering over the burger can't fetch the top bun.
        assert!(TOPPING_AT[3].distance(top) > 2.0 * PICK_R);
    }

    #[test]
    fn hands_at_rest_pick_nothing_up() {
        let reach = Reach::of(Vec2::new(0.0, 170.0), 224.0);
        for x in [-67.0, 67.0] {
            let p = reach.assist(Vec2::new(x, -75.0));
            for (name, at) in grab_points().into_iter().filter(|(n, _)| {
                !matches!(
                    *n,
                    "burger"
                        | "buttering"
                        | "salting"
                        | "serving platter"
                        | "corn dish"
                        | "toppings board"
                )
            }) {
                assert!(p.distance(at) > PICK_R, "a resting hand is on the {name}");
            }
        }
    }
}
