//! The frogs and the rules of the hop.
//!
//! Each player is a frog on a lily pad. Their turn aims (straight ahead
//! facing the TV, up to 60 degrees either way), and the pad the aim points
//! at lights up: that is where a jump goes. Aiming is forgiving: the pad
//! nearest the aim within 36 degrees is the target, and the target only
//! changes when another pad is clearly nearer the aim (no flicker).
//!
//! - **Hop** (jump in place): to a pad in the next row, up to 5 m.
//! - **Big leap** (crouch, then jump): up to two rows on, or over wide
//!   water, up to 8.3 m; it flies through any fireflies on the way. A big
//!   leap never passes a meeting lily.
//! - **Splash**: a hop aimed at open water, or one too short for wide
//!   water, lands in the pond: a splash, the frog bobs up, swims to the
//!   pad it was heading for and climbs on. That's all: no miss, nothing
//!   lost, and the bud there still blooms.
//! - **Blooms**: landing on a pad with a bud opens it into a water lily in
//!   the frog's colour. Fireflies over a pad fly to the frog that lands.
//! - **Meeting lilies**: with two frogs, the first to arrive waits (a jump
//!   is a happy hop on the spot) until the other lands; then the lily
//!   bursts into a golden lotus together. Alone, it blooms at once.
//! - **Nobody is left behind**: a frog three rows behind the other gets
//!   helper leaps (every jump a big leap), and a frog nobody has jumped
//!   for in a while hops on by itself toward the guide's pad.
//! - **Home**: the family's giant lily at the end. Everyone home ends the
//!   pond.
//!
//! [`Autopilot`] plays a frog for the desktop's bots and the tests.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::Vec3;

use crate::gesture::Jump;
use crate::pond::{GOLD, HOP_REACH, LEAP_REACH, PadKind, Pond, Rand, SHARED, Spec};

/// The aim at full turn, and the cone a pad must be in.
pub const AIM_DEGREES: f32 = 60.0;
pub const CONE_DEGREES: f32 = 36.0;
/// The current target is kept unless another is this much nearer the aim.
const KEEP_DEGREES: f32 = 7.0;
/// A hop and a big leap: how long in the air (s) and how high (m).
pub const HOP_SECS: f32 = 0.72;
pub const HOP_HEIGHT: f32 = 1.0;
pub const LEAP_SECS: f32 = 1.1;
pub const LEAP_HEIGHT: f32 = 2.1;
/// A splash short of the aim: how far a hop and a leap go.
const HOP_SPLASH: f32 = 3.3;
const LEAP_SPLASH: f32 = 6.0;
/// Sitting this long after landing before the next jump counts (s).
pub const SETTLE: f32 = 0.3;
/// The splash: bobbing (s), then swimming (m/s), then climbing on (s).
const BOB_SECS: f32 = 0.9;
const SWIM_SPEED: f32 = 1.8;
const CLIMB_SECS: f32 = 0.4;
/// A happy hop on the spot (waiting on a meeting lily).
const SPOT_SECS: f32 = 0.5;
const SPOT_HEIGHT: f32 = 0.45;
/// Nobody jumped for this long: the frog hops on by itself (the guide
/// leads). Sooner while the other frog waits on a meeting lily.
pub const HELP_SECS: f32 = 14.0;
const HELP_WAITED: f32 = 8.0;
/// A frog this many rows behind the other gets helper leaps.
const BEHIND_ROWS: usize = 3;
/// Fireflies in the air are caught within this of the frog (m).
const CATCH: f32 = 1.2;
/// Where frogs sit on a shared lily (m apart).
pub const MEET_SPOT: f32 = 3.0;
const HOME_SPOT: f32 = 1.7;
const SHARE_SPOT: f32 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Sit,
    /// In the air: from, to (feet), how far through (s), how long, how
    /// high; the pad it lands on (None: the water).
    Air {
        from: Vec3,
        to: Vec3,
        t: f32,
        dur: f32,
        height: f32,
        pad: Option<usize>,
        leap: bool,
    },
    /// In the water: bobbing up.
    Splash {
        t: f32,
    },
    /// Swimming to a pad.
    Swim {
        pad: usize,
    },
}

/// What a frog wants this frame (from the player's body, or the
/// autopilot).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub jump: Option<Jump>,
    /// -1 .. 1 (AIM_DEGREES at 1), to the player's right positive.
    pub aim: f32,
    /// 0..1: how low they crouch (the frog squashes).
    pub crouch: f32,
    /// A big leap is charged (the target shows for a leap).
    pub charged: bool,
    pub croak: bool,
}

#[derive(Clone, Debug)]
pub struct Frog {
    pub slot: usize,
    pub lane: u8,
    /// The pad it sits on, or last sat on.
    pub pad: usize,
    /// Where its feet are.
    pub pos: Vec3,
    /// Which way it faces (radians, 0 along -z, positive to the right).
    pub yaw: f32,
    pub phase: Phase,
    /// Seconds on this pad, and since its player last jumped.
    pub sit: f32,
    pub idle: f32,
    pub aim: f32,
    pub crouch: f32,
    pub charged: bool,
    /// Where a jump would go now: the pad (None: the water) and the point.
    pub target: Option<usize>,
    pub target_at: Vec3,
    pub blooms: u32,
    pub fireflies: u32,
    pub hops: u32,
    pub leaps: u32,
    pub splashes: u32,
    pub waiting: bool,
    pub home: bool,
    /// The next jump is helped (a leap for a frog left behind).
    pub helped: bool,
}

impl Frog {
    fn new(slot: usize, lane: u8, pad: usize, pos: Vec3) -> Frog {
        Frog {
            slot,
            lane,
            pad,
            pos,
            yaw: 0.0,
            phase: Phase::Sit,
            sit: 1.0,
            idle: 0.0,
            aim: 0.0,
            crouch: 0.0,
            charged: false,
            target: None,
            target_at: pos,
            blooms: 0,
            fireflies: 0,
            hops: 0,
            leaps: 0,
            splashes: 0,
            waiting: false,
            home: false,
            helped: false,
        }
    }

    /// The row it's on (or swimming to).
    pub fn row(&self, pond: &Pond) -> usize {
        match self.phase {
            Phase::Swim { pad } => pond.pads[pad].row,
            Phase::Air { pad: Some(p), .. } => pond.pads[p].row,
            _ => pond.pads[self.pad].row,
        }
    }

    pub fn sitting(&self) -> bool {
        self.phase == Phase::Sit
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Jump {
        slot: usize,
        leap: bool,
        help: bool,
    },
    Land {
        slot: usize,
        pad: usize,
        leap: bool,
    },
    Bloom {
        slot: usize,
        pad: usize,
    },
    /// A meeting lily bloomed (together, or alone).
    BigBloom {
        pad: usize,
        together: bool,
    },
    Firefly {
        slot: usize,
        index: usize,
        at: Vec3,
    },
    Splash {
        slot: usize,
        at: Vec3,
    },
    Climb {
        slot: usize,
        pad: usize,
    },
    /// A happy hop on the spot (waiting for the other frog).
    Spot {
        slot: usize,
    },
    Home {
        slot: usize,
    },
    AllHome,
    Croak {
        slot: usize,
    },
}

/// One round on a pond.
#[derive(Clone, Debug)]
pub struct Hop {
    pub pond: Pond,
    pub frogs: Vec<Frog>,
    pub time: f32,
    /// Flowers bloomed and fireflies caught, everyone's together.
    pub blooms: u32,
    pub fireflies: u32,
    /// Meeting lilies bloomed together.
    pub together: u32,
    pub done: bool,
}

/// Radians to the aim's -1..1.
fn aim_of(angle: f32) -> f32 {
    angle / AIM_DEGREES.to_radians()
}

/// The angle of a step on the water (0 along -z, positive to +x).
pub fn heading(d: Vec2) -> f32 {
    d.x.atan2(-d.y)
}

fn wrap(a: f32) -> f32 {
    let mut a = a;
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// The arc of a jump at `k` (0..1): from and to (feet), and how high.
pub fn arc(from: Vec3, to: Vec3, height: f32, k: f32) -> Vec3 {
    from.lerp(to, k) + Vec3::Y * (4.0 * height * k * (1.0 - k))
}

impl Hop {
    /// A round on `pond` for these players (by slot, left to right).
    pub fn new(pond: Pond, slots: &[usize]) -> Hop {
        let mut hop = Hop {
            pond,
            frogs: Vec::new(),
            time: 0.0,
            blooms: 0,
            fireflies: 0,
            together: 0,
            done: false,
        };
        let n = slots.len().max(1);
        for (i, &slot) in slots.iter().enumerate() {
            let lane = if hop.pond.lanes == 2 && n == 2 {
                i as u8
            } else {
                0
            };
            let pad = hop.pond.start(lane);
            hop.frogs.push(Frog::new(slot, lane, pad, Vec3::ZERO));
        }
        for i in 0..hop.frogs.len() {
            let at = hop.spot(i, hop.frogs[i].pad);
            hop.frogs[i].pos = Vec3::new(at.x, 0.0, at.y);
            hop.frogs[i].target_at = hop.frogs[i].pos;
        }
        hop
    }

    /// Where frog `i` sits on `pad` (its share of a shared lily).
    pub fn spot(&self, i: usize, pad: usize) -> Vec2 {
        let p = &self.pond.pads[pad];
        let c = p.pos(self.time);
        let (k, n, gap) = match p.kind {
            PadKind::Meet => (i, self.frogs.len(), MEET_SPOT),
            PadKind::Home => (i, self.frogs.len(), HOME_SPOT),
            _ => {
                // Frogs sharing a lane share its pads (a late joiner).
                let lane = self.frogs[i].lane;
                let mates: Vec<usize> = (0..self.frogs.len())
                    .filter(|&j| self.frogs[j].lane == lane)
                    .collect();
                (
                    mates.iter().position(|&j| j == i).unwrap_or(0),
                    mates.len(),
                    SHARE_SPOT,
                )
            }
        };
        let x = (k as f32 - (n as f32 - 1.0) * 0.5) * gap;
        // The home lily: a little further on, so the family has room behind.
        let z = if p.kind == PadKind::Home { 0.9 } else { 0.0 };
        c + Vec2::new(x, z)
    }

    /// The pad a jump from frog `i` would land on, aimed `aim` (-1..1),
    /// as a big leap or not; None: the water, at the point returned.
    pub fn pick(
        &self,
        i: usize,
        aim: f32,
        leap: bool,
        keep: Option<usize>,
    ) -> (Option<usize>, Vec2) {
        let f = &self.frogs[i];
        let from = flat(f.pos);
        let row = self.pond.pads[f.pad].row;
        let stop = self.pond.next_stop(row);
        let last = if leap { (row + 2).min(stop) } else { row + 1 };
        let (reach, secs) = if leap {
            (LEAP_REACH, LEAP_SECS)
        } else {
            (HOP_REACH, HOP_SECS)
        };
        let want = aim.clamp(-1.0, 1.0) * AIM_DEGREES.to_radians();
        let cone = CONE_DEGREES.to_radians();
        let off = |pad: usize| -> Option<f32> {
            let d = self.landing(i, pad, secs) - from;
            (d.length() <= reach + self.pond.pads[pad].r * 0.5)
                .then(|| wrap(heading(d) - want).abs())
        };
        // A big leap goes as far as it can (the furthest row with a pad in
        // the cone); a hop to the next row.
        for r in (row + 1..=last.min(self.pond.rows.len() - 1)).rev() {
            let mut best: Option<(usize, f32)> = None;
            for (k, p) in self.pond.pads.iter().enumerate() {
                if p.row != r || !self.pond.lands(k, f.lane) {
                    continue;
                }
                if let Some(a) = off(k).filter(|&a| a <= cone) {
                    if best.is_none_or(|(_, b)| a < b) {
                        best = Some((k, a));
                    }
                }
            }
            if let Some((k, a)) = best {
                // The pad already lit stays lit unless this one is clearly
                // nearer the aim.
                if let Some(kept) = keep.filter(|&kp| kp != k && self.pond.pads[kp].row == r) {
                    if off(kept).is_some_and(|ka| ka <= cone && ka < a + KEEP_DEGREES.to_radians())
                    {
                        return (Some(kept), self.landing(i, kept, secs));
                    }
                }
                return (Some(k), self.landing(i, k, secs));
            }
        }
        let dist = if leap { LEAP_SPLASH } else { HOP_SPLASH };
        (None, from + Vec2::new(want.sin(), -want.cos()) * dist)
    }

    /// Where frog `i` lands on `pad` after `secs` (a drifting pad moves).
    fn landing(&self, i: usize, pad: usize, secs: f32) -> Vec2 {
        let p = &self.pond.pads[pad];
        self.spot(i, pad) + (p.pos(self.time + secs) - p.pos(self.time))
    }

    /// The pad the guide shows frog `i`: the next row's, a bud first, the
    /// one nearest the lane's middle; over wide water the golden lotus (a
    /// big leap). With the aim to reach it.
    pub fn suggest(&self, i: usize) -> Option<(usize, bool, f32)> {
        let f = &self.frogs[i];
        let row = self.pond.pads[f.pad].row;
        if row + 1 >= self.pond.rows.len() || f.home {
            return None;
        }
        let wide = self.pond.rows[row + 1].spec == Spec::Wide;
        let from = flat(f.pos);
        let reach = if wide { LEAP_REACH } else { HOP_REACH };
        let mut best: Option<(usize, f32)> = None;
        for (k, p) in self.pond.pads.iter().enumerate() {
            if p.row != row + 1 || !self.pond.lands(k, f.lane) {
                continue;
            }
            let at = self.spot(i, k);
            let d = at - from;
            if d.length() > reach + p.r * 0.5 || wrap(heading(d)).abs() > AIM_DEGREES.to_radians() {
                continue;
            }
            let lx = self.pond.lane_x(f.lane, p.at.y);
            let score = (p.at.x - lx).abs() * 0.3 + wrap(heading(d)).abs() * 0.5
                - if p.bud() { 2.0 } else { 0.0 }
                - if p.firefly.is_some() { 0.6 } else { 0.0 };
            if best.is_none_or(|(_, b)| score < b) {
                best = Some((k, score));
            }
        }
        best.map(|(k, _)| (k, wide, aim_of(wrap(heading(self.spot(i, k) - from)))))
    }

    /// Player `slot` joins mid-round: a free lane if there is one (beside
    /// the other frog's row), else beside the other frog on its pads.
    pub fn join(&mut self, slot: usize) {
        if self.frogs.iter().any(|f| f.slot == slot) {
            return;
        }
        let Some(other) = self.frogs.first().cloned() else {
            let pad = self.pond.start(0);
            self.frogs.push(Frog::new(slot, 0, pad, Vec3::ZERO));
            self.settle_on(self.frogs.len() - 1, pad);
            return;
        };
        let free = (self.pond.lanes == 2)
            .then(|| (0..2u8).find(|l| self.frogs.iter().all(|f| f.lane != *l)))
            .flatten();
        let row = self.pond.pads[other.pad].row;
        let (lane, pad) = match free {
            Some(l) => {
                let pad = self
                    .pond
                    .pads
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.row <= row && (p.lane == l || p.lane == SHARED))
                    .max_by_key(|(_, p)| p.row)
                    .map_or(self.pond.start(l), |(k, _)| k);
                (l, pad)
            }
            None => (other.lane, other.pad),
        };
        let mut f = Frog::new(slot, lane, pad, other.pos);
        f.yaw = other.yaw;
        self.frogs.push(f);
        // Left to right by slot (lanes too).
        self.frogs.sort_by_key(|f| (f.lane, f.slot));
        let i = self.frogs.iter().position(|f| f.slot == slot).unwrap();
        self.settle_on(i, pad);
    }

    /// Player `slot` left: their frog goes, and the others hop on (one
    /// waiting on a meeting lily for them has it bloom now).
    pub fn leave(&mut self, slot: usize, events: &mut Vec<Event>) {
        self.frogs.retain(|f| f.slot != slot);
        if let Some(pad) = self.frogs.iter().find(|f| f.waiting).map(|f| f.pad) {
            self.meet(pad, events);
        }
        if !self.frogs.is_empty() && self.frogs.iter().all(|f| f.home) && !self.done {
            self.done = true;
            events.push(Event::AllHome);
        }
    }

    /// Starts every frog at `row` (or the last pad of its lane before it):
    /// a start option for looking at the far end of a pond.
    pub fn skip_to(&mut self, row: usize) {
        let row = row.min(self.pond.rows.len() - 2);
        for i in 0..self.frogs.len() {
            let lane = self.frogs[i].lane;
            let pad = (0..self.pond.pads.len())
                .filter(|&k| self.pond.pads[k].row <= row && self.pond.lands(k, lane))
                .max_by_key(|&k| self.pond.pads[k].row);
            if let Some(p) = pad {
                self.settle_on(i, p);
                self.frogs[i].sit = 1.0;
            }
        }
    }

    fn settle_on(&mut self, i: usize, pad: usize) {
        let at = self.spot(i, pad);
        let f = &mut self.frogs[i];
        f.pad = pad;
        f.pos = Vec3::new(at.x, 0.0, at.y);
        f.phase = Phase::Sit;
        f.sit = 0.0;
        f.home = self.pond.pads[pad].kind == PadKind::Home;
    }

    /// One frame: each frog's intent (by frog index), dt.
    pub fn step(&mut self, intents: &[Intent], dt: f32, events: &mut Vec<Event>) {
        self.time += dt;
        for i in 0..self.frogs.len() {
            let it = intents.get(i).copied().unwrap_or_default();
            self.step_frog(i, it, dt, events);
        }
    }

    fn step_frog(&mut self, i: usize, it: Intent, dt: f32, events: &mut Vec<Event>) {
        let slot = self.frogs[i].slot;
        {
            let f = &mut self.frogs[i];
            f.aim = it.aim.clamp(-1.0, 1.0);
            f.crouch = it.crouch;
            f.charged = it.charged;
        }
        if it.croak {
            events.push(Event::Croak { slot });
        }
        match self.frogs[i].phase {
            Phase::Sit => self.sit(i, it, dt, events),
            Phase::Air {
                from,
                to,
                t,
                dur,
                height,
                pad,
                leap,
            } => {
                let t = t + dt;
                let k = (t / dur).min(1.0);
                let pos = arc(from, to, height, k);
                self.frogs[i].pos = pos;
                if to != from {
                    let want = heading(flat(to - from));
                    let f = &mut self.frogs[i];
                    f.yaw += wrap(want - f.yaw) * (1.0 - (-dt / 0.08).exp());
                }
                // Fireflies in the air fly to the frog passing through.
                for (k, ff) in self.pond.fireflies.iter_mut().enumerate() {
                    if !ff.caught && ff.pad.is_none() && ff.at.distance(pos + Vec3::Y * 0.3) < CATCH
                    {
                        ff.caught = true;
                        self.fireflies += 1;
                        self.frogs[i].fireflies += 1;
                        events.push(Event::Firefly {
                            slot,
                            index: k,
                            at: ff.at,
                        });
                    }
                }
                if t < dur {
                    self.frogs[i].phase = Phase::Air {
                        from,
                        to,
                        t,
                        dur,
                        height,
                        pad,
                        leap,
                    };
                    return;
                }
                match pad {
                    Some(p) => self.land(i, p, leap, events),
                    None => {
                        let f = &mut self.frogs[i];
                        f.phase = Phase::Splash { t: 0.0 };
                        f.splashes += 1;
                        f.pos.y = 0.0;
                        events.push(Event::Splash { slot, at: f.pos });
                    }
                }
            }
            Phase::Splash { t } => {
                let t = t + dt;
                if t < BOB_SECS {
                    self.frogs[i].phase = Phase::Splash { t };
                    return;
                }
                // Swim to the pad it was heading for: the nearest pad on
                // from where it came down (within the next stop).
                let pad = self.swim_to(i);
                self.frogs[i].phase = Phase::Swim { pad };
            }
            Phase::Swim { pad } => {
                let goal = self.spot(i, pad);
                let r = self.pond.pads[pad].r;
                let f = &mut self.frogs[i];
                let d = goal - flat(f.pos);
                let dist = d.length();
                if dist > 0.01 {
                    f.yaw += wrap(heading(d) - f.yaw) * (1.0 - (-dt / 0.3).exp());
                }
                // Climb on from the pad's rim.
                if dist < r * 0.85 {
                    let from = f.pos;
                    let to = Vec3::new(goal.x, 0.0, goal.y);
                    f.phase = Phase::Air {
                        from,
                        to,
                        t: 0.0,
                        dur: CLIMB_SECS,
                        height: 0.35,
                        pad: Some(pad),
                        leap: false,
                    };
                    events.push(Event::Climb { slot, pad });
                    return;
                }
                let step = (SWIM_SPEED * dt).min(dist);
                let v = d / dist.max(1e-4) * step;
                f.pos += Vec3::new(v.x, 0.0, v.y);
            }
        }
    }

    fn swim_to(&self, i: usize) -> usize {
        let f = &self.frogs[i];
        let row = self.pond.pads[f.pad].row;
        let stop = self.pond.next_stop(row);
        let at = flat(f.pos);
        let mut best = (f.pad, f32::MAX);
        for (k, p) in self.pond.pads.iter().enumerate() {
            if p.row <= row || p.row > stop || !self.pond.lands(k, f.lane) {
                continue;
            }
            // Nearest, and not past where it came down.
            let d = p.pos(self.time).distance(at) - p.r + (p.row - row - 1) as f32 * 1.5;
            if d < best.1 {
                best = (k, d);
            }
        }
        best.0
    }

    fn sit(&mut self, i: usize, it: Intent, dt: f32, events: &mut Vec<Event>) {
        let slot = self.frogs[i].slot;
        let pad = self.frogs[i].pad;
        // Riding the pad (it drifts).
        let at = self.spot(i, pad);
        let n = self.frogs.len();
        let (other_row, other_waits) = if n > 1 {
            let o = self.frogs.iter().filter(|g| g.slot != slot);
            (
                o.clone().map(|g| g.row(&self.pond)).max().unwrap_or(0),
                o.clone().any(|g| g.waiting),
            )
        } else {
            (0, false)
        };
        let row = self.pond.pads[pad].row;
        let (target, target_at) = self.pick(
            i,
            it.aim,
            it.charged || self.frogs[i].helped,
            self.frogs[i].target,
        );
        {
            let f = &mut self.frogs[i];
            f.pos = Vec3::new(at.x, 0.0, at.y);
            f.sit += dt;
            f.idle += dt;
            f.target = target;
            f.target_at = Vec3::new(target_at.x, 0.0, target_at.y);
            f.helped = n > 1 && other_row >= row + BEHIND_ROWS;
            // Facing where it would go (the player's turn, seen at once).
            let want = if f.home {
                0.0
            } else {
                wrap(heading(target_at - Vec2::new(at.x, at.y)))
            };
            f.yaw += wrap(want - f.yaw) * (1.0 - (-dt / 0.25).exp());
        }
        if self.frogs[i].home || self.frogs[i].sit < SETTLE {
            return;
        }
        let waiting = self.frogs[i].waiting;
        // The guide leads a frog nobody has jumped for.
        let help_after = if other_waits { HELP_WAITED } else { HELP_SECS };
        let mut jump = it.jump;
        let mut aim = it.aim;
        let mut helped = false;
        if jump.is_none() && !waiting && self.frogs[i].idle > help_after {
            if let Some((_, leap, a)) = self.suggest(i) {
                jump = Some(if leap { Jump::Leap } else { Jump::Hop });
                aim = a;
                helped = true;
            }
        }
        let Some(j) = jump else { return };
        self.frogs[i].idle = 0.0;
        if waiting {
            // A happy hop on the spot while the other frog comes.
            let p = self.frogs[i].pos;
            self.frogs[i].phase = Phase::Air {
                from: p,
                to: p,
                t: 0.0,
                dur: SPOT_SECS,
                height: SPOT_HEIGHT,
                pad: Some(pad),
                leap: false,
            };
            events.push(Event::Spot { slot });
            return;
        }
        let leap = j == Jump::Leap || self.frogs[i].helped;
        let help = helped || (self.frogs[i].helped && j == Jump::Hop);
        let shown = leap == (it.charged || self.frogs[i].helped);
        let (to_pad, to) = self.pick(
            i,
            aim,
            leap,
            if helped || !shown {
                None
            } else {
                self.frogs[i].target
            },
        );
        let from = self.frogs[i].pos;
        let (dur, height) = if leap {
            (LEAP_SECS, LEAP_HEIGHT)
        } else {
            (HOP_SECS, HOP_HEIGHT)
        };
        let f = &mut self.frogs[i];
        f.phase = Phase::Air {
            from,
            to: Vec3::new(to.x, 0.0, to.y),
            t: 0.0,
            dur,
            height,
            pad: to_pad,
            leap,
        };
        f.waiting = false;
        if leap {
            f.leaps += 1;
        } else {
            f.hops += 1;
        }
        events.push(Event::Jump { slot, leap, help });
    }

    fn land(&mut self, i: usize, pad: usize, leap: bool, events: &mut Vec<Event>) {
        let slot = self.frogs[i].slot;
        let same = self.frogs[i].pad == pad;
        self.settle_on(i, pad);
        if same {
            // Back down from a happy hop on a meeting lily: still waiting,
            // unless the other frog came meanwhile.
            if self.pond.pads[pad].kind == PadKind::Meet {
                self.meet(pad, events);
            }
            return;
        }
        events.push(Event::Land { slot, pad, leap });
        // Fireflies over the pad come to the frog.
        if let Some(k) = self.pond.pads[pad].firefly.take() {
            let ff = &mut self.pond.fireflies[k];
            if !ff.caught {
                ff.caught = true;
                self.fireflies += 1;
                self.frogs[i].fireflies += 1;
                events.push(Event::Firefly {
                    slot,
                    index: k,
                    at: ff.at,
                });
            }
        }
        match self.pond.pads[pad].kind {
            PadKind::Bud | PadKind::Golden if self.pond.pads[pad].bud() => {
                self.pond.pads[pad].bloom = Some(slot as u8);
                self.blooms += 1;
                self.frogs[i].blooms += 1;
                events.push(Event::Bloom { slot, pad });
            }
            PadKind::Meet => self.meet(pad, events),
            PadKind::Home => {
                self.frogs[i].home = true;
                events.push(Event::Home { slot });
                if self.frogs.iter().all(|f| f.home) && !self.done {
                    self.done = true;
                    self.pond.pads[pad].bloom = Some(GOLD);
                    events.push(Event::AllHome);
                }
            }
            _ => {}
        }
    }

    /// A frog landed on meeting lily `pad`: everyone there, it blooms;
    /// else those there wait.
    fn meet(&mut self, pad: usize, events: &mut Vec<Event>) {
        let all = self
            .frogs
            .iter()
            .all(|f| f.pad == pad && f.phase == Phase::Sit);
        for f in &mut self.frogs {
            f.waiting = !all && f.pad == pad;
            if all {
                f.idle = 0.0;
            }
        }
        if all && self.pond.pads[pad].bud() {
            self.pond.pads[pad].bloom = Some(GOLD);
            self.blooms += 1;
            let together = self.frogs.len() > 1;
            if together {
                self.together += 1;
            }
            events.push(Event::BigBloom { pad, together });
        }
    }
}

/// Plays a frog (the desktop's bots, the tests): looks at the guide's pad
/// (sometimes another), turns to it, waits a moment like a child would,
/// crouches for wide water (and now and then for fun), and jumps.
#[derive(Clone, Debug)]
pub struct Autopilot {
    rng: Rand,
    plan: Option<(usize, bool)>,
    wait: f32,
    aim: f32,
    crouch: f32,
    /// Hops (never leaps) over wide water: splashes and swims (a start
    /// option, to see them).
    pub splashy: bool,
}

impl Autopilot {
    pub fn new(seed: u32) -> Autopilot {
        Autopilot {
            rng: Rand::new(seed),
            plan: None,
            wait: 0.0,
            aim: 0.0,
            crouch: 0.0,
            splashy: false,
        }
    }

    pub fn intent(&mut self, hop: &Hop, i: usize, dt: f32) -> Intent {
        let f = &hop.frogs[i];
        let mut it = Intent {
            aim: self.aim,
            ..Intent::default()
        };
        if !f.sitting() || f.home {
            self.plan = None;
            self.crouch = (self.crouch - dt * 4.0).max(0.0);
            it.crouch = self.crouch;
            return it;
        }
        if f.waiting {
            // Now and then a happy hop, or a croak, while waiting.
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.wait = self.rng.range(1.5, 3.0);
                if self.rng.f() < 0.4 {
                    it.croak = true;
                } else if self.rng.f() < 0.5 {
                    it.jump = Some(Jump::Hop);
                }
            }
            return it;
        }
        if self.plan.is_none() {
            let Some((pad, leap, _)) = hop.suggest(i) else {
                return it;
            };
            // Sometimes another pad in the next row (curious frogs).
            let row = hop.pond.pads[pad].row;
            let others: Vec<usize> = (0..hop.pond.pads.len())
                .filter(|&k| k != pad && hop.pond.pads[k].row == row && hop.pond.lands(k, f.lane))
                .collect();
            let pad = if !others.is_empty() && self.rng.f() < 0.3 {
                others[(self.rng.f() * others.len() as f32) as usize % others.len()]
            } else {
                pad
            };
            // A big leap two rows on now and then, when there's one.
            let two_on = !leap
                && row + 1 < hop.pond.rows.len()
                && hop.pond.next_stop(row - 1) > row
                && self.rng.f() < 0.15;
            self.plan = Some((pad, leap || two_on));
            self.wait = self.rng.range(0.9, 1.7);
        }
        let (pad, leap) = self.plan.unwrap();
        let leap = leap && !self.splashy;
        let to = hop.spot(i, pad) - flat(f.pos);
        let want = aim_of(wrap(heading(to))).clamp(-1.0, 1.0);
        self.aim += (want - self.aim) * (1.0 - (-dt / 0.35).exp());
        it.aim = self.aim;
        self.wait -= dt;
        if leap && self.wait < 0.6 {
            self.crouch = (self.crouch + dt * 3.0).min(1.0);
        }
        it.crouch = self.crouch;
        it.charged = leap && self.crouch > 0.6;
        if self.wait <= 0.0 && f.sit > SETTLE {
            it.jump = Some(if leap { Jump::Leap } else { Jump::Hop });
            self.plan = None;
            self.crouch = 0.0;
            if self.rng.f() < 0.1 {
                it.croak = true;
            }
        }
        it
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pond::Kind;

    const DT: f32 = 1.0 / 30.0;

    fn run(hop: &mut Hop, secs: f32, f: &mut impl FnMut(&Hop, usize, f32) -> Intent) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..(secs / DT) as usize {
            let intents: Vec<Intent> = (0..hop.frogs.len()).map(|i| f(hop, i, DT)).collect();
            hop.step(&intents, DT, &mut events);
            if hop.done {
                break;
            }
        }
        events
    }

    fn jump_once(hop: &mut Hop, aim: f32, leap: bool) -> Vec<Event> {
        let mut fired = false;
        run(hop, 3.0, &mut |h, _, _| {
            let ready = !fired && h.frogs[0].sitting() && h.frogs[0].sit > SETTLE;
            let jump = ready.then_some(if leap { Jump::Leap } else { Jump::Hop });
            fired |= jump.is_some();
            Intent {
                aim,
                jump,
                charged: leap,
                ..Intent::default()
            }
        })
    }

    /// A solo pond's frog on a middle pad in the row before the first row
    /// of `spec` that has one.
    fn before(kind: Kind, spec: Spec) -> Hop {
        let pond = Pond::new(kind, 1, 0);
        let middle = |r: usize| {
            pond.pads
                .iter()
                .position(|p| p.row == r && (p.at.x - crate::pond::centre_x(p.at.y)).abs() < 0.6)
        };
        let row = (1..pond.rows.len())
            .find(|&r| pond.rows[r].spec == spec && middle(r - 1).is_some())
            .unwrap();
        let pad = middle(row - 1).unwrap();
        let mut hop = Hop::new(pond, &[0]);
        hop.settle_on(0, pad);
        hop.frogs[0].sit = 1.0;
        hop
    }

    #[test]
    fn turning_picks_left_middle_or_right() {
        for (aim, side) in [(-0.7f32, -1.0f32), (0.0, 0.0), (0.7, 1.0)] {
            let mut hop = before(Kind::Sunny, Spec::Three);
            let from = hop.frogs[0].pos;
            let row = hop.pond.pads[hop.frogs[0].pad].row;
            jump_once(&mut hop, aim, false);
            let to = hop.frogs[0].pos;
            assert!(hop.frogs[0].sitting());
            let dx = to.x - from.x;
            if side == 0.0 {
                assert!(dx.abs() < 0.8, "ahead: {dx}");
            } else {
                assert!(dx * side > 1.5, "{aim}: {dx}");
            }
            assert_eq!(hop.frogs[0].splashes, 0);
            assert_eq!(hop.pond.pads[hop.frogs[0].pad].row, row + 1);
        }
    }

    #[test]
    fn the_lit_pad_holds_through_a_wobble() {
        let mut hop = before(Kind::Sunny, Spec::Three);
        let mut events = Vec::new();
        // Aim half way between the middle and the right pad, wobbling.
        let mut seen = Vec::new();
        for k in 0..90 {
            let aim = 0.36 + 0.06 * (k as f32 * 0.9).sin();
            hop.step(
                &[Intent {
                    aim,
                    ..Intent::default()
                }],
                DT,
                &mut events,
            );
            seen.push(hop.frogs[0].target);
        }
        let changes = seen.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(changes <= 1, "{changes} changes");
    }

    #[test]
    fn a_hop_over_wide_water_splashes_swims_and_still_blooms() {
        let mut hop = before(Kind::Sunny, Spec::Wide);
        let mut events = jump_once(&mut hop, 0.0, false);
        assert!(
            events.iter().any(|e| matches!(e, Event::Splash { .. })),
            "{events:?}"
        );
        assert_eq!(hop.frogs[0].splashes, 1);
        // It swims and climbs onto the golden lotus, which blooms.
        events.extend(run(&mut hop, 6.0, &mut |_, _, _| Intent::default()));
        assert!(events.iter().any(|e| matches!(e, Event::Climb { .. })));
        assert_eq!(hop.pond.pads[hop.frogs[0].pad].kind, PadKind::Golden);
        assert!(events.iter().any(|e| matches!(e, Event::Bloom { .. })));
    }

    #[test]
    fn a_big_leap_clears_wide_water() {
        let mut hop = before(Kind::Sunny, Spec::Wide);
        let events = jump_once(&mut hop, 0.0, true);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Land { leap: true, .. })),
            "{events:?}"
        );
        assert_eq!(hop.pond.pads[hop.frogs[0].pad].kind, PadKind::Golden);
        assert_eq!(hop.frogs[0].splashes, 0);
    }

    #[test]
    fn a_big_leap_flies_through_the_fireflies() {
        let mut hop = before(Kind::Night, Spec::Wide);
        let events = jump_once(&mut hop, 0.0, true);
        let caught = events
            .iter()
            .filter(|e| matches!(e, Event::Firefly { .. }))
            .count();
        assert!(caught >= 2, "{caught}: {events:?}");
    }

    #[test]
    fn a_big_leap_goes_two_rows_but_never_past_a_meeting_lily() {
        let mut hop = before(Kind::Sunny, Spec::Three);
        let row = hop.pond.pads[hop.frogs[0].pad].row;
        jump_once(&mut hop, 0.0, true);
        assert_eq!(hop.pond.pads[hop.frogs[0].pad].row, row + 2);
        // From the row before a meeting lily, a leap lands on it.
        let pond = hop.pond.clone();
        let meet = (0..pond.rows.len())
            .find(|&r| pond.rows[r].spec == Spec::Meet)
            .unwrap();
        let pad = pond.pads.iter().position(|p| p.row == meet - 1).unwrap();
        hop.settle_on(0, pad);
        hop.frogs[0].sit = 1.0;
        jump_once(&mut hop, 0.0, true);
        assert_eq!(hop.pond.pads[hop.frogs[0].pad].kind, PadKind::Meet);
    }

    #[test]
    fn aiming_at_open_water_splashes_then_swims_on() {
        let mut hop = before(Kind::Sunny, Spec::One);
        let row = hop.pond.pads[hop.frogs[0].pad].row;
        jump_once(&mut hop, 1.0, false);
        assert_eq!(hop.frogs[0].splashes, 1);
        run(&mut hop, 8.0, &mut |_, _, _| Intent::default());
        assert!(hop.frogs[0].sitting());
        assert!(hop.pond.pads[hop.frogs[0].pad].row > row);
    }

    #[test]
    fn landing_on_a_bud_blooms_it_in_the_frogs_colour() {
        let mut hop = before(Kind::Sunny, Spec::Three);
        hop.frogs[0].slot = 1;
        let row = hop.pond.pads[hop.frogs[0].pad].row + 1;
        let bud = hop
            .pond
            .pads
            .iter()
            .position(|p| p.row == row && p.kind == PadKind::Bud)
            .unwrap();
        let aim = aim_of(heading(hop.spot(0, bud) - flat(hop.frogs[0].pos)));
        jump_once(&mut hop, aim, false);
        assert_eq!(hop.frogs[0].pad, bud);
        assert_eq!(hop.pond.pads[bud].bloom, Some(1));
        assert_eq!((hop.blooms, hop.frogs[0].blooms), (1, 1));
    }

    #[test]
    fn two_frogs_meet_and_bloom_together() {
        let pond = Pond::new(Kind::Sunny, 2, 0);
        let meet = (0..pond.rows.len())
            .find(|&r| pond.rows[r].spec == Spec::Meet)
            .unwrap();
        let mut hop = Hop::new(pond, &[0, 1]);
        for i in 0..2 {
            let pad = hop
                .pond
                .pads
                .iter()
                .position(|p| p.row == meet - 1 && p.lane == i as u8)
                .unwrap();
            hop.settle_on(i, pad);
            hop.frogs[i].sit = 1.0;
        }
        // Red jumps; Blue waits a while.
        let mut red = false;
        let mut events = run(&mut hop, 3.0, &mut |h, i, _| {
            let go = i == 0 && !red && h.frogs[0].sit > SETTLE;
            red |= go;
            Intent {
                jump: go.then_some(Jump::Hop),
                ..Intent::default()
            }
        });
        assert!(hop.frogs[0].waiting && !hop.frogs[1].waiting);
        assert!(!events.iter().any(|e| matches!(e, Event::BigBloom { .. })));
        // Red's jump while waiting is a hop on the spot.
        let mut spot = false;
        events.extend(run(&mut hop, 2.0, &mut |h, i, _| {
            let go = i == 0 && !spot && h.frogs[0].sitting() && h.frogs[0].sit > SETTLE;
            spot |= go;
            Intent {
                jump: go.then_some(Jump::Hop),
                ..Intent::default()
            }
        }));
        assert!(events.iter().any(|e| matches!(e, Event::Spot { slot: 0 })));
        assert_eq!(hop.pond.pads[hop.frogs[0].pad].kind, PadKind::Meet);
        // Blue comes: together.
        let mut blue = false;
        let events = run(&mut hop, 3.0, &mut |h, i, _| {
            let go = i == 1 && !blue && h.frogs[1].sit > SETTLE;
            blue |= go;
            Intent {
                jump: go.then_some(Jump::Hop),
                ..Intent::default()
            }
        });
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::BigBloom { together: true, .. })),
            "{events:?}"
        );
        assert_eq!(hop.together, 1);
        assert!(hop.frogs.iter().all(|f| !f.waiting));
        // They sit apart on it.
        assert!(hop.frogs[0].pos.distance(hop.frogs[1].pos) > 1.5);
    }

    #[test]
    fn two_lanes_never_cross() {
        let pond = Pond::new(Kind::Sunny, 2, 1);
        let mut hop = Hop::new(pond, &[0, 1]);
        let mut a = [Autopilot::new(1), Autopilot::new(2)];
        // Each frog aims hard across, the wrong way, the whole time.
        run(&mut hop, 60.0, &mut |h, i, dt| {
            let mut it = a[i].intent(h, i, dt);
            it.aim = if i == 0 { 1.0 } else { -1.0 };
            it
        });
        for f in &hop.frogs {
            let p = &hop.pond.pads[f.pad];
            assert!(
                p.lane == f.lane || p.lane == SHARED,
                "frog {} on lane {}",
                f.slot,
                p.lane
            );
        }
    }

    #[test]
    fn a_frog_left_behind_gets_helper_leaps() {
        let pond = Pond::new(Kind::Sunny, 2, 0);
        let mut hop = Hop::new(pond, &[0, 1]);
        let mut a = Autopilot::new(4);
        let mut events = Vec::new();
        // Red hops along; Blue does nothing.
        for _ in 0..(12.0 / DT) as usize {
            let red = a.intent(&hop, 0, DT);
            hop.step(&[red, Intent::default()], DT, &mut events);
        }
        assert!(
            hop.frogs[0].row(&hop.pond) >= hop.frogs[1].row(&hop.pond) + 3 || hop.frogs[0].waiting,
            "red on"
        );
        // Blue jumps once: a helped leap.
        let mut go = true;
        let events = run(&mut hop, 3.0, &mut |h, i, _| {
            let j = i == 1 && go && h.frogs[1].sitting() && h.frogs[1].sit > SETTLE;
            go &= !j;
            Intent {
                jump: j.then_some(Jump::Hop),
                ..Intent::default()
            }
        });
        assert!(
            events.iter().any(|e| matches!(
                e,
                Event::Jump {
                    slot: 1,
                    leap: true,
                    help: true
                }
            )),
            "{events:?}"
        );
    }

    #[test]
    fn a_frog_nobody_jumps_for_is_led_on() {
        let mut hop = Hop::new(Pond::new(Kind::Sunny, 1, 0), &[0]);
        let events = run(&mut hop, HELP_SECS + 2.0, &mut |_, _, _| Intent::default());
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Jump { help: true, .. })),
            "{events:?}"
        );
        assert!(hop.frogs[0].row(&hop.pond) >= 1);
    }

    #[test]
    fn bots_finish_every_pond_in_two_to_three_minutes() {
        for kind in Kind::ALL {
            for slots in [vec![0], vec![0, 1]] {
                let pond = Pond::new(kind, slots.len(), 2);
                let mut hop = Hop::new(pond, &slots);
                let mut a: Vec<Autopilot> = (0..slots.len())
                    .map(|k| Autopilot::new(9 + k as u32))
                    .collect();
                let events = run(&mut hop, 400.0, &mut |h, i, dt| a[i].intent(h, i, dt));
                assert!(hop.done, "{kind:?} {}: not home", slots.len());
                assert!(events.iter().any(|e| *e == Event::AllHome));
                // The bots are quicker than a small child (who takes 3-4 s
                // a hop): about 70-110 s for them is 2-3 minutes for a family.
                assert!(
                    (50.0..130.0).contains(&hop.time),
                    "{kind:?} {}: {:.0} s",
                    slots.len(),
                    hop.time
                );
                assert!(hop.blooms >= 12, "{kind:?}: {} blooms", hop.blooms);
                if slots.len() == 2 {
                    assert!(hop.together >= 3, "{kind:?}: together {}", hop.together);
                }
            }
        }
    }

    #[test]
    fn a_creek_frog_rides_its_drifting_pad() {
        let pond = Pond::new(Kind::Creek, 1, 0);
        let pad = pond.pads.iter().position(|p| p.drift > 0.0).unwrap();
        let mut hop = Hop::new(pond, &[0]);
        hop.settle_on(0, pad);
        let x0 = hop.frogs[0].pos.x;
        let mut moved: f32 = 0.0;
        for _ in 0..60 {
            hop.step(&[Intent::default()], DT, &mut Vec::new());
            moved = moved.max((hop.frogs[0].pos.x - x0).abs());
            let p = hop.pond.pads[pad].pos(hop.time);
            assert!(flat(hop.frogs[0].pos).distance(p) < 0.1);
        }
        assert!(moved > 0.3);
    }

    #[test]
    fn a_late_joiner_takes_the_free_lane_or_shares() {
        // Two lanes, Red alone mid-way: Blue takes the right lane there.
        let pond = Pond::new(Kind::Sunny, 2, 0);
        let mut hop = Hop::new(pond, &[0, 1]);
        hop.leave(1, &mut Vec::new());
        let mut a = Autopilot::new(3);
        run(&mut hop, 15.0, &mut |h, i, dt| a.intent(h, i, dt));
        hop.join(1);
        let blue = hop.frogs.iter().find(|f| f.slot == 1).unwrap();
        assert_eq!(blue.lane, 1);
        let red = hop.frogs.iter().find(|f| f.slot == 0).unwrap();
        assert!(hop.pond.pads[blue.pad].row + 2 >= hop.pond.pads[red.pad].row);
        // One lane: Blue appears beside Red, on its pad.
        let mut hop = Hop::new(Pond::new(Kind::Sunny, 1, 0), &[0]);
        run(&mut hop, 10.0, &mut |h, i, dt| a.intent(h, i, dt));
        hop.join(1);
        assert_eq!(hop.frogs.len(), 2);
        assert_eq!(hop.frogs[0].pad, hop.frogs[1].pad);
        assert!(hop.frogs[0].pos.distance(hop.frogs[1].pos) > 0.5);
        // Both still get home.
        let mut b = [Autopilot::new(5), Autopilot::new(6)];
        run(&mut hop, 300.0, &mut |h, i, dt| b[i].intent(h, i, dt));
        assert!(hop.done);
    }
}
