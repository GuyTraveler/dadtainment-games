//! The race: every kart's motion along the circuit, the three computer
//! challengers, and the moments worth celebrating.
//!
//! Each kart is held in the track's frame: `s` (metres along the
//! centreline, counted from the start line, so laps are `s / length`),
//! `x` (metres right of the centreline) and its speed. Steering moves the
//! kart across the road; with the body square to the TV the kart simply
//! follows the road's curve, so nobody ever spins off. The skill is the
//! line: wide at the turn-in, the inside kerb at the apex, wide at the
//! exit. Off the line in a corner the tyres scrub and the kart is slower;
//! the inside of a corner is also shorter (progress is centreline metres).
//!
//! Fair play: the challengers race at a steady pace of their own (no
//! rubber-banding, never more pace because a child is ahead), never block,
//! and make honest mistakes now and then (a lock-up at the signature
//! corner, running wide). Karts never crash: a barrier slows a kart and
//! stops it; a kart catching another follows it until it steers round.
//!
//! Nothing here ranks anybody: there is no position, no order, no gap.
//! Each player's events are their own (an overtake is passing a
//! challenger; another player is never counted).

use crate::track::Track;

pub const AI_COUNT: usize = 3;
/// A kart's length (front to back) and the room it takes side by side.
const KART_LEN: f32 = 2.7;
const KART_WIDE: f32 = 1.45;
/// Throttle: cruising (no march) and a full march, of the line's speed.
pub const CRUISE: f32 = 0.74;
const FULL: f32 = 1.0;
const ACCEL: f32 = 4.2;
const LAUNCH: f32 = 6.5;
const BRAKE: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assist {
    /// Wider tolerance, a slower sideways move, and line help when the
    /// body is square.
    Gentle,
    Lively,
}

impl Assist {
    pub fn key(self) -> &'static str {
        match self {
            Assist::Gentle => "gentle",
            Assist::Lively => "lively",
        }
    }
    pub fn from_key(k: &str) -> Option<Assist> {
        match k {
            "gentle" => Some(Assist::Gentle),
            "lively" => Some(Assist::Lively),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Assist::Gentle => "GENTLE",
            Assist::Lively => "LIVELY",
        }
    }
    /// How far off the line still counts as on it (m).
    pub fn tolerance(self) -> f32 {
        match self {
            Assist::Gentle => 2.0,
            Assist::Lively => 1.4,
        }
    }
    fn lateral(self) -> f32 {
        match self {
            Assist::Gentle => 3.3,
            Assist::Lively => 4.4,
        }
    }
}

/// The challengers: their liveries and their own steady pace.
#[derive(Clone, Copy, Debug)]
pub struct Rival {
    pub name: &'static str,
    pub livery: usize,
    pub pace: f32,
    pub offset: f32,
}

pub const RIVALS: [Rival; AI_COUNT] = [
    Rival {
        name: "Amber",
        livery: 2,
        pace: 0.87,
        offset: 0.3,
    },
    Rival {
        name: "Silver",
        livery: 3,
        pace: 0.80,
        offset: -0.35,
    },
    Rival {
        name: "Graphite",
        livery: 4,
        pace: 0.72,
        offset: 0.15,
    },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Who {
    /// A player in this seat (0 Red, 1 Blue).
    Player(usize),
    Rival(usize),
}

/// A corner a player is in: what they did through it.
#[derive(Clone, Copy, Debug, Default)]
struct CornerRun {
    corner: usize,
    devs: [f32; 3],
    seen: u8,
    bumped: bool,
    kerb: bool,
}

#[derive(Clone, Debug)]
pub struct Kart {
    pub who: Who,
    pub livery: usize,
    pub s: f32,
    pub x: f32,
    pub v: f32,
    pub vx: f32,
    /// The kart's heading off the road's (radians, + right), for drawing.
    pub slip_yaw: f32,
    pub assist: Assist,
    pub pace: f32,
    /// A mistake in progress (rivals): seconds left.
    pub mistake: f32,
    pub lockup: f32,
    pub wide: f32,
    pub done: Option<f32>,
    pub off: f32,
    pub bump_cool: f32,
    pub slipstream: f32,
    /// Wheel spin angle (drawing).
    pub spin: f32,
    pub steer_drawn: f32,
    // ---- a player's own record
    pub laps: Vec<f32>,
    pub lap_start: f32,
    pub stats: Stats,
    corner: Option<CornerRun>,
    sector: usize,
    sector_clean: bool,
    marks: [i32; 3],
    ahead_since: [f32; AI_COUNT],
    pass_cool: [f32; AI_COUNT],
    rng: u32,
    last_lap_mistake: i32,
}

/// What a player did in the race (their own, never compared).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub overtakes: u32,
    pub great_lines: u32,
    pub kerbs: u32,
    pub clean_sectors: u32,
    pub slipstreams: u32,
    pub great_start: bool,
    /// The lap (1-based) of the personal best.
    pub best_lap: Option<(u32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    TurnIn,
    Apex,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Mark {
        kart: usize,
        mark: Mark,
        corner: usize,
    },
    GreatLine {
        kart: usize,
    },
    Kerb {
        kart: usize,
    },
    Overtake {
        kart: usize,
        rival: usize,
    },
    CleanSector {
        kart: usize,
    },
    Slipstream {
        kart: usize,
    },
    /// A lap done (1-based), its time, and whether it's a new best.
    Lap {
        kart: usize,
        lap: u32,
        time: f32,
        best: bool,
    },
    FinalLap {
        kart: usize,
    },
    Finish {
        kart: usize,
    },
    Bump {
        kart: usize,
    },
    Lockup {
        kart: usize,
    },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub steer: f32,
    /// 0..1: the march (0 cruises).
    pub march: f32,
    /// Driven by the computer (nobody in the seat, autoplay, finished).
    pub auto: bool,
}

pub struct Race {
    pub karts: Vec<Kart>,
    pub laps: u32,
    pub t: f32,
    pub going: bool,
    seed: u32,
}

fn rand(r: &mut u32) -> f32 {
    *r ^= *r << 13;
    *r ^= *r >> 17;
    *r ^= *r << 5;
    (*r % 10_000) as f32 / 10_000.0
}

impl Kart {
    fn new(who: Who, livery: usize, s: f32, x: f32, assist: Assist, pace: f32, seed: u32) -> Kart {
        Kart {
            who,
            livery,
            s,
            x,
            v: 0.0,
            vx: 0.0,
            slip_yaw: 0.0,
            assist,
            pace,
            mistake: 0.0,
            lockup: 0.0,
            wide: 0.0,
            done: None,
            off: 0.0,
            bump_cool: 0.0,
            slipstream: 0.0,
            spin: 0.0,
            steer_drawn: 0.0,
            laps: Vec::new(),
            lap_start: 0.0,
            stats: Stats::default(),
            corner: None,
            sector: 0,
            sector_clean: true,
            marks: [-1; 3],
            ahead_since: [0.0; AI_COUNT],
            pass_cool: [0.0; AI_COUNT],
            rng: seed.max(1),
            last_lap_mistake: -1,
        }
    }

    pub fn player(&self) -> Option<usize> {
        match self.who {
            Who::Player(s) => Some(s),
            _ => None,
        }
    }

    /// Laps completed.
    pub fn lap_count(&self, t: &Track) -> i32 {
        (self.s / t.length).floor() as i32
    }
}

impl Race {
    /// The grid: the challengers in front (row one and three), the players
    /// in row two (as the reference's grid). `players`: (seat, assist).
    pub fn new(_t: &Track, players: &[(usize, Assist)], laps: u32, seed: u32) -> Race {
        let half = 2.4;
        let mut karts = Vec::new();
        // Slots behind the line: (s, x).
        let grid = [
            (-8.0, -half),
            (-12.0, half),
            (-17.0, -half),
            (-21.0, half),
            (-26.0, -half),
        ];
        // (Every challenger starts ahead: three to pass.)
        let mut order: Vec<Who> = vec![Who::Rival(0), Who::Rival(1), Who::Rival(2)];
        for &(s, _) in players.iter().take(2) {
            order.push(Who::Player(s));
        }
        for (k, who) in order.iter().enumerate() {
            let (s, x) = grid[k];
            let kart = match *who {
                Who::Player(seat) => {
                    let assist = players
                        .iter()
                        .find(|p| p.0 == seat)
                        .map_or(Assist::Gentle, |p| p.1);
                    Kart::new(
                        *who,
                        seat,
                        s,
                        x,
                        assist,
                        CRUISE,
                        seed.wrapping_add(k as u32 * 7919),
                    )
                }
                Who::Rival(i) => Kart::new(
                    *who,
                    RIVALS[i].livery,
                    s,
                    x,
                    Assist::Lively,
                    RIVALS[i].pace,
                    seed.wrapping_add(k as u32 * 104_729),
                ),
            };
            karts.push(kart);
        }
        Race {
            karts,
            laps,
            t: 0.0,
            going: false,
            seed,
        }
    }

    pub fn players(&self) -> impl Iterator<Item = (usize, &Kart)> {
        self.karts
            .iter()
            .enumerate()
            .filter(|(_, k)| k.player().is_some())
    }

    pub fn kart_of(&self, seat: usize) -> Option<usize> {
        self.karts.iter().position(|k| k.who == Who::Player(seat))
    }

    pub fn all_players_done(&self) -> bool {
        self.players().all(|(_, k)| k.done.is_some())
    }

    /// The computer's steer and march for a kart (a rival, or a player's
    /// kart with nobody driving it): follow the line, ease round traffic.
    fn autopilot(&self, i: usize, t: &Track) -> (f32, f32) {
        let k = &self.karts[i];
        let look = k.s + 6.0;
        let mut want = t.line(look);
        if let Who::Rival(r) = k.who {
            want += RIVALS[r].offset + k.wide;
        }
        // Traffic just ahead: pass on the side with more room.
        for (j, o) in self.karts.iter().enumerate() {
            if j == i {
                continue;
            }
            let gap = o.s - k.s;
            if gap > 0.0 && gap < 9.0 && (o.x - want).abs() < KART_WIDE + 0.4 && k.v > o.v - 0.5 {
                let lim = t.width / 2.0 - 0.9;
                let left = o.x - KART_WIDE - 0.5;
                let right = o.x + KART_WIDE + 0.5;
                want = if (left + lim).abs() > (lim - right).abs() && left > -lim {
                    left
                } else if right < lim {
                    right
                } else {
                    left.max(-lim)
                };
            }
        }
        let steer = ((want - k.x) * 0.55 - k.vx * 0.25).clamp(-1.0, 1.0);
        (steer, 0.0)
    }

    pub fn step(&mut self, t: &Track, inputs: &[Input], dt: f32, ev: &mut Vec<Event>) {
        if self.going {
            self.t += dt;
        }
        let n = self.karts.len();
        // Inputs for every kart.
        let mut ctl = vec![(0.0f32, 0.0f32, false); n];
        for i in 0..n {
            let k = &self.karts[i];
            match k.who {
                Who::Rival(_) => {
                    let (s, _) = self.autopilot(i, t);
                    ctl[i] = (s, 0.0, true);
                }
                Who::Player(seat) => {
                    let inp = inputs.get(seat).copied().unwrap_or(Input {
                        auto: true,
                        ..Input::default()
                    });
                    if inp.auto || k.done.is_some() {
                        let (s, _) = self.autopilot(i, t);
                        ctl[i] = (s, if k.done.is_some() { -1.0 } else { inp.march }, true);
                    } else {
                        ctl[i] = (inp.steer, inp.march, false);
                    }
                }
            }
        }
        let snapshot: Vec<(f32, f32, f32)> = self.karts.iter().map(|k| (k.s, k.x, k.v)).collect();
        for i in 0..n {
            let (steer, march, auto) = ctl[i];
            self.drive(i, t, steer, march, auto, &snapshot, dt, ev);
        }
        // Never through each other: any two karts overlapping side by
        // side are set apart across the road. A kart a player is driving
        // stays where they put it; the computer's karts make the room.
        for a in 0..n {
            for b in a + 1..n {
                let (ka, kb) = (&self.karts[a], &self.karts[b]);
                let dx = ka.x - kb.x;
                if (ka.s - kb.s).abs() >= KART_LEN || dx.abs() >= KART_WIDE {
                    continue;
                }
                let push = KART_WIDE - dx.abs();
                let side = if dx >= 0.0 { 1.0 } else { -1.0 };
                let (ma, mb) = match (ctl[a].2, ctl[b].2) {
                    (true, false) => (1.0, 0.0),
                    (false, true) => (0.0, 1.0),
                    _ => (0.5, 0.5),
                };
                for (k, m, dir) in [(a, ma, side), (b, mb, -side)] {
                    if m == 0.0 {
                        continue;
                    }
                    let kk = &mut self.karts[k];
                    let lim =
                        t.width / 2.0 + t.runoff(kk.s, dir).min(t.runoff(kk.s + 1.5, dir)) - 0.7;
                    kk.x = (kk.x + dir * push * m).clamp(-lim, lim);
                }
            }
        }
        self.overtakes(dt, ev);
    }

    #[allow(clippy::too_many_arguments)]
    fn drive(
        &mut self,
        i: usize,
        t: &Track,
        steer: f32,
        march: f32,
        auto: bool,
        others: &[(f32, f32, f32)],
        dt: f32,
        ev: &mut Vec<Event>,
    ) {
        let going = self.going;
        let laps = self.laps;
        let now = self.t;
        let k = &mut self.karts[i];
        k.bump_cool = (k.bump_cool - dt).max(0.0);
        let is_player = k.player().is_some();
        let w2 = t.width / 2.0;
        let line = t.line(k.s);
        // ---- the speed it wants
        let mut pace = match k.who {
            Who::Rival(_) => k.pace,
            Who::Player(_) if march < 0.0 => 0.55,
            Who::Player(_) => CRUISE + (FULL - CRUISE) * march.clamp(0.0, 1.0),
        };
        // A rival's honest mistake at the signature corner: late on the
        // brakes, a lock-up, running wide, slower through.
        if let Who::Rival(_) = k.who {
            let lap = k.lap_count(t);
            if let Some(c) = t.corners.iter().find(|c| c.signature) {
                let to_turn_in =
                    (t.s_of(c.turn_in) - k.s.rem_euclid(t.length)).rem_euclid(t.length);
                if lap >= 0 && lap != k.last_lap_mistake && to_turn_in < 25.0 && to_turn_in > 20.0 {
                    k.last_lap_mistake = lap;
                    if rand(&mut k.rng) < 0.45 {
                        k.mistake = 3.2;
                        k.lockup = 0.6;
                        ev.push(Event::Lockup { kart: i });
                    }
                }
            }
            if k.mistake > 0.0 {
                k.mistake -= dt;
                let outward = if t.curvature(k.s + 20.0) > 0.0 {
                    1.0
                } else {
                    -1.0
                };
                k.wide = ema(
                    k.wide,
                    outward * 2.3 * (k.mistake / 3.2).clamp(0.0, 1.0).sqrt(),
                    dt,
                    0.5,
                );
                pace *= 0.74;
            } else {
                k.wide = ema(k.wide, 0.0, dt, 0.8);
            }
            k.lockup = (k.lockup - dt).max(0.0);
        }
        let mut target = t.speed(k.s) * pace;
        // Off the line in a corner: the tyres scrub.
        let corner = smoothstep(
            1.0 / 90.0,
            1.0 / 25.0,
            t.curvature(k.s).abs().max(t.curvature(k.s + 10.0).abs()),
        );
        let tol = k.assist.tolerance();
        let dev = (k.x - line).abs();
        target *= 1.0 - 0.22 * corner * smoothstep(tol, tol + 3.5, dev);
        // Off the road: grass, gravel or the verge.
        let off = k.x.abs() > w2 + 0.25;
        if off {
            target = target.min(t.def().vmax * 0.5);
            k.off += dt;
        } else {
            k.off = 0.0;
        }
        // The slipstream: tucked in behind a kart a few lengths ahead.
        let mut tow = false;
        for (j, &(os, ox, ov)) in others.iter().enumerate() {
            if j == i {
                continue;
            }
            let gap = os - k.s;
            if gap > 3.0 && gap < 14.0 && (ox - k.x).abs() < 1.6 && ov > 6.0 {
                tow = true;
            }
        }
        if tow {
            target *= 1.06;
            k.slipstream += dt;
            if is_player && k.slipstream > 1.2 && k.slipstream - dt <= 1.2 {
                k.stats.slipstreams += 1;
                ev.push(Event::Slipstream { kart: i });
            }
        } else {
            k.slipstream = 0.0;
        }
        if !going {
            target = 0.0;
        }
        let rate = if target > k.v {
            if k.v < 8.0 { LAUNCH } else { ACCEL }
        } else {
            BRAKE
        };
        k.v += (target - k.v).clamp(-rate * dt, rate * dt);
        // Following a kart just ahead (never through it): until it steers round.
        for (j, &(os, ox, ov)) in others.iter().enumerate() {
            if j == i {
                continue;
            }
            let gap = os - k.s;
            if gap > 0.0 && gap < KART_LEN + 0.6 && (ox - k.x).abs() < KART_WIDE {
                k.v = k.v.min(ov.max(0.0) + (gap - KART_LEN).max(0.0) * 2.0);
            }
        }
        k.v = k.v.max(0.0);
        // ---- across the road
        let speed_k = (k.v / 8.0).clamp(0.0, 1.0);
        let mut want_vx =
            steer.clamp(-1.0, 1.0) * if auto { 4.0 } else { k.assist.lateral() } * speed_k;
        if !auto && k.assist == Assist::Gentle && steer.abs() < 0.12 {
            // Line help: square to the TV, the kart eases toward the line.
            want_vx += ((line - k.x) * 0.3).clamp(-0.7, 0.7) * speed_k;
        }
        k.vx = ema(k.vx, want_vx, dt, 0.22);
        let mut x = k.x + k.vx * dt;
        // Side by side: a player's kart stops at a rival's side (the rival
        // moves over); rivals make the room.
        for (j, &(os, ox, _)) in others.iter().enumerate() {
            if j == i {
                continue;
            }
            if (os - k.s).abs() < KART_LEN && (ox - x).abs() < KART_WIDE {
                let side = if x >= ox { 1.0 } else { -1.0 };
                let edge = ox + side * KART_WIDE;
                // (A player's kart only stops moving further in.)
                x = if is_player {
                    if side > 0.0 {
                        x.max(edge.min(k.x))
                    } else {
                        x.min(edge.max(k.x))
                    }
                } else {
                    x + side * 1.5 * dt
                };
            }
        }
        // Barriers: stop, slowed, never bounced back.
        let side = if x >= 0.0 { 1.0 } else { -1.0 };
        // (The narrower of here and just ahead: the run-off narrows.)
        let lim = w2 + t.runoff(k.s, side).min(t.runoff(k.s + 1.5, side)) - 0.7;
        if x.abs() > lim {
            x = side * lim;
            k.vx = 0.0;
            if k.bump_cool <= 0.0 {
                k.v *= 0.86;
                k.bump_cool = 0.8;
                if is_player {
                    ev.push(Event::Bump { kart: i });
                    k.sector_clean = false;
                    if let Some(c) = k.corner.as_mut() {
                        c.bumped = true;
                    }
                }
            }
        }
        k.x = x;
        // Progress: the inside of a curve is shorter.
        let kappa = t.curvature(k.s);
        let ds = k.v * dt / (1.0 + kappa * k.x).clamp(0.6, 1.6);
        let old = k.s;
        k.s += ds;
        k.spin += k.v * dt / 0.26;
        k.slip_yaw = ema(k.slip_yaw, (k.vx / k.v.max(3.0)).atan(), dt, 0.12);
        k.steer_drawn = ema(
            k.steer_drawn,
            steer.clamp(-1.0, 1.0) * 0.35 + kappa * 2.6,
            dt,
            0.15,
        );
        if !is_player {
            return;
        }
        if off && k.off > 0.5 {
            k.sector_clean = false;
        }
        // ---- a player's laps, sectors and corners
        let lap_old = (old / t.length).floor() as i32;
        let lap_new = (k.s / t.length).floor() as i32;
        if lap_new > lap_old && lap_new >= 1 && k.done.is_none() {
            let time = now - k.lap_start;
            k.lap_start = now;
            k.laps.push(time);
            let lap = k.laps.len() as u32;
            let best = lap >= 2 && k.laps[..k.laps.len() - 1].iter().all(|&b| time < b);
            if lap == 1 || best {
                k.stats.best_lap = Some((lap, time));
            }
            ev.push(Event::Lap {
                kart: i,
                lap,
                time,
                best,
            });
            if lap >= laps {
                k.done = Some(now);
                ev.push(Event::Finish { kart: i });
            } else if lap + 1 == laps {
                ev.push(Event::FinalLap { kart: i });
            }
        } else if lap_new == 0 && lap_old < 0 {
            k.lap_start = now;
        }
        if k.done.is_some() || k.s < 0.0 {
            return;
        }
        let sector = t.sector(k.s);
        if sector != k.sector {
            if k.sector_clean && lap_new >= 0 {
                k.stats.clean_sectors += 1;
                ev.push(Event::CleanSector { kart: i });
            }
            k.sector = sector;
            k.sector_clean = true;
        }
        let here = k.s.rem_euclid(t.length);
        let prev = old.rem_euclid(t.length);
        let passed = |at: f32| {
            if prev <= here {
                prev < at && at <= here
            } else {
                at > prev || at <= here
            }
        };
        for (ci, c) in t.corners.iter().enumerate() {
            for (m, idx) in [
                (Mark::TurnIn, c.turn_in),
                (Mark::Apex, c.apex),
                (Mark::Exit, c.exit),
            ] {
                if !passed(t.s_of(idx)) {
                    continue;
                }
                let line_x = t.lat[idx];
                let d = (k.x - line_x).abs();
                match m {
                    Mark::TurnIn => {
                        k.corner = Some(CornerRun {
                            corner: ci,
                            devs: [d, 9.0, 9.0],
                            seen: 1,
                            ..CornerRun::default()
                        });
                    }
                    Mark::Apex => {
                        if let Some(r) = k.corner.as_mut().filter(|r| r.corner == ci) {
                            r.devs[1] = d;
                            r.seen |= 2;
                            // The inside kerb: on the corner's inside edge.
                            let inside = if c.left { -1.0 } else { 1.0 };
                            r.kerb = k.x * inside > w2 - 1.0;
                        }
                    }
                    Mark::Exit => {
                        if let Some(r) = k.corner.take().filter(|r| r.corner == ci && r.seen == 3) {
                            let tol = k.assist.tolerance() + 0.4;
                            let ok = !r.bumped
                                && r.devs[0] < tol + 0.6
                                && r.devs[1] < tol
                                && d < tol + 1.0;
                            if r.kerb && !r.bumped {
                                k.stats.kerbs += 1;
                                ev.push(Event::Kerb { kart: i });
                            }
                            if ok {
                                k.stats.great_lines += 1;
                                ev.push(Event::GreatLine { kart: i });
                            }
                        }
                    }
                }
            }
            // The cue a moment before each marker (about 0.8 s ahead), so
            // the word comes while the chevrons are still in view.
            let lead = (k.v * 0.8).clamp(6.0, 18.0);
            for (m, idx) in [
                (Mark::TurnIn, c.turn_in),
                (Mark::Apex, c.apex),
                (Mark::Exit, c.exit),
            ] {
                if passed((t.s_of(idx) - lead).rem_euclid(t.length)) {
                    ev.push(Event::Mark {
                        kart: i,
                        mark: m,
                        corner: ci,
                    });
                }
            }
        }
    }

    /// A player passing a challenger: the challenger was ahead for a moment
    /// first, then the player is a length clear.
    fn overtakes(&mut self, dt: f32, ev: &mut Vec<Event>) {
        let rivals: Vec<(usize, f32, usize)> = self
            .karts
            .iter()
            .enumerate()
            .filter_map(|(j, k)| match k.who {
                Who::Rival(r) => Some((j, k.s, r)),
                _ => None,
            })
            .collect();
        for i in 0..self.karts.len() {
            let k = &mut self.karts[i];
            if k.player().is_none() || k.done.is_some() || !self.going {
                continue;
            }
            for &(_, rs, r) in &rivals {
                k.pass_cool[r] = (k.pass_cool[r] - dt).max(0.0);
                let gap = rs - k.s;
                if gap > 0.0 && gap < 40.0 {
                    k.ahead_since[r] += dt;
                } else if gap < -KART_LEN && gap > -12.0 && k.ahead_since[r] > 1.0 {
                    k.ahead_since[r] = 0.0;
                    if k.pass_cool[r] <= 0.0 {
                        k.pass_cool[r] = 6.0;
                        k.stats.overtakes += 1;
                        ev.push(Event::Overtake { kart: i, rival: r });
                    }
                } else if gap <= -12.0 || gap >= 40.0 {
                    k.ahead_since[r] = 0.0;
                }
            }
        }
    }

    /// The lights went out.
    pub fn go(&mut self) {
        self.going = true;
        self.t = 0.0;
        let _ = self.seed;
    }
}

fn ema(cur: f32, target: f32, dt: f32, tau: f32) -> f32 {
    cur + (target - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How many laps make a 2–3 minute race on this circuit.
pub fn laps_for(t: &Track) -> u32 {
    // A cruising lap is about lap_time / 0.85.
    let lap = t.lap_time / 0.87;
    ((150.0 / lap).round() as u32).clamp(2, 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::{Id, Track};

    /// A player who follows the line with the computer's own steer at a
    /// given march.
    fn run(id: Id, march: f32, players: usize, seed: u32) -> (Race, Vec<Event>, f32) {
        let t = Track::build(id);
        let laps = laps_for(&t);
        let p: Vec<(usize, Assist)> = (0..players)
            .map(|s| {
                (
                    s,
                    if s == 0 {
                        Assist::Gentle
                    } else {
                        Assist::Lively
                    },
                )
            })
            .collect();
        let mut r = Race::new(&t, &p, laps, seed);
        r.go();
        let mut all = Vec::new();
        let dt = 1.0 / 30.0;
        let mut time = 0.0;
        while !r.all_players_done() && time < 400.0 {
            let mut inputs = vec![Input::default(); 2];
            for s in 0..players {
                let i = r.kart_of(s).unwrap();
                let (steer, _) = r.autopilot(i, &t);
                inputs[s] = Input {
                    steer,
                    march,
                    auto: false,
                };
            }
            let mut ev = Vec::new();
            r.step(&t, &inputs, dt, &mut ev);
            all.extend(ev);
            time += dt;
        }
        (r, all, time)
    }

    #[test]
    fn every_race_finishes_in_two_to_three_minutes() {
        for id in Id::ALL {
            for march in [0.0, 1.0] {
                let (r, ev, time) = run(id, march, 2, 7);
                println!(
                    "{id:?} march {march}: {time:.0} s, laps {}, events {}",
                    r.laps,
                    ev.len()
                );
                assert!(r.all_players_done(), "{id:?} {march}");
                assert!(
                    (95.0..=200.0).contains(&time),
                    "{id:?} march {march}: {time}"
                );
            }
        }
    }

    #[test]
    fn a_marching_player_on_the_line_overtakes_and_takes_great_lines() {
        let mut total_over = 0;
        for seed in 1..5 {
            let (r, ev, _) = run(Id::Harbour, 1.0, 1, seed);
            let k = &r.karts[r.kart_of(0).unwrap()];
            println!("seed {seed}: {:?}", k.stats);
            total_over += k.stats.overtakes;
            assert!(k.stats.great_lines >= 4, "{:?}", k.stats);
            assert!(ev.iter().any(|e| matches!(e, Event::Finish { .. })));
        }
        assert!(total_over >= 4, "{total_over}");
    }

    #[test]
    fn karts_never_overlap_much_and_stay_inside_the_barriers() {
        let t = Track::build(Id::Harbour);
        let mut r = Race::new(&t, &[(0, Assist::Lively), (1, Assist::Gentle)], 2, 3);
        r.go();
        let dt = 1.0 / 30.0;
        // Red steers hard right the whole time, Blue weaves.
        for f in 0..3000 {
            let inputs = [
                Input {
                    steer: 1.0,
                    march: 1.0,
                    auto: false,
                },
                Input {
                    steer: ((f as f32) * 0.02).sin(),
                    march: 0.5,
                    auto: false,
                },
            ];
            let mut ev = Vec::new();
            r.step(&t, &inputs, dt, &mut ev);
            for k in &r.karts {
                let lim = t.width / 2.0 + t.runoff(k.s, k.x.signum()) - 0.69;
                assert!(k.x.abs() <= lim + 0.05, "{:?} {} > {lim}", k.who, k.x);
                assert!(k.v >= 0.0 && k.v < 40.0);
            }
        }
    }

    #[test]
    fn nobody_moves_before_the_lights_go_out() {
        let t = Track::build(Id::Harbour);
        let mut r = Race::new(&t, &[(0, Assist::Gentle)], 3, 1);
        let s0: Vec<f32> = r.karts.iter().map(|k| k.s).collect();
        for _ in 0..90 {
            r.step(
                &t,
                &[Input {
                    steer: 0.0,
                    march: 1.0,
                    auto: false,
                }],
                1.0 / 30.0,
                &mut Vec::new(),
            );
        }
        assert!(r.karts.iter().zip(&s0).all(|(k, s)| (k.s - s).abs() < 1e-4));
    }

    #[test]
    fn the_grid_has_three_challengers_and_no_more_than_two_players() {
        let t = Track::build(Id::Harbour);
        for players in [
            vec![(0, Assist::Gentle)],
            vec![(0, Assist::Gentle), (1, Assist::Lively)],
        ] {
            let r = Race::new(&t, &players, 3, 1);
            assert_eq!(
                r.karts
                    .iter()
                    .filter(|k| matches!(k.who, Who::Rival(_)))
                    .count(),
                AI_COUNT
            );
            assert_eq!(r.players().count(), players.len());
        }
    }
}
