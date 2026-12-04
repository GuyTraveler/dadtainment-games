//! Inside the temple: explore its dark halls and rooms to find the hidden
//! treasure, at your own pace.
//!
//! - **March on the spot** to walk; stand still and the temple waits.
//! - **Turn your body** to look down a way (the view turns with you) and
//!   to choose it (not a lean); march to take it.
//! - **The torch:** raise a hand to lift it. Its light shows a room's dark
//!   corners (relics, carvings, and now and then a startled bat swarm),
//!   and a **cracked wall** in one room gives way to a secret passage.
//! - **Puzzles** on the way on: a sealed door whose switch hides in the
//!   dark (lift the torch), and the treasure's door, opened by turning the
//!   mirror statue so the sunbeam reaches its gem. Each has a hint after
//!   15 s and solves itself after 30 s (puzzle.rs).
//! - **You can't get lost.** The temple is a tree: every junction has the
//!   one way on and a dead end or two. A dead end holds a discovery (a
//!   cache, an animal stone, a mural, a map) and turns you back to the junction,
//!   where that way is then closed. The guide light floats in the doorway
//!   that leads on; after a while footprints show it and the light leads.
//! - **Two players** can go different ways at a junction (each turning to
//!   their own way): each then walks on their own, and they become one
//!   party again when they meet (in a room, or along a hall), and at the
//!   latest at the treasure, which waits for everyone.
//!
//! The layout is fixed per region (a seed), on a grid of 12 m cells:
//! rooms on cells, halls along the grid between them, so nothing overlaps.

use std::collections::HashSet;
use std::f32::consts::PI;

use dadtainment_sdk::Vec2;

use crate::course::Rand;
use crate::gesture::{COMFORT, ema};
use crate::puzzle::{self, Puzzle};
use crate::region::Region;
use crate::trail::Intent;

/// The grid (metres between cell centres); room and hall half sizes.
pub const CELL: f32 = 12.0;
pub const ROOM_HALF: f32 = 3.6;
pub const ALCOVE_HALF: f32 = 2.8;
pub const TREASURE_HALF: f32 = 4.6;
pub const HALL_HALF: f32 = 1.7;
/// Junctions on the way to the treasure, and dead ends in all.
const JUNCTIONS: usize = 4;
const DEAD_ENDS: usize = 4;
/// Walking at the comfortable march (m/s); back from a dead end.
pub const WALK_SPEED: f32 = 2.6;
pub const BACK_SPEED: f32 = 4.0;
/// Turning round after a find: radians a second at a full body turn, the
/// turn that counts (below it, nothing turns), and the soft assist (after
/// this long without anyone turning, a slow turn).
const TURN_RATE: f32 = 2.6;
const TURN_DEAD: f32 = 0.18;
pub const TURN_ASSIST: f32 = 12.0;
const TURN_ASSIST_RATE: f32 = 0.7;
/// Arriving at a junction, a moment to look round; a choice held this long
/// is chosen (march to take it); with no choice this long the footprints
/// show, and later the guide light leads.
const LOOK_AROUND: f32 = 1.0;
const VOTE_HOLD: f32 = 0.7;
pub const HINT_AFTER: f32 = 5.0;
const GUIDE_AFTER: f32 = 9.0;
/// A turn of this much (Turning's -1 .. 1) picks a side exit; with an
/// exit ahead, the vote goes to the nearest one.
const VOTE_REACH: f32 = 0.6;
const VOTE_SCALE: f32 = 1.25;
const VOTE_KEEP: f32 = 0.25;
/// A clear turn (for choosing apart, and changing a choice).
const CLEAR_TURN: f32 = 0.3;
/// The treasure's reveal (the biggest of all), before the celebration.
/// (A dead end's discovery: `Find::reveal_secs`.)
pub const TREASURE_SECS: f32 = 7.0;
/// A puzzle door: once solved, its light runs to it for this long, then it
/// grinds up over DOOR_SECS.
pub const GATE_LEAD: f32 = 1.2;
pub const DOOR_SECS: f32 = 2.6;
/// A cracked wall's reveal: the party stays in the room while it glows
/// and sinks (then the way is open).
pub const PASSAGE_SECS: f32 = 3.6;
/// Where along a gated hall its door stands (from its start).
pub const DOOR_AT: f32 = 0.5;
/// The torch held up this long in a room shows its corners.
const TORCH_LOOK: f32 = 0.8;
/// Corner relics in a junction room, found by torchlight.
pub const CORNER_RELICS: u32 = 2;
/// Two parties this close along a hall become one.
const MERGE: f32 = 2.5;
/// The treasure waits this long for someone still far away, then they
/// catch up.
const GATHER_PATIENCE: f32 = 10.0;

/// What a dead end holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Find {
    /// A cache of relics (behind a cracked wall: a big one).
    Cache,
    /// The animal stone: a carved parrot, fox or owl in the region's own
    /// stone, on a low carved rock (it wakes in character).
    Idol,
    /// A painted mural that tells the temple's story.
    Mural,
    /// An old map: the footprints light the way on for a while.
    Map,
}

impl Find {
    pub fn relics(self, secret: bool) -> u32 {
        match self {
            Find::Cache if secret => 8,
            Find::Cache => 4,
            _ => 2,
        }
    }

    /// How long its reveal plays before the way back (a small find 3-5 s;
    /// the secret cache a little longer).
    pub fn reveal_secs(self, secret: bool) -> f32 {
        match self {
            Find::Cache if secret => 5.0,
            Find::Cache => 4.0,
            _ => 4.5,
        }
    }
}

/// What stands in a hall.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate {
    Open,
    /// A sealed door; its switch hides in the dark (the torch).
    Torch,
    /// The treasure's door: the mirror's beam on its gem.
    Mirror,
    /// A cracked wall over the doorway: only the torch shows it's there.
    Hidden,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoomKind {
    Entrance,
    Junction,
    DeadEnd(Find),
    Treasure,
}

#[derive(Clone, Debug)]
pub struct Room {
    pub cell: (i32, i32),
    pub kind: RoomKind,
    /// The hall that leads in (None: the entrance).
    pub parent: Option<usize>,
    /// The halls that lead on.
    pub exits: Vec<usize>,
}

impl Room {
    /// The room's centre on the floor plan (x right, y towards -z: the
    /// way in is "up" the plan).
    pub fn pos(&self) -> Vec2 {
        Vec2::new(self.cell.0 as f32 * CELL, self.cell.1 as f32 * CELL)
    }

    pub fn half(&self) -> f32 {
        match self.kind {
            RoomKind::DeadEnd(_) => ALCOVE_HALF,
            RoomKind::Treasure => TREASURE_HALF,
            _ => ROOM_HALF,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Hall {
    pub from: usize,
    pub to: usize,
    pub gate: Gate,
    pub relics: u32,
    /// On the way to the treasure.
    pub main: bool,
}

#[derive(Clone, Debug)]
pub struct Maze {
    pub region: Region,
    pub rooms: Vec<Room>,
    pub halls: Vec<Hall>,
    /// The room whose bats startle at the first torchlight.
    pub bat_room: usize,
}

/// Grid directions: 0 north (the way in, -z), 1 east, 2 south, 3 west.
pub const DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

fn dir_of(a: (i32, i32), b: (i32, i32)) -> usize {
    let d = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    DIRS.iter().position(|&x| x == d).unwrap_or(0)
}

/// A plan direction as a vector (the grid's: north is -y).
pub fn dir_vec(d: usize) -> Vec2 {
    Vec2::new(DIRS[d].0 as f32, DIRS[d].1 as f32)
}

impl Maze {
    /// The region's temple (the same every round).
    pub fn new(region: Region) -> Maze {
        let base = match region {
            Region::Jungle => 101,
            Region::Desert => 202,
            Region::Snow => 303,
        };
        (0..500)
            .find_map(|k| Maze::generate(region, base + k * 7919))
            .expect("a temple layout")
    }

    /// One try at a layout; None when it would overlap itself or lacks
    /// variety (some turns left and right, not all straight on).
    fn generate(region: Region, seed: u32) -> Option<Maze> {
        let mut r = Rand(seed);
        let mut used: HashSet<(i32, i32)> = HashSet::new();
        let mut m = Maze {
            region,
            rooms: vec![Room {
                cell: (0, 0),
                kind: RoomKind::Entrance,
                parent: None,
                exits: Vec::new(),
            }],
            halls: Vec::new(),
            bat_room: 0,
        };
        used.insert((0, 0));
        for c in [(0, 1), (1, 0), (-1, 0), (1, 1), (-1, 1)] {
            used.insert(c);
        }
        let mut at = 0usize;
        let mut dir = 0usize;
        let (mut lefts, mut rights, mut aheads) = (0, 0, 0);
        let finds = [Find::Idol, Find::Mural, Find::Map, Find::Cache];
        let mut dead_ends = 0;
        let secret_dead_end = 1 + (r.f() * (JUNCTIONS - 1) as f32) as usize;
        // The sealed door (the torch's switch) on the way on from here.
        let torch_at = 2;
        for j in 0..=JUNCTIONS {
            let here = m.rooms[at].cell;
            let next_dir = if j == 0 {
                0
            } else {
                let k = r.f();
                if k < 0.4 {
                    (dir + 3) % 4
                } else if k < 0.8 {
                    (dir + 1) % 4
                } else {
                    dir
                }
            };
            let (dx, dy) = DIRS[next_dir];
            let mid = (here.0 + dx, here.1 + dy);
            let to = (here.0 + 2 * dx, here.1 + 2 * dy);
            if used.contains(&mid) || used.contains(&to) {
                return None;
            }
            if j > 0 {
                if next_dir == (dir + 3) % 4 {
                    lefts += 1;
                } else if next_dir == (dir + 1) % 4 {
                    rights += 1;
                } else {
                    aheads += 1;
                }
                // One dead end off each junction: another side, one cell.
                let mut sides: Vec<usize> = [(dir + 3) % 4, dir, (dir + 1) % 4]
                    .into_iter()
                    .filter(|&d| d != next_dir)
                    .collect();
                if r.f() < 0.5 {
                    sides.reverse();
                }
                let mut made = false;
                for d in sides {
                    let (ex, ey) = DIRS[d];
                    let cell = (here.0 + ex, here.1 + ey);
                    if used.contains(&cell) || cell == mid || cell == to {
                        continue;
                    }
                    used.insert(cell);
                    let secret = j == secret_dead_end;
                    let plain = dead_ends - (secret_dead_end < j) as usize;
                    let find = if secret {
                        Find::Cache
                    } else {
                        finds[plain % (finds.len() - 1)]
                    };
                    let room = m.rooms.len();
                    m.rooms.push(Room {
                        cell,
                        kind: RoomKind::DeadEnd(find),
                        parent: Some(m.halls.len()),
                        exits: Vec::new(),
                    });
                    m.rooms[at].exits.push(m.halls.len());
                    m.halls.push(Hall {
                        from: at,
                        to: room,
                        gate: if secret { Gate::Hidden } else { Gate::Open },
                        relics: 2,
                        main: false,
                    });
                    dead_ends += 1;
                    made = true;
                    break;
                }
                if !made {
                    return None;
                }
            }
            used.insert(mid);
            used.insert(to);
            let last = j == JUNCTIONS;
            let room = m.rooms.len();
            m.rooms.push(Room {
                cell: to,
                kind: if last {
                    RoomKind::Treasure
                } else {
                    RoomKind::Junction
                },
                parent: Some(m.halls.len()),
                exits: Vec::new(),
            });
            m.rooms[at].exits.push(m.halls.len());
            let gate = if last {
                Gate::Mirror
            } else if j == torch_at {
                Gate::Torch
            } else {
                Gate::Open
            };
            m.halls.push(Hall {
                from: at,
                to: room,
                gate,
                relics: 4,
                main: true,
            });
            at = room;
            dir = next_dir;
        }
        // The bats live in the second junction.
        m.bat_room = m
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| r.kind == RoomKind::Junction)
            .nth(1)
            .map_or(0, |(i, _)| i);
        (lefts >= 1 && rights >= 1 && aheads <= 2 && dead_ends == DEAD_ENDS).then_some(m)
    }

    /// The direction (0..4) a hall runs from its `from` room.
    pub fn hall_dir(&self, h: usize) -> usize {
        dir_of(
            self.rooms[self.halls[h].from].cell,
            self.rooms[self.halls[h].to].cell,
        )
    }

    pub fn hall_len(&self, h: usize) -> f32 {
        self.rooms[self.halls[h].from]
            .pos()
            .distance(self.rooms[self.halls[h].to].pos())
    }

    /// The way a room is entered (its "ahead"): its parent hall's
    /// direction; north for the entrance.
    pub fn room_dir(&self, room: usize) -> usize {
        self.rooms[room].parent.map_or(0, |h| self.hall_dir(h))
    }

    /// Where an exit lies from the way in: -1 left, 0 ahead, 1 right.
    pub fn side_of(&self, room: usize, h: usize) -> f32 {
        let d = (self.hall_dir(h) + 4 - self.room_dir(room)) % 4;
        match d {
            1 => 1.0,
            3 => -1.0,
            _ => 0.0,
        }
    }

    /// The exit that leads on towards the treasure.
    pub fn way_on(&self, room: usize) -> Option<usize> {
        self.rooms[room]
            .exits
            .iter()
            .copied()
            .find(|&h| self.halls[h].main)
    }

    pub fn treasure(&self) -> usize {
        self.rooms
            .iter()
            .position(|r| r.kind == RoomKind::Treasure)
            .unwrap_or(0)
    }

    /// The mirror's angle that sends the beam to the gem (degrees, + right).
    pub fn mirror_target(&self) -> f32 {
        match self.region {
            Region::Jungle => 30.0,
            Region::Desert => -30.0,
            Region::Snow => 35.0,
        }
    }

    /// The puzzle a gate holds.
    pub fn puzzle(&self, h: usize) -> Option<puzzle::Kind> {
        match self.halls[h].gate {
            Gate::Torch => Some(puzzle::Kind::Torch),
            Gate::Mirror => Some(puzzle::Kind::Mirror {
                target: self.mirror_target(),
            }),
            _ => None,
        }
    }

    /// Every relic in the temple (halls, finds and dark corners).
    #[cfg(test)]
    pub fn relic_total(&self) -> u32 {
        let halls: u32 = self.halls.iter().map(|h| h.relics).sum();
        let finds: u32 = self
            .rooms
            .iter()
            .map(|r| {
                if let RoomKind::DeadEnd(f) = r.kind {
                    f.relics(r.parent.is_some_and(|p| self.halls[p].gate == Gate::Hidden))
                } else {
                    0
                }
            })
            .sum();
        let corners = self
            .rooms
            .iter()
            .filter(|r| r.kind == RoomKind::Junction)
            .count() as u32
            * CORNER_RELICS;
        halls + finds + corners
    }
}

/// Where a party is.
#[derive(Clone, Debug)]
pub enum At {
    /// In a room: how long, the exit chosen and how long it's held, and
    /// how long two players have pointed at different exits.
    Room {
        room: usize,
        t: f32,
        choice: Option<usize>,
        held: f32,
        apart: f32,
    },
    /// Walking a hall, `d` metres from its start; `back`: returning from a
    /// dead end.
    Hall { hall: usize, d: f32, back: bool },
    /// At a puzzle door: the puzzle, how far the door is up (0..1), and
    /// seconds since it was solved (its reveal).
    Gate {
        hall: usize,
        puzzle: Puzzle,
        open: f32,
        since: f32,
    },
    /// A discovery at a dead end.
    Find { room: usize, t: f32 },
    /// After a discovery, turning round to go back: the family turns
    /// their bodies and the explorers turn with them (`yaw`: radians
    /// turned from facing in; round at ±PI), seconds since it began, and
    /// the turn's speed now (damped).
    Turn {
        room: usize,
        yaw: f32,
        t: f32,
        spin: f32,
    },
    /// At the treasure chamber's door, waiting for the rest of the family.
    Wait { t: f32 },
    /// The treasure!
    Treasure { t: f32 },
}

#[derive(Clone, Debug)]
pub struct Party {
    pub slots: Vec<usize>,
    pub at: At,
    pub speed: f32,
    /// Everyone's turn averaged, smoothed: the view peeks that way.
    pub peek: f32,
    /// Seconds the torch has been up in this room.
    torch: f32,
    /// Halls walked (in either direction), for the tests.
    pub walks: Vec<u32>,
    led: bool,
    /// A cracked wall giving way in this room (its hall), and seconds
    /// since: they stay to watch (PASSAGE_SECS), then walk on.
    pub reveal: Option<(usize, f32)>,
}

impl Party {
    fn new(slots: Vec<usize>, halls: usize) -> Party {
        Party {
            slots,
            at: At::Room {
                room: 0,
                t: 0.0,
                choice: None,
                held: 0.0,
                apart: 0.0,
            },
            speed: 0.0,
            peek: 0.0,
            torch: 0.0,
            walks: vec![0; halls],
            led: false,
            reveal: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Arrived(usize),
    /// A new choice in a room (the exit), for a tick.
    Voted(usize),
    Chose(usize),
    Relic(usize, u32),
    Found(usize, Find),
    /// A find done: the way back is behind them (they're asked to turn).
    TurnBack,
    /// They've turned round.
    TurnedRound,
    /// A puzzle door: reached, its puzzle's moments, rising, open.
    GateReached(usize),
    Puzzle(usize, puzzle::Cue),
    DoorRising(usize),
    DoorOpen(usize),
    GuideLeads,
    /// The torch lit a room's dark corners (and its relics).
    Lit(usize),
    Bats(usize),
    /// A cracked wall gave way: a secret passage (the hall).
    Revealed(usize),
    Split,
    Merged,
    Waiting,
    CaughtUp(usize),
    Treasure,
}

pub struct Explore {
    pub maze: Maze,
    pub parties: Vec<Party>,
    /// Halls closed (a dead end explored).
    pub done: Vec<bool>,
    /// Puzzle doors opened.
    pub opened: Vec<bool>,
    /// Cracked walls found.
    pub revealed: Vec<bool>,
    /// Rooms lit by a torch.
    pub lit: Vec<bool>,
    /// Relics taken per hall (bit j).
    pub taken: Vec<u64>,
    pub relics: u32,
    pub finds: Vec<Find>,
    pub clock: f32,
    /// The map: footprints on for this long.
    pub map_glow: f32,
}

impl Explore {
    pub fn new(maze: Maze, slots: &[usize]) -> Explore {
        let n = maze.halls.len();
        let rooms = maze.rooms.len();
        let slots = if slots.is_empty() {
            vec![0]
        } else {
            slots.to_vec()
        };
        Explore {
            parties: vec![Party::new(slots, n)],
            maze,
            done: vec![false; n],
            opened: vec![false; n],
            revealed: vec![false; n],
            lit: vec![false; rooms],
            taken: vec![0; n],
            relics: 0,
            finds: Vec::new(),
            clock: 0.0,
            map_glow: 0.0,
        }
    }

    pub fn players(&self) -> usize {
        self.parties.iter().map(|p| p.slots.len()).sum()
    }

    pub fn finished(&self) -> bool {
        self.parties.len() == 1
            && matches!(self.parties[0].at, At::Treasure { t } if t > TREASURE_SECS)
    }

    /// The exits still open (and found) from a room.
    pub fn options(&self, room: usize) -> Vec<usize> {
        self.maze.rooms[room]
            .exits
            .iter()
            .copied()
            .filter(|&h| {
                !self.done[h] && (self.maze.halls[h].gate != Gate::Hidden || self.revealed[h])
            })
            .collect()
    }

    /// The vote: the open exit nearest a turn (kept unless another is
    /// clearly nearer); None when the turn is between two.
    pub fn vote(&self, room: usize, turn: f32, current: Option<usize>) -> Option<usize> {
        let opts = self.options(room);
        if opts.len() == 1 {
            return Some(opts[0]);
        }
        let want = (turn * VOTE_SCALE).clamp(-1.0, 1.0);
        let dist = |h: usize| (self.maze.side_of(room, h) - want).abs();
        let best = opts
            .iter()
            .copied()
            .min_by(|&a, &b| dist(a).total_cmp(&dist(b)))?;
        if let Some(c) = current.filter(|c| opts.contains(c)) {
            if dist(c) <= dist(best) + VOTE_KEEP && dist(c) <= VOTE_REACH + VOTE_KEEP {
                return Some(c);
            }
        }
        (dist(best) <= VOTE_REACH).then_some(best)
    }

    /// The footprints show from a party's room (nobody chose for a while,
    /// a dead end here was explored, or the map is glowing).
    pub fn hint(&self, p: &Party) -> Option<usize> {
        match p.at {
            At::Room {
                room, t, choice, ..
            } => {
                let explored = self.maze.rooms[room].exits.iter().any(|&h| self.done[h]);
                let show = self.map_glow > 0.0
                    || explored
                    || (choice.is_none() && t > HINT_AFTER)
                    || (choice.is_some()
                        && choice != self.maze.way_on(room)
                        && t > HINT_AFTER * 2.0);
                show.then(|| self.maze.way_on(room)).flatten()
            }
            _ => None,
        }
    }

    /// Someone joined or left: those still here keep their place; a
    /// newcomer joins the party furthest on (the first). Only two players
    /// ever go apart.
    pub fn set_slots(&mut self, slots: &[usize]) {
        if slots.is_empty() {
            return;
        }
        for p in &mut self.parties {
            p.slots.retain(|s| slots.contains(s));
        }
        self.parties.retain(|p| !p.slots.is_empty());
        if self.parties.is_empty() {
            self.parties
                .push(Party::new(slots.to_vec(), self.maze.halls.len()));
        }
        for &s in slots {
            if !self.parties.iter().any(|p| p.slots.contains(&s)) {
                self.parties[0].slots.push(s);
            }
        }
        if slots.len() != 2 {
            while self.parties.len() > 1 {
                let o = self.parties.pop().unwrap_or_else(|| unreachable!());
                self.parties[0].slots.extend(o.slots);
            }
        }
        for p in &mut self.parties {
            p.slots.sort_unstable();
        }
    }

    /// One frame. `intents` by slot.
    pub fn step(&mut self, intents: &[Intent], dt: f32, cues: &mut Vec<Cue>) {
        self.clock += dt;
        self.map_glow = (self.map_glow - dt).max(0.0);
        let players = self.players();
        let mut born = Vec::new();
        for pi in 0..self.parties.len() {
            if let Some(q) = self.step_party(pi, intents, players, dt, cues) {
                born.push(q);
            }
        }
        if !born.is_empty() {
            self.parties.extend(born);
            cues.push(Cue::Split);
        }
        self.merge(cues);
    }

    /// Two parties in the same place become one.
    fn merge(&mut self, cues: &mut Vec<Cue>) {
        if self.parties.len() < 2 {
            return;
        }
        let gate_door = |h: usize| self.maze.hall_len(h) * DOOR_AT - 1.4;
        let same = match (&self.parties[0].at, &self.parties[1].at) {
            // (One arriving where the other is: not two who just went
            // their own ways from here.)
            (At::Room { room: a, t: ta, .. }, At::Room { room: b, t: tb, .. }) => {
                a == b && ta.min(*tb) < 0.5
            }
            (
                At::Hall {
                    hall: a,
                    d: da,
                    back: x,
                },
                At::Hall {
                    hall: b,
                    d: db,
                    back: y,
                },
            ) => a == b && x == y && (da - db).abs() < MERGE,
            (
                At::Gate { hall: a, .. },
                At::Hall {
                    hall: b,
                    d,
                    back: false,
                },
            )
            | (
                At::Hall {
                    hall: b,
                    d,
                    back: false,
                },
                At::Gate { hall: a, .. },
            ) => a == b && *d >= gate_door(*a) - MERGE,
            (At::Wait { .. }, At::Wait { .. }) => true,
            _ => false,
        };
        // The treasure's patience: someone far away (walking, not in the
        // middle of a puzzle or a discovery) is brought along.
        let mut caught = None;
        for (g, o) in [(0, 1), (1, 0)] {
            if let At::Wait { t } = self.parties[g].at {
                if t > GATHER_PATIENCE
                    && matches!(self.parties[o].at, At::Room { .. } | At::Hall { .. })
                {
                    caught = Some(g);
                }
            }
        }
        if !same && caught.is_none() {
            return;
        }
        // Keep the one further on (the one at the gate, the one waiting).
        let rank = |a: &At| match a {
            At::Wait { .. } => 3,
            At::Gate { .. } => 2,
            At::Hall { .. } => 1,
            _ => 0,
        };
        let keep = caught.unwrap_or(if rank(&self.parties[1].at) > rank(&self.parties[0].at) {
            1
        } else {
            0
        });
        let other = self.parties.remove(1 - keep);
        if caught.is_some() {
            for &s in &other.slots {
                cues.push(Cue::CaughtUp(s));
            }
        }
        let p = &mut self.parties[0];
        if let (At::Hall { d: a, .. }, At::Hall { d: b, back, .. }) = (&mut p.at, &other.at) {
            *a = if *back { a.min(*b) } else { a.max(*b) };
        }
        if let At::Room {
            t, choice, held, ..
        } = &mut p.at
        {
            *t = t.max(LOOK_AROUND);
            *choice = None;
            *held = 0.0;
        }
        for (w, o) in p.walks.iter_mut().zip(&other.walks) {
            *w = (*w).max(*o);
        }
        p.slots.extend(other.slots);
        p.slots.sort_unstable();
        cues.push(Cue::Merged);
    }

    fn step_party(
        &mut self,
        pi: usize,
        intents: &[Intent],
        players: usize,
        dt: f32,
        cues: &mut Vec<Cue>,
    ) -> Option<Party> {
        let ins: Vec<Intent> = self.parties[pi]
            .slots
            .iter()
            .map(|&s| intents.get(s).copied().unwrap_or_default())
            .collect();
        let n = ins.len().max(1);
        let marching = ins.iter().any(|i| i.moving);
        let pace = ins.iter().map(|i| i.drive).fold(0.0, f32::max);
        let turn = crate::steer::group_turn(&ins.iter().map(|i| i.turn).collect::<Vec<_>>());
        let torch = ins.iter().any(|i| i.torch);
        let walk = if marching {
            WALK_SPEED * (pace / COMFORT).clamp(0.85, 1.25)
        } else {
            0.0
        };
        {
            let p = &mut self.parties[pi];
            p.peek = ema(p.peek, turn, dt, 0.3);
        }
        let mut born = None;
        let at = self.parties[pi].at.clone();
        match at {
            At::Room {
                room,
                t,
                mut choice,
                mut held,
                apart,
            } => {
                let t = t + dt;
                // The torch in a dark room: its corners, its bats, a
                // cracked wall.
                let p = &mut self.parties[pi];
                p.torch = if torch { p.torch + dt } else { 0.0 };
                if p.torch >= TORCH_LOOK {
                    if !self.lit[room] {
                        self.lit[room] = true;
                        if self.maze.rooms[room].kind == RoomKind::Junction {
                            self.relics += CORNER_RELICS;
                        }
                        cues.push(Cue::Lit(room));
                        if room == self.maze.bat_room {
                            cues.push(Cue::Bats(room));
                        }
                    }
                    let mut found = None;
                    for &h in &self.maze.rooms[room].exits {
                        if self.maze.halls[h].gate == Gate::Hidden && !self.revealed[h] {
                            self.revealed[h] = true;
                            cues.push(Cue::Revealed(h));
                            found = Some(h);
                        }
                    }
                    if let Some(h) = found {
                        self.parties[pi].reveal = Some((h, 0.0));
                        // A new way: the choice is open again.
                        (choice, held) = (None, 0.0);
                    }
                }
                // A cracked wall giving way: they watch it, then go on.
                let p = &mut self.parties[pi];
                p.reveal = p
                    .reveal
                    .map(|(h, s)| (h, s + dt))
                    .filter(|&(_, s)| s < PASSAGE_SECS);
                let watching = p.reveal.is_some();
                // Each player's own clear turn.
                let own: Vec<Option<usize>> = ins
                    .iter()
                    .map(|i| {
                        if i.turn.abs() > CLEAR_TURN {
                            self.vote(room, i.turn, None)
                        } else {
                            None
                        }
                    })
                    .collect();
                let differ = players == 2
                    && n == 2
                    && own[0].is_some()
                    && own[1].is_some()
                    && own[0] != own[1]
                    && !watching;
                let apart = if differ { apart + dt } else { 0.0 };
                if differ && apart >= VOTE_HOLD && t >= LOOK_AROUND {
                    // They go their own ways.
                    let p = &mut self.parties[pi];
                    let mut q = p.clone();
                    q.slots = vec![p.slots[1]];
                    p.slots.truncate(1);
                    p.at = At::Room {
                        room,
                        t,
                        choice: own[0],
                        held: VOTE_HOLD,
                        apart: 0.0,
                    };
                    q.at = At::Room {
                        room,
                        t,
                        choice: own[1],
                        held: VOTE_HOLD,
                        apart: 0.0,
                    };
                    born = Some(q);
                } else {
                    let locked = choice.is_some() && held >= VOTE_HOLD;
                    let mut new = if n <= 2 {
                        let clear: Vec<usize> = own.iter().flatten().copied().collect();
                        if !clear.is_empty() && clear.iter().all(|&c| c == clear[0]) {
                            Some(clear[0])
                        } else if locked || !clear.is_empty() {
                            choice
                        } else {
                            self.vote(room, 0.0, choice)
                        }
                    } else {
                        let v = self.vote(room, turn, choice);
                        if locked && turn.abs() < CLEAR_TURN {
                            choice
                        } else {
                            v
                        }
                    };
                    if new.is_some_and(|h| !self.options(room).contains(&h)) {
                        new = None;
                    }
                    let p = &mut self.parties[pi];
                    if new.is_none() && t > GUIDE_AFTER {
                        new = self.maze.way_on(room);
                        if !p.led {
                            p.led = true;
                            cues.push(Cue::GuideLeads);
                        }
                    }
                    if new != choice {
                        if let Some(h) = new {
                            cues.push(Cue::Voted(h));
                        }
                    }
                    let held = if new == choice { held + dt } else { 0.0 };
                    p.speed = 0.0;
                    match new {
                        Some(h)
                            if held >= VOTE_HOLD && t >= LOOK_AROUND && walk > 0.0 && !watching =>
                        {
                            cues.push(Cue::Chose(h));
                            p.walks[h] += 1;
                            p.speed = walk;
                            p.torch = 0.0;
                            p.reveal = None;
                            p.at = At::Hall {
                                hall: h,
                                d: 0.0,
                                back: false,
                            };
                        }
                        _ => {
                            p.at = At::Room {
                                room,
                                t,
                                choice: new,
                                held,
                                apart,
                            }
                        }
                    }
                }
            }
            At::Hall { hall, d, back } => {
                let len = self.maze.hall_len(hall);
                let p = &mut self.parties[pi];
                if back {
                    p.speed = ema(p.speed, if marching { BACK_SPEED } else { 0.0 }, dt, 0.3);
                    let d = d - p.speed * dt;
                    if d <= 0.0 {
                        self.done[hall] = true;
                        let room = self.maze.halls[hall].from;
                        p.at = At::Room {
                            room,
                            t: LOOK_AROUND,
                            choice: None,
                            held: 0.0,
                            apart: 0.0,
                        };
                        cues.push(Cue::Arrived(room));
                    } else {
                        p.at = At::Hall { hall, d, back };
                    }
                    return None;
                }
                p.speed = ema(p.speed, walk, dt, 0.3);
                let d2 = d + p.speed * dt;
                let n = self.maze.halls[hall].relics;
                for j in 0..n {
                    let at = relic_d(len, n, j);
                    if d < at && d2 >= at && self.taken[hall] & (1 << j) == 0 {
                        self.taken[hall] |= 1 << j;
                        self.relics += 1;
                        cues.push(Cue::Relic(hall, j));
                    }
                }
                let door = len * DOOR_AT - 1.4;
                if let Some(kind) = self.maze.puzzle(hall) {
                    if !self.opened[hall] && d2 >= door {
                        p.speed = 0.0;
                        cues.push(Cue::GateReached(hall));
                        p.at = At::Gate {
                            hall,
                            puzzle: Puzzle::new(kind),
                            open: 0.0,
                            since: 0.0,
                        };
                        return None;
                    }
                }
                if d2 >= len {
                    let room = self.maze.halls[hall].to;
                    match self.maze.rooms[room].kind {
                        RoomKind::DeadEnd(f) => {
                            let secret = self.maze.halls[hall].gate == Gate::Hidden;
                            self.relics += f.relics(secret);
                            self.finds.push(f);
                            if f == Find::Map {
                                self.map_glow = 40.0;
                            }
                            cues.push(Cue::Found(room, f));
                            p.at = At::Find { room, t: 0.0 };
                        }
                        RoomKind::Treasure => {
                            if p.slots.len() >= players {
                                cues.push(Cue::Treasure);
                                p.at = At::Treasure { t: 0.0 };
                            } else {
                                cues.push(Cue::Waiting);
                                p.at = At::Wait { t: 0.0 };
                            }
                        }
                        _ => {
                            cues.push(Cue::Arrived(room));
                            p.at = At::Room {
                                room,
                                t: 0.0,
                                choice: None,
                                held: 0.0,
                                apart: 0.0,
                            };
                        }
                    }
                } else {
                    p.at = At::Hall { hall, d: d2, back };
                }
            }
            At::Gate {
                hall,
                mut puzzle,
                open,
                since,
            } => {
                let mut pc = Vec::new();
                let inp = puzzle::Input {
                    poses: ins.iter().map(|i| i.pose).collect(),
                    torch,
                    turns: ins.iter().map(|i| i.turn).collect(),
                };
                let solved = puzzle.step(&inp, dt, &mut pc);
                cues.extend(pc.into_iter().map(|c| Cue::Puzzle(hall, c)));
                let p = &mut self.parties[pi];
                if solved {
                    // Its light runs to the door first (GATE_LEAD), then
                    // the stone grinds up.
                    let s = since + dt;
                    if since < GATE_LEAD && s >= GATE_LEAD {
                        cues.push(Cue::DoorRising(hall));
                    }
                    let open = ((s - GATE_LEAD) / DOOR_SECS).clamp(0.0, 1.0);
                    if open >= 1.0 {
                        self.opened[hall] = true;
                        cues.push(Cue::DoorOpen(hall));
                        let len = self.maze.hall_len(hall);
                        p.at = At::Hall {
                            hall,
                            d: len * DOOR_AT - 1.4,
                            back: false,
                        };
                    } else {
                        p.at = At::Gate {
                            hall,
                            puzzle,
                            open,
                            since: s,
                        };
                    }
                } else {
                    p.at = At::Gate {
                        hall,
                        puzzle,
                        open,
                        since,
                    };
                }
            }
            At::Find { room, t } => {
                let t = t + dt;
                let hall = self.maze.rooms[room].parent.unwrap_or(0);
                let secs = match self.maze.rooms[room].kind {
                    RoomKind::DeadEnd(f) => {
                        f.reveal_secs(self.maze.halls[hall].gate == Gate::Hidden)
                    }
                    _ => 4.0,
                };
                let p = &mut self.parties[pi];
                if t > secs {
                    // The way on is behind them: they're asked to turn
                    // round (the game never turns or pulls them back).
                    cues.push(Cue::TurnBack);
                    p.speed = 0.0;
                    p.at = At::Turn {
                        room,
                        yaw: 0.0,
                        t: 0.0,
                        spin: 0.0,
                    };
                } else {
                    p.at = At::Find { room, t };
                }
            }
            At::Turn { room, yaw, t, spin } => {
                let t = t + dt;
                let hall = self.maze.rooms[room].parent.unwrap_or(0);
                // The explorers turn the way the family's bodies turn, as
                // fast as they turn (damped); once they lean one way, that
                // way stays the way round. A soft assist only for a
                // family that hasn't turned at all after TURN_ASSIST (as a
                // puzzle helps): a slow turn, never a pull backwards.
                let want = if turn.abs() > TURN_DEAD {
                    turn * TURN_RATE
                } else if t > TURN_ASSIST {
                    if yaw >= 0.0 {
                        TURN_ASSIST_RATE
                    } else {
                        -TURN_ASSIST_RATE
                    }
                } else {
                    0.0
                };
                let spin = ema(spin, want, dt, 0.25);
                let yaw = (yaw + spin * dt).clamp(-PI, PI);
                let p = &mut self.parties[pi];
                p.speed = 0.0;
                if yaw.abs() >= PI - 0.02 {
                    // Round: facing the way back. Marching walks it.
                    p.walks[hall] += 1;
                    cues.push(Cue::TurnedRound);
                    p.at = At::Hall {
                        hall,
                        d: self.maze.hall_len(hall),
                        back: true,
                    };
                } else {
                    p.at = At::Turn { room, yaw, t, spin };
                }
            }
            At::Wait { t } => {
                let p = &mut self.parties[pi];
                if p.slots.len() >= players {
                    cues.push(Cue::Treasure);
                    p.at = At::Treasure { t: 0.0 };
                } else {
                    p.at = At::Wait { t: t + dt };
                }
            }
            At::Treasure { t } => self.parties[pi].at = At::Treasure { t: t + dt },
        }
        born
    }

    /// Where a party stands on the plan, and which way it faces (a unit
    /// plan vector): in a room, the way in, turned towards the choice (or
    /// peeking the way they're turned).
    pub fn place(&self, p: &Party) -> (Vec2, Vec2) {
        let m = &self.maze;
        let hall_at = |h: usize, d: f32| {
            let a = m.rooms[m.halls[h].from].pos();
            let dir = dir_vec(m.hall_dir(h));
            (a + dir * d, dir)
        };
        match &p.at {
            At::Room { room, choice, .. } => {
                let ahead = dir_vec(m.room_dir(*room));
                let face = match choice {
                    Some(h) => (ahead + dir_vec(m.hall_dir(*h)) * 1.4).normalize_or(ahead),
                    None => {
                        // Peeking: the view turns with the body.
                        let a = p.peek.clamp(-1.0, 1.0) * 0.9;
                        let right = Vec2::new(-ahead.y, ahead.x);
                        (ahead * a.cos() + right * a.sin()).normalize_or(ahead)
                    }
                };
                (m.rooms[*room].pos(), face)
            }
            At::Hall { hall, d, back } => {
                let (pos, dir) = hall_at(*hall, *d);
                (pos, if *back { -dir } else { dir })
            }
            At::Gate { hall, .. } => hall_at(*hall, m.hall_len(*hall) * DOOR_AT - 1.4),
            At::Find { room, .. } => (m.rooms[*room].pos(), dir_vec(m.room_dir(*room))),
            At::Turn { room, yaw, .. } => {
                // (The same way round as a room's peek: a turn to the
                // right turns them to their right.)
                let ahead = dir_vec(m.room_dir(*room));
                let right = Vec2::new(-ahead.y, ahead.x);
                (
                    m.rooms[*room].pos(),
                    (ahead * yaw.cos() + right * yaw.sin()).normalize_or(ahead),
                )
            }
            At::Wait { .. } | At::Treasure { .. } => {
                let t = m.treasure();
                (
                    m.rooms[t].pos() + dir_vec(m.room_dir(t)) * -1.2,
                    dir_vec(m.room_dir(t)),
                )
            }
        }
    }
}

/// Where the j-th relic of a hall lies along it.
pub fn relic_d(len: f32, n: u32, j: u32) -> f32 {
    len * (j + 1) as f32 / (n + 1) as f32
}

/// A player on autopilot (DAD_AUTOPLAY): marches, turns towards the way
/// on, lifts the torch on entering a room, and solves the puzzles.
pub fn autopilot(e: &Explore, pi: usize) -> Intent {
    let p = &e.parties[pi];
    let mut i = Intent {
        drive: COMFORT,
        moving: true,
        ..Intent::default()
    };
    match &p.at {
        At::Room { room, t, .. } => {
            i.turn = e
                .maze
                .way_on(*room)
                .map_or(0.0, |h| e.maze.side_of(*room, h) * 0.8);
            i.torch = *t < LOOK_AROUND;
        }
        // Turning round after a find: the bots turn their bodies right.
        At::Turn { .. } => i.turn = 0.8,
        At::Gate { puzzle, .. } => {
            let (pose, torch, turn) = puzzle.bot();
            i.pose = pose;
            i.torch = torch;
            i.turn = turn;
        }
        _ => {}
    }
    i
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    /// The exploration with a brain (explore, party index, slot): seconds
    /// to the treasure (or None).
    pub fn explore(
        region: Region,
        slots: &[usize],
        secs: f32,
        brain: impl Fn(&Explore, usize, usize) -> Intent,
    ) -> (Option<f32>, Explore, Vec<Cue>) {
        let mut e = Explore::new(Maze::new(region), slots);
        let mut cues = Vec::new();
        let mut t = 0.0;
        while t < secs {
            let mut intents = vec![Intent::default(); 4];
            for (pi, p) in e.parties.iter().enumerate() {
                for &s in &p.slots {
                    intents[s] = brain(&e, pi, s);
                }
            }
            e.step(&intents, DT, &mut cues);
            t += DT;
            if e.finished() {
                return (Some(t), e, cues);
            }
        }
        (None, e, cues)
    }

    /// Marching and turned towards a side (-1, 0, 1); solving any puzzle.
    fn turning(e: &Explore, pi: usize, side: f32) -> Intent {
        let mut i = autopilot(e, pi);
        if matches!(e.parties[pi].at, At::Room { .. }) {
            i.turn = side * 0.8;
            i.torch = false;
        }
        i
    }

    /// At each room, the open exit that is NOT the way on when there is
    /// one (with the torch up: every cracked wall found): explores every
    /// dead end first.
    fn contrary(e: &Explore, pi: usize) -> Intent {
        let p = &e.parties[pi];
        let mut i = autopilot(e, pi);
        if let At::Room { room, t, .. } = p.at {
            let way = e.maze.way_on(room);
            i.torch = t < LOOK_AROUND + 0.5;
            i.turn = e
                .options(room)
                .into_iter()
                .find(|&h| Some(h) != way)
                .or(way)
                .map_or(0.0, |h| e.maze.side_of(room, h) * 0.8);
        }
        i
    }

    #[test]
    fn every_region_has_a_sound_temple() {
        for region in Region::ALL {
            let m = Maze::new(region);
            for (i, r) in m.rooms.iter().enumerate() {
                assert_eq!(r.parent.is_none(), i == 0);
                if let Some(p) = r.parent {
                    assert_eq!(m.halls[p].to, i);
                }
                for &h in &r.exits {
                    assert_eq!(m.halls[h].from, i);
                }
            }
            let cells: HashSet<_> = m.rooms.iter().map(|r| r.cell).collect();
            assert_eq!(cells.len(), m.rooms.len());
            for (h, hall) in m.halls.iter().enumerate() {
                let (a, b) = (m.rooms[hall.from].cell, m.rooms[hall.to].cell);
                assert!(
                    a.0 == b.0 || a.1 == b.1,
                    "{region:?}: hall {h} is not along the grid"
                );
                let len = (a.0 - b.0).abs() + (a.1 - b.1).abs();
                for k in 1..len {
                    let (dx, dy) = DIRS[m.hall_dir(h)];
                    assert!(
                        !cells.contains(&(a.0 + dx * k, a.1 + dy * k)),
                        "{region:?}: hall {h} runs through a room"
                    );
                }
            }
            let mut room = 0;
            let mut sides = Vec::new();
            let mut steps = 0;
            while m.rooms[room].kind != RoomKind::Treasure {
                let h = m.way_on(room).expect("a way on");
                if room != 0 {
                    sides.push(m.side_of(room, h));
                    assert!(
                        m.rooms[room].exits.len() >= 2,
                        "{region:?}: a junction with no choice"
                    );
                }
                room = m.halls[h].to;
                steps += 1;
            }
            assert_eq!(steps, JUNCTIONS + 1);
            assert_eq!(
                m.halls[m.rooms[room].parent.unwrap()].gate,
                Gate::Mirror,
                "the treasure is behind the mirror's door"
            );
            assert!(
                sides.contains(&-1.0) && sides.contains(&1.0),
                "{region:?}: {sides:?}"
            );
            assert_eq!(
                m.rooms
                    .iter()
                    .filter(|r| matches!(r.kind, RoomKind::DeadEnd(_)))
                    .count(),
                DEAD_ENDS
            );
            let gates = |g: Gate| m.halls.iter().filter(|h| h.gate == g).count();
            assert_eq!(
                (gates(Gate::Torch), gates(Gate::Mirror), gates(Gate::Hidden)),
                (1, 1, 1)
            );
            assert!(
                m.halls.iter().any(|h| h.gate == Gate::Torch && h.main),
                "the torch's door is on the way on"
            );
            assert_eq!(m.rooms[m.bat_room].kind, RoomKind::Junction);
        }
    }

    #[test]
    fn the_temples_differ_by_region() {
        let a: Vec<_> = Maze::new(Region::Jungle)
            .rooms
            .iter()
            .map(|r| r.cell)
            .collect();
        let b: Vec<_> = Maze::new(Region::Desert)
            .rooms
            .iter()
            .map(|r| r.cell)
            .collect();
        let c: Vec<_> = Maze::new(Region::Snow)
            .rooms
            .iter()
            .map(|r| r.cell)
            .collect();
        assert!(a != b && b != c && a != c);
    }

    #[test]
    fn turning_votes_for_the_exit_on_that_side() {
        let mut e = Explore::new(Maze::new(Region::Jungle), &[0]);
        e.revealed.iter_mut().for_each(|r| *r = true);
        let m = e.maze.clone();
        for room in 1..m.rooms.len() {
            if m.rooms[room].kind != RoomKind::Junction {
                continue;
            }
            for &h in &m.rooms[room].exits {
                let side = m.side_of(room, h);
                assert_eq!(
                    e.vote(room, side * 0.6, None),
                    Some(h),
                    "room {room}, side {side}"
                );
            }
            let ahead = m.rooms[room]
                .exits
                .iter()
                .copied()
                .find(|&h| m.side_of(room, h) == 0.0);
            assert_eq!(e.vote(room, 0.0, None), ahead);
            assert!(
                e.vote(room, 0.2, None)
                    .is_none_or(|h| m.side_of(room, h) == 0.0)
            );
        }
    }

    #[test]
    fn a_cracked_wall_hides_its_way_until_the_torch() {
        let m = Maze::new(Region::Desert);
        let h = m.halls.iter().position(|h| h.gate == Gate::Hidden).unwrap();
        let room = m.halls[h].from;
        let mut e = Explore::new(m, &[0]);
        assert!(!e.options(room).contains(&h));
        e.parties[0].at = At::Room {
            room,
            t: 0.0,
            choice: None,
            held: 0.0,
            apart: 0.0,
        };
        let mut cues = Vec::new();
        for _ in 0..30 {
            e.step(
                &[Intent {
                    torch: true,
                    ..Intent::default()
                }],
                DT,
                &mut cues,
            );
        }
        assert!(cues.contains(&Cue::Revealed(h)) && e.options(room).contains(&h));
    }

    /// A cracked wall's reveal: they stay in the room while it glows and
    /// sinks, then walk on by themselves (never longer than the reveal).
    #[test]
    fn a_secret_passage_is_watched_then_play_goes_on() {
        for region in Region::ALL {
            let m = Maze::new(region);
            let h = m.halls.iter().position(|h| h.gate == Gate::Hidden).unwrap();
            let room = m.halls[h].from;
            let mut e = Explore::new(m, &[0]);
            e.parties[0].at = At::Room {
                room,
                t: 0.0,
                choice: None,
                held: 0.0,
                apart: 0.0,
            };
            let (mut cues, mut t, mut found, mut left) = (Vec::new(), 0.0, None, None);
            while t < 20.0 && left.is_none() {
                let i = autopilot(&e, 0);
                e.step(&[i], DT, &mut cues);
                t += DT;
                if found.is_none() && cues.contains(&Cue::Revealed(h)) {
                    found = Some(t);
                }
                if matches!(e.parties[0].at, At::Hall { .. }) {
                    left = Some(t);
                }
            }
            let (found, left) = (found.expect("the wall found"), left.expect("they walk on"));
            assert!(
                left - found >= PASSAGE_SECS - DT * 2.0 && left - found < PASSAGE_SECS + 1.0,
                "{region:?}: walked on {} s after",
                left - found
            );
            assert!(e.parties[0].reveal.is_none());
        }
    }

    /// A discovery's reveal plays for its time (3-5 s), then they turn back
    /// by themselves.
    #[test]
    fn a_discovery_plays_its_reveal_then_turns_back() {
        for f in [Find::Idol, Find::Mural, Find::Map, Find::Cache] {
            for secret in [false, true] {
                assert!((3.0..=5.0).contains(&f.reveal_secs(secret)));
            }
        }
        let m = Maze::new(Region::Desert);
        let room = m
            .rooms
            .iter()
            .position(|r| r.kind == RoomKind::DeadEnd(Find::Idol))
            .unwrap();
        let hall = m.rooms[room].parent.unwrap();
        let mut e = Explore::new(m, &[0]);
        e.parties[0].at = At::Hall {
            hall,
            d: e.maze.hall_len(hall) - 0.5,
            back: false,
        };
        let (mut cues, mut t, mut at_find) = (Vec::new(), 0.0, 0.0);
        let march = [Intent {
            moving: true,
            drive: COMFORT,
            ..Intent::default()
        }];
        while t < 10.0 && !cues.contains(&Cue::TurnBack) {
            e.step(&march, DT, &mut cues);
            t += DT;
            if matches!(e.parties[0].at, At::Find { .. }) {
                at_find += DT;
            }
        }
        assert!(cues.contains(&Cue::TurnBack));
        assert!(
            (at_find - Find::Idol.reveal_secs(false)).abs() < DT * 2.0,
            "{at_find} s at the idol"
        );
    }

    #[test]
    fn following_the_light_finds_the_treasure_in_about_a_minute() {
        for region in Region::ALL {
            for slots in [vec![0], vec![1], vec![0, 1]] {
                let (t, e, cues) = explore(region, &slots, 300.0, |e, pi, _| autopilot(e, pi));
                let t = t.unwrap_or_else(|| panic!("{region:?}: stuck at {:?}", e.parties[0].at));
                // (About 11 s of it are the reveals: the secret passage,
                // the two doors' light, the treasure.)
                assert!((45.0..80.0).contains(&t), "{region:?}: {t} s");
                assert!(e.finds.is_empty(), "the guided way meets no dead end");
                assert!(e.relics >= 20, "{region:?}: {} relics", e.relics);
                assert!(
                    cues.iter()
                        .any(|c| matches!(c, Cue::Puzzle(_, puzzle::Cue::SwitchFound)))
                        && cues
                            .iter()
                            .any(|c| matches!(c, Cue::Puzzle(_, puzzle::Cue::BeamOn)))
                );
                assert!(cues.iter().any(|c| matches!(c, Cue::Bats(_))));
                assert!(!cues.contains(&Cue::Split));
            }
        }
    }

    /// The can't-get-lost guarantee: whatever is chosen, the treasure is
    /// reached, no hall walked more than twice (in and back), the way on
    /// only once.
    #[test]
    fn you_cannot_get_lost_whatever_you_choose() {
        let policies: Vec<(&str, Box<dyn Fn(&Explore, usize) -> Intent>)> = vec![
            ("every dead end first", Box::new(contrary)),
            (
                "always left",
                Box::new(|e: &Explore, pi| turning(e, pi, -1.0)),
            ),
            (
                "always right",
                Box::new(|e: &Explore, pi| turning(e, pi, 1.0)),
            ),
            (
                "never turning",
                Box::new(|e: &Explore, pi| turning(e, pi, 0.0)),
            ),
            (
                "turning back and forth",
                Box::new(|e: &Explore, pi| turning(e, pi, (e.clock * 0.9).sin())),
            ),
        ];
        for region in Region::ALL {
            for (name, p) in &policies {
                let (t, e, _) = explore(region, &[0], 400.0, |e, pi, _| p(e, pi));
                let t =
                    t.unwrap_or_else(|| panic!("{region:?} {name}: lost at {:?}", e.parties[0].at));
                let walks = &e.parties[0].walks;
                assert!(
                    walks.iter().all(|&w| w <= 2),
                    "{region:?} {name}: {walks:?}"
                );
                for (h, hall) in e.maze.halls.iter().enumerate() {
                    if hall.main {
                        assert!(walks[h] <= 1, "{region:?} {name}: the way on walked twice");
                    }
                }
                assert!(t < 200.0, "{region:?} {name}: {t} s");
            }
        }
    }

    /// Standing still the temple waits; a puzzle reached still solves
    /// itself.
    #[test]
    fn standing_still_waits_and_puzzles_solve_themselves() {
        let (t, e, _) = explore(Region::Snow, &[0], 30.0, |_, _, _| Intent::default());
        assert!(t.is_none() && matches!(e.parties[0].at, At::Room { room: 0, .. }));
        // Marching only (no torch, no turning): every puzzle opens on its
        // own, about 30 s each.
        let (t, _, cues) = explore(Region::Snow, &[0], 400.0, |e, pi, _| Intent {
            pose: None,
            torch: false,
            turn: if matches!(e.parties[pi].at, At::Gate { .. }) {
                0.0
            } else {
                autopilot(e, pi).turn
            },
            ..autopilot(e, pi)
        });
        assert!(t.is_some());
        assert_eq!(
            cues.iter()
                .filter(|c| matches!(c, Cue::DoorOpen(_)))
                .count(),
            2
        );
    }

    #[test]
    fn dead_ends_hold_a_discovery_and_the_torch_finds_the_rest() {
        let (_, e, cues) = explore(Region::Jungle, &[0], 400.0, |e, pi, _| contrary(e, pi));
        assert_eq!(e.finds.len(), DEAD_ENDS);
        assert_eq!(
            e.relics,
            e.maze.relic_total(),
            "every relic, exploring everything"
        );
        assert!(cues.iter().any(|c| matches!(c, Cue::Revealed(_))));
        for (h, hall) in e.maze.halls.iter().enumerate() {
            if !hall.main {
                assert!(e.done[h], "a dead end left open");
            }
        }
    }

    #[test]
    fn footprints_show_after_a_while_without_a_choice() {
        let m = Maze::new(Region::Snow);
        let room = (1..m.rooms.len()).find(|&r| {
            m.rooms[r].kind == RoomKind::Junction
                && !m.rooms[r].exits.iter().any(|&h| m.side_of(r, h) == 0.0)
        });
        let Some(room) = room else { return };
        let mut e = Explore::new(m, &[0]);
        e.parties[0].at = At::Room {
            room,
            t: 0.0,
            choice: None,
            held: 0.0,
            apart: 0.0,
        };
        let mut cues = Vec::new();
        let march = [Intent {
            moving: true,
            drive: COMFORT,
            ..Intent::default()
        }];
        for _ in 0..(1.0 / DT) as usize {
            e.step(&march, DT, &mut cues);
        }
        assert_eq!(e.hint(&e.parties[0]), None);
        for _ in 0..((HINT_AFTER + 0.5) / DT) as usize {
            e.step(&march, DT, &mut cues);
        }
        assert_eq!(e.hint(&e.parties[0]), e.maze.way_on(room));
        for _ in 0..((GUIDE_AFTER + 2.0) / DT) as usize {
            e.step(&march, DT, &mut cues);
        }
        assert!(cues.contains(&Cue::GuideLeads));
    }

    /// Two players turning to different exits go their own ways, walk on
    /// their own, and are one party again at the treasure at the latest.
    #[test]
    fn two_players_go_their_own_ways_and_meet_again() {
        let mut splits = 0;
        for region in Region::ALL {
            // A junction whose way on and dead end are both to the sides.
            let m = Maze::new(region);
            let Some(room) = (1..m.rooms.len()).find(|&r| {
                m.rooms[r].kind == RoomKind::Junction
                    && m.rooms[r]
                        .exits
                        .iter()
                        .all(|&h| m.side_of(r, h) != 0.0 && m.halls[h].gate != Gate::Hidden)
            }) else {
                continue;
            };
            let dead = m.rooms[room]
                .exits
                .iter()
                .copied()
                .find(|&h| !m.halls[h].main)
                .unwrap();
            let (t, e, cues) = explore(region, &[0, 1], 400.0, |e, pi, slot| {
                let mut i = autopilot(e, pi);
                // There, Red heads for the dead end while Blue goes on.
                if matches!(e.parties[pi].at, At::Room { room: r, .. } if r == room)
                    && slot == 0
                    && !e.done[dead]
                {
                    i.turn = e.maze.side_of(room, dead) * 0.8;
                }
                i
            });
            assert!(
                t.is_some(),
                "{region:?}: {:?}",
                e.parties.iter().map(|p| &p.at).collect::<Vec<_>>()
            );
            assert!(cues.contains(&Cue::Split), "{region:?}");
            let split = cues.iter().position(|c| *c == Cue::Split).unwrap();
            assert!(cues[split..].contains(&Cue::Merged), "{region:?}");
            assert!(e.finds.len() == 1);
            assert_eq!(e.parties.len(), 1);
            assert_eq!(e.parties[0].slots, vec![0, 1]);
            splits += 1;
        }
        assert!(splits >= 1, "no region has a junction to split at");
    }

    /// Apart, someone standing still is caught up at the treasure.
    #[test]
    fn the_treasure_waits_then_catches_up() {
        let mut e = Explore::new(Maze::new(Region::Desert), &[0, 1]);
        // Blue has wandered into a dead end and stays there.
        let dead = e
            .maze
            .rooms
            .iter()
            .position(|r| matches!(r.kind, RoomKind::DeadEnd(_)))
            .unwrap();
        let mut q = e.parties[0].clone();
        q.slots = vec![1];
        q.at = At::Room {
            room: dead,
            t: 5.0,
            choice: None,
            held: 0.0,
            apart: 0.0,
        };
        e.parties[0].slots = vec![0];
        e.parties.push(q);
        let mut cues = Vec::new();
        let mut t = 0.0;
        while !e.finished() && t < 300.0 {
            let mut intents = vec![Intent::default(); 4];
            for (pi, p) in e.parties.iter().enumerate() {
                if p.slots.contains(&0) {
                    intents[0] = autopilot(&e, pi);
                }
            }
            e.step(&intents, DT, &mut cues);
            t += DT;
        }
        assert!(e.finished());
        assert!(cues.contains(&Cue::Waiting) && cues.contains(&Cue::CaughtUp(1)));
    }
}
