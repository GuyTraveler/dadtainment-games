//! Building snowmen: each player builds their own, side by side (alone,
//! one in the middle), and at the end they come alive together.
//!
//! The steps, one clear move each (body.rs):
//!
//! | Step | Move | What happens |
//! |---|---|---|
//! | Roll the base, the middle, the head | busy hands low in front: circling (stir), pushing, rubbing | the snowball rolls to and fro and grows |
//! | Lift the middle, then the head | scoop: both hands low, lifted up | it hops up onto the snowman |
//! | Face | a hand to the sparkle by its face (about chin height) | coal eyes, a smile and the carrot nose pop on |
//! | Buttons | a hand to the sparkle on its tummy (chest height) | three coal buttons |
//! | Scarf | a big hug | the scarf wraps round |
//! | Stick arms | both arms out wide | its arms pop out |
//! | Hat | a hand to the sparkle over its head (head height) | the top hat lands on top |
//! | Wake up | both arms up, everyone together | the snowmen come alive and wave |
//!
//! Gentle help everywhere: a snowball rolls a little by itself after a
//! while, a step nobody manages does itself after a pause, so a small child
//! always gets there.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Pbr, Quat, Tf3, Vec3};
use dadtainment_sdk::ui::{PLAYER_COLORS, cream, gold, z};
use dadtainment_sdk::{Color, Ctx, Node, Tf, Vec2};

use crate::art;
use crate::body::Moves;
use crate::common::*;
use crate::decor::active_hand;
use crate::mesh::*;
use crate::world::{Piece, Set, World};

use std::f32::consts::{FRAC_PI_2, PI};

/// Where the snowmen stand and the players stand (z).
pub const SNOW_Z: f32 = 4.0;
pub const STAND_Z: f32 = 6.5;
/// The balls' finished radii (m): base, middle, head; and their start.
pub const RADII: [f32; 3] = [0.5, 0.37, 0.27];
const R0: f32 = 0.12;
/// Seconds of full-vigour rolling for a ball.
pub const ROLL_SECS: f32 = 7.0;
/// Help: a ball rolls by itself at this rate (share a second) once no
/// rolling has come for HELP_ROLL s; other steps do themselves after
/// HELP_STEP s.
const HELP_ROLL: f32 = 9.0;
const HELP_ROLL_RATE: f32 = 0.05;
const HELP_STEP: f32 = 13.0;
const HELP_WAKE: f32 = 20.0;
/// Hover this long on a sparkle; the sparkle's reach radius (TL).
const HOVER: f32 = 0.45;
const SPOT_R: f32 = 0.32;

/// The camera: behind the builders, the snowmen and the lit tree beyond.
/// Once they're alive it eases a little further back (it used to push in,
/// and the finale then cut both builders at the screen edges):
/// each builder stays whole, well inside the frame, beside their snowman.
pub fn camera(alive: bool) -> dadtainment_sdk::scene3d::Camera3 {
    let k = if alive { 1.0 } else { 0.0 };
    cam(
        Vec3::new(0.0, 2.25 + k * 0.1, 11.0 + k * 0.6),
        Vec3::new(0.0, 1.05 - k * 0.1, SNOW_Z - 1.0),
        52.0,
    )
}

/// Each builder stands just outside their snowman (from the camera behind
/// them both show: the snowman a little towards the middle), each pair in
/// its own half; alone, the pair about the middle.
pub fn stand_x(side: usize, two: bool) -> f32 {
    if !two {
        0.85
    } else if side == 0 {
        -2.3
    } else {
        2.3
    }
}

pub fn snow_x(side: usize, two: bool) -> f32 {
    if !two {
        -0.55
    } else if side == 0 {
        -1.6
    } else {
        1.6
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    RollBase,
    RollMiddle,
    LiftMiddle,
    RollHead,
    LiftHead,
    Face,
    Buttons,
    Scarf,
    Arms,
    Hat,
    Ready,
}

impl Step {
    pub const ALL: [Step; 11] = [
        Step::RollBase,
        Step::RollMiddle,
        Step::LiftMiddle,
        Step::RollHead,
        Step::LiftHead,
        Step::Face,
        Step::Buttons,
        Step::Scarf,
        Step::Arms,
        Step::Hat,
        Step::Ready,
    ];
    pub fn next(self) -> Step {
        let i = Step::ALL.iter().position(|s| *s == self).unwrap();
        Step::ALL[(i + 1).min(Step::ALL.len() - 1)]
    }
    pub fn prompt(self) -> &'static str {
        match self {
            Step::RollBase => "Roll a big snowball!",
            Step::RollMiddle => "Roll another snowball!",
            Step::LiftMiddle | Step::LiftHead => "Scoop it up on top!",
            Step::RollHead => "Now a small one for the head!",
            Step::Face => "Reach to the sparkle for a face!",
            Step::Buttons => "Reach to the sparkle for buttons!",
            Step::Scarf => "Give your snowman a big hug!",
            Step::Arms => "Arms out wide for stick arms!",
            Step::Hat => "Reach up to the sparkle for a hat!",
            Step::Ready => "Hands up high to wake them up!",
        }
    }
    /// The hover spot (in the reach: TL from the shoulders), if this step
    /// is a reach.
    pub fn spot(self) -> Option<Vec2> {
        match self {
            Step::Face => Some(Vec2::new(0.0, 0.3)),
            Step::Buttons => Some(Vec2::new(0.0, -0.3)),
            Step::Hat => Some(Vec2::new(0.0, 0.58)),
            _ => None,
        }
    }
}

/// Each side's input.
#[derive(Clone, Copy, Debug, Default)]
pub struct SnowIn {
    pub roll: f32,
    pub scoop: bool,
    pub hug: bool,
    pub arms_wide: bool,
    pub arms_up: bool,
    pub hands: [Option<Vec2>; 2],
}

impl SnowIn {
    pub fn from_moves(m: &Moves) -> SnowIn {
        SnowIn {
            roll: m.roll,
            scoop: m.scoop,
            hug: m.hug,
            arms_wide: m.arms_wide,
            arms_up: m.arms_up,
            hands: m.hands,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Builder {
    pub on: bool,
    pub step: Step,
    /// The rolling ball's progress (0..1), its roll angle and sway.
    pub progress: f32,
    pub turn: f32,
    pub since: f32,
    last_roll: f32,
    hover: f32,
    pub hand: Option<Vec2>,
    pub arms_up_at: f32,
    /// Rolling this second (for the sound).
    pub rolling: f32,
}

impl Builder {
    fn new(on: bool) -> Builder {
        Builder {
            on,
            step: Step::RollBase,
            progress: 0.0,
            turn: 0.0,
            since: 0.0,
            last_roll: 0.0,
            hover: 0.0,
            hand: None,
            arms_up_at: -10.0,
            rolling: 0.0,
        }
    }
    /// A ball's radius now (0 base, 1 middle, 2 head).
    pub fn radius(&self, ball: usize) -> f32 {
        let rolling = match self.step {
            Step::RollBase => Some(0),
            Step::RollMiddle => Some(1),
            Step::RollHead => Some(2),
            _ => None,
        };
        let done = match ball {
            0 => self.step > Step::RollBase,
            1 => self.step > Step::RollMiddle,
            _ => self.step > Step::RollHead,
        };
        if done {
            RADII[ball]
        } else if rolling == Some(ball) {
            R0 + (RADII[ball] - R0) * smooth(self.progress)
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Done {
        side: usize,
        step: Step,
        helped: bool,
    },
    Wake,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Building,
    /// All ready: waiting for arms up (since when).
    Wake(f32),
    /// Alive (since when).
    Alive(f32),
}

pub struct Sim {
    pub b: [Builder; 2],
    pub phase: Phase,
    pub t: f32,
    pub events: Vec<Ev>,
}

impl Sim {
    pub fn new(two: bool) -> Sim {
        Sim {
            b: [Builder::new(true), Builder::new(two)],
            phase: Phase::Building,
            t: 0.0,
            events: Vec::new(),
        }
    }

    pub fn two(&self) -> bool {
        self.b[1].on
    }

    pub fn seat(&mut self, k: usize, on: bool) {
        if self.b[k].on != on {
            self.b[k] = Builder::new(on);
            self.b[k].since = self.t;
            self.b[k].last_roll = self.t;
            if on && !matches!(self.phase, Phase::Building) {
                self.phase = Phase::Building;
            }
        }
    }

    pub fn step(&mut self, dt: f32, ins: [SnowIn; 2]) {
        self.events.clear();
        self.t += dt;
        let t = self.t;
        match self.phase {
            Phase::Building => {
                for k in 0..2 {
                    if self.b[k].on {
                        self.build(k, ins[k], dt);
                    }
                }
                if self
                    .b
                    .iter()
                    .filter(|b| b.on)
                    .all(|b| b.step == Step::Ready)
                {
                    self.phase = Phase::Wake(t);
                }
            }
            Phase::Wake(since) => {
                for k in 0..2 {
                    if ins[k].arms_up {
                        self.b[k].arms_up_at = t;
                    }
                }
                let all = self
                    .b
                    .iter()
                    .filter(|b| b.on)
                    .all(|b| t - b.arms_up_at < 1.0);
                if all || t - since > HELP_WAKE {
                    self.phase = Phase::Alive(t);
                    self.events.push(Ev::Wake);
                }
            }
            Phase::Alive(_) => {}
        }
    }

    fn build(&mut self, k: usize, i: SnowIn, dt: f32) {
        let t = self.t;
        let b = &mut self.b[k];
        b.hand = active_hand(&i.hands);
        let mut done = None;
        let waited = t - b.since;
        match b.step {
            Step::RollBase | Step::RollMiddle | Step::RollHead => {
                let mut rate = i.roll / ROLL_SECS;
                if i.roll > 0.15 {
                    b.last_roll = t;
                }
                if t - b.last_roll > HELP_ROLL {
                    rate = rate.max(HELP_ROLL_RATE);
                }
                b.rolling = i.roll.max(if rate > 0.0 { 0.3 } else { 0.0 });
                b.progress = (b.progress + rate * dt).min(1.0);
                b.turn += rate * dt * 14.0 + i.roll * dt * 2.0;
                if b.progress >= 1.0 {
                    done = Some(false);
                }
            }
            Step::LiftMiddle | Step::LiftHead => {
                if i.scoop && waited > 0.4 {
                    done = Some(false);
                } else if waited > HELP_STEP {
                    done = Some(true);
                }
            }
            Step::Face | Step::Buttons | Step::Hat => {
                let spot = b.step.spot().unwrap();
                let near = i.hands.iter().flatten().any(|h| h.distance(spot) < SPOT_R);
                b.hover = if near {
                    b.hover + dt
                } else {
                    (b.hover - dt * 2.0).max(0.0)
                };
                if b.hover >= HOVER {
                    done = Some(false);
                } else if waited > HELP_STEP {
                    done = Some(true);
                }
            }
            Step::Scarf => {
                if i.hug {
                    done = Some(false);
                } else if waited > HELP_STEP {
                    done = Some(true);
                }
            }
            Step::Arms => {
                if i.arms_wide {
                    done = Some(false);
                } else if waited > HELP_STEP {
                    done = Some(true);
                }
            }
            Step::Ready => {}
        }
        if let Some(helped) = done {
            let step = b.step;
            b.step = step.next();
            b.since = t;
            b.last_roll = t;
            b.progress = 0.0;
            b.hover = 0.0;
            b.rolling = 0.0;
            self.events.push(Ev::Done {
                side: k,
                step,
                helped,
            });
        }
    }
}

/// A bot builder (autoplay and the tests).
#[derive(Clone, Debug)]
pub struct Bot {
    rng: Rng,
    act_at: f32,
    hand: Vec2,
    step: Option<Step>,
    /// How long before it acts on a new step (s), how busily it rolls.
    delay: (f32, f32),
    vigor: f32,
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot {
            rng: Rng::new(seed),
            act_at: 0.0,
            hand: Vec2::new(0.35, -1.0),
            step: None,
            delay: (0.8, 2.2),
            vigor: 0.65,
        }
    }

    /// A small child's pace: gentler rolling, a look round before each step.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn child(seed: u64) -> Bot {
        Bot {
            delay: (2.5, 6.0),
            vigor: 0.35,
            ..Bot::new(seed)
        }
    }

    pub fn play(&mut self, sim: &Sim, k: usize, dt: f32) -> SnowIn {
        let b = &sim.b[k];
        let t = sim.t;
        let mut out = SnowIn::default();
        let step = if let Phase::Wake(_) = sim.phase {
            Step::Ready
        } else {
            b.step
        };
        if self.step != Some(step) {
            self.step = Some(step);
            self.act_at = t + self.rng.range(self.delay.0, self.delay.1);
        }
        let ready = t >= self.act_at;
        let mut goal = Vec2::new(0.35, -1.0);
        match step {
            Step::RollBase | Step::RollMiddle | Step::RollHead => {
                out.roll = if ready {
                    self.vigor + 0.3 * (t * 0.7 + k as f32).sin().abs()
                } else {
                    0.0
                };
            }
            Step::LiftMiddle | Step::LiftHead => out.scoop = ready,
            Step::Face | Step::Buttons | Step::Hat => {
                if ready {
                    goal = step.spot().unwrap();
                }
            }
            Step::Scarf => out.hug = ready,
            Step::Arms => out.arms_wide = ready,
            Step::Ready => out.arms_up = matches!(sim.phase, Phase::Wake(_)) && ready,
        }
        let d = goal - self.hand;
        let s = 1.8 * dt;
        self.hand += if d.length() > s { d.normalize() * s } else { d };
        out.hands = [Some(Vec2::new(-0.35, -1.0)), Some(self.hand)];
        out
    }
}

// ---- the stage ------------------------------------------------------------------

/// One snowman's nodes.
struct Man {
    root: Node,
    balls: [Node; 3],
    face: Node,
    nose: Node,
    buttons: Node,
    scarf: Node,
    arms: [Node; 2],
    hat: Node,
    spark: Node,
}

pub struct Stage {
    pub sim: Sim,
    pub slots: [Option<usize>; 2],
    men: [Man; 2],
    calls: Calls,
    prompts: [Node; 2],
    prompt_text: [String; 2],
    bots: [Bot; 2],
    reach: [BotHands; 2],
    roll_sound: f32,
    alive_at: f32,
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn pieces() -> Vec<Piece> {
    let man = tris(&art::snowball_big(0)) * 3
        + tris(&art::snowman_face())
        + tris(&art::carrot())
        + tris(&art::buttons())
        + tris(&art::scarf(Color::WHITE, Color::BLACK))
        + tris(&art::stick_arm()) * 2
        + tris(&art::top_hat());
    vec![
        Piece {
            name: "snowman",
            set: Set::Snowmen,
            centre: Vec3::new(-2.3, 0.9, SNOW_Z),
            radius: 1.2,
            tris: man,
        },
        Piece {
            name: "snowman",
            set: Set::Snowmen,
            centre: Vec3::new(2.3, 0.9, SNOW_Z),
            radius: 1.2,
            tris: man,
        },
    ]
}

impl Stage {
    pub fn spawn(ctx: &mut Ctx, w: &World) -> Stage {
        let ball_m = [
            ctx.mesh3d(&art::snowball_big(1)),
            ctx.mesh3d(&art::snowball_big(2)),
            ctx.mesh3d(&art::snowball_big(3)),
        ];
        let face_m = ctx.mesh3d(&art::snowman_face());
        let nose_m = ctx.mesh3d(&art::carrot());
        let buttons_m = ctx.mesh3d(&art::buttons());
        let arm_m = ctx.mesh3d(&art::stick_arm());
        let hat_m = ctx.mesh3d(&art::top_hat());
        let spark_m = ctx.mesh3d(&ball(Vec3::splat(0.1), 10, 7, Color::WHITE));
        let men = [0usize, 1].map(|k| {
            let scarf_m = ctx.mesh3d(&art::scarf(
                if k == 0 {
                    lin(0.85, 0.1, 0.12)
                } else {
                    lin(0.15, 0.35, 0.85)
                },
                lin(0.98, 0.95, 0.88),
            ));
            let root = ctx.spawn3d(None, None, None, Tf3::at(0.0, -50.0, 0.0));
            let balls = [0, 1, 2].map(|i| {
                ctx.spawn3d_with(
                    Some(ball_m[i]),
                    Some(w.mats.snow),
                    Some(root),
                    Tf3::IDENTITY,
                    op::NODEF_DEFAULT,
                    1,
                )
            });
            let face = ctx.spawn3d_with(
                Some(face_m),
                Some(w.mats.gloss),
                Some(balls[2]),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            );
            let nose = ctx.spawn3d_with(
                Some(nose_m),
                Some(w.mats.vcol),
                Some(balls[2]),
                Tf3::at(0.0, 0.0, 0.92).scaled(1.0),
                op::NODEF_VISIBLE,
                1,
            );
            let buttons = ctx.spawn3d_with(
                Some(buttons_m),
                Some(w.mats.gloss),
                Some(balls[1]),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            );
            let scarf = ctx.spawn3d_with(
                Some(scarf_m),
                Some(w.mats.vcol),
                Some(root),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            let arms = [-1.0f32, 1.0].map(|_| {
                ctx.spawn3d_with(
                    Some(arm_m),
                    Some(w.mats.vcol),
                    Some(root),
                    Tf3::IDENTITY,
                    op::NODEF_VISIBLE,
                    1,
                )
            });
            let hat = ctx.spawn3d_with(
                Some(hat_m),
                Some(w.mats.gloss),
                Some(root),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            let mat = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.85, 0.45), 5.0));
            let spark = ctx.spawn3d_with(
                Some(spark_m),
                Some(mat),
                Some(root),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            );
            let _ = PLAYER_COLORS[k];
            Man {
                root,
                balls,
                face,
                nose,
                buttons,
                scarf,
                arms,
                hat,
                spark,
            }
        });
        let calls = Calls::spawn(ctx, 6);
        let prompts = [0, 1]
            .map(|_| ctx.spawn_text("", 46.0, cream(), 5.0, None, Tf::at(0.0, -3000.0, z::HUD)));
        let mut s = Stage {
            sim: Sim::new(false),
            slots: [None, None],
            men,
            calls,
            prompts,
            prompt_text: [String::new(), String::new()],
            bots: [Bot::new(2), Bot::new(9)],
            roll_sound: 0.0,
            alive_at: 0.0,
            reach: [BotHands::spawn(ctx), BotHands::spawn(ctx)],
        };
        s.show(ctx, false);
        s
    }

    pub fn show(&mut self, ctx: &mut Ctx, on: bool) {
        for m in &self.men {
            ctx.set_visible(m.root, on);
        }
        if !on {
            for p in &self.prompts {
                ctx.set_transform(*p, Tf::at(0.0, -3000.0, z::HUD));
            }
            self.calls.clear(ctx);
        }
    }

    pub fn start(&mut self, ctx: &mut Ctx, slots: &[usize]) {
        self.slots = [slots.first().copied(), slots.get(1).copied()];
        self.sim = Sim::new(self.slots[1].is_some());
        self.bots = [Bot::new(2), Bot::new(9)];
        self.prompt_text = [String::new(), String::new()];
        self.show(ctx, true);
        for k in 0..2 {
            ctx.set_visible(self.men[k].root, self.slots[k].is_some());
        }
    }

    pub fn reseat(&mut self, ctx: &mut Ctx, slots: &[usize]) {
        let new = [slots.first().copied(), slots.get(1).copied()];
        for k in 0..2 {
            if new[k].is_some() != self.slots[k].is_some() {
                self.sim.seat(k, new[k].is_some());
            }
            ctx.set_visible(self.men[k].root, new[k].is_some());
        }
        self.slots = new;
        self.prompt_text = [String::new(), String::new()];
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
        camera(matches!(self.sim.phase, Phase::Alive(_)))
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
        let mut ins = [SnowIn::default(); 2];
        for k in 0..2 {
            let Some(slot) = self.slots[k] else { continue };
            ins[k] = if auto {
                self.bots[k].play(&self.sim, k, dt)
            } else {
                moves[slot].map_or(SnowIn::default(), |m| SnowIn::from_moves(&m))
            };
            if auto {
                // (The desktop's simulated player shows the bot's move.)
                let i = ins[k];
                let t = self.sim.t * 4.0;
                let pair = |x: f32, y: f32| [Some(Vec2::new(-x, y)), Some(Vec2::new(x, y))];
                let hands = if i.arms_up {
                    pair(0.55, 1.35)
                } else if i.arms_wide {
                    pair(1.2, 0.05)
                } else if i.hug {
                    pair(0.12, -0.25)
                } else if i.scoop {
                    pair(0.2, -0.3)
                } else if i.roll > 0.1 {
                    [
                        Some(Vec2::new(-0.25 + t.cos() * 0.2, -0.75 + t.sin() * 0.15)),
                        Some(Vec2::new(0.25 + t.cos() * 0.2, -0.75 + t.sin() * 0.15)),
                    ]
                } else {
                    i.hands
                };
                self.reach[k].reach(ctx, slot, hands);
            }
        }
        self.sim.step(dt, ins);
        let t = self.sim.t;
        let two = self.sim.two();
        for e in self.sim.events.clone() {
            match e {
                Ev::Done { side, step, .. } => {
                    let at = self.man_at(side, two) + Vec3::Y * 1.0;
                    w.puffs.burst(
                        at - Vec3::Y * 0.6,
                        8,
                        1.4,
                        0.1,
                        0.7,
                        (t * 50.0) as u32 + side as u32,
                    );
                    w.sparks
                        .burst(at + Vec3::Y * 0.3, 8, 1.6, 0.05, 0.8, (t * 70.0) as u32);
                    let (sound, word) = match step {
                        Step::RollBase | Step::RollMiddle | Step::RollHead => {
                            ("pop.wav", "Big and round!")
                        }
                        Step::LiftMiddle | Step::LiftHead => ("plop.wav", "Up it goes!"),
                        Step::Face => ("pop.wav", "Hello there!"),
                        Step::Buttons => ("pop.wav", "Smart buttons!"),
                        Step::Scarf => ("ting.wav", "Cosy scarf!"),
                        Step::Arms => ("pop.wav", "Stick arms!"),
                        Step::Hat => ("ting.wav", "What a hat!"),
                        Step::Ready => ("ting.wav", ""),
                    };
                    out.sound(sound, 0.55);
                    if !word.is_empty() {
                        let x = half_centre(ctx.field(), side, two) * 0.9;
                        self.calls
                            .pop(ctx, word, Vec2::new(x, 120.0), gold(), 0.9, 1.3);
                    }
                    let next = self.sim.b[side].step;
                    if !two {
                        out.moment(next.prompt(), false);
                    }
                }
                Ev::Wake => {
                    out.sound("finale.wav", 0.8);
                    out.key("Hooray! They're alive!", true);
                    w.more_snow(0.8);
                    w.warmth = 1.0;
                    for k in 0..2 {
                        if self.slots[k].is_some() {
                            let at = self.man_at(k, two) + Vec3::Y * 1.4;
                            w.sparks.burst(at, 18, 2.6, 0.07, 1.3, k as u32 * 9 + 1);
                        }
                    }
                    self.calls.pop(
                        ctx,
                        "They're alive!",
                        Vec2::new(0.0, 220.0),
                        gold(),
                        1.2,
                        3.0,
                    );
                    self.alive_at = t;
                }
            }
        }
        if let Phase::Wake(since) = self.sim.phase {
            if (t - since) < dt * 1.5 {
                out.key(Step::Ready.prompt(), false);
            }
        }
        // A soft crunch while rolling.
        let rolling = self
            .sim
            .b
            .iter()
            .filter(|b| b.on)
            .map(|b| b.rolling)
            .fold(0.0, f32::max);
        self.roll_sound -= dt;
        if rolling > 0.3 && self.roll_sound <= 0.0 {
            out.sound("crunch.wav", 0.25 + rolling * 0.2);
            self.roll_sound = 0.55;
        }
        self.draw(ctx, w, two, t, dt);
        matches!(self.sim.phase, Phase::Alive(since) if t - since > 6.0)
    }

    fn man_at(&self, k: usize, two: bool) -> Vec3 {
        Vec3::new(snow_x(k, two), 0.0, SNOW_Z)
    }

    fn draw(&mut self, ctx: &mut Ctx, w: &mut World, two: bool, t: f32, dt: f32) {
        let field = ctx.field();
        let alive = match self.sim.phase {
            Phase::Alive(since) => Some(t - since),
            _ => None,
        };
        for k in 0..2 {
            if self.slots[k].is_none() {
                continue;
            }
            let b = self.sim.b[k].clone();
            let m = &self.men[k];
            let base = self.man_at(k, two);
            // Alive: a hop now and then, a sway.
            let (hop, sway) = match alive {
                Some(a) => (
                    ((a * 2.2).sin().max(0.0)).powf(3.0) * 0.18,
                    (a * 1.6).sin() * 0.06,
                ),
                None => (0.0, 0.0),
            };
            ctx.set_transform3d(
                m.root,
                Tf3 {
                    pos: base + Vec3::Y * hop,
                    rot: Quat::from_rotation_z(sway),
                    scale: Vec3::ONE,
                },
            );
            let r = [b.radius(0), b.radius(1), b.radius(2)];
            // Where each ball is: stacked once lifted; a ball being rolled
            // rolls to and fro beside the snowman.
            // (Towards the middle: the other's snowman is on the outside.)
            let beside = if two && k == 0 { 0.95 } else { -0.95 };
            let roll_x = |p: f32| (b.turn * 0.35).sin() * 0.45 * (1.0 - p * 0.3);
            let stacked = |i: usize| -> bool {
                match i {
                    0 => b.step > Step::RollBase,
                    1 => b.step > Step::LiftMiddle,
                    _ => b.step > Step::LiftHead,
                }
            };
            let mut y = 0.0;
            for i in 0..3 {
                let rr = r[i];
                let (pos, rot) = if i == 0 {
                    let rolling = b.step == Step::RollBase;
                    let x = if rolling { roll_x(b.progress) } else { 0.0 };
                    let p = Vec3::new(x, rr * 0.92, 0.0);
                    y = rr * 1.75;
                    (
                        p,
                        if rolling {
                            Quat::from_rotation_z(-b.turn)
                        } else {
                            Quat::IDENTITY
                        },
                    )
                } else if stacked(i) {
                    let p = Vec3::new(0.0, y + rr * 0.85, 0.0);
                    y += rr * 1.7;
                    (p, Quat::IDENTITY)
                } else {
                    // Rolling or waiting beside.
                    let rolling =
                        matches!((i, b.step), (1, Step::RollMiddle) | (2, Step::RollHead));
                    let x = beside + if rolling { roll_x(b.progress) } else { 0.0 };
                    let p = Vec3::new(x, rr * 0.92, 0.35);
                    (
                        p,
                        if rolling {
                            Quat::from_rotation_z(-b.turn)
                        } else {
                            Quat::IDENTITY
                        },
                    )
                };
                ctx.set_transform3d(
                    m.balls[i],
                    Tf3 {
                        pos,
                        rot,
                        scale: Vec3::splat(rr.max(0.001)),
                    },
                );
            }
            let head_y = r[0] * 1.75 + r[1] * 1.7 + r[2] * 0.85;
            let mid_y = r[0] * 1.75 + r[1] * 0.85;
            let has = |s: Step| b.step > s;
            ctx.set_visible(m.face, has(Step::Face));
            ctx.set_visible(m.nose, has(Step::Face));
            ctx.set_visible(m.buttons, has(Step::Buttons));
            ctx.set_visible(m.scarf, has(Step::Scarf));
            ctx.set_visible(m.hat, has(Step::Hat));
            for a in m.arms {
                ctx.set_visible(a, has(Step::Arms));
            }
            // The face looks at the camera (+Z); alive, it blinks (a quick
            // squash) and nods.
            let blink = alive.map_or(1.0, |a| if (a * 0.7).fract() < 0.06 { 0.25 } else { 1.0 });
            ctx.set_transform3d(
                m.face,
                Tf3 {
                    pos: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(1.0, blink, 1.0),
                },
            );
            // The scarf (the one part in the player's colour) round the neck,
            // wider than the head so it shows from the camera (at 2.2 its
            // ring sat inside the head and the middle ball).
            ctx.set_transform3d(
                m.scarf,
                Tf3 {
                    pos: Vec3::new(0.0, r[0] * 1.75 + r[1] * 1.66, 0.0),
                    rot: Quat::from_rotation_y(0.4),
                    scale: Vec3::splat(r[2] * 3.0),
                },
            );
            ctx.set_transform3d(
                m.hat,
                Tf3 {
                    pos: Vec3::new(0.0, head_y + r[2] * 0.82, 0.0),
                    rot: Quat::from_rotation_z(
                        -0.12 + alive.map_or(0.0, |a| (a * 3.0).sin() * 0.1),
                    ),
                    scale: Vec3::splat(r[2] * 2.0),
                },
            );
            // Stick arms: out from the middle ball; alive, one waves.
            for (j, a) in m.arms.iter().enumerate() {
                let s = if j == 0 { -1.0 } else { 1.0 };
                let wave = alive.map_or(0.0, |al| {
                    if j == 1 {
                        0.5 + (al * 6.0).sin() * 0.45
                    } else {
                        0.15 + (al * 2.0).sin() * 0.1
                    }
                });
                let rot = Quat::from_rotation_y(if s < 0.0 { PI } else { 0.0 })
                    * Quat::from_rotation_z(0.35 + wave);
                ctx.set_transform3d(
                    *a,
                    Tf3 {
                        pos: Vec3::new(s * r[1] * 0.85, mid_y + r[1] * 0.2, 0.0),
                        rot,
                        scale: Vec3::splat(1.0),
                    },
                );
            }
            // The sparkle for a reach step, at its place on the snowman.
            let spark = match b.step {
                Step::Face => Some(Vec3::new(0.0, head_y, r[2] + 0.12)),
                Step::Buttons => Some(Vec3::new(0.0, mid_y, r[1] + 0.12)),
                Step::Hat => Some(Vec3::new(0.0, head_y + r[2] + 0.25, 0.1)),
                _ => None,
            };
            match spark.filter(|_| alive.is_none()) {
                Some(p) => ctx.set_transform3d(
                    m.spark,
                    Tf3 {
                        pos: p,
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(1.0 + 0.25 * (t * 5.0).sin()),
                    },
                ),
                None => ctx.set_transform3d(m.spark, Tf3::at(0.0, -50.0, 0.0)),
            }
            let _ = (FRAC_PI_2, &w);
            // The prompt over each player's half.
            let want = if alive.is_some() {
                ""
            } else if let Phase::Wake(_) = self.sim.phase {
                Step::Ready.prompt()
            } else {
                b.step.prompt()
            };
            if self.prompt_text[k] != want {
                self.prompt_text[k] = want.to_string();
                ctx.set_text(self.prompts[k], want);
            }
            // Waking up is one prompt for everyone, in the middle.
            let waking = matches!(self.sim.phase, Phase::Wake(_));
            let x = if two && !waking {
                half_centre(field, k, true)
            } else {
                0.0
            };
            let shown = !(waking && k == 1);
            // (Below the core's pause chip at the top right.)
            let y = if shown {
                field.y * 0.5 - 175.0
            } else {
                -3000.0
            };
            ctx.set_transform(
                self.prompts[k],
                Tf::at(x, y, z::HUD).scaled(if two && !waking { 0.8 } else { 1.0 }),
            );
        }
        self.calls.update(ctx, dt);
    }

    pub fn summary(&self) -> (String, String) {
        let n = self.sim.b.iter().filter(|b| b.on).count();
        (
            "Hello, snowmen!".to_string(),
            if n > 1 {
                "Two snowmen built side by side".to_string()
            } else {
                "A snowman built from scratch".to_string()
            },
        )
    }

    pub fn celebrate(&mut self, ctx: &mut Ctx, w: &mut World, t: f32, dt: f32) {
        if let Phase::Alive(_) = self.sim.phase {
            self.sim.t += dt;
            self.draw(ctx, w, self.sim.two(), self.sim.t, dt);
        }
        if (t * 1.3).fract() < dt * 1.3 {
            let x = (t * 2.7).sin() * 2.5;
            w.sparks.burst(
                Vec3::new(x, 2.2, SNOW_Z),
                8,
                2.0,
                0.06,
                1.0,
                (t * 100.0) as u32,
            );
        }
        self.calls.update(ctx, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Reader;
    use dadtainment_sdk::gestures::Gesture;
    use dadtainment_sdk::gestures::synth::{Act, Condition, Performer, Size};

    const DT: f32 = 1.0 / 30.0;

    fn run(two: bool, seed: u64) -> (Sim, bool) {
        run_with(two, [Bot::new(seed), Bot::new(seed + 3)])
    }

    fn run_with(two: bool, mut bots: [Bot; 2]) -> (Sim, bool) {
        let mut sim = Sim::new(two);
        let mut helped = false;
        while !matches!(sim.phase, Phase::Alive(_)) {
            let ins = [
                bots[0].play(&sim, 0, DT),
                if two {
                    bots[1].play(&sim, 1, DT)
                } else {
                    SnowIn::default()
                },
            ];
            sim.step(DT, ins);
            helped |= sim
                .events
                .iter()
                .any(|e| matches!(e, Ev::Done { helped: true, .. }));
            assert!(sim.t < 400.0);
        }
        (sim, helped)
    }

    #[test]
    fn bots_build_and_wake_the_snowmen() {
        for two in [false, true] {
            let (sim, helped) = run(two, 1);
            println!("{} builder(s): {:.0} s", if two { 2 } else { 1 }, sim.t);
            assert!((35.0..=170.0).contains(&sim.t), "{}", sim.t);
            assert!(!helped, "the bots do every step themselves");
            assert!(sim.b.iter().filter(|b| b.on).all(|b| b.step == Step::Ready));
        }
    }

    #[test]
    fn a_small_child_s_pace_takes_two_to_three_minutes() {
        for two in [false, true] {
            let (sim, _) = run_with(two, [Bot::child(5), Bot::child(8)]);
            println!(
                "a small child's pace, {} builder(s): {:.0} s",
                if two { 2 } else { 1 },
                sim.t
            );
            assert!((90.0..=200.0).contains(&sim.t), "{}", sim.t);
        }
    }

    #[test]
    fn a_child_who_does_nothing_still_gets_a_snowman() {
        let mut sim = Sim::new(false);
        while !matches!(sim.phase, Phase::Alive(_)) {
            sim.step(DT, [SnowIn::default(), SnowIn::default()]);
            assert!(sim.t < 600.0);
        }
    }

    #[test]
    fn still_hands_do_not_roll_and_busy_hands_do() {
        let roll = |act: Act| {
            let cond = Condition {
                size: Size::Child,
                near: false,
                jitter: 2.0,
                ..Condition::default()
            };
            let mut p = Performer::new(cond, act, 7);
            let mut r = Reader::new();
            r.listen(&[
                Gesture::Stir,
                Gesture::Scrub,
                Gesture::Towel,
                Gesture::Stroke,
                Gesture::Scoop,
                Gesture::Hug,
                Gesture::ArmsWide,
                Gesture::ArmsUp,
            ]);
            let mut sim = Sim::new(false);
            let mut t = 0.0;
            while t < p.length().min(7.0) {
                let b = p.pose(t);
                let m = r.read(b.as_ref(), DT);
                sim.step(DT, [SnowIn::from_moves(&m), SnowIn::default()]);
                t += DT;
            }
            sim.b[0].progress
        };
        let busy = roll(Act::Gesture(Gesture::Stir));
        let still = roll(Act::Idle(dadtainment_sdk::gestures::synth::Idle::Still));
        println!("rolled: stirring {busy:.2}, standing still {still:.2}");
        assert!(busy > 0.15 && still < 0.05, "{busy} {still}");
    }

    #[test]
    fn reach_steps_need_the_hand_at_the_sparkle() {
        let mut sim = Sim::new(false);
        sim.b[0].step = Step::Face;
        for _ in 0..60 {
            sim.step(
                DT,
                [
                    SnowIn {
                        hands: [Some(Vec2::new(-0.35, -1.0)), Some(Vec2::new(0.35, -1.0))],
                        ..SnowIn::default()
                    },
                    SnowIn::default(),
                ],
            );
        }
        assert_eq!(sim.b[0].step, Step::Face);
        for _ in 0..20 {
            sim.step(
                DT,
                [
                    SnowIn {
                        hands: [None, Some(Vec2::new(0.05, 0.32))],
                        ..SnowIn::default()
                    },
                    SnowIn::default(),
                ],
            );
        }
        assert_eq!(sim.b[0].step, Step::Buttons);
        // Every reach is within a child's comfortable reach: chest to head
        // height, in front (no straight arm raised up).
        for s in Step::ALL {
            if let Some(p) = s.spot() {
                assert!(p.y <= 0.65 && p.x.abs() <= 0.5, "{s:?}");
            }
        }
    }

    #[test]
    fn the_snowmen_wake_only_when_everyone_raises_their_arms() {
        let mut sim = Sim::new(true);
        sim.b[0].step = Step::Ready;
        sim.b[1].step = Step::Ready;
        for _ in 0..60 {
            sim.step(
                DT,
                [
                    SnowIn {
                        arms_up: true,
                        ..SnowIn::default()
                    },
                    SnowIn::default(),
                ],
            );
        }
        assert!(matches!(sim.phase, Phase::Wake(_)));
        sim.step(
            DT,
            [
                SnowIn {
                    arms_up: true,
                    ..SnowIn::default()
                },
                SnowIn {
                    arms_up: true,
                    ..SnowIn::default()
                },
            ],
        );
        assert!(matches!(sim.phase, Phase::Alive(_)));
    }

    /// The finale keeps every builder whole in the frame (both were cut by
    /// the screen edges when the camera pushed in).
    #[test]
    fn the_finale_frames_each_builder_whole() {
        let field = Vec2::new(1920.0, 1080.0);
        for alive in [false, true] {
            let c = camera(alive);
            for two in [false, true] {
                for k in 0..if two { 2 } else { 1 } {
                    let x = stand_x(k, two);
                    for (dx, y) in [(-0.45, 0.0), (0.45, 0.0), (-0.45, 1.85), (0.45, 1.85)] {
                        let p = c
                            .project(Vec3::new(x + dx, y, STAND_Z), field)
                            .expect("in front");
                        assert!(
                            p.x.abs() < field.x * 0.45 && p.y.abs() < field.y * 0.47,
                            "alive {alive} two {two} builder {k}: {p:?}"
                        );
                    }
                }
            }
        }
    }
}
