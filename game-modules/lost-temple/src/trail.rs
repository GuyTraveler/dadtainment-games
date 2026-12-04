//! The trail's rules: at your own pace, together or apart.
//!
//! - **At your pace.** A party moves only while someone in it marches or
//!   jogs on the spot. Stand still and the world waits: nothing is timed,
//!   no danger comes to you.
//! - **Dangers wait for you.** Each one is a hold point (course.rs): the
//!   path stops you at it, the danger shows itself (eyes glow, the floor
//!   cracks, a rumble and a shadow), and then you act. Do it (duck, jump,
//!   step aside) and you're through. Miss it and it's a **close call** (a
//!   stumble, a dust puff) and just that moment plays again, slower: every
//!   danger after a close call gives more time. The third time it lets you
//!   through anyway. Nothing fails.
//! - **The fork.** Turn your body to look down a way (peeking) and march to
//!   take it. Together, the family's turns choose (one person turning while
//!   the other faces the TV: the turned one leads). Two players turning
//!   different ways split up: each takes their own way, and from then on
//!   each moves on their own (the screen splits, lib.rs).
//! - **Meeting again.** Two parties on the same path within a couple of
//!   metres become one again. The cart and the seal wait for everyone (a
//!   gathering point); after a while, someone still far behind catches up.
//! - **Set pieces** (vine, zip-line, climb) wait for hands, and help after
//!   a while; the raft moves while you paddle, the cart while you march;
//!   the chase (the Pot Tumble, the snowball) always stays behind you.
//!
//! The game seats one or two (lib.rs `MAX_PLAYERS`). The rules here take
//! any number (more than two: one party, the turns averaged); only two
//! players ever split.

use crate::course::{Course, Event, Kind, Lane, TRACK_X, relic_x};
use crate::gesture::{COMFORT, Pose, Reader, ema};
use crate::puzzle::{self, Puzzle};

/// Walking at the comfortable march (m/s); a little more for marching
/// harder.
pub const WALK: f32 = 3.2;
/// The chase: everyone moves this much quicker with the chase behind.
const CHASE_BOOST: f32 = 1.3;
/// The raft while paddling (marching moves it at half), the cart while
/// pumping (marching).
pub const RAFT_SPEED: f32 = 3.6;
pub const TROLLEY_SPEED: f32 = 6.0;
const ZIP_SPEED: f32 = 7.0;
/// Through a danger once it's done (a glide past it).
const THROUGH_SPEED: f32 = 3.5;
/// Stop this far short of a danger, and of the seal.
pub const HOLD: f32 = 1.6;
pub const SEAL_STOP: f32 = 4.0;
/// A danger: it shows itself for OPEN seconds before it can be met, then
/// waits READY (plus the party's ease) for the action; a close call adds
/// EASE_STEP to every danger after, up to EASE_MAX. After MAX_TRIES close
/// calls the danger lets them through.
pub const OPEN: f32 = 0.5;
pub const READY: f32 = 2.2;
const EASE_STEP: f32 = 1.0;
pub const EASE_MAX: f32 = 2.5;
const MAX_TRIES: u32 = 2;
/// A close call's stumble before the moment plays again.
const STUMBLE: f32 = 1.0;
/// The fork: a look round first; a choice held this long sets off; the
/// footprints show after HINT_AFTER, the guide light leads after
/// GUIDE_AFTER.
const LOOK: f32 = 0.8;
const VOTE_HOLD: f32 = 0.7;
pub const HINT_AFTER: f32 = 5.0;
const GUIDE_AFTER: f32 = 9.0;
/// A turn this big picks a side.
const TURN_PICK: f32 = 0.3;
/// Set pieces: help comes after this long; the swing; the climb.
pub const SET_HELP: f32 = 10.0;
const SWING_SECS: f32 = 2.2;
const CLIMB_SELF: f32 = 0.35;
const CLIMB_ARMS: f32 = 1.4;
const OVER_SECS: f32 = 1.0;
/// Parties this close on the same path become one again.
pub const MERGE: f32 = 2.5;
/// A gathering point waits this long before someone far behind catches up.
pub const GATHER_PATIENCE: f32 = 10.0;
/// The chase: the rumble starts this far before it rolls; it rolls this
/// far behind, closing to no nearer than TUMBLE_MIN while they stand.
pub const RUMBLE: f32 = 12.0;
pub const TUMBLE_GAP: f32 = 8.5;
pub const TUMBLE_MIN: f32 = 4.5;
/// The seal's reveal: its carvings wake and light runs between them for
/// SEAL_LEAD, then the door grinds up over DOOR_SECS, and the walk in.
pub const SEAL_LEAD: f32 = 1.4;
pub const DOOR_SECS: f32 = 2.8;
/// The river's surface and the raft's deck; the cart's floor.
pub const WATER_Y: f32 = -0.55;
const DECK: f32 = 0.18;
const TROLLEY_FLOOR: f32 = 0.45;
/// The rope bridge sags this much at its middle.
const BRIDGE_SAG: f32 = 0.6;
/// A secret answers a torch lifted within this far of it.
const SECRET_REACH: f32 = 5.0;
pub const SECRET_RELICS: u32 = 3;

/// What a player did this frame (from their pose, or a bot).
#[derive(Clone, Copy, Debug, Default)]
pub struct Intent {
    pub drive: f32,
    pub moving: bool,
    pub jump: bool,
    pub duck: bool,
    /// A step or a lean: -1 (left) .. 1 (right).
    pub side: f32,
    pub arms_up: bool,
    pub climb: f32,
    pub torch: bool,
    pub paddle: f32,
    /// Their bodily turn (Turning: -1 left .. 1 right).
    pub turn: f32,
    pub pose: Option<Pose>,
}

impl Intent {
    pub fn read(r: &Reader, turn: f32) -> Intent {
        Intent {
            drive: r.drive,
            moving: r.moving,
            jump: r.jump,
            duck: r.duck,
            side: r.side,
            arms_up: r.arms_up,
            climb: r.climb,
            torch: r.torch,
            paddle: r.paddle,
            turn,
            pose: r.pose(),
        }
    }
}

/// One player on the trail.
#[derive(Clone, Debug)]
pub struct Walker {
    pub slot: usize,
    /// Across: their place in the party, and a step aside (metres).
    pub off: f32,
    pub x: f32,
    /// Up: a leap, a swing, a climb.
    pub y: f32,
    pub stumble: f32,
    pub duck: bool,
    pub arms_up: bool,
    pub torch: bool,
}

impl Walker {
    fn new(slot: usize) -> Walker {
        Walker {
            slot,
            off: 0.0,
            x: 0.0,
            y: 0.0,
            stumble: 0.0,
            duck: false,
            arms_up: false,
            torch: false,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Act {
    Walk,
    /// At a danger: how long, the close calls so far, who has acted.
    Hazard {
        k: usize,
        t: f32,
        tries: u32,
        acted: [bool; 4],
    },
    /// Past it: the glide through.
    Through {
        k: usize,
    },
    /// At the fork: how long, the way chosen and how long it's held, and
    /// how long two players have pointed different ways.
    Choose {
        k: usize,
        t: f32,
        pick: Option<Lane>,
        held: f32,
        apart: f32,
    },
    Vine {
        k: usize,
        t: f32,
        swing: Option<f32>,
    },
    Zip {
        k: usize,
        t: f32,
        ride: bool,
    },
    Climb {
        k: usize,
        h: f32,
        over: Option<f32>,
    },
    /// Waiting at a gathering point for the rest of the family.
    Gather {
        k: usize,
        t: f32,
    },
    Seal {
        k: usize,
        puzzle: Puzzle,
    },
    /// Through the door.
    Open {
        t: f32,
    },
}

#[derive(Clone, Debug)]
pub struct Party {
    pub walkers: Vec<Walker>,
    pub s: f32,
    pub lane: Lane,
    pub speed: f32,
    pub act: Act,
    /// More time at every danger (after a close call).
    pub ease: f32,
    pub met: Vec<bool>,
    /// The party's turn (for peeking), smoothed.
    pub turn: f32,
    /// Seconds nobody has marched.
    pub idle: f32,
    /// The cart's track at each switch (-1, 1; 0 not yet), and the track
    /// it is on now (smoothed).
    pub picks: Vec<f32>,
    pub track: f32,
    /// The chase behind them (metres), while it follows.
    pub tumble: Option<f32>,
    /// The guide light has led at the fork.
    led: bool,
}

impl Party {
    fn new(slots: &[usize], events: usize) -> Party {
        let mut p = Party {
            walkers: slots.iter().map(|&s| Walker::new(s)).collect(),
            s: 0.0,
            lane: Lane::Main,
            speed: 0.0,
            act: Act::Walk,
            ease: 0.0,
            met: vec![false; events],
            turn: 0.0,
            idle: 0.0,
            picks: vec![0.0; events],
            track: 0.0,
            tumble: None,
            led: false,
        };
        p.lay_out();
        p
    }

    /// Everyone's place across the party.
    fn lay_out(&mut self) {
        self.walkers.sort_by_key(|w| w.slot);
        let places = lanes(self.walkers.len());
        for (w, x) in self.walkers.iter_mut().zip(places) {
            w.off = x * 0.75;
        }
    }

    pub fn slots(&self) -> Vec<usize> {
        self.walkers.iter().map(|w| w.slot).collect()
    }

    /// Settled where they are: walking, or waiting to be joined.
    fn settled(&self) -> bool {
        matches!(self.act, Act::Walk | Act::Gather { .. })
    }
}

/// Something worth a sound, a word or a sparkle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// A danger shows itself (the hold point reached, or played again).
    Warn(usize),
    /// It goes: the darts, the log, the rock, the floor.
    Fired(usize),
    Passed(usize, usize),
    CloseCall(usize, usize),
    /// Let through after close calls.
    Phew(usize),
    Relic(usize, usize, u32),
    SecretFound(usize),
    ForkReached,
    Chose(Lane),
    GuideLeads,
    /// Two players took different ways.
    Split,
    Merged,
    /// Someone far behind brought up to a gathering point.
    CaughtUp(usize),
    Waiting,
    Grabbed,
    Helped,
    Landed,
    ZipStart,
    ZipEnd,
    ClimbTop,
    BridgeOn,
    Crack,
    RaftOn,
    RaftOff,
    TrolleyOn,
    TrolleyOff,
    TrackPicked(f32),
    Rumble,
    TumbleStarts,
    TumbleEnds,
    Puzzle(puzzle::Cue),
    /// The seal solved: its reveal begins.
    SealOpen,
    /// Its door starts grinding up.
    SealRising,
}

/// How a danger looks now (world.rs): its warning 0..1, and seconds since
/// it went (negative: not yet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fx {
    pub warn: f32,
    pub fired: f32,
}

pub struct Trail {
    pub course: Course,
    pub parties: Vec<Party>,
    /// Each event's relics caught (bit j), shared.
    pub taken: Vec<u64>,
    pub revealed: Vec<bool>,
    pub relics: u32,
    pub finds: u32,
    pub fx: Vec<Fx>,
    pub clock: f32,
}

/// Places across for `n` players (a lone one in the middle).
pub fn lanes(n: usize) -> Vec<f32> {
    let gap = if n <= 2 { 2.0 } else { 1.7 };
    (0..n)
        .map(|i| (i as f32 - (n as f32 - 1.0) * 0.5) * gap)
        .collect()
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where the trail stops a party for an event (None: walked through).
fn stop_at(e: &Event) -> Option<f32> {
    match e.kind {
        _ if e.is_hazard() => Some(e.s - HOLD),
        Kind::Fork { .. }
        | Kind::Vine { .. }
        | Kind::Zip { .. }
        | Kind::Climb { .. }
        | Kind::Trolley { .. } => Some(e.s),
        Kind::Seal(_) => Some(e.s - SEAL_STOP),
        _ => None,
    }
}

/// The action that meets a danger.
fn meets(kind: Kind, i: &Intent) -> bool {
    match kind {
        Kind::Pit => i.jump,
        Kind::Gust | Kind::Swing => i.duck,
        Kind::Rock { side } => i.side * side < -0.35,
        _ => true,
    }
}

impl Trail {
    pub fn new(course: Course, slots: &[usize]) -> Trail {
        let n = course.events.len();
        let party = Party::new(if slots.is_empty() { &[0] } else { slots }, n);
        Trail {
            course,
            parties: vec![party],
            taken: vec![0; n],
            revealed: vec![false; n],
            relics: 0,
            finds: 0,
            fx: vec![
                Fx {
                    warn: 0.0,
                    fired: -1.0
                };
                n
            ],
            clock: 0.0,
        }
    }

    /// Everyone playing.
    pub fn players(&self) -> usize {
        self.parties.iter().map(|p| p.walkers.len()).sum()
    }

    /// Start further along (screenshots and tests): everything before is
    /// behind them.
    pub fn start_at(&mut self, s: f32) {
        let ev = self.course.events.clone();
        for p in &mut self.parties {
            p.s = s;
            for (k, e) in ev.iter().enumerate() {
                p.met[k] = e.s + e.len() < s + 0.5 || stop_at(e).is_some_and(|x| x < s);
            }
            if s > self.course.fork.0 && s < self.course.fork.1 {
                p.lane = Lane::Left;
            }
        }
    }

    pub fn done(&self) -> bool {
        self.parties.len() == 1
            && matches!(self.parties[0].act, Act::Open { t } if t > SEAL_LEAD + DOOR_SECS + 1.2)
    }

    /// The door's rise 0..1 (the party at the seal).
    pub fn door_open(&self) -> f32 {
        self.parties
            .iter()
            .find_map(|p| {
                if let Act::Open { t } = p.act {
                    Some(((t - SEAL_LEAD) / DOOR_SECS).clamp(0.0, 1.0))
                } else {
                    None
                }
            })
            .unwrap_or(0.0)
    }

    /// Seconds since the seal was solved (its reveal), if it has been.
    pub fn seal_reveal(&self) -> Option<f32> {
        self.parties.iter().find_map(|p| {
            if let Act::Open { t } = p.act {
                Some(t)
            } else {
                None
            }
        })
    }

    /// The path's height at s on a lane (a bridge sags; the river and the
    /// cart are lower and higher).
    pub fn path_y(&self, lane: Lane, s: f32) -> f32 {
        path_y(&self.course, lane, s)
    }

    /// Where a walker's feet are (x across, y up, z = -s).
    pub fn feet(&self, p: &Party, w: &Walker) -> [f32; 3] {
        let c = &self.course;
        let squeeze = 1.0 - 0.45 * c.fork_open(p.s);
        let ride = self.riding(p);
        let mut y = path_y(c, p.lane, p.s) + w.y;
        let mut off = w.off * squeeze;
        match ride {
            Some(Kind::Raft { .. }) => {
                y = WATER_Y + DECK + w.y;
                off *= 0.7;
            }
            Some(Kind::Trolley { .. }) => {
                y += TROLLEY_FLOOR;
                off *= 0.5;
            }
            _ => {}
        }
        [
            c.lane_x(p.lane, p.s) + p.track * TRACK_X + off + w.x,
            y,
            -p.s,
        ]
    }

    /// The raft or the cart the party is riding.
    pub fn riding(&self, p: &Party) -> Option<Kind> {
        self.course
            .events
            .iter()
            .find(|e| {
                matches!(e.kind, Kind::Raft { .. } | Kind::Trolley { .. })
                    && e.lane.meets(p.lane)
                    && p.s >= e.s
                    && p.s <= e.s + e.len()
            })
            .map(|e| e.kind)
    }

    /// The fork's way the footprints show for a party (None: not yet).
    pub fn hint(&self, p: &Party) -> Option<Lane> {
        match p.act {
            Act::Choose { k, t, pick, .. } if t > HINT_AFTER && pick.is_none() => {
                match self.course.events[k].kind {
                    Kind::Fork { hint, .. } => Some(hint),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Someone joined or left: at once. Those still here keep their place;
    /// a newcomer joins the party furthest on. Only two players ever split:
    /// any other count is one party (at the furthest on).
    pub fn set_slots(&mut self, slots: &[usize]) {
        if slots.is_empty() {
            return;
        }
        let mut have: Vec<usize> = self.parties.iter().flat_map(|p| p.slots()).collect();
        have.sort_unstable();
        if have == slots {
            return;
        }
        for p in &mut self.parties {
            p.walkers.retain(|w| slots.contains(&w.slot));
        }
        self.parties.retain(|p| !p.walkers.is_empty());
        if self.parties.is_empty() {
            let mut p = Party::new(slots, self.course.events.len());
            p.s = 0.0;
            self.parties.push(p);
        }
        let lead = (0..self.parties.len())
            .max_by(|&a, &b| self.parties[a].s.total_cmp(&self.parties[b].s))
            .unwrap_or(0);
        for &s in slots {
            if !self
                .parties
                .iter()
                .any(|p| p.walkers.iter().any(|w| w.slot == s))
            {
                self.parties[lead].walkers.push(Walker::new(s));
            }
        }
        if slots.len() != 2 {
            while self.parties.len() > 1 {
                let lead = (0..self.parties.len())
                    .max_by(|&a, &b| self.parties[a].s.total_cmp(&self.parties[b].s))
                    .unwrap_or(0);
                let other = if lead == 0 { 1 } else { 0 };
                let o = self.parties.remove(other);
                let lead = if other < lead { lead - 1 } else { lead };
                absorb(&mut self.parties[lead], o);
            }
        }
        for p in &mut self.parties {
            p.lay_out();
        }
    }

    /// One frame. `intents` by slot.
    pub fn step(&mut self, intents: &[Intent], dt: f32, cues: &mut Vec<Cue>) {
        self.clock += dt;
        let first = cues.len();
        let players = self.players();
        let mut born = Vec::new();
        for pi in 0..self.parties.len() {
            if let Some(new) = self.step_party(pi, intents, players, dt, cues) {
                born.push(new);
            }
        }
        if !born.is_empty() {
            self.parties.extend(born);
            cues.push(Cue::Split);
        }
        self.merge(cues);
        self.update_fx(dt);
        // A danger that went this frame plays its going (the gust blows,
        // the log swings through, the floor drops, the rock lands): its
        // clock starts. (Before 2026-11-28 nothing started it, so on screen
        // every danger only ever showed its warning.)
        for c in &cues[first..] {
            if let Cue::Fired(k) = *c {
                self.fx[k].fired = 0.0;
            }
        }
    }

    /// Parties together again: on the same path, close, and settled.
    fn merge(&mut self, cues: &mut Vec<Cue>) {
        if self.parties.len() < 2 {
            return;
        }
        let (a, b) = (&self.parties[0], &self.parties[1]);
        let same_path = a.lane == b.lane
            || (a.lane == Lane::Main || b.lane == Lane::Main)
                && self.course.fork_open(a.s.max(b.s)) == 0.0;
        let close = (a.s - b.s).abs() < MERGE;
        let mut caught = None;
        // A gathering point's patience: someone far behind, walking, is
        // brought up.
        for (g, o) in [(0, 1), (1, 0)] {
            if let Act::Gather { t, .. } = self.parties[g].act {
                if t > GATHER_PATIENCE
                    && matches!(self.parties[o].act, Act::Walk | Act::Choose { .. })
                {
                    caught = Some((g, o));
                }
            }
        }
        if (same_path && close && a.settled() && b.settled()) || caught.is_some() {
            if let Some((_, o)) = caught {
                for w in &self.parties[o].walkers {
                    cues.push(Cue::CaughtUp(w.slot));
                }
            }
            let lead = if let Some((g, _)) = caught {
                g
            } else if a.s >= b.s {
                0
            } else {
                1
            };
            let other = self.parties.remove(1 - lead);
            absorb(&mut self.parties[0], other);
            cues.push(Cue::Merged);
        }
    }

    fn update_fx(&mut self, dt: f32) {
        let mut want: Vec<Option<Fx>> = vec![None; self.fx.len()];
        for p in &self.parties {
            for (k, e) in self.course.events.iter().enumerate() {
                if !e.is_hazard() || !e.lane.meets(p.lane) {
                    continue;
                }
                let f = match p.act {
                    Act::Hazard { k: hk, t, .. } if hk == k => Some(Fx {
                        warn: (0.3 + 0.7 * (t / (READY + p.ease)).clamp(0.0, 1.0)).max(0.0),
                        fired: -1.0,
                    }),
                    Act::Through { k: hk } if hk == k => None,
                    _ if !p.met[k] => {
                        // Approaching: the first signs (dust, a creak).
                        let d = e.s - HOLD - p.s;
                        (0.0..10.0).contains(&d).then(|| Fx {
                            warn: 0.3 * (1.0 - d / 10.0),
                            fired: -1.0,
                        })
                    }
                    _ => None,
                };
                if let Some(f) = f {
                    want[k] = Some(want[k].map_or(f, |o: Fx| if f.warn > o.warn { f } else { o }));
                }
            }
        }
        for (k, fx) in self.fx.iter_mut().enumerate() {
            if fx.fired >= 0.0 {
                fx.fired += dt;
                if let Some(w) = want[k] {
                    // Played again after a close call.
                    if w.warn < 0.5 && fx.fired > 1.2 {
                        *fx = w;
                    }
                }
            } else if let Some(w) = want[k] {
                *fx = w;
            } else {
                fx.warn = (fx.warn - dt).max(0.0);
            }
        }
    }

    fn step_party(
        &mut self,
        pi: usize,
        intents: &[Intent],
        players: usize,
        dt: f32,
        cues: &mut Vec<Cue>,
    ) -> Option<Party> {
        let course = self.course.clone();
        let ins: Vec<Intent> = self.parties[pi]
            .walkers
            .iter()
            .map(|w| intents.get(w.slot).copied().unwrap_or_default())
            .collect();
        let riding = self.riding(&self.parties[pi]);
        let p = &mut self.parties[pi];
        let n = ins.len().max(1);
        let moving = ins.iter().any(|i| i.moving);
        let pace = ins.iter().map(|i| i.drive).fold(0.0, f32::max);
        let turn = crate::steer::group_turn(&ins.iter().map(|i| i.turn).collect::<Vec<_>>());
        p.turn = ema(p.turn, turn, dt, 0.25);
        p.idle = if moving { 0.0 } else { p.idle + dt };
        let reach = if n == 1 { 0.9 } else { 0.55 };
        for (w, i) in p.walkers.iter_mut().zip(&ins) {
            w.arms_up = i.arms_up;
            w.torch = i.torch;
            w.duck = i.duck;
            w.x = ema(w.x, i.side.clamp(-1.0, 1.0) * reach, dt, 0.25);
            w.stumble = (w.stumble - dt).max(0.0);
        }
        let s0 = p.s;
        let mut born = None;
        match p.act.clone() {
            Act::Walk => {
                let mut target = if moving {
                    WALK * (pace / COMFORT).clamp(0.9, 1.25)
                } else {
                    0.0
                };
                match riding {
                    Some(Kind::Raft { .. }) => {
                        let stroke = ins
                            .iter()
                            .map(|i| i.paddle.max(if i.moving { 0.5 } else { 0.0 }))
                            .fold(0.0, f32::max);
                        target = RAFT_SPEED * stroke;
                    }
                    Some(Kind::Trolley { .. }) => {
                        target = if moving || ins.iter().any(|i| i.paddle > 0.5) {
                            TROLLEY_SPEED
                        } else {
                            0.0
                        }
                    }
                    _ => {}
                }
                if p.tumble.is_some() {
                    target *= CHASE_BOOST;
                }
                p.speed = ema(
                    p.speed,
                    target,
                    dt,
                    if target > p.speed { 0.3 } else { 0.4 },
                );
                let s1 = p.s + p.speed * dt;
                // The next stop on this path.
                let stop = course
                    .events
                    .iter()
                    .enumerate()
                    .filter(|(k, e)| !p.met[*k] && e.lane.meets(p.lane))
                    .filter_map(|(k, e)| stop_at(e).map(|x| (k, x)))
                    .filter(|&(_, x)| x <= s1 + 1e-4 && x >= s0 - 3.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                match stop {
                    Some((k, x)) => {
                        p.s = x.max(s0);
                        p.speed = 0.0;
                        let e = course.events[k];
                        p.act = match e.kind {
                            _ if e.is_hazard() => {
                                cues.push(Cue::Warn(k));
                                Act::Hazard {
                                    k,
                                    t: 0.0,
                                    tries: 0,
                                    acted: [false; 4],
                                }
                            }
                            Kind::Fork { .. } => {
                                cues.push(Cue::ForkReached);
                                Act::Choose {
                                    k,
                                    t: 0.0,
                                    pick: None,
                                    held: 0.0,
                                    apart: 0.0,
                                }
                            }
                            Kind::Vine { .. } => Act::Vine {
                                k,
                                t: 0.0,
                                swing: None,
                            },
                            Kind::Zip { .. } => Act::Zip {
                                k,
                                t: 0.0,
                                ride: false,
                            },
                            Kind::Climb { .. } => Act::Climb {
                                k,
                                h: 0.0,
                                over: None,
                            },
                            Kind::Trolley { .. } | Kind::Seal(_) => {
                                if p.walkers.len() < players {
                                    cues.push(Cue::Waiting);
                                }
                                Act::Gather { k, t: 0.0 }
                            }
                            _ => Act::Walk,
                        };
                    }
                    None => p.s = s1,
                }
            }
            Act::Hazard {
                k,
                t,
                tries,
                mut acted,
            } => {
                let e = course.events[k];
                let t = t + dt;
                if t >= OPEN {
                    for (a, i) in acted.iter_mut().zip(&ins) {
                        *a |= meets(e.kind, i);
                    }
                }
                let all = acted.iter().take(n).all(|&a| a);
                if (t >= OPEN + 0.35 && all) || t >= READY + p.ease {
                    cues.push(Cue::Fired(k));
                    let missed: Vec<usize> = (0..n).filter(|&i| !acted[i]).collect();
                    if !missed.is_empty() && tries < MAX_TRIES {
                        for &i in &missed {
                            cues.push(Cue::CloseCall(p.walkers[i].slot, k));
                            p.walkers[i].stumble = STUMBLE;
                        }
                        p.ease = (p.ease + EASE_STEP).min(EASE_MAX);
                        // Just that moment again, after the stumble.
                        p.act = Act::Hazard {
                            k,
                            t: -STUMBLE,
                            tries: tries + 1,
                            acted: [false; 4],
                        };
                    } else {
                        for i in 0..n {
                            if acted[i] {
                                cues.push(Cue::Passed(p.walkers[i].slot, k));
                            }
                        }
                        if !missed.is_empty() {
                            cues.push(Cue::Phew(k));
                        }
                        p.act = Act::Through { k };
                    }
                } else {
                    if t >= 0.0 && t - dt < 0.0 {
                        cues.push(Cue::Warn(k));
                    }
                    p.act = Act::Hazard { k, t, tries, acted };
                }
            }
            Act::Through { k } => {
                let e = course.events[k];
                let end = e.s + e.len() + 0.6;
                p.s = (p.s + THROUGH_SPEED * dt).min(end);
                let u = ((p.s - (e.s - HOLD)) / (end - (e.s - HOLD))).clamp(0.0, 1.0);
                for w in &mut p.walkers {
                    w.y = if e.kind == Kind::Pit {
                        4.0 * 0.9 * u * (1.0 - u)
                    } else {
                        0.0
                    };
                }
                if p.s >= end {
                    p.met[k] = true;
                    p.act = Act::Walk;
                    p.speed = if moving { WALK } else { 0.0 };
                }
            }
            Act::Choose {
                k,
                t,
                pick,
                held,
                apart,
            } => {
                let t = t + dt;
                let Kind::Fork { hint, .. } = course.events[k].kind else {
                    unreachable!()
                };
                let side = |v: f32| {
                    if v > TURN_PICK {
                        Some(Lane::Right)
                    } else if v < -TURN_PICK {
                        Some(Lane::Left)
                    } else {
                        None
                    }
                };
                let own: Vec<Option<Lane>> = ins.iter().map(|i| side(i.turn)).collect();
                // Two players pointing different ways, held: they split up.
                let differ = players == 2
                    && n == 2
                    && own[0].is_some()
                    && own[1].is_some()
                    && own[0] != own[1];
                let apart = if differ { apart + dt } else { 0.0 };
                if differ && apart >= VOTE_HOLD && t >= LOOK {
                    let w1 = p.walkers.remove(1);
                    let lane0 = own[0].unwrap_or(Lane::Left);
                    let lane1 = own[1].unwrap_or(Lane::Right);
                    p.act = Act::Choose {
                        k,
                        t,
                        pick: Some(lane0),
                        held: VOTE_HOLD,
                        apart: 0.0,
                    };
                    p.lay_out();
                    let mut q = p.clone();
                    q.walkers = vec![w1];
                    q.lay_out();
                    q.act = Act::Choose {
                        k,
                        t,
                        pick: Some(lane1),
                        held: VOTE_HOLD,
                        apart: 0.0,
                    };
                    born = Some(q);
                } else {
                    // Together: everyone choosing agrees, or the one who
                    // chose leads; with three or four, the turns averaged.
                    // (A choice stays until someone turns the other way, so
                    // they can face the TV again to march off.)
                    let mut new = if n <= 2 {
                        let chosen: Vec<Lane> = own.iter().flatten().copied().collect();
                        if !chosen.is_empty() && chosen.iter().all(|&c| c == chosen[0]) {
                            Some(chosen[0])
                        } else {
                            pick
                        }
                    } else {
                        side(turn).or(pick)
                    };
                    if new.is_none() && t > GUIDE_AFTER {
                        new = Some(hint);
                        if !p.led {
                            p.led = true;
                            cues.push(Cue::GuideLeads);
                        }
                    }
                    let held = if new == pick { held + dt } else { 0.0 };
                    match new {
                        Some(lane) if held >= VOTE_HOLD && t >= LOOK && moving => {
                            p.lane = lane;
                            p.met[k] = true;
                            p.act = Act::Walk;
                            cues.push(Cue::Chose(lane));
                        }
                        _ => {
                            p.act = Act::Choose {
                                k,
                                t,
                                pick: new,
                                held,
                                apart,
                            }
                        }
                    }
                }
            }
            Act::Vine { k, t, swing } => {
                let Kind::Vine { gap } = course.events[k].kind else {
                    unreachable!()
                };
                match swing {
                    None => {
                        let t = t + dt;
                        let hands = ins.iter().any(|i| i.arms_up);
                        if hands || t > SET_HELP {
                            cues.push(if hands { Cue::Grabbed } else { Cue::Helped });
                            p.act = Act::Vine {
                                k,
                                t,
                                swing: Some(0.0),
                            };
                        } else {
                            p.act = Act::Vine { k, t, swing: None };
                        }
                    }
                    Some(u) => {
                        let u = (u + dt / SWING_SECS).min(1.0);
                        p.s = course.events[k].s + gap * u;
                        for w in &mut p.walkers {
                            w.y = (u * std::f32::consts::PI).sin() * 1.6;
                        }
                        if u >= 1.0 {
                            cues.push(Cue::Landed);
                            for w in &mut p.walkers {
                                w.y = 0.0;
                            }
                            p.met[k] = true;
                            p.act = Act::Walk;
                        } else {
                            p.act = Act::Vine {
                                k,
                                t,
                                swing: Some(u),
                            };
                        }
                    }
                }
            }
            Act::Zip { k, t, ride } => {
                let e = course.events[k];
                if !ride {
                    let t = t + dt;
                    let hands = ins.iter().any(|i| i.arms_up);
                    if hands || t > SET_HELP {
                        cues.push(if hands { Cue::ZipStart } else { Cue::Helped });
                        p.act = Act::Zip { k, t, ride: true };
                    } else {
                        p.act = Act::Zip { k, t, ride: false };
                    }
                } else {
                    p.s += ZIP_SPEED * dt;
                    let u = ((p.s - e.s) / e.len()).clamp(0.0, 1.0);
                    for w in &mut p.walkers {
                        w.y = zip_hang(u);
                    }
                    if u >= 1.0 {
                        cues.push(Cue::ZipEnd);
                        for w in &mut p.walkers {
                            w.y = 0.0;
                        }
                        p.met[k] = true;
                        p.act = Act::Walk;
                    }
                }
            }
            Act::Climb { k, h, over } => {
                let e = course.events[k];
                let Kind::Climb { height } = e.kind else {
                    unreachable!()
                };
                match over {
                    None => {
                        let climb = ins.iter().map(|i| i.climb).fold(0.0, f32::max);
                        let h = (h + (CLIMB_SELF + CLIMB_ARMS * climb) * dt).min(height);
                        for w in &mut p.walkers {
                            w.y = h;
                        }
                        if h >= height {
                            cues.push(Cue::ClimbTop);
                            p.act = Act::Climb {
                                k,
                                h,
                                over: Some(0.0),
                            };
                        } else {
                            p.act = Act::Climb { k, h, over: None };
                        }
                    }
                    Some(u) => {
                        let u = (u + dt / OVER_SECS).min(1.0);
                        p.s = e.s + e.len() * u;
                        for w in &mut p.walkers {
                            w.y = height * (1.0 - u * u) + 0.5 * (u * std::f32::consts::PI).sin();
                        }
                        if u >= 1.0 {
                            for w in &mut p.walkers {
                                w.y = 0.0;
                            }
                            p.met[k] = true;
                            p.act = Act::Walk;
                        } else {
                            p.act = Act::Climb {
                                k,
                                h,
                                over: Some(u),
                            };
                        }
                    }
                }
            }
            Act::Gather { k, t } => {
                if p.walkers.len() >= players {
                    p.met[k] = matches!(course.events[k].kind, Kind::Trolley { .. });
                    p.act = match course.events[k].kind {
                        Kind::Seal(poses) => Act::Seal {
                            k,
                            puzzle: Puzzle::new(puzzle::Kind::Seal(poses)),
                        },
                        _ => {
                            cues.push(Cue::TrolleyOn);
                            Act::Walk
                        }
                    };
                } else {
                    p.act = Act::Gather { k, t: t + dt };
                }
            }
            Act::Seal { k, mut puzzle } => {
                let inp = puzzle::Input {
                    poses: ins.iter().map(|i| i.pose).collect(),
                    torch: ins.iter().any(|i| i.torch),
                    turns: ins.iter().map(|i| i.turn).collect(),
                };
                let mut pc = Vec::new();
                let solved = puzzle.step(&inp, dt, &mut pc);
                cues.extend(pc.into_iter().map(Cue::Puzzle));
                if solved {
                    cues.push(Cue::SealOpen);
                    p.met[k] = true;
                    p.act = Act::Open { t: 0.0 };
                } else {
                    p.act = Act::Seal { k, puzzle };
                }
            }
            Act::Open { t } => {
                let t1 = t + dt;
                if t < SEAL_LEAD && t1 >= SEAL_LEAD {
                    cues.push(Cue::SealRising);
                }
                let t = t1;
                if t > SEAL_LEAD + DOOR_SECS {
                    p.s += 2.0 * dt;
                }
                p.act = Act::Open { t };
            }
        }

        // Passed on the way (the parts walked through, not stopped at).
        let s1 = p.s;
        let crossed = |x: f32| s0 < x && s1 >= x;
        for (k, e) in course.events.iter().enumerate() {
            if !e.lane.meets(p.lane) {
                continue;
            }
            match e.kind {
                Kind::Raft { len } => {
                    if crossed(e.s) {
                        cues.push(Cue::RaftOn);
                    }
                    if crossed(e.s + len) {
                        cues.push(Cue::RaftOff);
                    }
                }
                Kind::Trolley { len } if crossed(e.s + len) => cues.push(Cue::TrolleyOff),
                Kind::Bridge { len } => {
                    if crossed(e.s) {
                        cues.push(Cue::BridgeOn);
                    }
                    if s1 > e.s && s1 < e.s + len && (s0 / 2.2).floor() != (s1 / 2.2).floor() {
                        cues.push(Cue::Crack);
                    }
                }
                Kind::Tumble { len } => {
                    if crossed(e.s - RUMBLE) {
                        cues.push(Cue::Rumble);
                    }
                    if crossed(e.s) {
                        cues.push(Cue::TumbleStarts);
                        p.tumble = Some(TUMBLE_GAP);
                    }
                    if crossed(e.s + len) && p.tumble.is_some() {
                        cues.push(Cue::TumbleEnds);
                        p.tumble = None;
                    }
                }
                Kind::Switch { .. } => {
                    // The track: the turn on the way up to it, kept from
                    // the switch on.
                    if s1 > e.s - 8.0 && s1 <= e.s && p.turn.abs() > 0.2 {
                        p.picks[k] = p.turn.signum();
                    }
                    if crossed(e.s) {
                        if p.picks[k] == 0.0 {
                            p.picks[k] = -1.0;
                        }
                        cues.push(Cue::TrackPicked(p.picks[k]));
                    }
                }
                _ => {}
            }
        }
        // The fork is behind them: one path again.
        if p.lane != Lane::Main && p.s >= course.fork.1 {
            p.lane = Lane::Main;
        }
        // The chase: dramatic, and always behind.
        if let Some(g) = p.tumble.as_mut() {
            let want = if p.speed > 0.5 {
                TUMBLE_GAP
            } else {
                TUMBLE_MIN
            };
            *g = ema(*g, want, dt, 1.5).max(TUMBLE_MIN);
        }
        // The cart's track now.
        let want_track = course
            .switch_at(p.s)
            .map_or(0.0, |(k, open)| p.picks[k] * open);
        p.track = want_track;

        // Relics and secrets.
        let p = &self.parties[pi];
        let feet: Vec<[f32; 3]> = p.walkers.iter().map(|w| self.feet(p, w)).collect();
        let (lane, ps, torch) = (p.lane, p.s, p.walkers.iter().any(|w| w.torch));
        let mut got = Vec::new();
        for (k, e) in course.events.iter().enumerate() {
            if !e.lane.meets(lane) {
                continue;
            }
            match e.kind {
                Kind::Relics { n, len, .. } if ps > e.s - 2.0 && ps < e.s + len + 2.0 => {
                    for j in 0..n {
                        if self.taken[k] & (1 << j) != 0 {
                            continue;
                        }
                        let [rx, ry, rs] = relic_spot(&course, &e, j);
                        for (wi, f) in feet.iter().enumerate() {
                            if (f[2] + rs).abs() < 0.9
                                && (f[0] - rx).abs() < 1.0
                                && (f[1] + 1.1 - ry).abs() < 1.0
                            {
                                got.push((wi, k, j));
                                self.taken[k] |= 1 << j;
                                break;
                            }
                        }
                    }
                }
                Kind::Secret { .. }
                    if torch && !self.revealed[k] && (ps - e.s).abs() < SECRET_REACH =>
                {
                    self.revealed[k] = true;
                    self.relics += SECRET_RELICS;
                    self.finds += 1;
                    cues.push(Cue::SecretFound(k));
                }
                _ => {}
            }
        }
        for (wi, k, j) in got {
            self.relics += 1;
            cues.push(Cue::Relic(self.parties[pi].walkers[wi].slot, k, j));
        }
        born
    }
}

/// One party joins another (the other's walkers, its progress).
fn absorb(into: &mut Party, other: Party) {
    if other.s > into.s && matches!(into.act, Act::Walk) {
        into.s = other.s;
        into.act = other.act.clone();
    }
    for (a, b) in into.met.iter_mut().zip(&other.met) {
        *a |= *b;
    }
    into.ease = into.ease.max(other.ease);
    into.walkers.extend(other.walkers);
    into.lay_out();
}

/// The path's height at s on a lane: the rope bridge sags; the river's
/// surface on the raft's stretch.
pub fn path_y(c: &Course, lane: Lane, s: f32) -> f32 {
    let mut y = 0.0;
    for e in &c.events {
        if !e.lane.meets(lane) {
            continue;
        }
        if let Kind::Bridge { len } = e.kind {
            if s > e.s && s < e.s + len {
                y -= BRIDGE_SAG * (std::f32::consts::PI * (s - e.s) / len).sin();
            }
        }
    }
    y
}

/// How high the zip-line holds them over its gap.
pub fn zip_hang(u: f32) -> f32 {
    let sag = (u * std::f32::consts::PI).sin();
    (2.2 - 1.2 * sag) * (1.0 - smooth(0.9, 1.0, u)) * smooth(0.0, 0.08, u)
}

/// Where the j-th relic of a trail floats (x across, y up, s along).
pub fn relic_spot(c: &Course, e: &Event, j: u32) -> [f32; 3] {
    let Kind::Relics { n, len, high, x } = e.kind else {
        return [0.0, 1.15, e.s];
    };
    let s = e.s + len * j as f32 / n.max(1) as f32;
    let across = c.lane_x(e.lane, s)
        + if x != 0.0 || high {
            x
        } else {
            relic_x(s) * if e.lane == Lane::Main { 1.6 } else { 0.8 }
        };
    let raft = c.events.iter().any(|r| {
        matches!(r.kind, Kind::Raft { .. })
            && r.lane.meets(e.lane)
            && e.lane != Lane::Main
            && s >= r.s
            && s <= r.s + r.len()
    });
    let cart = c
        .events
        .iter()
        .any(|r| matches!(r.kind, Kind::Trolley { .. }) && s >= r.s && s <= r.s + r.len());
    let base = if raft {
        WATER_Y + DECK
    } else {
        path_y(c, e.lane, s) + if cart { TROLLEY_FLOOR } else { 0.0 }
    };
    [across, base + if high { 2.2 } else { 1.15 }, s]
}

/// A player on autopilot (the desktop's bots, DAD_AUTOPLAY): marches,
/// meets every danger, takes the guide's way at the fork, hands up for
/// the vine and the zip-line, climbs, paddles, picks the track with the
/// relics, lifts the torch by a cracked wall, and copies the seal's poses.
pub fn autopilot(trail: &Trail, pi: usize, wi: usize) -> Intent {
    let p = &trail.parties[pi];
    let c = &trail.course;
    let mut i = Intent {
        drive: COMFORT,
        moving: true,
        ..Intent::default()
    };
    match &p.act {
        Act::Hazard { k, t, .. } if *t > OPEN + 0.2 => match c.events[*k].kind {
            Kind::Pit => i.jump = true,
            Kind::Gust | Kind::Swing => i.duck = true,
            Kind::Rock { side } => i.side = -side,
            _ => {}
        },
        Act::Choose { k, .. } => {
            if let Kind::Fork { hint, .. } = c.events[*k].kind {
                i.turn = hint.side() * 0.7;
            }
        }
        Act::Vine { .. } | Act::Zip { .. } => i.arms_up = true,
        Act::Climb { .. } => i.climb = 0.9,
        Act::Seal { puzzle, .. } => i.pose = puzzle.bot().0,
        _ => {}
    }
    if matches!(trail.riding(p), Some(Kind::Raft { .. })) {
        i.paddle = 1.0;
    }
    // The track with the relics on it.
    for e in &c.events {
        if let Kind::Relics { x, .. } = e.kind {
            if x != 0.0 && e.s > p.s && e.s < p.s + 14.0 {
                i.turn = x.signum() * 0.6;
            }
        }
        if let Kind::Secret { .. } = e.kind {
            if (p.s - e.s).abs() < SECRET_REACH * 0.8 && e.lane.meets(p.lane) {
                i.torch = wi == 0;
            }
        }
    }
    i
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::region::Region;

    pub const DT: f32 = 1.0 / 30.0;

    /// Runs a trail with a brain (trail, party, walker) until done: the
    /// seconds and every cue.
    pub fn play(
        region: Region,
        slots: &[usize],
        secs: f32,
        brain: impl Fn(&Trail, usize, usize) -> Intent,
    ) -> (Option<f32>, Vec<Cue>, Trail) {
        let mut trail = Trail::new(Course::new(region, 0), slots);
        let mut cues = Vec::new();
        let mut t = 0.0;
        while t < secs {
            let mut intents = vec![Intent::default(); 4];
            for (pi, p) in trail.parties.iter().enumerate() {
                for (wi, w) in p.walkers.iter().enumerate() {
                    intents[w.slot] = brain(&trail, pi, wi);
                }
            }
            trail.step(&intents, DT, &mut cues);
            t += DT;
            if trail.done() {
                return (Some(t), cues, trail);
            }
        }
        (None, cues, trail)
    }

    fn where_(t: &Trail) -> String {
        t.parties
            .iter()
            .map(|p| format!("{:?} at {:.1} on {:?}", p.act, p.s, p.lane))
            .collect::<Vec<_>>()
            .join("; ")
    }

    #[test]
    fn the_autopilot_walks_every_trail_to_the_open_door() {
        for region in Region::ALL {
            // One or two seated (Blue alone too: seat 1 without seat 0).
            for slots in [vec![0], vec![1], vec![0, 1]] {
                let (t, cues, trail) = play(region, &slots, 400.0, autopilot);
                let t =
                    t.unwrap_or_else(|| panic!("{region:?} {slots:?}: stuck: {}", where_(&trail)));
                assert!(
                    (65.0..100.0).contains(&t),
                    "{region:?} {slots:?}: the trail took {t} s"
                );
                assert!(
                    !cues.iter().any(|c| matches!(c, Cue::CloseCall(..))),
                    "{region:?}: a careful bot has no close call"
                );
                assert!(!cues.contains(&Cue::Split), "the guide's way together");
                assert!(
                    cues.contains(&Cue::SealOpen)
                        && cues.contains(&Cue::TumbleEnds)
                        && cues.contains(&Cue::RaftOn)
                );
                assert!(
                    cues.iter().filter(|c| matches!(c, Cue::Passed(..))).count() >= 4 * slots.len()
                );
                assert!(
                    trail.relics > 20 && trail.finds == 1,
                    "{region:?}: relics {} finds {}",
                    trail.relics,
                    trail.finds
                );
            }
        }
    }

    /// Standing still, the world waits: nothing comes to them.
    #[test]
    fn standing_still_nothing_moves_or_fires() {
        let (t, cues, trail) = play(Region::Jungle, &[0, 1], 60.0, |_, _, _| Intent::default());
        assert!(t.is_none());
        assert_eq!(trail.parties[0].s, 0.0);
        assert!(cues.is_empty(), "{cues:?}");
        // Marching up to the darts and stopping there: they wait to show
        // themselves until reached, then wait for a duck (and never hurt).
        let darts = Course::new(Region::Jungle, 0)
            .find(|k| *k == Kind::Gust)
            .unwrap()
            .s;
        let (_, cues, trail) = play(Region::Jungle, &[0], 30.0, move |tr, _, _| Intent {
            moving: tr.parties[0].s < darts - 6.0,
            drive: COMFORT,
            ..Intent::default()
        });
        assert!(
            trail.parties[0].s < darts - HOLD - 0.5,
            "stopped short: {}",
            trail.parties[0].s
        );
        assert!(!cues.iter().any(|c| matches!(c, Cue::Fired(_))));
    }

    /// Never ducking, never jumping: close calls, more time each time, and
    /// through in the end.
    #[test]
    fn a_missed_danger_is_a_close_call_then_more_time_then_through() {
        for region in Region::ALL {
            let (t, cues, trail) = play(region, &[0], 600.0, |tr, pi, wi| {
                let mut i = autopilot(tr, pi, wi);
                i.jump = false;
                i.duck = false;
                i.side = 0.0;
                i
            });
            assert!(t.is_some(), "{region:?}: stuck: {}", where_(&trail));
            let calls = cues
                .iter()
                .filter(|c| matches!(c, Cue::CloseCall(..)))
                .count();
            let phews = cues.iter().filter(|c| matches!(c, Cue::Phew(_))).count();
            assert!(
                calls >= 4 && phews >= 2,
                "{region:?}: {calls} close calls, {phews} let through"
            );
            assert!(calls <= phews * MAX_TRIES as usize);
            assert!((trail.parties[0].ease - EASE_MAX).abs() < 1e-5);
        }
    }

    /// When a danger goes, its effect's clock starts (props.rs plays the
    /// gust, the swing, the drop, the landing from it), and runs on.
    #[test]
    fn a_danger_that_goes_starts_its_clock() {
        let mut trail = Trail::new(Course::new(Region::Jungle, 0), &[0]);
        let (k, darts) = trail.course.find_k(|k| *k == Kind::Gust).unwrap();
        trail.parties[0].s = darts.s - 4.0;
        let mut t = 0.0;
        let mut went = None;
        while t < 20.0 {
            let mut cues = Vec::new();
            trail.step(
                &[Intent {
                    moving: true,
                    drive: COMFORT,
                    duck: true,
                    ..Intent::default()
                }],
                DT,
                &mut cues,
            );
            t += DT;
            if cues.contains(&Cue::Fired(k)) {
                went = Some(t);
                assert!(
                    trail.fx[k].fired >= 0.0 && trail.fx[k].fired < 0.1,
                    "{}",
                    trail.fx[k].fired
                );
            }
            if went.is_some_and(|w| t > w + 0.5) {
                break;
            }
        }
        assert!(went.is_some(), "the gust went");
        assert!(
            trail.fx[k].fired > 0.4,
            "its clock runs: {}",
            trail.fx[k].fired
        );
    }

    #[test]
    fn a_close_call_gives_the_next_danger_more_time() {
        let mut trail = Trail::new(Course::new(Region::Jungle, 0), &[0]);
        let (k, darts) = trail.course.find_k(|k| *k == Kind::Gust).unwrap();
        trail.parties[0].s = darts.s - 4.0;
        let mut cues = Vec::new();
        let mut fired = Vec::new();
        let mut t = 0.0;
        while fired.len() < 2 && t < 30.0 {
            trail.step(
                &[Intent {
                    moving: true,
                    drive: COMFORT,
                    ..Intent::default()
                }],
                DT,
                &mut cues,
            );
            t += DT;
            if cues.iter().filter(|c| **c == Cue::Fired(k)).count() > fired.len() {
                fired.push(t);
            }
        }
        // The first fires after READY; the second (after the stumble) only
        // after READY plus the ease.
        assert!(
            fired[1] - fired[0] > STUMBLE + READY + EASE_STEP - 0.1,
            "{fired:?}"
        );
    }

    #[test]
    fn each_regions_ways_and_set_pieces_happen() {
        // The right-hand way: the region's set piece on foot.
        for (region, want) in [
            (Region::Jungle, Cue::Landed),
            (Region::Desert, Cue::ClimbTop),
            (Region::Snow, Cue::ZipEnd),
        ] {
            let (t, cues, _) = play(region, &[0], 300.0, |tr, pi, wi| {
                let mut i = autopilot(tr, pi, wi);
                if matches!(tr.parties[pi].act, Act::Choose { .. }) {
                    i.turn = 0.7;
                }
                i
            });
            assert!(t.is_some() && cues.contains(&want), "{region:?}");
            assert!(cues.contains(&Cue::Chose(Lane::Right)) && !cues.contains(&Cue::RaftOn));
            if region != Region::Jungle {
                assert!(cues.contains(&Cue::BridgeOn) && cues.contains(&Cue::Crack));
            }
        }
    }

    #[test]
    fn set_pieces_wait_for_hands_then_help() {
        let (t, cues, _) = play(Region::Jungle, &[0], 300.0, |tr, pi, wi| {
            let mut i = autopilot(tr, pi, wi);
            if matches!(tr.parties[pi].act, Act::Choose { .. }) {
                i.turn = 0.7;
            }
            i.arms_up = false;
            i
        });
        assert!(t.is_some() && cues.contains(&Cue::Helped) && cues.contains(&Cue::Landed));
    }

    /// Two players turning different ways at the fork split up, each walks
    /// their own way at their own pace, and they meet again before the
    /// door.
    #[test]
    fn two_players_split_at_the_fork_and_meet_again() {
        for region in Region::ALL {
            let (t, cues, trail) = play(region, &[0, 1], 400.0, |tr, pi, wi| {
                let mut i = autopilot(tr, pi, wi);
                let p = &tr.parties[pi];
                if matches!(p.act, Act::Choose { .. }) {
                    i.turn = if p.walkers[wi].slot == 0 { -0.7 } else { 0.7 };
                }
                // Red dawdles a little on the way.
                if p.walkers[wi].slot == 0 && p.walkers.len() == 1 && tr.clock % 6.0 < 2.0 {
                    i.moving = false;
                }
                i
            });
            assert!(t.is_some(), "{region:?}: {}", where_(&trail));
            let split = cues
                .iter()
                .position(|c| *c == Cue::Split)
                .expect("they split");
            let merged = cues
                .iter()
                .position(|c| *c == Cue::Merged)
                .expect("they meet again");
            assert!(split < merged);
            assert!(cues.contains(&Cue::RaftOn), "Red took the river");
            assert_eq!(trail.parties.len(), 1);
            assert_eq!(trail.parties[0].walkers.len(), 2);
        }
    }

    #[test]
    fn apart_each_moves_only_with_their_own_marching() {
        let mut trail = Trail::new(Course::new(Region::Desert, 0), &[0, 1]);
        let mut cues = Vec::new();
        // Walk to the fork, split.
        for _ in 0..(120.0 / DT) as usize {
            let mut intents = vec![Intent::default(); 4];
            for (pi, p) in trail.parties.iter().enumerate() {
                for (wi, w) in p.walkers.iter().enumerate() {
                    let mut i = autopilot(&trail, pi, wi);
                    if matches!(p.act, Act::Choose { .. }) {
                        i.turn = if w.slot == 0 { -0.7 } else { 0.7 };
                    }
                    intents[w.slot] = i;
                }
            }
            trail.step(&intents, DT, &mut cues);
            if trail.parties.len() == 2 && trail.parties.iter().all(|p| matches!(p.act, Act::Walk))
            {
                break;
            }
        }
        assert_eq!(trail.parties.len(), 2);
        // Only Blue marches for 3 s: only Blue's party moves.
        let before: Vec<f32> = trail.parties.iter().map(|p| p.s).collect();
        for _ in 0..90 {
            let mut intents = vec![Intent::default(); 4];
            intents[1] = Intent {
                moving: true,
                drive: COMFORT,
                ..Intent::default()
            };
            trail.step(&intents, DT, &mut cues);
        }
        for (p, b) in trail.parties.iter().zip(before) {
            let moved = p.s - b;
            if p.walkers[0].slot == 0 {
                assert!(moved.abs() < 0.01, "Red stood still yet moved {moved}");
            } else {
                assert!(moved > 2.0, "Blue moved {moved}");
            }
        }
    }

    #[test]
    fn one_chooser_leads_and_nobody_splits() {
        let (t, cues, _) = play(Region::Snow, &[0, 1], 300.0, |tr, pi, wi| {
            let mut i = autopilot(tr, pi, wi);
            if matches!(tr.parties[pi].act, Act::Choose { .. }) {
                i.turn = if wi == 0 { 0.7 } else { 0.0 };
            }
            i
        });
        assert!(
            t.is_some() && cues.contains(&Cue::Chose(Lane::Right)) && !cues.contains(&Cue::Split)
        );
    }

    #[test]
    fn nobody_choosing_the_guide_light_leads() {
        let (t, cues, _) = play(Region::Jungle, &[0], 300.0, |tr, pi, wi| Intent {
            turn: 0.0,
            ..autopilot(tr, pi, wi)
        });
        assert!(
            t.is_some()
                && cues.contains(&Cue::GuideLeads)
                && cues.contains(&Cue::Chose(Lane::Left))
        );
    }

    /// Someone far behind at a gathering point is caught up after a while.
    #[test]
    fn a_gathering_point_waits_then_catches_up() {
        let (t, cues, trail) = play(Region::Jungle, &[0, 1], 400.0, |tr, pi, wi| {
            let mut i = autopilot(tr, pi, wi);
            let p = &tr.parties[pi];
            if matches!(p.act, Act::Choose { .. }) {
                i.turn = if p.walkers[wi].slot == 0 { -0.7 } else { 0.7 };
            }
            // Blue stops for good once on their own past the fork.
            if p.walkers[wi].slot == 1 && p.walkers.len() == 1 && p.s > tr.course.fork.1 - 4.0 {
                i = Intent::default();
            }
            i
        });
        assert!(t.is_some(), "{}", where_(&trail));
        assert!(
            cues.contains(&Cue::Waiting) && cues.contains(&Cue::CaughtUp(1)),
            "{cues:?}"
        );
    }

    #[test]
    fn the_tumble_never_catches_them() {
        let course = Course::new(Region::Snow, 0);
        let b = course.find(|k| matches!(k, Kind::Tumble { .. })).unwrap();
        let mut trail = Trail::new(course, &[0]);
        trail.start_at(b.s - 2.0);
        let mut cues = Vec::new();
        let mut closest = f32::MAX;
        for f in 0..(40.0 / DT) as usize {
            // Stop and go: standing for a while every few seconds.
            let go = (f / 90) % 2 == 0;
            let i = if go {
                autopilot(&trail, 0, 0)
            } else {
                Intent::default()
            };
            trail.step(&[i], DT, &mut cues);
            if let Some(g) = trail.parties[0].tumble {
                closest = closest.min(g);
            }
        }
        assert!(cues.contains(&Cue::TumbleStarts));
        assert!(closest >= TUMBLE_MIN - 1e-3, "{closest}");
    }

    #[test]
    fn a_cracked_wall_answers_the_torch() {
        let (_, cues, trail) = play(Region::Desert, &[0], 300.0, autopilot);
        assert!(cues.iter().any(|c| matches!(c, Cue::SecretFound(_))));
        assert_eq!(trail.finds, 1);
        // Without a torch, walked straight past.
        let (_, cues, trail) = play(Region::Desert, &[0], 300.0, |tr, pi, wi| Intent {
            torch: false,
            ..autopilot(tr, pi, wi)
        });
        assert!(!cues.iter().any(|c| matches!(c, Cue::SecretFound(_))));
        assert_eq!(trail.finds, 0);
    }

    #[test]
    fn relics_are_caught_once_and_shared() {
        let (_, cues, trail) = play(Region::Jungle, &[0, 1], 300.0, autopilot);
        let caught: Vec<_> = cues
            .iter()
            .filter_map(|c| {
                if let Cue::Relic(_, k, j) = c {
                    Some((*k, *j))
                } else {
                    None
                }
            })
            .collect();
        let mut unique = caught.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(caught.len(), unique.len());
        assert_eq!(trail.relics as usize, caught.len() + SECRET_RELICS as usize);
    }

    #[test]
    fn players_joining_and_leaving_keep_their_place() {
        let mut trail = Trail::new(Course::new(Region::Snow, 0), &[0]);
        let mut cues = Vec::new();
        for _ in 0..300 {
            let i = autopilot(&trail, 0, 0);
            trail.step(&[i], DT, &mut cues);
        }
        let at = trail.parties[0].s;
        trail.set_slots(&[0, 2]);
        assert_eq!(trail.players(), 2);
        assert_eq!(trail.parties[0].s, at);
        trail.set_slots(&[2]);
        assert_eq!(trail.parties[0].slots(), vec![2]);
        // Three joining a split pair: one party, at the furthest on.
        let mut trail = Trail::new(Course::new(Region::Snow, 0), &[0, 1]);
        let mut q = trail.parties[0].clone();
        q.walkers.remove(0);
        q.s = 50.0;
        trail.parties[0].walkers.remove(1);
        trail.parties.push(q);
        trail.set_slots(&[0, 1, 3]);
        assert_eq!(trail.parties.len(), 1);
        assert_eq!(trail.parties[0].s, 50.0);
        assert_eq!(trail.players(), 3);
    }

    #[test]
    fn lanes_put_a_lone_player_in_the_middle() {
        assert_eq!(lanes(1), vec![0.0]);
        let l = lanes(4);
        assert!((l[0] + l[3]).abs() < 1e-5 && l[0] < l[1]);
    }
}
