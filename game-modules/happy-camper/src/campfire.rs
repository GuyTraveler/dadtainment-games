//! Campfire: one activity in three beats as the day turns:
//!
//! 1. **Chop wood** (golden afternoon). Each player splits three logs at
//!    their own chopping block: the log is lifted from the woodpile onto
//!    the block, a two-handed overhead swing bites (a deep thunk, chips, a
//!    crack opens), a second swing splits it, and the halves fall apart
//!    onto the grass, split faces up, where they stay as the pile grows.
//! 2. **Light the fire** (dusk). Strike the ferro rod, down low at the
//!    fire lay: each strike throws a shower of sparks onto the tinder and
//!    the third catches (an ember glow, a wisp of smoke). Then feed it
//!    gently: a hand reaches down low to place each kindling stick. With
//!    two, one strikes and the other feeds (they swap next time).
//! 3. **Toast marshmallows** (night), a skill like fishing: the stick
//!    follows your hands (low toasts close to the flames, up to your chest
//!    pulls it back), busy hands turn it. Doneness shows on the
//!    marshmallow itself, white to golden, with a toasty patch where it got
//!    too close ("A bit toasty! Turn it": a nudge, never a fail). Pull it
//!    back when it's golden all round: "Golden brown!".
//!
//! House rule here: nothing that reads as worship toward the fire. Bodies
//! stay low and practical at the fire; nobody is asked to raise, wave or
//! hold their arms toward it; the only arms-up move (the axe swing) is at
//! the chopping block, away from the fire; and the round ends calmly.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Camera3, Mat3, MaterialId, Quat, ShaderMat, ShaderSrc, Tf3, Vec3};
use dadtainment_sdk::ui::{cream, gold};
use dadtainment_sdk::{Color, Ctx, Node, Vec2};

use crate::art;
use crate::body::Moves;
use crate::common::*;
use crate::hud::{Demo, Hud, Move, counted};
use crate::mesh::*;
use crate::objs;
use crate::shaders;
use crate::world::{CAMP_Y, CHOP, FIRE, Tod, World};

use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Logs each player splits.
pub const LOGS: u32 = 3;
/// The blocks either side of CHOP (m).
pub const BLOCK_X: f32 = 1.1;
const BLOCK_TOP: f32 = 0.45;
/// A log: radius and height (the reference's halves).
const LOG_R: f32 = 0.13;
const LOG_H: f32 = 0.4;
/// Strikes to catch the tinder; kindling sticks to feed.
pub const STRIKES: u32 = 3;
pub const STICKS: u32 = 3;
/// The toasting beat's length (s) and a marshmallow's sectors.
pub const TOAST_SECS: f32 = 72.0;
const SECTORS: usize = 8;
/// Toast: golden from this on every side; toasty past TOASTY.
const GOLDEN: f32 = 0.75;
const TOASTY: f32 = 1.2;
/// Turning: rad/s at full busy hands, and the slow turn it always has.
const TURN_RATE: f32 = 3.4;
const TURN_ASSIST: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beat {
    Chop,
    Light,
    Toast,
}

impl Beat {
    pub fn tag(self) -> &'static str {
        match self {
            Beat::Chop => "Chop wood",
            Beat::Light => "Light the fire",
            Beat::Toast => "Toast marshmallows",
        }
    }
}

/// What a player does this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct CampIn {
    pub chop: bool,
    pub strike: bool,
    pub place: bool,
    /// The hands' middle height (TL), if seen.
    pub hands_y: Option<f32>,
    /// Busy hands (turning the stick).
    pub roll: f32,
    /// Crouching (setting a log on the block).
    pub crouch: bool,
}

/// A log on a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Log {
    /// Lying on the grass by the block, waiting to be set (s since).
    Waiting(f32),
    /// Being lifted onto the block (s since).
    Coming(f32),
    /// Standing ready.
    Ready,
    /// The axe bit in: a crack.
    Bitten,
    /// Split (s since): the halves falling.
    Split(f32),
    /// All three done.
    Done,
}

/// The stick's reach from the hands' height (TL): up at the chest pulls
/// it back (0), held low toasts close (1); arms hanging down rest it at a
/// fair height (the stick on a stone), so idle never scorches.
pub fn reach_from(y: Option<f32>) -> f32 {
    let Some(y) = y else { return 0.55 };
    // (Always the same way round: lower is closer, never a jump.)
    (-(y + 0.02) / 0.62).clamp(0.0, 1.0)
}

/// Arms hanging down at rest (the stick propped on a stone): the heat is
/// gentler, so standing idle never scorches it.
pub fn resting(y: Option<f32>) -> bool {
    y.is_some_and(|y| y < -0.85)
}

/// Heat a marshmallow takes per second at this reach (fire at full).
pub fn heat(reach: f32) -> f32 {
    if reach < 0.25 {
        0.0
    } else if reach < 0.6 {
        0.1 + (reach - 0.25) * 0.5
    } else if reach < 0.9 {
        0.28 + (reach - 0.6) * 0.3
    } else {
        0.5
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Marsh {
    pub toast: [f32; SECTORS],
    pub angle: f32,
    pub reach: f32,
    /// Golden all round (waiting to be pulled back), since when.
    pub ready: Option<f32>,
    /// Just done: a fresh one comes after this (s).
    pub fresh: f32,
    pub told_toasty: bool,
    pub told_pull: bool,
    pub told_turn: bool,
}

impl Default for Marsh {
    fn default() -> Self {
        Marsh {
            toast: [0.0; SECTORS],
            angle: 0.0,
            reach: 0.55,
            ready: None,
            fresh: 0.0,
            told_toasty: false,
            told_pull: false,
            told_turn: false,
        }
    }
}

impl Marsh {
    /// The least-toasted side (0..).
    pub fn least(&self) -> f32 {
        self.toast.iter().copied().fold(f32::MAX, f32::min)
    }
    pub fn most(&self) -> f32 {
        self.toast.iter().copied().fold(0.0, f32::max)
    }
    /// One step of toasting: the side facing down to the fire warms.
    pub fn step(&mut self, dt: f32, reach: f32, roll: f32, fire: f32) {
        self.reach = ease(self.reach, reach, 0.25, dt);
        self.angle = (self.angle + (roll * TURN_RATE + TURN_ASSIST) * dt).rem_euclid(TAU);
        let h = heat(self.reach) * fire;
        // The sector facing straight down, and its neighbours a little.
        let down = ((TAU - self.angle).rem_euclid(TAU) / TAU * SECTORS as f32) % SECTORS as f32;
        for i in 0..SECTORS {
            let d = ((i as f32 + 0.5 - down).rem_euclid(SECTORS as f32))
                .min((down - i as f32 - 0.5).rem_euclid(SECTORS as f32));
            let w = (1.0 - d / 1.6).max(0.0);
            self.toast[i] = (self.toast[i] + h * w * dt).min(1.7);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    LogSet(usize),
    Bite(usize),
    Split(usize),
    Spark(usize),
    Caught,
    Placed(usize, u32),
    Going,
    Toasty(usize),
    PullBack(usize),
    TurnIt(usize),
    Golden(usize),
    Beat(Beat),
}

pub struct Sim {
    pub beat: Beat,
    pub on: [bool; 2],
    pub t: f32,
    pub beat_t: f32,
    pub logs: [Log; 2],
    pub split: [u32; 2],
    pub strikes: u32,
    pub caught: bool,
    pub sticks: u32,
    /// Who strikes and who feeds (alone, the same).
    pub striker: usize,
    pub feeder: usize,
    pub fire: f32,
    pub marsh: [Marsh; 2],
    pub golden: u32,
    pub events: Vec<Ev>,
    /// After the beat's last act, a short pause (s) before the next.
    pause: f32,
    pub over: bool,
}

impl Sim {
    pub fn new(on: [bool; 2], round: u32) -> Sim {
        let two = on[0] && on[1];
        let first = if on[0] { 0 } else { 1 };
        let (striker, feeder) = if two {
            if round % 2 == 0 { (0, 1) } else { (1, 0) }
        } else {
            (first, first)
        };
        Sim {
            beat: Beat::Chop,
            on,
            t: 0.0,
            beat_t: 0.0,
            logs: [Log::Coming(0.0); 2],
            split: [0; 2],
            strikes: 0,
            caught: false,
            sticks: 0,
            striker,
            feeder,
            fire: 0.0,
            marsh: [Marsh::default(); 2],
            golden: 0,
            events: Vec::new(),
            pause: -1.0,
            over: false,
        }
    }

    pub fn two(&self) -> bool {
        self.on[0] && self.on[1]
    }

    pub fn total_split(&self) -> u32 {
        self.split[0] + self.split[1]
    }

    /// A player joined or left: everyone keeps their own block and stick.
    pub fn seat(&mut self, k: usize, on: bool) {
        self.on[k] = on;
        if on && self.split[k] < LOGS && matches!(self.logs[k], Log::Done) {
            self.logs[k] = Log::Coming(0.0);
        }
        if !self.on[self.striker] {
            self.striker = 1 - self.striker;
        }
        if !self.on[self.feeder] {
            self.feeder = 1 - self.feeder;
        }
    }

    fn next_beat(&mut self, b: Beat) {
        self.beat = b;
        self.beat_t = 0.0;
        self.pause = -1.0;
        self.events.push(Ev::Beat(b));
    }

    pub fn step(&mut self, dt: f32, ins: [CampIn; 2]) {
        self.t += dt;
        self.beat_t += dt;
        self.events.clear();
        if self.pause >= 0.0 {
            self.pause += dt;
        }
        match self.beat {
            Beat::Chop => {
                for k in 0..2 {
                    if !self.on[k] {
                        continue;
                    }
                    self.logs[k] = match self.logs[k] {
                        // The next log lies by the block: crouch to stand it
                        // up (after a while it's set for you).
                        Log::Waiting(s) if ins[k].crouch || s + dt >= 5.0 => Log::Coming(0.0),
                        Log::Waiting(s) => Log::Waiting(s + dt),
                        Log::Coming(s) if s + dt >= 0.8 => {
                            self.events.push(Ev::LogSet(k));
                            Log::Ready
                        }
                        Log::Coming(s) => Log::Coming(s + dt),
                        Log::Ready if ins[k].chop => {
                            self.events.push(Ev::Bite(k));
                            Log::Bitten
                        }
                        Log::Bitten if ins[k].chop => {
                            self.split[k] += 1;
                            self.events.push(Ev::Split(k));
                            Log::Split(0.0)
                        }
                        Log::Split(s) if s + dt >= 1.3 => {
                            if self.split[k] >= LOGS {
                                Log::Done
                            } else {
                                Log::Waiting(0.0)
                            }
                        }
                        Log::Split(s) => Log::Split(s + dt),
                        l => l,
                    };
                }
                let all = (0..2)
                    .filter(|&k| self.on[k])
                    .all(|k| self.logs[k] == Log::Done);
                if all && self.pause < 0.0 {
                    self.pause = 0.0;
                }
                if self.pause > 1.6 {
                    self.next_beat(Beat::Light);
                }
            }
            Beat::Light => {
                if !self.caught {
                    if self.beat_t > 1.5 && ins[self.striker].strike {
                        self.strikes += 1;
                        self.events.push(Ev::Spark(self.striker));
                        if self.strikes >= STRIKES {
                            self.caught = true;
                            self.fire = 0.12;
                            self.events.push(Ev::Caught);
                        }
                    }
                } else if self.sticks < STICKS {
                    // (Alone, the hands just struck: a moment before feeding.)
                    if ins[self.feeder].place && self.beat_t > 2.0 {
                        self.sticks += 1;
                        self.fire = 0.12 + self.sticks as f32 * 0.22;
                        self.events.push(Ev::Placed(self.feeder, self.sticks));
                        if self.sticks >= STICKS {
                            self.events.push(Ev::Going);
                            self.pause = 0.0;
                        }
                    }
                }
                if self.pause > 2.8 {
                    self.next_beat(Beat::Toast);
                }
            }
            Beat::Toast => {
                self.fire = ease(self.fire, 1.0, 3.0, dt);
                for k in 0..2 {
                    if !self.on[k] {
                        continue;
                    }
                    let m = &mut self.marsh[k];
                    if m.fresh > 0.0 {
                        m.fresh -= dt;
                        if m.fresh <= 0.0 {
                            *m = Marsh {
                                reach: m.reach,
                                angle: m.angle,
                                ..Marsh::default()
                            };
                        }
                        continue;
                    }
                    if self.beat_t < 1.5 {
                        continue;
                    }
                    let reach = reach_from(ins[k].hands_y);
                    m.step(
                        dt,
                        reach,
                        ins[k].roll,
                        self.fire * if resting(ins[k].hands_y) { 0.55 } else { 1.0 },
                    );
                    if m.most() >= GOLDEN && m.least() < 0.3 && !m.told_turn {
                        m.told_turn = true;
                        self.events.push(Ev::TurnIt(k));
                    }
                    if m.most() > TOASTY && !m.told_toasty {
                        m.told_toasty = true;
                        self.events.push(Ev::Toasty(k));
                    }
                    if m.least() >= GOLDEN && m.ready.is_none() {
                        m.ready = Some(self.t);
                    }
                    if let Some(since) = m.ready {
                        if m.reach < 0.22 {
                            m.fresh = 1.6;
                            m.ready = None;
                            self.golden += 1;
                            self.events.push(Ev::Golden(k));
                        } else if self.t - since > 2.5 && !m.told_pull {
                            m.told_pull = true;
                            self.events.push(Ev::PullBack(k));
                        }
                    }
                }
                // The round ends calmly when the time's up and nobody is
                // mid-way through a golden one (or soon after anyway).
                let busy = (0..2).any(|k| self.on[k] && self.marsh[k].ready.is_some());
                if self.beat_t > TOAST_SECS && (!busy || self.beat_t > TOAST_SECS + 6.0) {
                    self.over = true;
                }
            }
        }
    }
}

/// The desktop's simulated campers.
pub struct Bot {
    rng: Rng,
    next: f32,
    t: f32,
    y: f32,
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot {
            rng: Rng::new(seed),
            next: 1.0,
            t: 0.0,
            y: -0.5,
        }
    }

    pub fn play(&mut self, sim: &Sim, k: usize, dt: f32) -> CampIn {
        self.t += dt;
        let mut i = CampIn {
            roll: 0.0,
            hands_y: Some(self.y),
            ..CampIn::default()
        };
        let act = self.t >= self.next;
        if act {
            self.next = self.t + 1.0 + self.rng.f() * 0.9;
        }
        match sim.beat {
            Beat::Chop => {
                i.chop = act;
                i.crouch = matches!(sim.logs[k], Log::Waiting(s) if s > 0.8);
            }
            Beat::Light => {
                i.strike = act && k == sim.striker;
                i.place = act && k == sim.feeder && sim.caught;
            }
            Beat::Toast => {
                let m = sim.marsh[k];
                let want = if m.ready.is_some() && sim.t - m.ready.unwrap_or(0.0) > 0.8 {
                    0.1
                } else {
                    -0.55 + 0.12 * (self.t * 0.7 + k as f32).sin()
                };
                self.y = ease(self.y, want, 0.4, dt);
                i.hands_y = Some(self.y);
                i.roll = if (self.t * 0.4 + k as f32).sin() > -0.3 {
                    0.6
                } else {
                    0.0
                };
            }
        }
        i
    }
}

/// A log's two halves (bark, face and ends: the reference's meshes and
/// textures), and where they rest once split.
struct Halves {
    group: [Node; 2],
}

pub struct Stage {
    pub sim: Sim,
    pub slots: [Option<usize>; 2],
    /// Per block: the log now (two halves), its crack.
    logs: [Halves; 2],
    cracks: [Node; 2],
    /// Split halves lying on the grass: per block, LOGS pairs.
    pile: [Vec<Halves>; 2],
    axes: [Node; 2],
    rod: Node,
    striker: Node,
    kindling: Vec<Node>,
    sticks: [Node; 2],
    marsh: [Node; 2],
    marsh_mats: [MaterialId; 2],
    sparkle: [f32; 2],
    calls: Calls,
    hud: Hud,
    demo: Demo,
    seen: [bool; 2],
    bots: [Bot; 2],
    cam: (Vec3, Vec3),
    /// Where each player's avatar stands (eased between beats).
    spots: [Vec3; 2],
    round: u32,
    said: Vec<&'static str>,
}

fn block_x(k: usize) -> f32 {
    CHOP.x + if k == 0 { -BLOCK_X } else { BLOCK_X }
}

fn log_top(k: usize) -> Vec3 {
    Vec3::new(block_x(k), CAMP_Y + BLOCK_TOP, CHOP.z)
}

/// Where a split log's halves come to rest on the grass (the n-th log of
/// block k): beside the block, split faces up, splayed a little.
fn rest_tf(k: usize, n: u32, half: usize) -> Tf3 {
    let side = if half == 0 { 1.0 } else { -1.0 };
    let spread = 0.36 + n as f32 * 0.07;
    let z = CHOP.z + 0.25 + (n as f32 - 1.0) * 0.18;
    let ay = (hash(k as u32 * 17 + n * 5 + half as u32) - 0.5) * 0.7;
    let pos = Vec3::new(block_x(k) + side * spread, CAMP_Y + LOG_R * 0.98, z);
    // The face (x = 0 plane, its normal -X for half 0) turned up.
    let base = if half == 0 {
        Quat::IDENTITY
    } else {
        Quat::from_rotation_y(PI)
    };
    let lie = Quat::from_rotation_z(if half == 0 { -FRAC_PI_2 } else { FRAC_PI_2 });
    Tf3 {
        pos,
        rot: Quat::from_rotation_y(ay) * lie * base,
        scale: Vec3::ONE,
    }
}

fn stand_tf(at: Vec3, half: usize) -> Tf3 {
    Tf3 {
        pos: at,
        rot: if half == 0 {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_y(PI)
        },
        scale: Vec3::ONE,
    }
}

impl Stage {
    pub fn spawn(ctx: &mut Ctx, w: &mut World) -> Stage {
        let bark = ctx.mesh3d(&objs::load(objs::HALF_BARK, Color::WHITE, false));
        let face = ctx.mesh3d(&objs::load(objs::HALF_FACE, Color::WHITE, false));
        let ends = ctx.mesh3d(&objs::load(objs::HALF_ENDS, Color::WHITE, false));
        let mut halves = |ctx: &mut Ctx| -> Halves {
            let group = [0, 1].map(|_| {
                let g = ctx.spawn3d(None, None, None, Tf3::at(0.0, -100.0, 0.0));
                ctx.spawn3d_with(
                    Some(bark),
                    Some(w.mats.bark),
                    Some(g),
                    Tf3::IDENTITY,
                    op::NODEF_DEFAULT,
                    1,
                );
                ctx.spawn3d_with(
                    Some(face),
                    Some(w.mats.splitface),
                    Some(g),
                    Tf3::IDENTITY,
                    op::NODEF_DEFAULT,
                    1,
                );
                ctx.spawn3d_with(
                    Some(ends),
                    Some(w.mats.endgrain),
                    Some(g),
                    Tf3::IDENTITY,
                    op::NODEF_DEFAULT,
                    1,
                );
                g
            });
            Halves { group }
        };
        let logs = [halves(ctx), halves(ctx)];
        let pile = [
            (0..LOGS).map(|_| halves(ctx)).collect(),
            (0..LOGS).map(|_| halves(ctx)).collect(),
        ];
        let crack_m = ctx.mesh3d(&cube(Vec3::new(0.24, 0.012, 0.022), lin(0.12, 0.08, 0.05)));
        let cracks = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(crack_m),
                Some(w.mats.vcol),
                None,
                Tf3::at(0.0, -100.0, 0.0),
                op::NODEF_VISIBLE,
                1,
            )
        });
        // The felling axe: ash handle, dark steel head, bright bit.
        let handle = ctx.mesh3d(&objs::load(objs::AXE_HANDLE, lin(0.72, 0.52, 0.3), false));
        let head = ctx.mesh3d(&objs::load(objs::AXE_HEAD, Color::WHITE, true));
        let edge = ctx.mesh3d(&objs::load(objs::AXE_EDGE, Color::WHITE, true));
        let axes = [0, 1].map(|_| {
            let g = ctx.spawn3d(None, None, None, Tf3::at(0.0, -100.0, 0.0));
            ctx.spawn3d_with(
                Some(handle),
                Some(w.mats.vcol),
                Some(g),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            ctx.spawn3d_with(
                Some(head),
                Some(w.mats.steel),
                Some(g),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            ctx.spawn3d_with(
                Some(edge),
                Some(w.mats.bright),
                Some(g),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            g
        });
        let rodm = ctx.mesh3d(&objs::load(objs::FERRO_ROD, lin(0.25, 0.24, 0.24), false));
        let rod = ctx.spawn3d_with(
            Some(rodm),
            Some(w.mats.vcol),
            None,
            Tf3::at(0.0, -100.0, 0.0),
            op::NODEF_DEFAULT,
            1,
        );
        let stm = ctx.mesh3d(&objs::load(objs::STRIKER, Color::WHITE, true));
        let striker = ctx.spawn3d_with(
            Some(stm),
            Some(w.mats.bright),
            None,
            Tf3::at(0.0, -100.0, 0.0),
            op::NODEF_DEFAULT,
            1,
        );
        let km = ctx.mesh3d(&art::kindling());
        let kindling = (0..STICKS)
            .map(|_| {
                ctx.spawn3d_with(
                    Some(km),
                    Some(w.mats.vcol),
                    None,
                    Tf3::at(0.0, -100.0, 0.0),
                    op::NODEF_DEFAULT,
                    1,
                )
            })
            .collect();
        let stm2 = ctx.mesh3d(&art::stick(0.008, lin(0.55, 0.4, 0.26)));
        let sticks = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(stm2),
                Some(w.mats.vcol),
                None,
                Tf3::at(0.0, -100.0, 0.0),
                op::NODEF_DEFAULT,
                1,
            )
        });
        let mm = ctx.mesh3d(&art::marshmallow());
        let marsh_mats = [0, 1].map(|_| {
            ctx.shader_material(&ShaderMat {
                params: &[[0.0; 4], [0.0; 4], [0.97, 0.95, 0.9, 0.0]],
                ..ShaderMat::new(ShaderSrc::Inline(shaders::MARSH))
            })
        });
        let marsh = [0, 1].map(|k| {
            ctx.spawn3d_with(
                Some(mm),
                Some(marsh_mats[k]),
                None,
                Tf3::at(0.0, -100.0, 0.0),
                op::NODEF_DEFAULT,
                1,
            )
        });
        let mut st = Stage {
            sim: Sim::new([true, false], 0),
            slots: [None; 2],
            logs,
            cracks,
            pile,
            axes,
            rod,
            striker,
            kindling,
            sticks,
            marsh,
            marsh_mats,
            sparkle: [0.0; 2],
            calls: Calls::spawn(ctx, 4),
            hud: Hud::spawn(ctx),
            demo: Demo::spawn(ctx),
            seen: [false; 2],
            bots: [Bot::new(2), Bot::new(7)],
            cam: (Vec3::ZERO, Vec3::NEG_Z),
            spots: [Vec3::ZERO; 2],
            round: 0,
            said: Vec::new(),
        };
        st.show(ctx, false);
        st
    }

    fn all_nodes(&self) -> Vec<Node> {
        let mut v = vec![self.rod, self.striker];
        for k in 0..2 {
            v.extend(self.logs[k].group);
            v.push(self.cracks[k]);
            v.push(self.axes[k]);
            v.push(self.sticks[k]);
            v.push(self.marsh[k]);
            for h in &self.pile[k] {
                v.extend(h.group);
            }
        }
        v.extend(self.kindling.iter().copied());
        v
    }

    pub fn show(&mut self, ctx: &mut Ctx, on: bool) {
        for n in self.all_nodes() {
            ctx.set_visible(n, on);
        }
        if !on {
            self.demo.hide(ctx);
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
        self.sim = Sim::new([slots[0].is_some(), slots[1].is_some()], self.round);
        self.round += 1;
        self.seen = [false; 2];
        self.said.clear();
        self.show(ctx, true);
        let away = Tf3::at(0.0, -100.0, 0.0);
        for k in 0..2 {
            for h in &self.pile[k] {
                for g in h.group {
                    ctx.set_transform3d(g, away);
                }
            }
            ctx.set_transform3d(self.cracks[k], away);
            ctx.set_transform3d(self.marsh[k], away);
            ctx.set_transform3d(self.sticks[k], away);
            ctx.set_visible(self.axes[k], slots[k].is_some());
        }
        for n in &self.kindling {
            ctx.set_transform3d(*n, away);
        }
        w.show_camp(ctx, true);
        w.fire.level = 0.0;
        w.fire.ember = 0.0;
        w.light_to(Tod::afternoon(), 0.0);
        for k in 0..2 {
            self.spots[k] = self.spot_for(k);
        }
        self.cam = self.camera_for();
        self.hud.tag(ctx, Beat::Chop.tag());
        let f = ctx.field();
        self.calls.pop(
            ctx,
            "Both hands up high, then chop down!",
            Vec2::new(0.0, f.y * 0.1),
            cream(),
            0.8,
            3.5,
        );
        self.hud.count(ctx, "");
    }

    pub fn reseat(&mut self, ctx: &mut Ctx, seats: &[usize]) {
        for k in 0..2 {
            if let Some(s) = self.slots[k] {
                if !seats.contains(&s) {
                    self.slots[k] = None;
                    self.sim.seat(k, false);
                    ctx.set_visible(self.axes[k], false);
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
            ctx.set_visible(self.axes[k], self.sim.beat == Beat::Chop);
            self.spots[k] = self.spot_for(k);
        }
    }

    pub fn two(&self) -> bool {
        self.slots.iter().filter(|s| s.is_some()).count() == 2
    }

    /// Where player k stands (or sits) in this beat.
    fn spot_for(&self, k: usize) -> Vec3 {
        let two = self.two();
        match self.sim.beat {
            Beat::Chop => Vec3::new(block_x(k), CAMP_Y, CHOP.z - 0.62),
            // Lighting and toasting: seated on the log behind the fire (the
            // avatars sit on the log seats whatever the children's own
            // stance; the upper body is still theirs).
            Beat::Light | Beat::Toast => {
                let x = if two {
                    if k == 0 { -0.68 } else { 0.68 }
                } else {
                    0.6
                };
                Vec3::new(FIRE.x + x, CAMP_Y + 0.37, FIRE.z - 1.75)
            }
        }
    }

    fn camera_for(&self) -> (Vec3, Vec3) {
        let two = self.two();
        match self.sim.beat {
            Beat::Chop => {
                let x = if two { CHOP.x } else { block_x(self.solo_k()) };
                // (A 3/4 view from the front right, as the reference: the
                // swing and the axe head read against the sky and the grass.)
                (
                    Vec3::new(x + 2.3, CAMP_Y + 1.75, CHOP.z + 3.1),
                    Vec3::new(x - 0.25, CAMP_Y + 0.75, CHOP.z - 0.45),
                )
            }
            Beat::Light => (
                FIRE + Vec3::new(0.15, 1.35, 2.75),
                FIRE + Vec3::new(0.15, 0.35, -0.6),
            ),
            // (Low beside the fire, as the reference: the toasters on their
            // log, the flames to one side, the marshmallows between.)
            Beat::Toast => (
                FIRE + Vec3::new(0.0, 1.2, 1.6),
                FIRE + Vec3::new(0.0, 0.5, -0.75),
            ),
        }
    }

    fn solo_k(&self) -> usize {
        if self.slots[0].is_some() { 0 } else { 1 }
    }

    pub fn place_avatars(&self, ctx: &mut Ctx) {
        for k in 0..2 {
            let Some(slot) = self.slots[k] else { continue };
            let seated = self.seated();
            // (Walking over to the log: on the ground; seated: on the log.)
            let mut p = self.spots[k];
            if !seated {
                p.y = CAMP_Y;
            }
            ctx.avatar3d_place(
                slot,
                p,
                Quat::IDENTITY,
                1.0,
                if seated { 0.0 } else { 0.25 },
            );
        }
    }

    /// Seated on the log for marshmallows (lib.rs asks for AV3F_SIT).
    pub fn seated(&self) -> bool {
        // (Once at the log: nobody sits down while still walking over.)
        self.sim.beat != Beat::Chop
            && (0..2)
                .filter(|&k| self.slots[k].is_some())
                .all(|k| self.spots[k].distance(self.spot_for(k)) < 0.35)
    }

    pub fn camera(&self) -> Camera3 {
        cam(self.cam.0, self.cam.1, 46.0)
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
        let mut ins = [CampIn::default(); 2];
        for k in 0..2 {
            let Some(slot) = self.slots[k] else { continue };
            if auto {
                ins[k] = self.bots[k].play(&self.sim, k, dt);
            } else if let Some(m) = moves[slot] {
                ins[k] = CampIn {
                    chop: m.chop,
                    strike: m.strike,
                    place: m.place,
                    hands_y: m.mid.map(|v| v.y),
                    roll: m.roll,
                    crouch: m.crouch,
                };
            }
        }
        let was = self.sim.beat;
        self.sim.step(dt, ins);
        let field = ctx.field();
        let two = self.two();
        let events = self.sim.events.clone();
        for e in events {
            self.event(ctx, w, e, out, field, two);
        }
        if self.sim.beat != was {
            for k in 0..2 {
                ctx.set_visible(self.axes[k], false);
            }
        }
        // The light follows the beat (the day turning).
        w.fire.level = self.sim.fire;
        // The shared count and the tag.
        self.hud.tag(ctx, self.sim.beat.tag());
        let count = match self.sim.beat {
            Beat::Chop => counted(self.sim.total_split(), "log", "logs", "split", two),
            Beat::Light => String::new(),
            Beat::Toast => counted(
                self.sim.golden,
                "golden marshmallow",
                "golden marshmallows",
                "",
                two,
            ),
        };
        self.hud.count(ctx, &count);
        self.hud.update(ctx, dt);
        self.calls.update(ctx, dt);
        // A little figure shows each move until it has been made once:
        // the swing, crouching for a log, the rod's scrape, placing a
        // stick, the stick held low and turned.
        let s = &self.sim;
        let waiting = (0..2).any(|k| s.on[k] && matches!(s.logs[k], Log::Waiting(t) if t > 0.6));
        let mv = match s.beat {
            Beat::Chop if !self.seen[0] => Some(Move::Chop),
            Beat::Chop if waiting && !self.seen[1] => Some(Move::Crouch),
            Beat::Light if !s.caught && s.strikes == 0 && s.beat_t > 1.0 => Some(Move::Strike),
            Beat::Light if s.caught && s.sticks == 0 => Some(Move::Place),
            Beat::Toast if s.golden == 0 && s.beat_t > 1.5 && s.beat_t < 40.0 => Some(Move::Toast),
            _ => None,
        };
        self.demo.show(mv);
        self.demo.update(ctx, dt);
        // Everyone walks (or sits) to their spot; the camera follows.
        for k in 0..2 {
            let want = self.spot_for(k);
            self.spots[k] = if self.sim.beat_t < 0.05 && was != self.sim.beat {
                self.spots[k]
            } else {
                ease3(self.spots[k], want, 0.5, dt)
            };
        }
        let (cp, cl) = self.camera_for();
        let tau = if self.sim.beat_t < 3.0 { 0.7 } else { 0.35 };
        self.cam = (
            ease3(self.cam.0, cp, tau, dt),
            ease3(self.cam.1, cl, tau, dt),
        );
        self.update_props(ctx, w, dt);
        self.sim.over
    }

    fn event(
        &mut self,
        ctx: &mut Ctx,
        w: &mut World,
        e: Ev,
        out: &mut Out,
        field: Vec2,
        two: bool,
    ) {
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
        match e {
            Ev::LogSet(_) => {
                out.sound("knock", 0.45);
                if self.sim.total_split() > 0 {
                    self.seen[1] = true;
                }
            }
            Ev::Bite(k) => {
                self.seen[0] = true;
                out.sound("thunk", 0.6);
                let top = log_top(k) + Vec3::Y * LOG_H;
                w.chips.set_floor(CAMP_Y);
                w.chips.burst(
                    top,
                    8,
                    2.2,
                    1.0,
                    1.6,
                    (self.sim.t * 97.0) as u32 + k as u32,
                    Vec3::new(0.0, 0.8, 0.6),
                );
            }
            Ev::Split(k) => {
                out.sound("crack", 0.65);
                out.sound("clatter", 0.35);
                let top = log_top(k) + Vec3::Y * (LOG_H * 0.6);
                w.chips.set_floor(CAMP_Y);
                w.chips.burst(
                    top,
                    10,
                    2.6,
                    1.0,
                    2.0,
                    (self.sim.t * 53.0) as u32 + k as u32,
                    Vec3::new(0.0, 0.9, 0.5),
                );
                let n = self.sim.split[k];
                let words = ["Split!", "Two!", "Three logs!"];
                self.calls.pop(
                    ctx,
                    words[(n as usize - 1).min(2)],
                    Vec2::new(x_of(k), field.y * 0.2),
                    gold(),
                    0.9,
                    1.1,
                );
                if n == LOGS {
                    out.sound("chime", 0.4);
                } else if n == 1 {
                    self.calls.pop(
                        ctx,
                        "Crouch down to set your next log",
                        Vec2::new(x_of(k), field.y * 0.08),
                        cream(),
                        0.7,
                        3.0,
                    );
                }
            }
            Ev::Spark(_) => {
                out.sound("scrape", 0.55);
                let tinder = FIRE + Vec3::Y * 0.12;
                w.sparks.burst(
                    tinder + Vec3::new(0.0, 0.18, -0.08),
                    22,
                    1.5,
                    0.022,
                    0.55,
                    (self.sim.t * 401.0) as u32,
                    Vec3::new(0.0, -0.8, 0.35),
                );
            }
            Ev::Caught => {
                out.sound("whoomph", 0.5);
                out.key("The tinder's caught!", true);
                self.calls.pop(
                    ctx,
                    "The tinder's caught!",
                    Vec2::new(0.0, field.y * 0.22),
                    gold(),
                    1.0,
                    1.8,
                );
                w.fire.ember = 1.0;
                w.puffs
                    .burst(FIRE + Vec3::Y * 0.3, 5, 0.3, 0.12, 2.5, 7, Vec3::Y * 0.6);
                // Now the feeder: told at once, by colour when there are two.
                out.key("Feed it gently.", false);
                let f = self.sim.feeder;
                let words = if two {
                    [
                        "Red: reach down low to place a stick",
                        "Blue: reach down low to place a stick",
                    ][f]
                } else {
                    "Reach down low to place a stick"
                };
                self.calls.pop(
                    ctx,
                    words,
                    Vec2::new(x_of(f), field.y * 0.1),
                    cream(),
                    0.8,
                    3.2,
                );
            }
            Ev::Placed(_, n) => {
                out.sound("place", 0.45);
                out.sound("crackle", 0.35);
                let _ = n;
            }
            Ev::TurnIt(k) => {
                self.calls.pop(
                    ctx,
                    "Turn it round!",
                    Vec2::new(x_of(k), field.y * 0.18),
                    cream(),
                    0.85,
                    1.8,
                );
            }
            Ev::Going => {
                out.key("The fire's going!", true);
                self.calls.pop(
                    ctx,
                    "The fire's going!",
                    Vec2::new(0.0, field.y * 0.22),
                    gold(),
                    1.0,
                    2.0,
                );
                out.sound("whoomph", 0.4);
            }
            Ev::Toasty(k) => {
                self.calls.pop(
                    ctx,
                    "A bit toasty! Turn it",
                    Vec2::new(x_of(k), field.y * 0.18),
                    cream(),
                    0.85,
                    1.8,
                );
                out.moment("A bit toasty! Turn it.", false);
            }
            Ev::PullBack(k) => {
                self.calls.pop(
                    ctx,
                    "Golden! Pull it back",
                    Vec2::new(x_of(k), field.y * 0.18),
                    cream(),
                    0.85,
                    1.8,
                );
            }
            Ev::Golden(k) => {
                out.sound("sparkle", 0.5);
                self.calls.pop(
                    ctx,
                    "Golden brown!",
                    Vec2::new(x_of(k), field.y * 0.2),
                    gold(),
                    1.0,
                    1.5,
                );
                out.moment("Golden brown!", true);
                self.sparkle[k] = 1.0;
                let p = self.marsh_pos(ctx, k);
                w.sparks.burst(
                    p,
                    12,
                    1.0,
                    0.03,
                    0.8,
                    (self.sim.t * 33.0) as u32 + k as u32,
                    Vec3::Y * 0.4,
                );
            }
            Ev::Beat(b) => {
                match b {
                    Beat::Light => {
                        w.light_to(Tod::dusk(), 5.0);
                        out.key("Now strike the rod, down low, for sparks!", false);
                        let s = self.sim.striker;
                        let words = if two {
                            [
                                "Red: strike the rod, down low!",
                                "Blue: strike the rod, down low!",
                            ][s]
                        } else {
                            "Strike the rod, down low!"
                        };
                        self.calls.pop(
                            ctx,
                            words,
                            Vec2::new(x_of(s), field.y * 0.1),
                            cream(),
                            0.8,
                            3.2,
                        );
                    }
                    Beat::Toast => {
                        w.light_to(Tod::night(), 6.0);
                        out.key("Marshmallows! Hold your stick low, and turn it.", false);
                        self.calls.pop(
                            ctx,
                            "Hold it low, turn it round",
                            Vec2::new(0.0, field.y * 0.1),
                            cream(),
                            0.8,
                            3.0,
                        );
                    }
                    Beat::Chop => {}
                }
                out.sound("chime", 0.3);
            }
        }
    }

    /// Where a player's marshmallow is: from back by the player (reach 0)
    /// to low over the flames (reach 1).
    fn marsh_pos(&self, _ctx: &Ctx, k: usize) -> Vec3 {
        let spot = self.spots[k];
        // Each marshmallow toasts at its own side of the flames, never
        // behind them from the camera (alone: the camera's side).
        let side = if (spot.x - FIRE.x).abs() < 0.1 {
            1.0
        } else {
            (spot.x - FIRE.x).signum()
        };
        let back = spot + Vec3::new(side * 0.1, 0.32, 0.6);
        let good = FIRE + Vec3::new(side * 0.55, 0.72, -0.1);
        let close = FIRE + Vec3::new(side * 0.4, 0.45, 0.0);
        let r = self.sim.marsh[k].reach;
        if r < 0.7 {
            back.lerp(good, smooth(r / 0.7))
        } else {
            good.lerp(close, smooth((r - 0.7) / 0.3))
        }
    }

    fn update_props(&mut self, ctx: &mut Ctx, _w: &mut World, dt: f32) {
        let away = Tf3::at(0.0, -100.0, 0.0);
        let beat = self.sim.beat;
        for k in 0..2 {
            let on = self.slots[k].is_some();
            // The log on the block, and the halves on the grass.
            let top = log_top(k);
            let pile = (self.sim.split[k] as usize).min(LOGS as usize);
            for (n, h) in self.pile[k].iter().enumerate() {
                for half in 0..2 {
                    let t = if n < pile && on {
                        Some(rest_tf(k, n as u32, half))
                    } else {
                        None
                    };
                    // (The one falling now is animated below.)
                    let falling =
                        n + 1 == pile && matches!(self.sim.logs[k], Log::Split(s) if s < 0.55);
                    if !falling {
                        ctx.set_transform3d(h.group[half], t.unwrap_or(away));
                    }
                }
            }
            let (log_tf, crack): ([Option<Tf3>; 2], bool) =
                match (on && beat == Beat::Chop, self.sim.logs[k]) {
                    (false, _) => ([None, None], false),
                    (true, Log::Waiting(_)) => {
                        // Lying on the grass in front of the block, ready.
                        let p = Vec3::new(top.x - 0.2, CAMP_Y + LOG_R, CHOP.z + 0.55);
                        let lie = Quat::from_rotation_z(FRAC_PI_2);
                        (
                            [
                                Some(Tf3 {
                                    pos: p,
                                    rot: lie,
                                    scale: Vec3::ONE,
                                }),
                                Some(Tf3 {
                                    pos: p,
                                    rot: lie * Quat::from_rotation_y(PI),
                                    scale: Vec3::ONE,
                                }),
                            ],
                            false,
                        )
                    }
                    (true, Log::Coming(s)) => {
                        // Stood up onto the block from the grass in a low arc.
                        let from = Vec3::new(top.x - 0.2, CAMP_Y + LOG_R, CHOP.z + 0.55);
                        let u = smooth(s / 0.8);
                        let p = from.lerp(top, u) + Vec3::Y * (u * PI).sin() * 0.5;
                        let tilt = Quat::from_rotation_z((1.0 - u) * FRAC_PI_2);
                        (
                            [
                                Some(Tf3 {
                                    pos: p,
                                    rot: tilt,
                                    ..stand_tf(p, 0)
                                }),
                                Some(Tf3 {
                                    pos: p,
                                    rot: tilt * Quat::from_rotation_y(PI),
                                    scale: Vec3::ONE,
                                }),
                            ],
                            false,
                        )
                    }
                    (true, Log::Ready) => ([Some(stand_tf(top, 0)), Some(stand_tf(top, 1))], false),
                    (true, Log::Bitten) => (
                        [
                            Some(stand_tf(top + Vec3::X * 0.004, 0)),
                            Some(stand_tf(top - Vec3::X * 0.004, 1)),
                        ],
                        true,
                    ),
                    (true, Log::Split(s)) if s < 0.55 => {
                        // The halves fall apart off the block onto the grass.
                        let n = self.sim.split[k] - 1;
                        let u = (s / 0.55).clamp(0.0, 1.0);
                        let e = u * u;
                        let a = [stand_tf(top, 0), stand_tf(top, 1)];
                        let b = [rest_tf(k, n, 0), rest_tf(k, n, 1)];
                        let mid = |i: usize| Tf3 {
                            pos: a[i].pos.lerp(b[i].pos, e) + Vec3::Y * (u * PI).sin() * 0.12,
                            rot: a[i].rot.slerp(b[i].rot, smooth(u)),
                            scale: Vec3::ONE,
                        };
                        let h = &self.pile[k][n as usize];
                        ctx.set_transform3d(h.group[0], mid(0));
                        ctx.set_transform3d(h.group[1], mid(1));
                        ([None, None], false)
                    }
                    _ => ([None, None], false),
                };
            for half in 0..2 {
                ctx.set_transform3d(self.logs[k].group[half], log_tf[half].unwrap_or(away));
            }
            ctx.set_transform3d(
                self.cracks[k],
                if crack {
                    Tf3 {
                        pos: top + Vec3::Y * (LOG_H + 0.004),
                        rot: Quat::from_rotation_y(0.05),
                        scale: Vec3::ONE,
                    }
                } else {
                    away
                },
            );
            // The axe in the player's hands (pointing out from the
            // shoulders through the hands, its bit to the swing).
            if on && beat == Beat::Chop {
                let slot = self.slots[k].unwrap();
                if let Some(t) = held_along(ctx, slot) {
                    let (grip, mut dir) = t;
                    // The head never sinks into the log or the block: it
                    // stops on the top (a bite), else it hangs to the side.
                    let log_up = matches!(self.sim.logs[k], Log::Ready | Log::Bitten);
                    let floor = top.y + if log_up { LOG_H } else { 0.0 } + 0.04;
                    let head = grip + dir * 0.68;
                    let near = Vec2::new(head.x - top.x, head.z - top.z).length() < 0.45;
                    if near && head.y < floor {
                        let want_y = ((floor - grip.y) / 0.68).clamp(-1.0, 1.0);
                        let flat = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::Z)
                            * (1.0 - want_y * want_y).max(0.0).sqrt();
                        dir = (flat + Vec3::Y * want_y).normalize_or(dir);
                    }
                    if !near && head.y < CAMP_Y + 0.05 {
                        dir = (dir + Vec3::new(0.5, 0.0, 0.0)).normalize();
                    }
                    // Arms hanging, not swinging: the axe is carried in one
                    // hand at the side, head down, never between the legs.
                    let mut grip = grip;
                    if dir.y < -0.75 {
                        let side = if k == 0 { -1.0 } else { 1.0 };
                        if let Some(h) = ctx.avatar_hand(slot, side > 0.0) {
                            grip = h;
                        }
                        dir = Vec3::new(side * 0.35, -0.9, 0.25).normalize();
                    }
                    let side = Vec3::X;
                    let bit = side.cross(dir).normalize_or(Vec3::Z);
                    let x_axis = bit;
                    let y_axis = dir;
                    let z_axis = x_axis.cross(y_axis).normalize_or(Vec3::Z);
                    let rot = Quat::from_mat3(&Mat3::from_cols(x_axis, y_axis, z_axis));
                    ctx.set_transform3d(
                        self.axes[k],
                        Tf3 {
                            pos: grip,
                            rot,
                            scale: Vec3::ONE,
                        },
                    );
                } else {
                    ctx.set_transform3d(
                        self.axes[k],
                        Tf3 {
                            pos: top + Vec3::new(0.25, 0.0, 0.1),
                            rot: Quat::from_rotation_z(-0.3),
                            scale: Vec3::ONE,
                        },
                    );
                }
            } else {
                ctx.set_transform3d(self.axes[k], away);
            }
            // The marshmallow on its stick.
            if on && beat == Beat::Toast {
                let m = self.sim.marsh[k];
                let p = self.marsh_pos(ctx, k);
                let slot = self.slots[k].unwrap();
                let grip = match (ctx.avatar_hand(slot, false), ctx.avatar_hand(slot, true)) {
                    (Some(a), Some(b)) => (a + b) * 0.5,
                    (Some(a), None) | (None, Some(a)) => a,
                    _ => self.spots[k] + Vec3::new(0.0, 0.45, 0.3),
                };
                let d = p - grip;
                let len = d.length().max(0.05);
                let dir = d / len;
                // The stick runs on 0.08 m past the marshmallow (it's skewered).
                let srot = Quat::from_rotation_arc(Vec3::Y, dir);
                ctx.set_transform3d(
                    self.sticks[k],
                    Tf3 {
                        pos: grip,
                        rot: srot,
                        scale: Vec3::new(1.0, len + 0.08, 1.0),
                    },
                );
                let shown = m.fresh <= 0.0 || m.fresh < 0.4;
                let mrot = Quat::from_rotation_arc(Vec3::Y, dir) * Quat::from_rotation_y(-m.angle);
                let pop = if m.fresh > 0.0 {
                    smooth((0.4 - m.fresh) / 0.4)
                } else {
                    1.0
                };
                ctx.set_transform3d(
                    self.marsh[k],
                    if shown {
                        Tf3 {
                            pos: p,
                            rot: mrot,
                            scale: Vec3::splat(pop.max(0.0)),
                        }
                    } else {
                        away
                    },
                );
                self.sparkle[k] = (self.sparkle[k] - dt * 1.5).max(0.0);
                let t = m.toast;
                ctx.set_params(
                    self.marsh_mats[k],
                    0,
                    &[
                        [t[0], t[1], t[2], t[3]],
                        [t[4], t[5], t[6], t[7]],
                        [0.97, 0.95, 0.9, self.sparkle[k] * 0.6],
                    ],
                );
            } else {
                ctx.set_transform3d(self.sticks[k], away);
                ctx.set_transform3d(self.marsh[k], away);
            }
        }
        // The rod and striker in the striker's hands while lighting.
        let lighting = beat == Beat::Light && !self.sim.caught;
        let striker_slot = self.slots[self.sim.striker];
        match (lighting, striker_slot) {
            (true, Some(slot)) => {
                let l = ctx.avatar_hand(slot, false);
                let r = ctx.avatar_hand(slot, true);
                let tinder = FIRE + Vec3::Y * 0.2;
                if let Some(l) = l {
                    let d = (tinder - l).normalize_or(Vec3::NEG_Y);
                    ctx.set_transform3d(
                        self.rod,
                        Tf3 {
                            pos: l,
                            rot: Quat::from_rotation_arc(Vec3::NEG_Y, d),
                            scale: Vec3::ONE,
                        },
                    );
                } else {
                    ctx.set_transform3d(self.rod, away);
                }
                if let Some(r) = r {
                    ctx.set_transform3d(
                        self.striker,
                        Tf3 {
                            pos: r,
                            rot: Quat::from_rotation_z(0.6),
                            scale: Vec3::splat(1.3),
                        },
                    );
                } else {
                    ctx.set_transform3d(self.striker, away);
                }
            }
            _ => {
                ctx.set_transform3d(self.rod, away);
                ctx.set_transform3d(self.striker, away);
            }
        }
        // Kindling in the teepee, one per stick placed.
        for (i, n) in self.kindling.iter().enumerate() {
            if (i as u32) < self.sim.sticks {
                let a = i as f32 * 2.1 + 0.6;
                let foot = FIRE + Vec3::new(a.cos() * 0.26, 0.0, a.sin() * 0.26);
                let lean =
                    Quat::from_rotation_arc(Vec3::Y, (FIRE + Vec3::Y * 0.5 - foot).normalize());
                ctx.set_transform3d(
                    *n,
                    Tf3 {
                        pos: foot,
                        rot: lean,
                        scale: Vec3::ONE,
                    },
                );
            } else {
                ctx.set_transform3d(*n, away);
            }
        }
    }

    pub fn summary(&self) -> (String, String) {
        let two = self.two();
        let mut d = counted(self.sim.total_split(), "log", "logs", "split", false);
        let g = counted(
            self.sim.golden,
            "golden marshmallow",
            "golden marshmallows",
            "",
            false,
        );
        if !g.is_empty() {
            if !d.is_empty() {
                d.push_str("  -  ");
            }
            d.push_str(&g);
        }
        if two && !d.is_empty() {
            d.push_str(" together");
        }
        ("Cosy campfire!".to_string(), d)
    }

    pub fn hide_hud(&mut self, ctx: &mut Ctx) {
        self.hud.hide(ctx);
        self.demo.hide(ctx);
        self.calls.clear(ctx);
    }

    /// The ending: calm by the fire, the camera easing back a little.
    pub fn celebrate(&mut self, ctx: &mut Ctx, w: &mut World, t: f32, dt: f32) {
        let want = (
            FIRE + Vec3::new(0.0, 1.5, 3.6),
            FIRE + Vec3::new(0.0, 0.7, -1.2),
        );
        self.cam = (
            ease3(self.cam.0, want.0, 1.2, dt),
            ease3(self.cam.1, want.1, 1.2, dt),
        );
        w.fire.level = 1.0;
        let _ = t;
        self.calls.update(ctx, dt);
        // (The marshmallows put away.)
        for k in 0..2 {
            ctx.set_transform3d(self.marsh[k], Tf3::at(0.0, -100.0, 0.0));
            ctx.set_transform3d(self.sticks[k], Tf3::at(0.0, -100.0, 0.0));
        }
    }
}

/// Something held in both hands, pointing out from the shoulders through
/// the hands (the reference's "extend" mode): (grip, direction).
fn held_along(ctx: &Ctx, slot: usize) -> Option<(Vec3, Vec3)> {
    let l = ctx.avatar_hand(slot, false)?;
    let r = ctx.avatar_hand(slot, true)?;
    let sl = ctx.avatar_joint(slot, op::JOINT_LEFT_SHOULDER)?;
    let sr = ctx.avatar_joint(slot, op::JOINT_RIGHT_SHOULDER)?;
    let grip = (l + r) * 0.5;
    let sh = (sl + sr) * 0.5;
    let dir = (grip - sh).normalize_or(Vec3::NEG_Y);
    Some((grip, dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(on: [bool; 2]) -> (Sim, Vec<(f32, Ev)>) {
        let mut sim = Sim::new(on, 0);
        let mut bots = [Bot::new(1), Bot::new(2)];
        let dt = 1.0 / 30.0;
        let mut evs = Vec::new();
        while !sim.over && sim.t < 400.0 {
            let mut ins = [CampIn::default(); 2];
            for k in 0..2 {
                if on[k] {
                    ins[k] = bots[k].play(&sim, k, dt);
                }
            }
            sim.step(dt, ins);
            for e in &sim.events {
                evs.push((sim.t, *e));
            }
        }
        (sim, evs)
    }

    #[test]
    fn three_logs_each_then_the_fire_then_marshmallows() {
        for on in [[true, false], [true, true], [false, true]] {
            let (sim, evs) = play(on);
            let n = on.iter().filter(|o| **o).count() as u32;
            assert_eq!(sim.total_split(), LOGS * n);
            assert!(sim.caught && sim.sticks == STICKS);
            assert!(sim.golden >= 2 * n, "{}", sim.golden);
            // Every split came after a bite on that block.
            for k in 0..2 {
                let bites = evs.iter().filter(|e| e.1 == Ev::Bite(k)).count();
                let splits = evs.iter().filter(|e| e.1 == Ev::Split(k)).count();
                assert_eq!(bites, splits);
            }
            println!("{on:?}: {:.0} s, {} golden", sim.t, sim.golden);
            assert!((85.0..260.0).contains(&sim.t), "{}", sim.t);
        }
    }

    #[test]
    fn two_players_take_turns_at_the_rod() {
        assert_eq!(
            (
                Sim::new([true, true], 0).striker,
                Sim::new([true, true], 0).feeder
            ),
            (0, 1)
        );
        assert_eq!(
            (
                Sim::new([true, true], 1).striker,
                Sim::new([true, true], 1).feeder
            ),
            (1, 0)
        );
        let s = Sim::new([false, true], 0);
        assert_eq!((s.striker, s.feeder), (1, 1));
    }

    #[test]
    fn idle_hands_toast_gently_and_never_fail() {
        // Lower is always closer; arms hanging rest it, gently.
        assert_eq!(reach_from(Some(0.1)), 0.0);
        assert_eq!(reach_from(Some(-0.7)), 1.0);
        assert!(reach_from(Some(-0.3)) < reach_from(Some(-0.5)));
        assert!(resting(Some(-0.95)) && !resting(Some(-0.5)));
        let mut m = Marsh::default();
        let mut t = 0.0;
        while t < 75.0 {
            m.step(1.0 / 30.0, reach_from(Some(-0.95)), 0.0, 0.55);
            t += 1.0 / 30.0;
        }
        // The slow turn toasts it all round in the end; nothing ever fails.
        assert!(m.least() >= GOLDEN, "{:?}", m.toast);
        assert!(m.most() <= 1.7);
    }

    #[test]
    fn holding_close_without_turning_gets_toasty() {
        let mut m = Marsh::default();
        let mut t = 0.0;
        while t < 8.0 {
            m.step(1.0 / 30.0, 1.0, 0.0, 1.0);
            t += 1.0 / 30.0;
        }
        assert!(m.most() > TOASTY);
    }
}
