//! A player's care station: their animal close up in front of them, their
//! hands drawn right at it, and the plan's steps, each one motion
//! (gesture.rs) shown as a little picture with a ring filling round it.
//!
//! The hands: each player's moves are read by the SDK's gesture library
//! from their own body (torso lengths from their shoulders) and mapped
//! onto the front of their animal, so the working space runs from the hips
//! (the animal's paws) to the shoulders (the top of its head), a little
//! wider than the body: no stretching, the same for a small child as for a
//! grown-up. Each step listens only for its own motion (petting takes a
//! pat or a stroke), so a child's slightly-off pat still reads as a pat.
//!
//! The animal answers all the way through, not just at the end
//! (react.rs): it looks at a hand that comes near and the fur parts under
//! it; while the right motion goes on it leans into the brush and follows
//! it, dips its head with each pat and wags faster as the pats come
//! faster, closes its eyes as the strokes settle, purrs, munches; and
//! every second or so it does something of its own (a wiggle, a nuzzle, a
//! slow blink, a giggly squirm), its own way, never the same twice in a
//! row, livelier when the care is lively. Each step done: a little happy
//! move and its sound; each animal done: its own happy finale (the
//! puppy's shake, the bunny's binky...), then it hops off and the next
//! hops in.
//!
//! Forgiving: the motion counts anywhere over the animal, each step is
//! quick (two to four seconds of doing it), and a step that takes very
//! long finishes itself. No failing and no clock on screen: a round is a
//! few animals each (about two to three minutes).

use dadtainment_sdk::scene3d::{Camera3, Vec3};
use dadtainment_sdk::ui::z;
use dadtainment_sdk::{Ctx, MeshId, Node, Tf, Vec2};

use crate::gesture::{Gesture, Reading, Recognizer, Signal, WORK_BOTTOM, WORK_TOP, demo};
use crate::pets3d::{Act, HEIGHT, Move, Pet3, Species, Worn, Zoo};
use crate::plans::{At, Fx, Place, Plan, Set, plan};
use crate::react::{Care, Director, done as done_moves};
use crate::scene::{Mats, Stage};
use crate::tools::{self, Library, Picture, Tool};

/// A round: animals are cared for until this long has passed (the one
/// being cared for is finished first), at most `MAX_ANIMALS` each (the
/// queue goes round again: everyone meets every animal, then some again).
pub const ROUND_SECS: f32 = 140.0;
pub const MAX_ANIMALS: usize = 8;
/// A step taking longer than this starts finishing itself.
const HELP_SECS: f32 = 18.0;
/// The work space's half width on the animal (m), and its height.
const WORK_HALF: f32 = 0.27;
const WORK_TALL: f32 = 0.46;
const Z_HAND: f32 = z::EFFECT + 4.0;
const Z_TOOL: f32 = z::EFFECT + 5.0;
const Z_FX: f32 = z::EFFECT + 6.0;

/// Where a work-space point (torso lengths from the shoulders) is on the
/// front of an animal sitting at `anchor`.
pub fn to_world(anchor: Vec3, u: Vec2) -> Vec3 {
    let v = (u.y - WORK_BOTTOM) / (WORK_TOP - WORK_BOTTOM);
    anchor + Vec3::new(u.x / 0.75 * WORK_HALF, v * WORK_TALL - 0.02, 0.15)
}

/// The work-space point over a place on the animal.
pub fn to_work(anchor: Vec3, p: Vec3) -> Vec2 {
    let d = p - anchor;
    Vec2::new(
        d.x / WORK_HALF * 0.75,
        WORK_BOTTOM + (d.y + 0.02) / WORK_TALL * (WORK_TOP - WORK_BOTTOM),
    )
}

/// The step's own motion as it's being done: the strongest of the motions
/// it accepts (the active one, if any).
pub fn step_signal(rd: &Reading, fx: Fx) -> (Gesture, Signal) {
    let mut best = (fx.gesture(), rd.get(fx.gesture()));
    for g in fx.accepts() {
        let s = rd.get(*g);
        if (s.active && !best.1.active)
            || (s.active == best.1.active && s.strength > best.1.strength)
        {
            best = (*g, s);
        }
    }
    best
}

/// A little 2D effect: a twinkle, a heart, a drop, a straw, a pea.
struct Spark {
    node: Node,
    pos: Vec2,
    vel: Vec2,
    life: f32,
    max: f32,
    size: f32,
    fall: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Arrive,
    Care,
    Finale,
    Leave,
    Done,
}

/// What a station gives its animal to keep for the end (a bandana).
#[derive(Clone, Copy, Debug)]
pub struct Cared {
    pub sp: Species,
    pub bandana: bool,
}

pub struct Station {
    pub slot: usize,
    pub x: f32,
    place: Place,
    queue: Vec<Species>,
    next: usize,
    pet: Option<Pet3>,
    plan: Option<Plan>,
    step: usize,
    phase: Phase,
    phase_t: f32,
    /// How much of the step is done (0..1).
    done: f32,
    on_step: f32,
    reader: Recognizer,
    director: Director,
    hands: [Node; 2],
    held: Option<(Tool, Node)>,
    picture: Picture,
    sparks: Vec<Spark>,
    spark_t: f32,
    sound_t: f32,
    voice_t: f32,
    bot: [Node; 2],
    bot_t: f32,
    /// Fetch: how long the ball has been gone (None: in hand), and which
    /// way the puppy goes about it this time.
    fetch: Option<f32>,
    fetch_style: u32,
    /// Feeding: how long the food has been held at the mouth.
    feeding: f32,
    reactions: u32,
    readout: Node,
    worn: Vec<Node>,
    bandana: bool,
    pub cared: Vec<Cared>,
    pub finished: bool,
    /// How long the round goes on (`ROUND_SECS`; the `round=` start option).
    pub round_secs: f32,
    /// The screen's scale for the drawn hands and pictures.
    k: f32,
}

impl Station {
    pub fn new(
        ctx: &mut Ctx,
        lib: &mut Library,
        place: Place,
        slot: usize,
        x: f32,
        first: usize,
        pair: bool,
    ) -> Station {
        let queue: Vec<Species> = (0..Species::ALL.len())
            .map(|i| Species::ALL[(first + i) % Species::ALL.len()])
            .collect();
        let k = if pair { 0.72 } else { 0.95 };
        let hm = [
            tools::hand_mesh(ctx, lib, slot, true),
            tools::hand_mesh(ctx, lib, slot, false),
        ];
        let hands = [
            ctx.spawn_mesh(hm[0], None, Tf::at(0.0, -3000.0, Z_HAND).scaled(k)),
            ctx.spawn_mesh(hm[1], None, Tf::at(0.0, -3000.0, Z_HAND).scaled(k)),
        ];
        let picture = Picture::spawn(ctx, lib, slot, Vec2::new(0.0, -3000.0), z::HUD);
        let readout = ctx.spawn_text(
            "",
            30.0,
            dadtainment_sdk::Color::srgb(0.6, 1.0, 0.85),
            3.0,
            None,
            Tf::at(0.0, -3000.0, z::HUD),
        );
        let bot = [
            ctx.spawn_empty(None, Tf::at(0.0, -3000.0, 0.0)),
            ctx.spawn_empty(None, Tf::at(0.0, -3000.0, 0.0)),
        ];
        let mut s = Station {
            slot,
            x,
            place,
            queue,
            next: 0,
            pet: None,
            plan: None,
            step: 0,
            phase: Phase::Done,
            phase_t: 0.0,
            done: 0.0,
            on_step: 0.0,
            reader: Recognizer::new(),
            director: Director::new(17 + slot as u32 * 101 + first as u32 * 7),
            hands,
            held: None,
            picture,
            sparks: Vec::new(),
            spark_t: 0.0,
            sound_t: 0.0,
            voice_t: 0.0,
            bot,
            bot_t: 0.0,
            fetch: None,
            fetch_style: 0,
            feeding: 0.0,
            reactions: 0,
            readout,
            worn: Vec::new(),
            bandana: false,
            cared: Vec::new(),
            finished: false,
            round_secs: ROUND_SECS,
            k,
        };
        s.picture.hide(ctx);
        s
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        if let Some(p) = self.pet.take() {
            p.despawn(ctx);
        }
        for n in self
            .hands
            .into_iter()
            .chain(self.bot)
            .chain([self.picture.node, self.readout])
        {
            ctx.despawn(n);
        }
        if let Some((_, n)) = self.held.take() {
            ctx.despawn(n);
        }
        for s in self.sparks.drain(..) {
            ctx.despawn(s.node);
        }
    }

    /// Moves the station (the players changed): the animal hops over.
    pub fn relocate(
        &mut self,
        ctx: &mut Ctx,
        stage: &mut Stage,
        mats: &Mats,
        lane: usize,
        x: f32,
        pair: bool,
    ) {
        self.x = x;
        self.k = if pair { 0.72 } else { 0.95 };
        if let (Some(p), Some(plan)) = (&mut self.pet, &self.plan) {
            p.pos.x = x;
            stage.furnish(ctx, mats, lane, x, plan.set);
        }
    }

    fn anchor(&self) -> Vec3 {
        Vec3::new(self.x, 0.0, 0.0)
    }

    fn current(&self) -> Option<crate::plans::Step> {
        self.plan
            .as_ref()
            .and_then(|p| p.steps.get(self.step).copied())
    }

    /// The step's spot (world), now.
    fn spot(&self, zoo: &Zoo, at: At, half: bool) -> Vec3 {
        let Some(p) = &self.pet else {
            return self.anchor();
        };
        p.spot(
            zoo,
            if at == At::Heart && half {
                At::Lungs
            } else {
                at
            },
        )
    }

    fn bring_next(
        &mut self,
        ctx: &mut Ctx,
        zoo: &Zoo,
        stage: &mut Stage,
        mats: &Mats,
        lane: usize,
        clock: f32,
    ) {
        if self.next >= MAX_ANIMALS || (clock >= self.round_secs && self.next > 0) {
            self.finished = true;
            self.picture.hide(ctx);
            return;
        }
        let sp = self.queue[self.next % self.queue.len()];
        self.next += 1;
        let plan = plan(self.place, sp);
        stage.furnish(ctx, mats, lane, self.x, plan.set);
        let mut pet = Pet3::spawn(
            ctx,
            zoo,
            sp,
            self.anchor() - Vec3::X * 1.1,
            std::f32::consts::FRAC_PI_2,
            1.0,
        );
        pet.play(Act::Hop(1.0));
        if plan.muddy {
            pet.mud = 0.75;
        }
        if plan.set == Set::Tub || plan.set == Set::Pool {
            pet.pos.y = 0.0;
        }
        self.pet = Some(pet);
        self.plan = Some(plan);
        self.step = 0;
        self.phase = Phase::Arrive;
        self.phase_t = 0.0;
        self.bandana = false;
        self.worn.clear();
        ctx.sound(sp.sound(), 0.45);
    }

    fn start_step(&mut self, ctx: &mut Ctx, lib: &mut Library) {
        self.done = 0.0;
        self.on_step = 0.0;
        self.fetch = None;
        self.feeding = 0.0;
        self.director.reset();
        if let Some((_, n)) = self.held.take() {
            ctx.despawn(n);
        }
        let Some(step) = self.current() else { return };
        // Listen only for this step's motion.
        self.reader.listen(step.fx.accepts());
        let tool = step.fx.tool();
        self.picture
            .show(ctx, lib, step.fx.gesture(), tool, step.line);
        if let Some(t) = tool {
            let m = t.mesh(ctx, lib);
            let n = ctx.spawn_mesh(m, None, Tf::at(0.0, -3000.0, Z_TOOL));
            self.held = Some((t, n));
        }
        if let Some(p) = &mut self.pet {
            p.paw = if step.at == At::Paw { 1.0 } else { 0.0 };
        }
        ctx.set_text(self.readout, "");
    }

    /// One frame. `live`: the round is on (else the animals just idle).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        ctx: &mut Ctx,
        zoo: &Zoo,
        lib: &mut Library,
        stage: &mut Stage,
        mats: &Mats,
        lane: usize,
        clock: f32,
        live: bool,
    ) {
        let dt = ctx.dt();
        let body = ctx.player(self.slot);
        let rd = *self.reader.update(body.as_ref(), dt);
        let cam = stage.cam;
        let field = ctx.field();
        self.phase_t += dt;
        if self.pet.is_none() && !self.finished && live {
            self.bring_next(ctx, zoo, stage, mats, lane, clock);
        }
        // The picture: over the animal's top corner, out of the way.
        let corner = cam
            .project(self.anchor() + Vec3::new(-0.26, 0.47, 0.0), field)
            .unwrap_or(Vec2::ZERO);
        self.picture.place(ctx, corner, z::HUD, self.k);
        self.picture.update(ctx, dt);

        match self.phase {
            Phase::Arrive => {
                if let Some(p) = &mut self.pet {
                    let t = (self.phase_t / 1.1).min(1.0);
                    p.pos.x = self.x - 1.1 * (1.0 - t);
                    if t >= 1.0 {
                        p.yaw += (0.0 - p.yaw) * (1.0 - (-dt * 10.0).exp());
                        if p.yaw.abs() < 0.05 {
                            p.yaw = 0.0;
                            p.play(Act::Happy);
                            self.phase = Phase::Care;
                            self.phase_t = 0.0;
                            self.start_step(ctx, lib);
                        }
                    }
                }
            }
            Phase::Care if live => self.care(ctx, zoo, lib, &rd, &cam),
            Phase::Finale => {
                if self.phase_t > 2.2 {
                    if let Some(p) = &mut self.pet {
                        p.yaw = std::f32::consts::FRAC_PI_2;
                        p.play(Act::Hop(1.0));
                    }
                    self.phase = Phase::Leave;
                    self.phase_t = 0.0;
                }
            }
            Phase::Leave => {
                if let Some(p) = &mut self.pet {
                    p.pos.x = self.x + 1.3 * (self.phase_t / 1.0).min(1.0);
                }
                if self.phase_t > 1.0 {
                    if let Some(p) = self.pet.take() {
                        self.cared.push(Cared {
                            sp: p.sp,
                            bandana: self.bandana,
                        });
                        ctx.log(&format!(
                            "pet-pals: {} cared for {} at {:.1}",
                            dadtainment_sdk::ui::player_name(self.slot),
                            p.sp.name(),
                            clock
                        ));
                        p.despawn(ctx);
                    }
                    self.phase = Phase::Done;
                }
            }
            _ => {}
        }

        // The hands, drawn at the animal; the tool in the hand.
        let anchor = self.anchor();
        let mut hand_world = [None, None];
        for ((hw, node), u) in hand_world.iter_mut().zip(self.hands).zip(rd.hands) {
            match u {
                Some(u) if self.pet.is_some() && !self.finished => {
                    let w = to_world(anchor, u);
                    *hw = Some(w);
                    let p = cam.project(w, field).unwrap_or(Vec2::new(0.0, -3000.0));
                    ctx.set_transform(node, Tf::at_v(p, Z_HAND).scaled(self.k));
                }
                _ => ctx.set_transform(node, Tf::at(0.0, -3000.0, Z_HAND)),
            }
        }
        if let (Some((tool, node)), Some(step)) = (self.held, self.current()) {
            let g = step.fx.gesture();
            let both = rd.hands[0].zip(rd.hands[1]).map(|(a, b)| (a + b) * 0.5);
            let one = rd.hands[1].or(rd.hands[0]);
            let u = if matches!(
                g,
                Gesture::Scoop | Gesture::Towel | Gesture::Hug | Gesture::Rock
            ) {
                both.or(one)
            } else {
                one
            };
            // A tool held out to the animal settles on its spot (forgiving:
            // the hand only has to be about there).
            let (sg, sig) = step_signal(&rd, step.fx);
            let u = match (u, sig.active && sg == Gesture::Offer) {
                (Some(h), true) => {
                    let spot = to_work(anchor, self.spot(zoo, step.at, false));
                    Some(h + (spot - h) * 0.65)
                }
                (h, _) => h,
            };
            let shown = self.fetch.is_none() && self.phase == Phase::Care;
            match u.filter(|_| shown) {
                Some(u) => {
                    let p = cam
                        .project(to_world(anchor, u), field)
                        .unwrap_or(Vec2::ZERO);
                    let s = self.k
                        * if matches!(tool, Tool::Food(_)) {
                            0.9 * (1.0 - 0.6 * self.done)
                        } else {
                            0.85
                        };
                    // (The feather dangles below the raised hand, swinging.)
                    let rot = if tool == Tool::Wand {
                        std::f32::consts::PI + (ctx.time() * 5.0).sin() * 0.25
                    } else {
                        0.0
                    };
                    let grip = if matches!(tool, Tool::Wand | Tool::Ball) {
                        Vec2::ZERO
                    } else {
                        tool.tip()
                    };
                    ctx.set_transform(node, Tf::at_v(p - grip * s, Z_TOOL).scaled(s).rotated(rot));
                }
                None => ctx.set_transform(node, Tf::at(0.0, -3000.0, Z_TOOL)),
            }
        }

        // The animal: looks at a hand near it, its fur parts under it.
        let now = (self.fetch, self.current().map(|s| s.fx));
        if let Some(p) = &mut self.pet {
            let close = |w: Option<Vec3>| {
                w.filter(|w| (w.x - anchor.x).abs() < 0.26 && w.y < HEIGHT + 0.06)
            };
            p.hands = [close(hand_world[0]), close(hand_world[1])];
            let look = p.hands[0].or(p.hands[1]);
            p.look = match now {
                (Some(_), _) => None,
                (_, Some(Fx::Wand)) => hand_world[1].or(hand_world[0]).map(|h| h - Vec3::Y * 0.1),
                _ => look.or(Some(cam.pos)),
            };
            p.update(ctx, zoo, dt);
        }
        self.sparks(ctx, dt);
        if ctx.autoplay() && live {
            self.bot_play(ctx, zoo, &rd);
        }
    }

    /// The care itself: is the step's motion going on? The animal answers
    /// all the way through; the step fills; done, the next.
    fn care(&mut self, ctx: &mut Ctx, zoo: &Zoo, lib: &mut Library, rd: &Reading, cam: &Camera3) {
        let dt = ctx.dt();
        let Some(step) = self.current() else {
            // All done: the finale.
            self.picture.hide(ctx);
            if let Some(p) = &mut self.pet {
                p.play(Act::Special);
                p.joy = 1.0;
                ctx.sound(p.sp.sound(), 0.55);
                ctx.sound("sparkle.wav", 0.4);
                let at = cam
                    .project(p.spot(zoo, At::Head), ctx.field())
                    .unwrap_or(Vec2::ZERO);
                for i in 0..7 {
                    let a = i as f32 / 7.0 * std::f32::consts::TAU;
                    let mesh = if i % 2 == 0 {
                        lib.get(ctx, "heart", tools::heart)
                    } else {
                        lib.get(ctx, "twinkle", tools::twinkle)
                    };
                    self.spark(
                        ctx,
                        mesh,
                        at,
                        Vec2::from_angle(a) * 160.0 + Vec2::new(0.0, 120.0),
                        1.3,
                        0.9,
                        0.0,
                    );
                }
            }
            self.phase = Phase::Finale;
            self.phase_t = 0.0;
            return;
        };
        self.on_step += dt;
        let g = step.fx.gesture();
        let care = Care::of(step.fx);
        let (sg, sig) = step_signal(rd, step.fx);
        let anchor = self.anchor();
        let half = step.fx == Fx::Listen && self.done >= 0.5;
        let spot = self.spot(zoo, step.at, half);
        let field = ctx.field();
        let spot_2d = cam.project(spot, field).unwrap_or(Vec2::ZERO);
        let strength = sig.strength.clamp(0.0, 1.0);
        let mut doing = false;

        if step.fx.counted() {
            if g == Gesture::Throw {
                self.fetching(ctx, lib, rd, cam);
                doing = self.fetch.is_some();
            } else if rd.fired(Gesture::Scoop) {
                self.done += 1.0 / step.fx.need();
                doing = true;
                self.splash_fx(ctx, lib, step.fx, rd, cam);
                if let Some(p) = &mut self.pet {
                    match step.fx {
                        Fx::Rinse => {
                            p.suds = (p.suds - 0.5).max(0.0);
                            p.mud = (p.mud - 0.5).max(0.0);
                            p.wet = 1.0;
                        }
                        _ => p.munch = 1.0,
                    }
                }
            }
        } else if sig.active {
            doing = true;
            // Quick: a steady, clear motion fills it in about `need`
            // seconds; a hesitant one a little slower.
            self.done += dt * (0.7 + 0.45 * strength) / step.fx.need();
        }
        // A step taking very long finishes itself, gently.
        if self.on_step > HELP_SECS {
            self.done += dt * 0.08;
        }

        // The animal, all the way through.
        let pet = self.pet.as_mut().unwrap();
        let sp = pet.sp;
        let k = 1.0 - (-dt * 5.0).exp();
        let held = if doing { strength.max(0.5) } else { 0.0 };
        let bliss = if care.soothing() { held } else { 0.3 * held };
        pet.bliss += (bliss - pet.bliss) * k;
        pet.joy += ((if doing { 1.0 } else { 0.35 }) - pet.joy) * k * 0.5;
        // Leaning into the hand, and following it.
        let hand_u = sig.at.or(rd.hands[1]).or(rd.hands[0]);
        let mid_now = rd.hands[0].zip(rd.hands[1]).map(|(a, b)| (a + b) * 0.5);
        let lean = match care {
            Care::Rock => {
                mid_now
                    .zip(sig.at)
                    .map_or(0.0, |(m, c)| ((m.x - c.x) * 4.0).clamp(-1.0, 1.0))
                    * held
            }
            Care::Groom | Care::Pet | Care::Cuddle | Care::Feed | Care::Bath | Care::Dry => {
                hand_u.map_or(0.0, |u| (u.x * 1.6).clamp(-1.0, 1.0)) * held
            }
            _ => 0.0,
        };
        pet.lean += (lean - pet.lean) * (1.0 - (-dt * 4.0).exp());
        let nuzzle = if matches!(care, Care::Pet | Care::Cuddle)
            || (care == Care::Feed && self.feeding < 0.3)
        {
            held
        } else {
            0.0
        };
        pet.nuzzle += (nuzzle - pet.nuzzle) * k;
        // Faster pats, faster wags.
        let wag = match care {
            Care::Pet | Care::Groom => sig.vigor.clamp(0.0, 2.0) * held,
            Care::Tickle | Care::Fetch | Care::Feather | Care::Splash => 1.6 * held.max(0.3),
            _ => 0.3 * held,
        };
        pet.wag += (wag - pet.wag) * k;
        let purr = if sp == Species::Kitten && care.soothing() {
            held
        } else {
            0.0
        };
        pet.purr += (purr - pet.purr) * k;
        if sig.beat && matches!(care, Care::Pet | Care::Groom | Care::Tickle) {
            pet.beat(0.4 + 0.5 * strength);
        }
        // Feeding: held at the mouth, it starts to eat.
        let eating = doing && care == Care::Feed;
        self.feeding = if eating { self.feeding + dt } else { 0.0 };
        let munching = eating && self.feeding > 0.3;
        pet.munch += ((if munching { 1.0 } else { 0.0 }) - pet.munch) * k;
        match step.fx {
            Fx::Shampoo if doing => {
                pet.suds = (pet.suds + dt * (0.25 + 0.35 * strength)).min(1.0);
                pet.mud = (pet.mud - dt * (0.06 + 0.1 * strength)).max(0.0);
            }
            Fx::Towel if doing => pet.wet = (pet.wet - dt * (0.25 + 0.3 * strength)).max(0.0),
            _ => {}
        }
        // Its own little reactions: at once when the care starts, then
        // every second or so, never the same twice running.
        let busy = matches!(
            pet.act(),
            Act::Special | Act::Hop(_) | Act::Happy | Act::Pounce
        );
        if let Some(m) = self.director.update(
            dt,
            care,
            sp,
            sg,
            doing && self.fetch.is_none(),
            sig.vigor,
            sig.beat,
        ) && !busy
        {
            // The kitten's feather: every other answer is a full pounce.
            let act = if care == Care::Feather
                && sp == Species::Kitten
                && self.reactions.is_multiple_of(2)
            {
                Act::Pounce
            } else {
                Act::Do(m)
            };
            pet.play(act);
            self.reactions += 1;
            if self.voice_t <= 0.0 && voiced(m) {
                ctx.sound(voice(sp, m), 0.32);
                self.voice_t = 1.6;
            }
        }
        self.voice_t -= dt;
        let pet_pos = pet.pos;
        // Soft sparkles and the move's sound, at the hand, in time with it.
        self.spark_t -= dt;
        self.sound_t -= dt;
        if doing && (self.spark_t <= 0.0 || (sig.beat && self.spark_t < 0.2)) {
            self.spark_t = 0.32;
            let at = hand_u.map_or(spot_2d, |u| {
                cam.project(to_world(anchor, u), field).unwrap_or(spot_2d)
            });
            let r = (ctx.time() * 7.7).sin();
            let mesh = match step.fx {
                Fx::Listen | Fx::Cuddle | Fx::Rock => lib.get(ctx, "heart", tools::heart),
                Fx::Shampoo | Fx::Drops => lib.get(ctx, "bubble", crate::props::bubble),
                Fx::Light | Fx::Otoscope => lib.get(ctx, "glow", tools::glow),
                Fx::Water => lib.get(ctx, "drop", tools::drop),
                _ => lib.get(ctx, "twinkle", tools::twinkle),
            };
            let (pos, vel, fall) = match step.fx {
                Fx::Listen => (spot_2d, Vec2::new(0.0, 30.0), 0.0),
                Fx::Light | Fx::Otoscope => (spot_2d, Vec2::ZERO, 0.0),
                Fx::Water => (
                    at + Vec2::new(r * 10.0, -30.0),
                    Vec2::new(r * 20.0, -60.0),
                    900.0,
                ),
                Fx::Cuddle | Fx::Rock => (
                    spot_2d + Vec2::new(r * 50.0, 40.0),
                    Vec2::new(r * 30.0, 90.0),
                    0.0,
                ),
                _ => (
                    at + Vec2::new(r * 40.0, 10.0),
                    Vec2::new(r * 40.0, 70.0),
                    0.0,
                ),
            };
            let size = if step.fx == Fx::Listen {
                0.8 + 0.3 * r.abs()
            } else {
                0.55 + 0.35 * strength + 0.1 * r.abs()
            };
            self.spark(ctx, mesh, pos, vel, 0.7, size, fall);
        }
        if doing && self.sound_t <= 0.0 {
            let (sound, every, vol) = match (step.fx, sp) {
                (Fx::Listen, _) => ("heartbeat.wav", 0.7, 0.4),
                (Fx::Brush | Fx::Comb | Fx::Chip | Fx::Stroke, _) => ("brush.wav", 0.9, 0.35),
                (Fx::Shampoo | Fx::Drops, _) => ("scrub.wav", 1.0, 0.35),
                (Fx::Towel, _) => ("dryer.wav", 1.4, 0.25),
                (Fx::Water, _) => ("shower.wav", 1.6, 0.3),
                (Fx::Treat(_), _) if munching => ("munch.wav", 0.8, 0.45),
                (Fx::Pet | Fx::Cuddle | Fx::Rock | Fx::Cloth | Fx::Weigh, Species::Kitten) => {
                    ("purr.wav", 1.6, 0.4)
                }
                (Fx::Nails, _) => ("core:tick", 0.5, 0.4),
                (Fx::Tickle, _) => ("core:pop", 0.6, 0.25),
                _ => ("core:tick", 1.4, 0.2),
            };
            ctx.sound(sound, vol);
            self.sound_t = every;
        }
        // The scale's reading, counting up while the pats go on.
        if step.fx == Fx::Weigh {
            let kg = match sp {
                Species::Puppy => 4.2,
                Species::Kitten => 1.1,
                Species::Bunny => 1.6,
                Species::GuineaPig => 0.9,
                Species::Duckling => 0.2,
            };
            let at = cam
                .project(pet_pos + Vec3::new(0.14, 0.035, 0.16), field)
                .unwrap_or(Vec2::ZERO);
            ctx.set_transform(self.readout, Tf::at_v(at, z::HUD).scaled(self.k));
            ctx.set_text(self.readout, &format!("{:.1} kg", kg * self.done.min(1.0)));
        }
        self.picture.fill(ctx, self.done);

        if self.done >= 1.0 {
            self.step_done(ctx, zoo, lib, step.fx, spot_2d);
        }
    }

    fn step_done(&mut self, ctx: &mut Ctx, zoo: &Zoo, lib: &mut Library, fx: Fx, at: Vec2) {
        let Some(p) = &mut self.pet else { return };
        ctx.sound("chime.wav", 0.4);
        if (self.step + p.sp as usize).is_multiple_of(2) {
            ctx.sound(p.sp.sound(), 0.4);
        }
        match fx {
            Fx::Towel if p.sp == Species::Puppy => {
                // A good shake, as wet dogs do.
                p.play(Act::Special);
                p.wet = 0.0;
            }
            Fx::Bandage => {
                self.worn.extend(p.wear(ctx, zoo, Worn::Bandage));
                p.play(Act::Happy);
            }
            Fx::Bandana => {
                self.worn.extend(p.wear(ctx, zoo, Worn::Bandana));
                self.bandana = true;
                p.play(Act::Happy);
            }
            _ => {
                // Its own little cheer for this care (not the one it just did).
                let m = self.director.pick(done_moves(Care::of(fx), p.sp));
                p.play(Act::Do(m));
            }
        }
        p.paw = 0.0;
        p.munch = 0.0;
        if fx == Fx::Thorn {
            let m = lib.get(ctx, "thorn", tools::thorn);
            self.spark(ctx, m, at, Vec2::new(160.0, 260.0), 1.0, 1.4, 700.0);
        }
        let tw = lib.get(ctx, "twinkle", tools::twinkle);
        for i in 0..5 {
            let a = i as f32 / 5.0 * std::f32::consts::TAU + 0.4;
            self.spark(ctx, tw, at, Vec2::from_angle(a) * 120.0, 0.8, 0.8, 0.0);
        }
        self.step += 1;
        self.start_step(ctx, lib);
    }

    /// Fetch: a throw sends the ball off; the puppy dashes after it (a
    /// spin first, or a bow, or straight off: it varies), and trots back
    /// with it.
    fn fetching(&mut self, ctx: &mut Ctx, lib: &mut Library, rd: &Reading, cam: &Camera3) {
        let dt = ctx.dt();
        let field = ctx.field();
        let anchor = self.anchor();
        match self.fetch {
            None => {
                if rd.fired(Gesture::Throw) {
                    self.fetch = Some(0.0);
                    self.fetch_style += 1;
                    ctx.sound("toss.wav", 0.5);
                    let m = Tool::Ball.mesh(ctx, lib);
                    let sig = rd.get(Gesture::Throw);
                    let from = sig.at.map_or(Vec2::ZERO, |u| {
                        cam.project(to_world(anchor, u), field)
                            .unwrap_or(Vec2::ZERO)
                    });
                    // The ball flies off to the side, over the garden: a
                    // harder throw, a longer flight.
                    let v = 0.8 + 0.25 * sig.vigor.clamp(0.0, 1.6);
                    let b = ctx.spawn_mesh(m, None, Tf::at_v(from, Z_FX).scaled(self.k));
                    self.sparks.push(Spark {
                        node: b,
                        pos: from,
                        vel: Vec2::new(900.0, 700.0) * v,
                        life: 1.4,
                        max: 1.4,
                        size: self.k,
                        fall: 1100.0,
                    });
                    if let Some(p) = &mut self.pet {
                        p.joy = 1.0;
                        p.wag = 2.0;
                        // Watches it go, then a little something first.
                        let first = match self.fetch_style % 3 {
                            0 => Move::Spin,
                            1 => Move::Bow,
                            _ => Move::Wiggle,
                        };
                        p.play(Act::Do(first));
                    }
                }
            }
            Some(t) => {
                let t = t + dt;
                self.fetch = Some(t);
                let Some(p) = &mut self.pet else { return };
                let lead = 0.55;
                if t < lead {
                    p.yaw = 0.0;
                } else if t < lead + 0.8 {
                    p.yaw = std::f32::consts::FRAC_PI_2;
                    if !matches!(p.act(), Act::Hop(_)) {
                        p.play(Act::Hop(1.0));
                    }
                    p.pos.x = self.x + (t - lead) / 0.8 * 1.3;
                } else if t < lead + 1.5 {
                    p.pos.x = self.x + 1.3;
                } else if t < lead + 2.5 {
                    p.yaw = -std::f32::consts::FRAC_PI_2;
                    p.pos.x = self.x + 1.3 * (1.0 - (t - lead - 1.5));
                } else {
                    p.pos.x = self.x;
                    p.yaw = 0.0;
                    // Back with the ball: proud, its own way each time.
                    let back = match self.fetch_style % 3 {
                        0 => Move::Wiggle,
                        1 => Move::Hop,
                        _ => Move::Bow,
                    };
                    p.play(Act::Do(back));
                    ctx.sound("yip.wav", 0.45);
                    self.fetch = None;
                    self.done += 1.0 / Fx::Fetch.need();
                }
            }
        }
    }

    fn splash_fx(&mut self, ctx: &mut Ctx, lib: &mut Library, fx: Fx, rd: &Reading, cam: &Camera3) {
        let field = ctx.field();
        let anchor = self.anchor();
        let (mesh, sound) = match fx {
            Fx::Rinse => (lib.get(ctx, "drop", tools::drop), "shower.wav"),
            Fx::Hay => (lib.get(ctx, "straw", tools::straw), "core:pop"),
            _ => (lib.get(ctx, "pea", tools::pea), "core:pop"),
        };
        ctx.sound(sound, 0.4);
        // Up from the hands and over the animal.
        let from = rd.hands[0]
            .zip(rd.hands[1])
            .map_or(Vec2::new(0.0, -0.3), |(a, b)| (a + b) * 0.5);
        let p = cam
            .project(to_world(anchor, from), field)
            .unwrap_or(Vec2::ZERO);
        for i in 0..9 {
            let r = ((i * 7) as f32 * 1.7).sin();
            self.spark(
                ctx,
                mesh,
                p + Vec2::new(r * 40.0, 0.0),
                Vec2::new(r * 120.0, 380.0 + 40.0 * (i % 3) as f32),
                1.0,
                1.0,
                900.0,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spark(
        &mut self,
        ctx: &mut Ctx,
        mesh: MeshId,
        pos: Vec2,
        vel: Vec2,
        life: f32,
        size: f32,
        fall: f32,
    ) {
        if self.sparks.len() > 40 {
            let s = self.sparks.remove(0);
            ctx.despawn(s.node);
        }
        let node = ctx.spawn_mesh(mesh, None, Tf::at_v(pos, Z_FX).scaled(0.01));
        self.sparks.push(Spark {
            node,
            pos,
            vel,
            life,
            max: life,
            size: size * self.k,
            fall,
        });
    }

    fn sparks(&mut self, ctx: &mut Ctx, dt: f32) {
        let mut i = 0;
        while i < self.sparks.len() {
            let s = &mut self.sparks[i];
            s.life -= dt;
            if s.life <= 0.0 {
                ctx.despawn(s.node);
                self.sparks.swap_remove(i);
                continue;
            }
            s.vel.y -= s.fall * dt;
            s.vel *= if s.fall > 0.0 { 1.0 } else { 1.0 - dt * 2.5 };
            s.pos += s.vel * dt;
            let age = 1.0 - s.life / s.max;
            // Grow in fast, fade out by shrinking.
            let k = (age / 0.15).min(1.0) * (1.0 - ((age - 0.7) / 0.3).clamp(0.0, 1.0));
            ctx.set_transform(
                s.node,
                Tf::at_v(s.pos, Z_FX)
                    .scaled(s.size * k.max(0.01))
                    .rotated(age * 1.5),
            );
            i += 1;
        }
    }

    /// Desktop autoplay: the bot's simulated hands play the step's motion
    /// on its spot (the same motions the pictures show).
    fn bot_play(&mut self, ctx: &mut Ctx, zoo: &Zoo, rd: &Reading) {
        let dt = ctx.dt();
        self.bot_t += dt;
        let Some(step) = self.current() else { return };
        if self.phase != Phase::Care || self.fetch.is_some() || rd.scale <= 0.0 {
            return;
        }
        let g = step.fx.gesture();
        let half = step.fx == Fx::Listen && self.done >= 0.5;
        let u = to_work(self.anchor(), self.spot(zoo, step.at, half));
        let hands = demo(g, self.bot_t, u);
        let due = ctx.time() + 0.1;
        for (k, h) in hands.into_iter().enumerate() {
            ctx.set_transform(self.bot[k], Tf::at_v(rd.to_world(h), 0.0));
            ctx.bot_reach(self.bot[k], k == 1, due);
        }
    }
}

/// Does this reaction make a sound?
pub(crate) fn voiced(m: Move) -> bool {
    matches!(
        m,
        Move::Chirp
            | Move::Hop
            | Move::Spin
            | Move::Giggle
            | Move::Wiggle
            | Move::Bow
            | Move::Nuzzle
            | Move::Blink
    )
}

/// The animal's voice for a reaction (the kitten purrs when content, the
/// guinea pig wheeks, the duckling peeps...).
pub(crate) fn voice(sp: Species, m: Move) -> &'static str {
    match (sp, m) {
        (Species::Kitten, Move::Nuzzle | Move::Blink) => "purr.wav",
        _ => sp.sound(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pets3d::build;

    #[test]
    fn every_spot_is_within_easy_reach() {
        // From the hips to the shoulders, not far out to the side.
        let anchor = Vec3::new(0.3, 0.0, 0.0);
        for sp in Species::ALL {
            // In both looks.
            for m in [build(sp), crate::cosy::build(sp)] {
                for at in [
                    At::Heart,
                    At::Lungs,
                    At::Paw,
                    At::Mouth,
                    At::Ear,
                    At::Eye,
                    At::Head,
                    At::Back,
                    At::Tummy,
                    At::Neck,
                ] {
                    let u = to_work(anchor, anchor + m.spot(at));
                    assert!(
                        u.x.abs() <= 0.65 && u.y >= WORK_BOTTOM && u.y <= WORK_TOP,
                        "{sp:?} {at:?} at {u:?}"
                    );
                }
                let fix = to_work(anchor, anchor + m.spot(At::Fix));
                assert!(fix.x.abs() <= 0.65 && fix.y >= WORK_BOTTOM && fix.y <= WORK_TOP);
            }
        }
    }

    #[test]
    fn the_work_space_maps_both_ways() {
        let anchor = Vec3::new(-0.4, 0.0, 0.0);
        for u in [
            Vec2::new(0.2, -0.3),
            Vec2::new(-0.6, -0.8),
            Vec2::new(0.5, 0.05),
        ] {
            let back = to_work(anchor, to_world(anchor, u));
            assert!(back.distance(u) < 1e-4, "{u:?} -> {back:?}");
        }
    }

    #[test]
    fn petting_takes_a_pat_or_a_stroke() {
        assert!(
            Fx::Pet.accepts().contains(&Gesture::Pat)
                && Fx::Pet.accepts().contains(&Gesture::Stroke)
        );
        assert_eq!(Fx::Brush.accepts(), &[Gesture::Stroke]);
        assert_eq!(
            Fx::Treat(crate::tools::Food::Carrot).accepts(),
            &[Gesture::Offer]
        );
    }
}
