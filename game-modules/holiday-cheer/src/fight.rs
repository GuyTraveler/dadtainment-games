//! The snowball fight: two snow forts across the square, a player behind
//! each (or Flurry the penguin, alone), snowballs flying in soft arcs.
//!
//! - **Throw**: an overhand throw (body.rs). **Aim**: turn the body, as in
//!   Splat Squad (the aim before the wind-up is held through the throw,
//!   since a pitch twists the torso), with a gentle pull towards the other
//!   player. **Duck**: squat behind the fort; a snowball that would have
//!   hit sails over ("What a dodge!"). **Make snowballs**: scoop (both
//!   hands low, lifted), three at a time; an empty hand gets one by itself
//!   after a moment, so nobody is ever stuck.
//! - **Hits** are a soft poof of snow and a snow hat on the head; Flurry
//!   spins round and plops down giggling. Calls are always kind.
//! - **Flurry adapts** (`Ai`): it throws less often and less true while it
//!   is ahead, more while behind, and ducks to match, so a small child
//!   wins about half the time (tested, `a_small_child_wins_about_half`).
//! - A round is 2 1/2 minutes; the end cheers both ("Snow champions!"),
//!   the score a small detail.
//!
//! Sides: side 0 stands at +Z behind the fort at FORT_Z (Red's, or the one
//! player's), side 1 at -Z (Blue's, or Flurry's). World x is the same for
//! both; each side's "right" on its own screen is `RIGHT[side]`.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Tf3, Vec3};
use dadtainment_sdk::ui::{PLAYER_COLORS, cream, gold, muted, player_light, z};
use dadtainment_sdk::{Color, Ctx, Node, Shape, Tf, Vec2};

use crate::art;
use crate::body::Moves;
use crate::common::*;
use crate::mesh::{fix, tris};
use crate::world::{Piece, Set, World};

use std::f32::consts::{PI, TAU};

/// The forts 7.2 m apart, the players 9.2 m apart: close enough that the
/// other side fills the view, far enough for a fair throw.
pub const FORT_Z: f32 = 3.6;
pub const STAND_Z: f32 = 4.6;
/// The field's middle (z): the south half of the square, so the far
/// camera stands clear of the big tree.
pub const CENTRE_Z: f32 = 6.5;
/// The field's offset across the square (x): the far fort stands in front
/// of the cottages, to the left of the big tree, so Flurry's silhouette
/// stands clear of the tree's lights.
pub const FIELD_X: f32 = -5.5;
/// Flurry's size (its model is about 1.15 m tall: about 2.5 m, a big
/// friendly cartoon, about a fifth of the solo picture's height).
const PENGUIN_SIZE: f32 = 2.2;
/// How far behind its wall Flurry stands (m), and how high the heap of
/// snow it stands on (higher than the wall, so it clearly stands on
/// something and its orange feet show over the wall).
const PENGUIN_BACK: f32 = 0.55;
const PENGUIN_UP: f32 = 0.85;
pub const ROUND_SECS: f32 = 150.0;
/// How far (m) a player's figure moves along their fort as they cross the
/// camera's whole picture (the engine's avatar follow).
pub const FOLLOW: f32 = 2.6;
/// The lateral reach along a fort (m either side).
pub const REACH: f32 = 1.3;
/// Each side's screen-right in world x.
pub const RIGHT: [f32; 2] = [1.0, -1.0];
/// A snowball arriving within this of someone standing hits them.
pub const HIT_R: f32 = 0.5;
pub const MAX_BALLS: u32 = 3;
/// The snowball in the hand: its size (of a thrown one), where it sits
/// from the palm's centre (m), and how long the hand shows empty after a
/// throw (s).
const HELD_SIZE: f32 = 0.85;
const HELD_OFFSET: Vec3 = Vec3::ZERO;
const EMPTY_HAND: f32 = 0.4;
/// An empty hand gets one snowball by itself after this long (s).
pub const AUTO_REFILL: f32 = 3.0;
/// Metres of aim (at the other fort) per unit of body turn.
pub const AIM_GAIN: f32 = 2.2;
/// The pull towards the other player when the aim is this close (m), and
/// how much of the way.
const ASSIST_R: f32 = 1.1;
const ASSIST: f32 = 0.5;
/// The aim held through a throw: from this long before the wind-up.
const HOLD_BEFORE: f32 = 0.35;
/// A duck counts this long after standing up again (s).
const DUCK_GRACE: f32 = 0.15;

/// Where each side stands (z).
pub fn stand_z(side: usize) -> f32 {
    CENTRE_Z + if side == 0 { STAND_Z } else { -STAND_Z }
}

/// A point on the field (the rules' frame) in the square.
pub fn in_square(p: Vec3) -> Vec3 {
    p + Vec3::X * FIELD_X
}

/// Where each side's fort wall is (z).
pub fn fort_z(side: usize) -> f32 {
    CENTRE_Z + if side == 0 { FORT_Z } else { -FORT_Z }
}

/// What one side does this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct SideIn {
    pub turn: f32,
    pub crouch: bool,
    pub throw: Option<f32>,
    pub winding: bool,
    pub scoop: bool,
    /// Where along the fort they stand (world x).
    pub x: f32,
}

impl SideIn {
    pub fn from_moves(m: &Moves, x: f32) -> SideIn {
        SideIn {
            turn: m.turn,
            crouch: m.crouch,
            throw: m.throw,
            winding: m.winding,
            scoop: m.scoop,
            x,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Thrower {
    pub x: f32,
    pub ducking: bool,
    duck_seen: f32,
    pub balls: u32,
    empty_for: f32,
    pub hits: u32,
    pub dodges: u32,
    pub throws: u32,
    /// The aim's lateral offset (m, in this side's screen-right) now.
    pub aim: f32,
    hist: Vec<(f32, f32)>,
    held: Option<f32>,
    wound_at: f32,
    /// A snow hat (s left), after being hit.
    pub snow_hat: f32,
}

impl Thrower {
    fn new(x: f32) -> Thrower {
        Thrower {
            x,
            ducking: false,
            duck_seen: -10.0,
            balls: MAX_BALLS,
            empty_for: 0.0,
            hits: 0,
            dodges: 0,
            throws: 0,
            aim: 0.0,
            hist: Vec::new(),
            held: None,
            wound_at: -10.0,
            snow_hat: 0.0,
        }
    }

    /// The aim's target x at the other fort.
    pub fn target(&self, side: usize) -> f32 {
        self.x + RIGHT[side] * self.held.unwrap_or(self.aim)
    }

    fn ducked(&self, t: f32) -> bool {
        self.ducking || t - self.duck_seen < DUCK_GRACE
    }
}

#[derive(Clone, Debug)]
pub struct Ball {
    pub from: usize,
    pub start: Vec3,
    pub end: Vec3,
    pub dur: f32,
    pub apex: f32,
    pub t: f32,
    pub resolved: bool,
    /// After arriving: flying on to the snow.
    pub after: Option<(Vec3, Vec3)>,
    pub pos: Vec3,
    pub gone: bool,
}

impl Ball {
    fn at(&self, u: f32) -> Vec3 {
        self.start.lerp(self.end, u) + Vec3::Y * self.apex * 4.0 * u * (1.0 - u)
    }
    fn vel_end(&self) -> Vec3 {
        let e = 1e-3;
        (self.at(1.0) - self.at(1.0 - e)) / (e * self.dur)
    }
}

/// What happened (the stage turns these into poofs, sounds and words).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Throw {
        side: usize,
    },
    Hit {
        by: usize,
        on: usize,
        at: Vec3,
    },
    Dodge {
        side: usize,
        at: Vec3,
    },
    Land {
        at: Vec3,
    },
    Scoop {
        side: usize,
    },
    Refill {
        side: usize,
    },
    Empty {
        side: usize,
    },
    /// Flurry winds up (the stage shows the flipper back).
    AiWind,
}

/// Flurry: how well it plays (k 0..1) follows the score, always easing
/// towards a close game: ahead, it throws less often and less true and
/// ducks less; behind, more. (A rubber band, like a kind grown-up
/// playing with a child.)
#[derive(Clone, Debug)]
pub struct Ai {
    pub k: f32,
    next_throw: f32,
    wind: Option<f32>,
    duck_until: f32,
    duck_at: Option<f32>,
    goal_x: f32,
    wander_at: f32,
    scoop_at: Option<f32>,
}

/// Flurry's skill to start with; how much each hit of lead takes off it at
/// once (proportional), and how fast a lead held wears it down further
/// (integral, a second): together the score stays close whoever plays, a
/// three-year-old or a grown-up.
const AI_START: f32 = 0.4;
const AI_PER_HIT: f32 = 0.15;
const AI_DRIFT: f32 = 0.006;

impl Ai {
    pub fn new() -> Ai {
        Ai {
            k: AI_START,
            next_throw: 4.0,
            wind: None,
            duck_until: -1.0,
            duck_at: None,
            goal_x: 0.0,
            wander_at: 2.0,
            scoop_at: None,
        }
    }
    /// Seconds between throws.
    fn gap(&self) -> f32 {
        7.5 - 5.7 * self.skill()
    }
    /// Aim error (m, one sigma).
    fn sigma(&self) -> f32 {
        1.9 - 1.6 * self.skill()
    }
    fn duck_p(&self) -> f32 {
        0.04 + 0.56 * self.skill()
    }
    fn skill(&self) -> f32 {
        self.k.clamp(0.0, 1.0)
    }
    /// Follows the score: `lead` is Flurry's hits less the player's.
    fn adapt(&mut self, lead: i32, dt: f32, lead_before: i32) {
        // A hit changes the skill at once; a lead held wears it slowly.
        self.k -= AI_PER_HIT * (lead - lead_before) as f32;
        self.k -= AI_DRIFT * lead as f32 * dt;
        self.k = self.k.clamp(-0.3, 1.3);
    }
}

impl Default for Ai {
    fn default() -> Self {
        Ai::new()
    }
}

pub struct Sim {
    pub t: f32,
    pub length: f32,
    pub sides: [Thrower; 2],
    pub balls: Vec<Ball>,
    pub ai: Option<Ai>,
    pub events: Vec<Ev>,
    rng: Rng,
}

impl Sim {
    pub fn new(solo: bool, seed: u64) -> Sim {
        Sim {
            t: 0.0,
            length: ROUND_SECS,
            sides: [Thrower::new(0.0), Thrower::new(0.0)],
            balls: Vec::new(),
            ai: solo.then(Ai::new),
            events: Vec::new(),
            rng: Rng::new(seed),
        }
    }

    pub fn done(&self) -> bool {
        self.t >= self.length && self.balls.iter().all(|b| b.gone)
    }

    pub fn left(&self) -> f32 {
        (self.length - self.t).max(0.0)
    }

    /// One frame. `inputs[1]` is ignored when Flurry plays side 1.
    pub fn step(&mut self, dt: f32, inputs: [Option<SideIn>; 2]) {
        self.events.clear();
        self.t += dt;
        let t = self.t;
        let open = t < self.length;
        let mut ins = inputs;
        if self.ai.is_some() {
            ins[1] = Some(self.ai_step(dt, ins[0]));
        }
        for side in 0..2 {
            let Some(i) = ins[side] else {
                continue;
            };
            let s = &mut self.sides[side];
            s.x = i.x.clamp(-REACH, REACH);
            s.ducking = i.crouch;
            if i.crouch {
                s.duck_seen = t;
            }
            s.snow_hat = (s.snow_hat - dt).max(0.0);
            // The aim, held through a throw (the pitch twists the torso).
            s.aim = i.turn.clamp(-1.0, 1.0) * AIM_GAIN;
            s.hist.push((t, s.aim));
            while s.hist.first().is_some_and(|h| t - h.0 > 1.0) {
                s.hist.remove(0);
            }
            if i.winding {
                if s.held.is_none() {
                    let before = s
                        .hist
                        .iter()
                        .rev()
                        .find(|h| h.0 <= t - HOLD_BEFORE)
                        .or(s.hist.first())
                        .map_or(s.aim, |h| h.1);
                    s.held = Some(before);
                }
                s.wound_at = t;
            } else if s.held.is_some() && t - s.wound_at > 0.5 {
                s.held = None;
            }
            if !open {
                continue;
            }
            if i.scoop && s.balls < MAX_BALLS {
                s.balls = MAX_BALLS;
                s.empty_for = 0.0;
                self.events.push(Ev::Scoop { side });
            }
            if s.balls == 0 {
                s.empty_for += dt;
                if s.empty_for >= AUTO_REFILL {
                    s.balls = 1;
                    s.empty_for = 0.0;
                    self.events.push(Ev::Refill { side });
                }
            }
            if let Some(power) = i.throw {
                if s.balls == 0 {
                    self.events.push(Ev::Empty { side });
                } else if !s.ducking {
                    s.balls -= 1;
                    s.throws += 1;
                    let target = s.target(side);
                    self.launch(side, target, power);
                }
            }
        }
        self.fly(dt);
    }

    fn launch(&mut self, side: usize, aim_x: f32, power: f32) {
        let opp = &self.sides[1 - side];
        let mut x = aim_x;
        if (x - opp.x).abs() < ASSIST_R {
            x += (opp.x - x) * ASSIST;
        }
        let me = &self.sides[side];
        let dz = if side == 0 { -1.0 } else { 1.0 };
        let start = Vec3::new(me.x + RIGHT[side] * 0.25, 1.75, stand_z(side) + dz * 0.3);
        let end = Vec3::new(x, 1.05, stand_z(1 - side));
        let p = power.clamp(0.3, 1.0);
        let dur = 1.2 - 0.35 * p;
        let apex = 0.9 + (1.0 - p) * 1.4;
        self.balls.push(Ball {
            from: side,
            start,
            end,
            dur,
            apex,
            t: 0.0,
            resolved: false,
            after: None,
            pos: start,
            gone: false,
        });
        self.events.push(Ev::Throw { side });
    }

    fn fly(&mut self, dt: f32) {
        let t = self.t;
        let mut evs = Vec::new();
        for b in &mut self.balls {
            if b.gone {
                continue;
            }
            b.t += dt;
            let u = b.t / b.dur;
            if !b.resolved && u >= 1.0 {
                b.resolved = true;
                let on = 1 - b.from;
                let target = &mut self.sides[on];
                let close = (b.end.x - target.x).abs() < HIT_R;
                if close && !target.ducked(t) {
                    target.snow_hat = 2.6;
                    self.sides[b.from].hits += 1;
                    evs.push(Ev::Hit {
                        by: b.from,
                        on,
                        at: b.end,
                    });
                    b.gone = true;
                    b.pos = b.end;
                    continue;
                }
                if close {
                    self.sides[on].dodges += 1;
                    evs.push(Ev::Dodge {
                        side: on,
                        at: b.end,
                    });
                }
                b.after = Some((b.end, b.vel_end()));
            }
            if let Some((p, v)) = b.after.as_mut() {
                v.y -= 9.8 * dt;
                *p += *v * dt;
                b.pos = *p;
                if p.y <= 0.08 {
                    b.gone = true;
                    evs.push(Ev::Land {
                        at: Vec3::new(p.x, 0.05, p.z),
                    });
                }
            } else {
                b.pos = b.at(u.min(1.0));
            }
        }
        self.balls.retain(|b| !b.gone);
        // Flurry follows the score.
        let lead = self.sides[1].hits as i32 - self.sides[0].hits as i32;
        let before = lead
            - evs
                .iter()
                .map(|e| {
                    if let Ev::Hit { by, .. } = e {
                        if *by == 1 { 1 } else { -1 }
                    } else {
                        0
                    }
                })
                .sum::<i32>();
        if let Some(ai) = self.ai.as_mut() {
            ai.adapt(lead, dt, before);
        }
        self.events.extend(evs);
    }

    /// Flurry's move this frame.
    fn ai_step(&mut self, dt: f32, player: Option<SideIn>) -> SideIn {
        let t = self.t;
        let me_x = self.sides[1].x;
        let balls = self.sides[1].balls;
        let player_x = self.sides[0].x;
        let ai = self.ai.as_mut().unwrap();
        let mut out = SideIn {
            x: me_x,
            ..SideIn::default()
        };
        // Waddle along the fort now and then.
        if t >= ai.wander_at {
            ai.goal_x = self.rng.range(-1.0, 1.0);
            ai.wander_at = t + self.rng.range(2.0, 4.5);
        }
        let step = 0.7 * dt;
        out.x = me_x + (ai.goal_x - me_x).clamp(-step, step);
        // Duck when the player throws (sometimes, after a moment).
        if let Some(p) = player {
            if p.throw.is_some()
                && self.sides[0].balls > 0
                && ai.duck_at.is_none()
                && t > ai.duck_until
                && self.rng.chance(ai.duck_p())
            {
                ai.duck_at = Some(t + self.rng.range(0.25, 0.45));
            }
        }
        if let Some(at) = ai.duck_at {
            if t >= at {
                ai.duck_until = t + self.rng.range(1.0, 1.5);
                ai.duck_at = None;
            }
        }
        out.crouch = t < ai.duck_until;
        // Scoop when empty.
        if balls == 0 {
            let at = *ai.scoop_at.get_or_insert(t + 1.4);
            if t >= at {
                out.scoop = true;
                ai.scoop_at = None;
            }
        }
        // Throw: wind up, then let go at the player (with a human error).
        if ai.wind.is_none()
            && t >= ai.next_throw
            && balls > 0
            && !out.crouch
            && t < self.length - 1.0
        {
            ai.wind = Some(t + 0.45);
            self.events.push(Ev::AiWind);
        }
        if let Some(at) = ai.wind {
            out.winding = true;
            if t >= at {
                ai.wind = None;
                let err = self.rng.gauss(ai.sigma());
                // Turn so the aim lands at the player (plus the error).
                let want = (player_x + err - out.x) * RIGHT[1];
                out.turn = (want / AIM_GAIN).clamp(-1.0, 1.0);
                out.throw = Some(self.rng.range(0.4, 0.8));
                out.winding = false;
                ai.next_throw = t + ai.gap() + self.rng.range(0.0, 1.2);
                // (Its aim this frame: no hold for Flurry.)
                self.sides[1].held = None;
            }
        }
        out
    }
}

/// How a bot (autoplay, or the tests' children) plays.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Seconds between throws (min, max).
    pub gap: (f32, f32),
    /// Aim error (m, one sigma) at the other fort.
    pub sigma: f32,
    /// Chance of ducking when the other side throws.
    pub duck: f32,
    /// Scoops when empty (else waits for the free snowball).
    pub scoops: bool,
    pub power: (f32, f32),
}

#[cfg_attr(not(test), allow(dead_code))]
impl Style {
    pub const SMALL_CHILD: Style = Style {
        gap: (3.2, 6.0),
        sigma: 1.1,
        duck: 0.1,
        scoops: false,
        power: (0.3, 0.6),
    };
    pub const CHILD: Style = Style {
        gap: (2.2, 4.0),
        sigma: 0.7,
        duck: 0.3,
        scoops: true,
        power: (0.4, 0.8),
    };
    pub const BIG_KID: Style = Style {
        gap: (1.6, 2.8),
        sigma: 0.4,
        duck: 0.5,
        scoops: true,
        power: (0.6, 1.0),
    };
}

#[derive(Clone, Debug)]
pub struct Bot {
    pub style: Style,
    rng: Rng,
    next: f32,
    wind: Option<f32>,
    duck_until: f32,
    x: f32,
    goal: f32,
    wander: f32,
    turn: f32,
    empty_since: Option<f32>,
}

impl Bot {
    pub fn new(style: Style, seed: u64) -> Bot {
        Bot {
            style,
            rng: Rng::new(seed),
            next: 2.0,
            wind: None,
            duck_until: -1.0,
            x: 0.0,
            goal: 0.0,
            wander: 0.0,
            turn: 0.0,
            empty_since: None,
        }
    }

    /// The bot's move for `side` in `sim` this frame.
    pub fn play(&mut self, sim: &Sim, side: usize, dt: f32) -> SideIn {
        let t = sim.t;
        let mut out = SideIn::default();
        if t >= self.wander {
            self.goal = self.rng.range(-0.8, 0.8);
            self.wander = t + self.rng.range(3.0, 6.0);
        }
        self.x += (self.goal - self.x).clamp(-0.5 * dt, 0.5 * dt);
        out.x = self.x;
        // Duck when the other side throws (sometimes).
        if sim.events.iter().any(|e| {
            matches!(e, Ev::Throw { side: s } if *s != side) || matches!(e, Ev::AiWind if side == 0)
        }) && self.rng.chance(self.style.duck)
        {
            self.duck_until = t + self.rng.range(0.9, 1.4);
        }
        out.crouch = t < self.duck_until;
        let me = &sim.sides[side];
        if me.balls == 0 {
            let since = *self.empty_since.get_or_insert(t);
            if self.style.scoops && t - since > 1.0 {
                out.scoop = true;
                self.empty_since = None;
            }
        } else {
            self.empty_since = None;
        }
        // Aim at the other side (with an error), wind up, throw.
        let opp = &sim.sides[1 - side];
        if self.wind.is_none() && t >= self.next && !out.crouch {
            let err = self.rng.gauss(self.style.sigma);
            let want = (opp.x + err - me.x) * RIGHT[side];
            self.turn = (want / AIM_GAIN).clamp(-1.0, 1.0);
            self.wind = Some(t + 0.35);
        }
        out.turn = self.turn;
        if let Some(at) = self.wind {
            out.winding = true;
            if t >= at {
                self.wind = None;
                out.winding = false;
                out.throw = Some(self.rng.range(self.style.power.0, self.style.power.1));
                self.next = t + self.rng.range(self.style.gap.0, self.style.gap.1);
            }
        }
        out
    }
}

/// Every word the fight shows or says (the test keeps them kind).
pub const GREAT: [&str; 5] = [
    "Great throw!",
    "Poof! Right on target!",
    "Snowtastic!",
    "What an arm!",
    "Splat-tastic!",
];
pub const HAT: [&str; 4] = ["Snow hat!", "Brrr, chilly!", "Ha ha, poof!", "Fluffy hat!"];
pub const DODGE: [&str; 3] = ["What a dodge!", "Nice duck!", "Whoosh, over you!"];
pub const FLURRY_HIT: [&str; 3] = ["Flurry got a snow hat!", "Wobble wobble!", "Great throw!"];
pub const END: &str = "Snow champions!";

/// What the voice might say for this frame's events (lib.rs's Talk keeps it
/// rare: a first hit, a first dodge, the first empty hands; routine hits are
/// left to the poofs, sounds and pop-up words). `people`: each side has a
/// player.
pub fn speech(sim: &Sim, people: [bool; 2]) -> Option<Line> {
    let mut out = Out::default();
    for e in &sim.events {
        match *e {
            Ev::Empty { side } if people[side] => {
                out.key("Scoop up some snow to make snowballs!", false)
            }
            Ev::Hit { by, .. } if people[by] => out.moment("Great throw!", true),
            Ev::Hit { on, .. } if people[on] && sim.ai.is_some() => {
                out.moment("Ha ha, a snow hat!", true)
            }
            Ev::Dodge { side, .. } if people[side] => out.moment("What a dodge!", true),
            _ => {}
        }
    }
    out.line
}

// ---- the stage ------------------------------------------------------------------

/// Flurry the penguin, posed from its parts.
struct Penguin {
    root: Node,
    body: Node,
    flippers: [Node; 2],
    eyes: Node,
    squint: Node,
    hat: Node,
    spin: f32,
    wind: f32,
    hop: f32,
    duck: f32,
    joy: f32,
    peek: f32,
}

impl Penguin {
    fn spawn(ctx: &mut Ctx, w: &World, field: Node) -> Penguin {
        let p = art::penguin();
        let root = ctx.spawn3d(
            None,
            None,
            Some(field),
            Tf3::at(0.0, PENGUIN_UP, stand_z(1)),
        );
        // The heap of snow it stands on (its feet show over the wall).
        let heap = ctx.mesh3d(&art::snow_heap(5));
        let k = 1.0 / PENGUIN_SIZE;
        ctx.spawn3d_with(
            Some(heap),
            Some(w.mats.snow),
            Some(root),
            Tf3 {
                pos: Vec3::new(0.0, -PENGUIN_UP * k, 0.0),
                rot: Quat::IDENTITY,
                scale: Vec3::new(1.7 * k, 1.6 * k, 1.4 * k),
            },
            op::NODEF_DEFAULT,
            1,
        );
        let body_m = ctx.mesh3d(&p.body);
        // (Matte, so its navy stays navy under the lamp and never reads as
        // a white snowman.)
        let body = ctx.spawn3d_with(
            Some(body_m),
            Some(w.mats.vcol),
            Some(root),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_CAST_SHADOW,
            1,
        );
        let fm = ctx.mesh3d(&p.flipper);
        let flippers = [-1.0f32, 1.0].map(|s| {
            ctx.spawn3d_with(
                Some(fm),
                Some(w.mats.gloss),
                Some(body),
                Tf3::at(s * 0.36, 0.62, 0.0),
                op::NODEF_VISIBLE,
                1,
            )
        });
        let em = ctx.mesh3d(&p.eyes);
        let eyes = ctx.spawn3d_with(
            Some(em),
            Some(w.mats.gloss),
            Some(body),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        );
        let sm = ctx.mesh3d(&p.squint);
        let squint = ctx.spawn3d_with(
            Some(sm),
            Some(w.mats.vcol),
            Some(body),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        );
        ctx.set_visible(squint, false);
        let hm = ctx.mesh3d(&art::snowball_big(7));
        let hat = ctx.spawn3d_with(
            Some(hm),
            Some(w.mats.snow),
            Some(body),
            Tf3 {
                pos: Vec3::new(0.0, 1.52, 0.0),
                rot: Quat::IDENTITY,
                scale: Vec3::new(0.2, 0.1, 0.2),
            },
            op::NODEF_VISIBLE,
            1,
        );
        ctx.set_visible(hat, false);
        Penguin {
            root,
            body,
            flippers,
            eyes,
            squint,
            hat,
            spin: 0.0,
            wind: 0.0,
            hop: 0.0,
            duck: 0.0,
            joy: 0.0,
            peek: 0.0,
        }
    }

    fn pose(&mut self, ctx: &mut Ctx, x: f32, ducking: bool, snow_hat: bool, t: f32, dt: f32) {
        self.duck = ease(self.duck, if ducking { 1.0 } else { 0.0 }, 0.12, dt);
        self.spin = (self.spin - dt).max(0.0);
        self.wind = (self.wind - dt).max(0.0);
        self.hop = (self.hop - dt).max(0.0);
        self.joy = (self.joy - dt).max(0.0);
        let waddle = (t * 6.0).sin() * 0.06;
        let spin = if self.spin > 0.0 {
            (1.0 - self.spin / 0.9) * TAU
        } else {
            0.0
        };
        let plop = if self.spin > 0.0 {
            -((self.spin / 0.9) * PI).sin() * 0.25
        } else {
            0.0
        };
        // (A small hop: at its size a big one looks like floating.)
        let hop = (self.hop / 0.5 * PI).sin().max(0.0) * 0.1;
        // It faces +Z (towards the player at +Z), turned round by the spin.
        let rot = Quat::from_rotation_y(spin) * Quat::from_rotation_z(waddle);
        // Between throws it crouches a little behind its wall, peeking; a
        // wind-up pops it right up (with a hop) to throw.
        let up = self.wind > 0.0 || self.joy > 0.0 || self.spin > 0.0;
        self.peek = ease(self.peek, if up { 0.0 } else { 0.22 }, 0.15, dt);
        let y = -0.62 * self.duck.max(self.peek) + plop + hop;
        // (Bigger than life and just behind the wall, so it reads well on
        // the TV from the player's end.)
        ctx.set_transform3d(
            self.root,
            Tf3::at(x, PENGUIN_UP, fort_z(1) - PENGUIN_BACK).scaled(PENGUIN_SIZE),
        );
        ctx.set_transform3d(
            self.body,
            Tf3 {
                pos: Vec3::new(0.0, y, 0.0),
                rot,
                scale: Vec3::new(1.0, 1.0 - 0.15 * self.duck, 1.0),
            },
        );
        // Flippers: a wind-up swings one back and over; joy flaps both.
        for (k, f) in self.flippers.iter().enumerate() {
            let s = if k == 0 { -1.0 } else { 1.0 };
            // (Held a little out from the body: a clear penguin outline.)
            let mut a = s * 0.55 + (t * 3.0 + k as f32).sin() * 0.06;
            if k == 1 && self.wind > 0.0 {
                a = s * (2.4 * (1.0 - (self.wind - 0.2).max(0.0) / 0.4)).min(2.4);
            }
            if self.joy > 0.0 || self.spin > 0.0 {
                a = s * (0.9 + (t * 18.0).sin() * 0.5);
            }
            ctx.set_transform3d(
                *f,
                Tf3 {
                    pos: Vec3::new(s * 0.34, 0.62, 0.0),
                    rot: Quat::from_rotation_z(a),
                    scale: Vec3::ONE,
                },
            );
        }
        let happy = self.joy > 0.0 || self.spin > 0.0;
        ctx.set_visible(self.eyes, !happy);
        ctx.set_visible(self.squint, happy);
        ctx.set_visible(self.hat, snow_hat);
    }
}

/// The fight's nodes and words.
pub struct Stage {
    forts: [Node; 2],
    penguin: Penguin,
    balls: Vec<Node>,
    held: [Node; 2],
    hats: [Node; 2],
    aims: [Node; 2],
    calls: Calls,
    ammo: [[Node; 3]; 2],
    scores: [Node; 2],
    clock: Node,
    prompt: [Node; 2],
    prompt_text: [String; 2],
    nodes: Vec<Node>,
    pub sim: Sim,
    pub slots: [Option<usize>; 2],
    /// Each side's sideways centre (their place in the picture at the
    /// start), for their place along the fort.
    centre: [f32; 2],
    bots: [Bot; 2],
    reach: [BotHands; 2],
    follow: [f32; 2],
    /// After a throw, the hand shows empty this long more (s).
    empty_hand: [f32; 2],
    empty_said: [f32; 2],
    shown: ([u32; 2], u32, [u32; 2]),
    /// The shared snow-hat count shown under the clock.
    shared_shown: Option<u32>,
}

/// The fight's pieces for the budget (two forts, Flurry, balls, hats).
#[cfg_attr(not(test), allow(dead_code))]
pub fn pieces() -> Vec<Piece> {
    let f = tris(&art::fort(3.4, 1));
    let p = art::penguin();
    let pen = tris(&p.body) + tris(&p.flipper) * 2 + tris(&p.eyes);
    let ball = tris(&art::snowball_small());
    vec![
        Piece {
            name: "fort",
            set: Set::Fight,
            centre: Vec3::new(FIELD_X, 0.5, fort_z(0)),
            radius: 2.0,
            tris: f,
        },
        Piece {
            name: "fort",
            set: Set::Fight,
            centre: Vec3::new(FIELD_X, 0.5, fort_z(1)),
            radius: 2.0,
            tris: f,
        },
        Piece {
            name: "Flurry",
            set: Set::Fight,
            centre: Vec3::new(FIELD_X, 1.8, fort_z(1) - PENGUIN_BACK),
            radius: 2.0,
            tris: pen + tris(&art::snow_heap(5)),
        },
        Piece {
            name: "snowballs",
            set: Set::Fight,
            centre: Vec3::new(FIELD_X, 1.0, CENTRE_Z),
            radius: 12.0,
            tris: ball * 14,
        },
    ]
}

impl Stage {
    pub fn spawn(ctx: &mut Ctx, w: &World) -> Stage {
        let fm = ctx.mesh3d(&art::fort(3.4, 1));
        let fm2 = ctx.mesh3d(&art::fort(3.4, 2));
        // Each fort's open side faces its own player (the wall curves
        // round in front of them).
        // Everything on the field hangs off one group, FIELD_X across the
        // square (the rules work in the field's own x).
        let field = ctx.spawn3d(None, None, None, Tf3::at(FIELD_X, 0.0, 0.0));
        let forts = [
            ctx.spawn3d_with(
                Some(fm),
                Some(w.mats.snow),
                Some(field),
                Tf3::at(0.0, 0.0, fort_z(0)),
                op::NODEF_DEFAULT,
                1,
            ),
            ctx.spawn3d_with(
                Some(fm2),
                Some(w.mats.snow),
                Some(field),
                Tf3 {
                    pos: Vec3::new(0.0, 0.0, fort_z(1)),
                    rot: Quat::from_rotation_y(PI),
                    scale: Vec3::ONE,
                },
                op::NODEF_DEFAULT,
                1,
            ),
        ];
        let penguin = Penguin::spawn(ctx, w, field);
        let bm = ctx.mesh3d(&art::snowball_small());
        let balls = (0..14)
            .map(|_| {
                ctx.spawn3d_with(
                    Some(bm),
                    Some(w.mats.snow),
                    Some(field),
                    Tf3::at(0.0, -20.0, 0.0),
                    op::NODEF_VISIBLE,
                    1,
                )
            })
            .collect();
        let held = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(bm),
                Some(w.mats.snow),
                None,
                Tf3::at(0.0, -20.0, 0.0),
                op::NODEF_VISIBLE,
                1,
            )
        });
        let hm = ctx.mesh3d(&art::snowball_big(3));
        let hats = [0, 1].map(|_| {
            ctx.spawn3d_with(
                Some(hm),
                Some(w.mats.snow),
                None,
                Tf3 {
                    pos: Vec3::new(0.0, -20.0, 0.0),
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(0.16, 0.09, 0.16),
                },
                op::NODEF_VISIBLE,
                1,
            )
        });
        // The aim marks: a soft ring in the player's colour at the other
        // fort, on a layer only that player's camera draws.
        let aims = [0usize, 1].map(|side| {
            let ring = aim_ring(PLAYER_COLORS[side]);
            let m = ctx.mesh3d(&ring);
            let mat = ctx.material3d(&dadtainment_sdk::scene3d::Pbr {
                unlit: true,
                alpha: dadtainment_sdk::scene3d::Alpha::Blend,
                fog: false,
                double_sided: true,
                ..dadtainment_sdk::scene3d::Pbr::glow(Color::WHITE, 1.5)
            });
            ctx.spawn3d_with(
                Some(m),
                Some(mat),
                Some(field),
                Tf3::at(0.0, -20.0, 0.0),
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                aim_layer(side),
            )
        });
        let calls = Calls::spawn(ctx, 6);
        let mut nodes = Vec::new();
        let dot = {
            let mut s = Shape::new();
            s.circle(Vec2::ZERO, 17.0, Color::srgb(0.95, 0.97, 1.0));
            s.circle(Vec2::new(-5.0, 5.0), 6.0, Color::WHITE);
            ctx.mesh(&s, false)
        };
        let ammo = [0, 1]
            .map(|_| [0, 1, 2].map(|_| ctx.spawn_mesh(dot, None, Tf::at(0.0, -3000.0, z::HUD))));
        for a in &ammo {
            nodes.extend(a.iter().copied());
        }
        let scores = [0, 1].map(|k| {
            ctx.spawn_text(
                "",
                34.0,
                player_light(k),
                3.0,
                None,
                Tf::at(0.0, -3000.0, z::HUD),
            )
        });
        let clock = ctx.spawn_text("", 34.0, muted(), 3.0, None, Tf::at(0.0, 500.0, z::HUD));
        let prompt = [0, 1]
            .map(|_| ctx.spawn_text("", 44.0, cream(), 5.0, None, Tf::at(0.0, -3000.0, z::HUD)));
        nodes.extend(scores);
        nodes.push(clock);
        nodes.extend(prompt);
        let mut s = Stage {
            forts,
            penguin,
            balls,
            held,
            hats,
            aims,
            calls,
            ammo,
            scores,
            clock,
            prompt,
            prompt_text: [String::new(), String::new()],
            nodes,
            sim: Sim::new(true, 1),
            slots: [None, None],
            centre: [0.0; 2],
            bots: [Bot::new(Style::CHILD, 11), Bot::new(Style::CHILD, 23)],
            reach: [BotHands::spawn(ctx), BotHands::spawn(ctx)],
            follow: [0.0; 2],
            empty_hand: [0.0; 2],
            empty_said: [-99.0; 2],
            shown: ([99; 2], 999, [99; 2]),
            shared_shown: None,
        };
        s.show(ctx, false);
        s
    }

    pub fn show(&mut self, ctx: &mut Ctx, on: bool) {
        for f in self.forts {
            ctx.set_visible(f, on);
        }
        ctx.set_visible(self.penguin.root, on && self.sim.ai.is_some());
        for n in self
            .balls
            .iter()
            .chain(self.held.iter())
            .chain(self.hats.iter())
            .chain(self.aims.iter())
        {
            ctx.set_visible(*n, on);
        }
        if !on {
            for n in &self.nodes {
                ctx.set_transform(*n, Tf::at(0.0, -3000.0, z::HUD));
            }
            self.calls.clear(ctx);
            for (side, h) in self.held.iter().enumerate() {
                ctx.detach3d(*h);
                ctx.detach3d(self.hats[side]);
            }
        }
    }

    /// The round's words go (the end's celebration has the screen).
    pub fn hide_hud(&mut self, ctx: &mut Ctx) {
        for n in &self.nodes {
            ctx.set_transform(*n, Tf::at(0.0, -3000.0, z::HUD));
        }
        for a in self.aims {
            ctx.set_visible(a, false);
        }
        self.shown = ([99; 2], 999, [99; 2]);
    }

    /// A new round: who plays which side (Flurry plays side 1 alone).
    pub fn start(&mut self, ctx: &mut Ctx, slots: &[usize], seed: u64) {
        self.slots = [slots.first().copied(), slots.get(1).copied()];
        let solo = slots.len() < 2;
        self.sim = Sim::new(solo, seed);
        self.bots = [
            Bot::new(Style::CHILD, seed * 3 + 1),
            Bot::new(Style::CHILD, seed * 5 + 2),
        ];
        self.shown = ([99; 2], 999, [99; 2]);
        self.show(ctx, true);
        self.calls.clear(ctx);
        for side in 0..2 {
            ctx.set_text(self.prompt[side], "");
            self.prompt_text[side].clear();
        }
    }

    /// Takes each side's sideways centre from where they stand now.
    pub fn centre_on(&mut self, ctx: &Ctx) {
        let field = ctx.field();
        for side in 0..2 {
            if let Some(b) = self.slots[side].and_then(|s| ctx.player(s)) {
                self.centre[side] = hip_x(&b, field);
            }
        }
    }

    /// The players' figures behind their forts.
    pub fn place_avatars(&self, ctx: &mut Ctx) {
        for side in 0..2 {
            if let Some(slot) = self.slots[side] {
                let rot = if side == 0 {
                    Quat::IDENTITY
                } else {
                    Quat::from_rotation_y(PI)
                };
                let base = in_square(Vec3::new(
                    -RIGHT[side] * self.centre[side] * FOLLOW,
                    0.0,
                    stand_z(side),
                ));
                ctx.avatar3d_place(slot, base, rot, 1.0, FOLLOW);
            }
        }
    }

    /// Where a side's camera stands.
    pub fn camera(&self, side: usize) -> dadtainment_sdk::scene3d::Camera3 {
        side_camera(side, self.sim.sides[side].x)
    }

    pub fn cams(&self, split: bool) -> Cams {
        if self.slots[1].is_some() && split {
            Cams::Two(self.camera(0), self.camera(1), 0.5)
        } else {
            Cams::One(self.camera(0))
        }
    }

    /// One frame of play; returns true when the round is over.
    pub fn step(
        &mut self,
        ctx: &mut Ctx,
        w: &mut World,
        moves: &[Option<Moves>; 4],
        auto: bool,
        out: &mut Out,
    ) -> bool {
        let dt = ctx.dt().min(0.1);
        let field = ctx.field();
        let mut ins: [Option<SideIn>; 2] = [None, None];
        for side in 0..2 {
            let Some(slot) = self.slots[side] else {
                continue;
            };
            if auto {
                let i = self.bots[side].play(&self.sim, side, dt);
                // (The desktop's simulated player shows the throw: the
                // hand back by the head, then flung forward and down.)
                if i.throw.is_some() {
                    self.follow[side] = 0.35;
                }
                self.follow[side] = (self.follow[side] - dt).max(0.0);
                let right = if i.winding {
                    Some(Vec2::new(0.45, 0.42))
                } else if self.follow[side] > 0.0 {
                    Some(Vec2::new(0.22, -0.5))
                } else {
                    None
                };
                if right.is_some() {
                    self.reach[side].reach(ctx, slot, [None, right]);
                }
                ins[side] = Some(i);
            } else if let Some(m) = moves[slot] {
                let x = ctx.player(slot).map_or(self.sim.sides[side].x, |b| {
                    (hip_x(&b, field) - self.centre[side]) * FOLLOW * RIGHT[side]
                });
                ins[side] = Some(SideIn::from_moves(&m, x));
            }
        }
        self.sim.step(dt, ins);
        let two = self.slots[1].is_some();
        let t = self.sim.t;
        let people = [self.slots[0].is_some(), self.slots[1].is_some()];
        if let Some(l) = speech(&self.sim, people) {
            out.line = Some(l);
        }
        for e in self.sim.events.clone() {
            match e {
                Ev::Throw { side } => {
                    out.sound("throw.wav", 0.5);
                    // The ball leaves from the thrower's hand (where the
                    // avatar holds it), and the hand is empty a moment.
                    if let Some(hand) =
                        self.slots[side].and_then(|slot| ctx.avatar_hand(slot, true))
                    {
                        if let Some(b) = self
                            .sim
                            .balls
                            .iter_mut()
                            .rev()
                            .find(|b| b.from == side && b.t == 0.0)
                        {
                            b.start = hand - Vec3::X * FIELD_X;
                            b.pos = b.start;
                        }
                    }
                    self.empty_hand[side] = EMPTY_HAND;
                    if side == 1 && self.sim.ai.is_some() {
                        self.penguin.wind = 0.0;
                    }
                }
                Ev::AiWind => {
                    // Up it pops from behind its fort.
                    self.penguin.wind = 0.6;
                    self.penguin.hop = 0.5;
                }
                Ev::Hit { by, on, at } => {
                    // (Flurry, big on its heap, is hit about its chest.)
                    let flurry = on == 1 && self.sim.ai.is_some();
                    let at = in_square(at)
                        + if flurry {
                            Vec3::new(0.0, PENGUIN_UP + 0.9, -PENGUIN_BACK - 0.3)
                        } else {
                            Vec3::ZERO
                        };
                    w.puffs.burst(at, 14, 2.6, 0.13, 0.9, (t * 100.0) as u32);
                    w.sparks
                        .burst(at + Vec3::Y * 0.2, 6, 1.5, 0.05, 0.8, (t * 50.0) as u32 + 7);
                    out.sound("poof.wav", 0.7);
                    let line = GREAT[(t * 7.0) as usize % GREAT.len()];
                    if self.slots[by].is_some() {
                        self.call(ctx, by, line, gold(), two);
                    }
                    if on == 1 && self.sim.ai.is_some() {
                        self.penguin.spin = 0.9;
                        out.sound("giggle.wav", 0.6);
                        let l = FLURRY_HIT[(t * 3.0) as usize % FLURRY_HIT.len()];
                        self.call(ctx, 0, l, cream(), two);
                    } else if self.slots[on].is_some() {
                        let l = HAT[(t * 5.0) as usize % HAT.len()];
                        self.call_at(ctx, on, l, Color::srgb(0.85, 0.93, 1.0), two, -40.0);
                        out.sound("giggle.wav", 0.4);
                    }
                    if by == 1 && self.sim.ai.is_some() {
                        self.penguin.joy = 1.2;
                    }
                }
                Ev::Dodge { side, at } => {
                    w.puffs.burst(
                        in_square(at) - Vec3::Y * 0.5,
                        6,
                        1.2,
                        0.1,
                        0.6,
                        (t * 77.0) as u32,
                    );
                    out.sound("whoosh.wav", 0.4);
                    if self.slots[side].is_some() {
                        let l = DODGE[(t * 3.0) as usize % DODGE.len()];
                        self.call(ctx, side, l, Color::srgb(0.7, 0.95, 1.0), two);
                    }
                }
                Ev::Land { at } => {
                    w.puffs
                        .burst(in_square(at), 8, 1.4, 0.1, 0.7, (t * 91.0) as u32);
                    out.sound("poof_soft.wav", 0.35);
                }
                Ev::Scoop { side } => {
                    out.sound("scoop.wav", 0.6);
                    if let Some(slot) = self.slots[side] {
                        let _ = slot;
                        self.call_at(ctx, side, "Snowballs ready!", cream(), two, -120.0);
                    }
                }
                Ev::Refill { side } => {
                    out.sound("pop.wav", 0.4);
                    let _ = side;
                }
                Ev::Empty { side } => {
                    if self.slots[side].is_some() && t - self.empty_said[side] > 5.0 {
                        self.empty_said[side] = t;
                        self.call_at(ctx, side, "Scoop up some snow!", cream(), two, -120.0);
                    }
                }
            }
        }
        self.draw(ctx, w, dt, two);
        self.sim.done()
    }

    fn call(&mut self, ctx: &mut Ctx, side: usize, text: &str, color: Color, two: bool) {
        self.call_at(ctx, side, text, color, two, 140.0);
    }

    fn call_at(&mut self, ctx: &mut Ctx, side: usize, text: &str, color: Color, two: bool, y: f32) {
        let x = half_centre(ctx.field(), side, two);
        self.calls.pop(
            ctx,
            text,
            Vec2::new(x, y),
            color,
            if two { 0.85 } else { 1.0 },
            1.4,
        );
    }

    fn draw(&mut self, ctx: &mut Ctx, w: &mut World, dt: f32, two: bool) {
        let t = self.sim.t;
        let field = ctx.field();
        // Snowballs in flight.
        for (k, n) in self.balls.iter().enumerate() {
            match self.sim.balls.get(k) {
                Some(b) => ctx.set_transform3d(
                    *n,
                    Tf3 {
                        pos: b.pos,
                        rot: Quat::from_rotation_x(b.t * 9.0),
                        scale: Vec3::ONE,
                    },
                ),
                None => ctx.set_transform3d(*n, Tf3::at(0.0, -20.0, 0.0)),
            }
        }
        // A snowball in the hand (held in the palm) while there are any,
        // but for a moment after a throw (the thrown one leaves from there);
        // a snow hat after a hit.
        for side in 0..2 {
            self.empty_hand[side] = (self.empty_hand[side] - dt).max(0.0);
            let s = &self.sim.sides[side];
            if let Some(slot) = self.slots[side] {
                if s.balls > 0 && self.empty_hand[side] <= 0.0 {
                    ctx.attach3d_hand(self.held[side], slot, true, HELD_OFFSET);
                    ctx.set_transform3d(
                        self.held[side],
                        Tf3 {
                            pos: Vec3::ZERO,
                            rot: Quat::IDENTITY,
                            scale: Vec3::splat(HELD_SIZE),
                        },
                    );
                } else {
                    ctx.detach3d(self.held[side]);
                    ctx.set_transform3d(self.held[side], Tf3::at(0.0, -20.0, 0.0));
                }
                if s.snow_hat > 0.0 {
                    ctx.attach3d(
                        self.hats[side],
                        slot,
                        op::JOINT_HEAD,
                        Vec3::new(0.0, 0.14, 0.0),
                        false,
                    );
                    let k = (s.snow_hat / 2.6).min(1.0);
                    ctx.set_transform3d(
                        self.hats[side],
                        Tf3 {
                            pos: Vec3::ZERO,
                            rot: Quat::IDENTITY,
                            scale: Vec3::new(0.16, 0.09, 0.16) * (0.4 + 0.6 * k),
                        },
                    );
                } else {
                    ctx.detach3d(self.hats[side]);
                    ctx.set_transform3d(self.hats[side], Tf3::at(0.0, -20.0, 0.0));
                }
                // The aim mark at the other fort.
                let tx = s.target(side);
                ctx.set_transform3d(
                    self.aims[side],
                    Tf3 {
                        pos: Vec3::new(
                            tx,
                            1.05,
                            stand_z(1 - side) + if side == 0 { 0.6 } else { -0.6 },
                        ),
                        rot: if side == 0 {
                            Quat::IDENTITY
                        } else {
                            Quat::from_rotation_y(PI)
                        },
                        scale: Vec3::ONE,
                    },
                );
            } else {
                ctx.set_transform3d(self.aims[side], Tf3::at(0.0, -20.0, 0.0));
            }
        }
        if self.sim.ai.is_some() {
            let s = &self.sim.sides[1];
            self.penguin
                .pose(ctx, s.x, s.ducking, s.snow_hat > 0.0, t, dt);
        }
        ctx.set_visible(self.penguin.root, self.sim.ai.is_some());
        // The words: each side's snowballs, its hits (small), the time.
        for side in 0..2 {
            let here = self.slots[side].is_some() || (side == 1 && self.sim.ai.is_some() && false);
            let s = &self.sim.sides[side];
            let cx = half_centre(field, side, two);
            let top = field.y * 0.5;
            if self.shown.0[side] != s.balls || !here {
                self.shown.0[side] = if here { s.balls } else { 99 };
                for (k, n) in self.ammo[side].iter().enumerate() {
                    let shown = here && (k as u32) < s.balls;
                    let x = cx - 330.0 * if two { 0.6 } else { 1.0 } + k as f32 * 44.0;
                    ctx.set_transform(
                        *n,
                        Tf::at(x, if shown { -top + 70.0 } else { -3000.0 }, z::HUD),
                    );
                }
            }
            // No count per side (positive only: nothing that compares
            // players); one shared count of snow hats under the clock.
            let flurry = side == 1 && self.sim.ai.is_some();
            self.shown.2[side] = if here || flurry { s.hits } else { 0 };
            // A gentle prompt when there are none.
            let want = if here && s.balls == 0 {
                "Scoop for snowballs!"
            } else {
                ""
            };
            if self.prompt_text[side] != want {
                self.prompt_text[side] = want.to_string();
                ctx.set_text(self.prompt[side], want);
                ctx.set_transform(self.prompt[side], Tf::at(cx, -top + 150.0, z::HUD));
            }
        }
        let together = self.shown.2[0] + self.shown.2[1];
        if self.shared_shown != Some(together) {
            self.shared_shown = Some(together);
            ctx.set_text(self.scores[0], &score_text(together));
            ctx.set_transform(self.scores[0], Tf::at(0.0, field.y * 0.5 - 115.0, z::HUD));
            ctx.set_transform(self.scores[1], Tf::at(0.0, -3000.0, z::HUD));
        }
        let secs = self.sim.left().ceil() as u32;
        if self.shown.1 != secs {
            self.shown.1 = secs;
            ctx.set_text(self.clock, &format!("{}:{:02}", secs / 60, secs % 60));
            ctx.set_transform(self.clock, Tf::at(0.0, field.y * 0.5 - 60.0, z::HUD));
        }
        self.calls.update(ctx, dt);
        let _ = w;
    }

    /// The end: "Snow champions!" over both; the score a small detail.
    pub fn summary(&self) -> (String, String) {
        (
            END.to_string(),
            end_detail(self.sim.sides[0].hits + self.sim.sides[1].hits),
        )
    }

    /// Celebrating at the end: Flurry hops and flaps.
    pub fn celebrate(&mut self, ctx: &mut Ctx, w: &mut World, t: f32, dt: f32) {
        if self.sim.ai.is_some() {
            self.penguin.joy = 0.5;
            if (t * 2.0).fract() < dt * 2.0 {
                self.penguin.hop = 0.5;
            }
            let s = &self.sim.sides[1];
            self.penguin.pose(ctx, s.x, false, false, t, dt);
        }
        if (t * 1.5).fract() < dt * 1.5 {
            let x = (t * 3.7).sin() * 2.0;
            w.sparks.burst(
                in_square(Vec3::new(x, 2.2, CENTRE_Z + (t * 1.3).cos() * 4.0)),
                10,
                2.0,
                0.06,
                1.0,
                (t * 100.0) as u32,
            );
        }
        self.calls.update(ctx, dt);
    }
}

fn hats(n: u32) -> String {
    if n == 1 {
        "1 snow hat".to_string()
    } else {
        format!("{n} snow hats")
    }
}

/// The live count, shared by everyone in the fight (never per side, so
/// nothing compares players): nothing until the first hit, never a zero.
pub fn score_text(together: u32) -> String {
    if together == 0 {
        String::new()
    } else {
        format!("{} together!", hats(together))
    }
}

/// The end card's small detail under "Snow champions!": the shared count
/// (never a scoreline), or nothing.
pub fn end_detail(together: u32) -> String {
    if together == 0 {
        String::new()
    } else {
        format!("{} handed out all together!", hats(together))
    }
}

/// Where a body stands across the picture (-0.5..0.5), as the engine
/// reads it for the avatar's follow.
pub fn hip_x(b: &dadtainment_sdk::Body, field: Vec2) -> f32 {
    use dadtainment_sdk::landmark as lm;
    let (l, r) = (b.joint_raw(lm::LEFT_HIP).0, b.joint_raw(lm::RIGHT_HIP).0);
    let (ls, rs) = (
        b.joint_raw(lm::LEFT_SHOULDER).0,
        b.joint_raw(lm::RIGHT_SHOULDER).0,
    );
    let x = if b.joint(lm::LEFT_HIP).is_some() && b.joint(lm::RIGHT_HIP).is_some() {
        (l.x + r.x) * 0.5
    } else {
        (ls.x + rs.x) * 0.5
    };
    (x / field.x.max(1.0)).clamp(-0.6, 0.6)
}

/// A side's camera: low behind them, over their fort, looking across at
/// the other fort; it drifts a little with them along the fort.
pub fn side_camera(side: usize, x: f32) -> dadtainment_sdk::scene3d::Camera3 {
    let d = if side == 0 { 1.0 } else { -1.0 };
    let x = x * 0.35;
    let mut c = cam(
        in_square(Vec3::new(x, 2.3, stand_z(side) + d * 3.6)),
        in_square(Vec3::new(x * 0.4, 1.3, fort_z(1 - side))),
        46.0,
    );
    c.layers = 1 | aim_layer(side);
    c
}

/// A side's own render layer (its aim mark shows only in its camera).
pub fn aim_layer(side: usize) -> u32 {
    1 << (2 + side)
}

/// A soft ring (faces +Z) in a colour, for the aim.
fn aim_ring(c: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = 28;
    for i in 0..=n {
        let a = i as f32 / n as f32 * TAU;
        for (r, alpha) in [(0.32, 0.0), (0.4, 0.9), (0.48, 0.0)] {
            m.vertex(
                Vec3::new(a.cos() * r, a.sin() * r, 0.0),
                Vec3::Z,
                Some(Vec2::ZERO),
                Some(c.with_alpha(alpha)),
            );
        }
    }
    for i in 0..n {
        for j in 0..2 {
            let a = i * 3 + j;
            let b = (i + 1) * 3 + j;
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    fix(m, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    /// One whole round: a bot (or two) against Flurry or each other.
    fn round(solo: bool, styles: [Style; 2], seed: u64) -> Sim {
        let mut sim = Sim::new(solo, seed);
        let mut bots = [
            Bot::new(styles[0], seed * 7 + 1),
            Bot::new(styles[1], seed * 13 + 5),
        ];
        while !sim.done() {
            let a = bots[0].play(&sim, 0, DT);
            let b = if solo {
                None
            } else {
                Some(bots[1].play(&sim, 1, DT))
            };
            sim.step(DT, [Some(a), b]);
            assert!(sim.t < ROUND_SECS + 10.0);
        }
        sim
    }

    fn win_share(style: Style, rounds: u64) -> (f32, f32) {
        let mut wins = 0.0;
        let mut lead = 0.0f32;
        for seed in 0..rounds {
            let s = round(true, [style, style], seed + 100);
            let (p, a) = (s.sides[0].hits, s.sides[1].hits);
            wins += if p > a {
                1.0
            } else if p == a {
                0.5
            } else {
                0.0
            };
            lead = lead.max(a as f32 - p as f32);
        }
        (wins / rounds as f32, lead)
    }

    #[test]
    fn a_round_speaks_only_a_handful_of_lines_well_apart() {
        use crate::common::{Line, Talk, Weight, talk_check};
        for (solo, seed) in [(true, 3), (true, 11), (false, 5), (false, 21)] {
            let mut sim = Sim::new(solo, seed);
            let mut bots = [
                Bot::new(Style::SMALL_CHILD, seed * 7 + 1),
                Bot::new(Style::CHILD, seed * 13 + 5),
            ];
            let mut talk = Talk::default();
            let mut spoken = Vec::new();
            let must = |text: &str| {
                Some(Line {
                    text: text.into(),
                    bright: false,
                    weight: Weight::Must,
                })
            };
            spoken.extend(talk.offer(0.0, must("Throw snowballs!")).map(|l| (0.0, l)));
            while !sim.done() {
                let a = bots[0].play(&sim, 0, DT);
                let b = if solo {
                    None
                } else {
                    Some(bots[1].play(&sim, 1, DT))
                };
                sim.step(DT, [Some(a), b]);
                spoken.extend(
                    talk.offer(sim.t, speech(&sim, [true, !solo]))
                        .map(|l| (sim.t, l)),
                );
            }
            let end = sim.t + 0.5;
            spoken.extend(talk.offer(end, must(END)).map(|l| (end, l)));
            let mut t = end;
            while talk_waiting(&mut talk, &mut t, &mut spoken) {}
            println!(
                "{}: {:?}",
                if solo { "solo" } else { "two" },
                spoken
                    .iter()
                    .map(|s| (s.0 as u32, s.1.text.as_str()))
                    .collect::<Vec<_>>()
            );
            talk_check::check(&spoken, 7);
            assert_eq!(
                spoken.last().map(|s| s.1.text.as_str()),
                Some(END),
                "the finish is said"
            );
        }
    }

    /// Lets a waiting line through (a few seconds more); true while one waits.
    fn talk_waiting(
        talk: &mut crate::common::Talk,
        t: &mut f32,
        spoken: &mut Vec<(f32, crate::common::Line)>,
    ) -> bool {
        for _ in 0..300 {
            *t += DT;
            if let Some(l) = talk.offer(*t, None) {
                spoken.push((*t, l));
                return true;
            }
        }
        false
    }

    #[test]
    fn a_small_child_wins_about_half() {
        let (share, lead) = win_share(Style::SMALL_CHILD, 160);
        println!(
            "small child wins {:.0}% (Flurry's biggest lead {lead})",
            share * 100.0
        );
        assert!((0.38..=0.65).contains(&share), "{share}");
        assert!(lead <= 5.0, "Flurry never runs away with it: {lead}");
    }

    #[test]
    fn older_children_and_grown_ups_still_get_a_close_game() {
        for (name, st) in [("child", Style::CHILD), ("big kid", Style::BIG_KID)] {
            let (share, lead) = win_share(st, 80);
            println!(
                "{name} wins {:.0}% (Flurry's biggest lead {lead})",
                share * 100.0
            );
            assert!((0.35..=0.8).contains(&share), "{name}: {share}");
        }
    }

    #[test]
    fn a_round_lasts_two_and_a_half_minutes_with_one_or_two() {
        for solo in [true, false] {
            let s = round(solo, [Style::CHILD, Style::CHILD], 3);
            assert!(s.t >= ROUND_SECS && s.t < ROUND_SECS + 4.0, "{}", s.t);
            assert!(
                s.sides[0].throws > 20 && s.sides[1].throws > 20,
                "{:?}",
                (s.sides[0].throws, s.sides[1].throws)
            );
            assert!(s.sides[0].hits > 3 && s.sides[1].hits > 3);
        }
    }

    #[test]
    fn nobody_is_ever_stuck_without_snowballs() {
        // A child who never scoops still throws all round.
        let s = round(true, [Style::SMALL_CHILD, Style::SMALL_CHILD], 9);
        assert!(s.sides[0].throws >= 20, "{}", s.sides[0].throws);
    }

    #[test]
    fn a_duck_lets_it_sail_over_and_standing_gets_a_snow_hat() {
        for duck in [false, true] {
            let mut sim = Sim::new(false, 1);
            let aim = SideIn {
                throw: Some(0.7),
                ..SideIn::default()
            };
            sim.step(DT, [Some(aim), Some(SideIn::default())]);
            let mut hit = false;
            let mut dodged = false;
            for _ in 0..90 {
                sim.step(
                    DT,
                    [
                        Some(SideIn::default()),
                        Some(SideIn {
                            crouch: duck,
                            ..SideIn::default()
                        }),
                    ],
                );
                hit |= sim
                    .events
                    .iter()
                    .any(|e| matches!(e, Ev::Hit { on: 1, .. }));
                dodged |= sim
                    .events
                    .iter()
                    .any(|e| matches!(e, Ev::Dodge { side: 1, .. }));
            }
            assert_eq!(hit, !duck);
            assert_eq!(dodged, duck);
            assert_eq!(
                sim.sides[1].snow_hat > 0.0,
                !duck && sim.sides[1].snow_hat > 0.0
            );
        }
    }

    #[test]
    fn the_aim_is_held_through_the_wind_up() {
        let mut sim = Sim::new(false, 1);
        // Aim right for a second, then wind up while the pitch twists the
        // torso left: the throw still goes right.
        for _ in 0..30 {
            sim.step(
                DT,
                [
                    Some(SideIn {
                        turn: 0.8,
                        ..SideIn::default()
                    }),
                    None,
                ],
            );
        }
        for _ in 0..8 {
            sim.step(
                DT,
                [
                    Some(SideIn {
                        turn: -0.6,
                        winding: true,
                        ..SideIn::default()
                    }),
                    None,
                ],
            );
        }
        sim.step(
            DT,
            [
                Some(SideIn {
                    turn: -0.6,
                    throw: Some(0.8),
                    ..SideIn::default()
                }),
                None,
            ],
        );
        let b = sim.balls.last().unwrap();
        assert!(b.end.x > 1.0, "{}", b.end.x);
    }

    #[test]
    fn the_turn_aims_each_side_to_its_own_screen_right() {
        for side in 0..2 {
            let mut sim = Sim::new(false, 1);
            let mut ins = [None, None];
            ins[side] = Some(SideIn {
                turn: 1.0,
                ..SideIn::default()
            });
            for _ in 0..5 {
                sim.step(DT, ins);
            }
            ins[side] = Some(SideIn {
                turn: 1.0,
                throw: Some(0.8),
                ..SideIn::default()
            });
            sim.step(DT, ins);
            let b = sim.balls.last().unwrap();
            assert!(b.end.x * RIGHT[side] > 1.0, "side {side}: {}", b.end.x);
        }
    }

    #[test]
    fn the_scores_never_show_a_zero() {
        assert_eq!(end_detail(0), "");
        assert_eq!(end_detail(1), "1 snow hat handed out all together!");
        assert_eq!(end_detail(5), "5 snow hats handed out all together!");
        assert_eq!(score_text(0), "");
        assert_eq!(score_text(4), "4 snow hats together!");
        // Shared, never a scoreline: no player or Flurry named in a count.
        for n in 0..9 {
            for d in [end_detail(n), score_text(n)] {
                assert!(
                    !d.split(|c: char| !c.is_ascii_digit()).any(|w| w == "0"),
                    "{d}"
                );
                assert!(
                    ["Red", "Blue", "Green", "Purple", "Flurry", ","]
                        .iter()
                        .all(|w| !d.contains(w)),
                    "{d}"
                );
            }
        }
    }

    #[test]
    fn every_word_is_kind() {
        let banned = [
            "miss", "lose", "lost", "fail", "wrong", "ouch", "hurt", "loser", "beat", "defeat",
            "out!",
        ];
        for w in GREAT
            .iter()
            .chain(HAT.iter())
            .chain(DODGE.iter())
            .chain(FLURRY_HIT.iter())
            .chain(
                [
                    END,
                    "Scoop up some snow!",
                    "Snowballs ready!",
                    "Scoop for snowballs!",
                ]
                .iter(),
            )
        {
            let l = w.to_lowercase();
            assert!(banned.iter().all(|b| !l.contains(b)), "{w}");
        }
    }
}
