//! The show's rules: which firework each move launches, where it flies and
//! when it bursts, the combos, the grand finale, the counts, the bots and
//! the guide. Plain data (the world draws it; music.rs gives the beat).
//!
//! - **Fireworks:** each move launches its own kind (`Kind::of`): a launch
//!   alternates peonies and chrysanthemums, a circle makes a ring, a clap
//!   crackles, a jump sends up comets, crouch-and-spring the giant golden
//!   willow. They rise from the player's own barge out on the water and
//!   burst where they aimed (turning the body), in their colour.
//! - **On the beat:** a shell bursts on the first beat after its shortest
//!   climb, so the show stays in time with the music.
//! - **One move, one firework:** a second reading of the same action (a
//!   launch with a jump in it) within `MERGE` is the same firework; a
//!   bigger one upgrades the shell still climbing (a launch, then a spring,
//!   is the giant one).
//! - **Together:** two players launching within `TOGETHER` burst on the
//!   same beat, and a heart in both their colours follows a beat later.
//! - **A chain:** launches in quick succession (anyone's, within
//!   `CHAIN_GAP`) build a chain; every third from the fourth sends a fan of
//!   little bursts sweeping across the water.
//! - **The arc:** about two minutes of open sky, then "Grand finale!" (20 s
//!   in which every launch is echoed and builds the finale), then the
//!   finale itself (a cascade whose size is what the family built), then a
//!   moment of afterglow. Nothing fails; the counts are shared.

use dadtainment_sdk::scene3d::Vec3;

use crate::gesture::Move;
use crate::music::{Clock, Voice};
use crate::place::{BARGE_Z, Rand};

/// Seats that play (left to right by seat number).
pub const SEATS: usize = 2;
/// Shells in flight or fading at once (one material each in the world).
pub const POOL: usize = 16;
/// The same player's moves this close are one firework.
pub const MERGE: f32 = 0.45;
/// Two players launching this close launch together.
pub const TOGETHER: f32 = 0.9;
/// Launches this close (anyone's) build a chain.
pub const CHAIN_GAP: f32 = 2.4;
/// The show's arc (s).
pub const OPEN_SECS: f32 = 115.0;
pub const BUILD_SECS: f32 = 20.0;
pub const FINALE_SECS: f32 = 14.0;
pub const AFTER_SECS: f32 = 5.0;
/// Nobody launched for this long: the show sends a little one up itself.
const IDLE_SECS: f32 = 9.0;
/// How far a shell's smoke lingers after its stars (s).
const SMOKE_SECS: f32 = 7.0;

pub fn total_secs() -> f32 {
    OPEN_SECS + BUILD_SECS + FINALE_SECS + AFTER_SECS
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Peony,
    Chrysanthemum,
    Ring,
    Crackle,
    Comet,
    Willow,
    Heart,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Peony,
        Kind::Chrysanthemum,
        Kind::Ring,
        Kind::Crackle,
        Kind::Comet,
        Kind::Willow,
        Kind::Heart,
    ];

    pub fn index(self) -> usize {
        Kind::ALL.iter().position(|&k| k == self).unwrap_or(0)
    }

    /// The firework a move launches; a launch alternates the two shells.
    pub fn of(m: Move, nth: u32) -> Kind {
        match m {
            Move::Launch => {
                if nth % 2 == 0 {
                    Kind::Peony
                } else {
                    Kind::Chrysanthemum
                }
            }
            Move::Circle => Kind::Ring,
            Move::Clap => Kind::Crackle,
            Move::Jump => Kind::Comet,
            Move::Spring => Kind::Willow,
        }
    }

    /// A bigger move upgrades a smaller one still climbing.
    pub fn priority(self) -> u8 {
        match self {
            Kind::Crackle => 0,
            Kind::Peony | Kind::Chrysanthemum => 1,
            Kind::Comet => 2,
            Kind::Ring => 3,
            Kind::Heart => 4,
            Kind::Willow => 5,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Peony => "peony",
            Kind::Chrysanthemum => "chrysanthemum",
            Kind::Ring => "ring",
            Kind::Crackle => "crackle",
            Kind::Comet => "comets",
            Kind::Willow => "giant willow",
            Kind::Heart => "heart",
        }
    }

    /// Burst height (m), size (1: about 40 m across the stars' reach),
    /// shortest climb (s) and how long its stars live (s).
    pub fn height(self) -> f32 {
        match self {
            Kind::Peony => 90.0,
            Kind::Chrysanthemum => 96.0,
            Kind::Ring => 90.0,
            Kind::Crackle => 78.0,
            Kind::Comet => 80.0,
            Kind::Willow => 102.0,
            Kind::Heart => 108.0,
        }
    }
    pub fn size(self) -> f32 {
        match self {
            Kind::Peony => 1.0,
            Kind::Chrysanthemum => 1.1,
            Kind::Ring => 1.05,
            Kind::Crackle => 0.95,
            Kind::Comet => 1.0,
            Kind::Willow => 1.35,
            Kind::Heart => 1.15,
        }
    }
    pub fn climb(self) -> f32 {
        match self {
            Kind::Willow => 1.9,
            Kind::Comet => 1.7,
            _ => 1.5,
        }
    }
    pub fn life(self) -> f32 {
        match self {
            Kind::Peony => 2.4,
            Kind::Chrysanthemum => 2.9,
            Kind::Ring => 2.4,
            Kind::Crackle => 2.6,
            Kind::Comet => 2.2,
            Kind::Willow => 5.0,
            Kind::Heart => 2.8,
        }
    }

    /// How its burst sings (height 0..1 for the single tones).
    pub fn voice(self, high: f32) -> Voice {
        let h = (high.clamp(0.0, 1.0) * 255.0) as u8;
        match self {
            Kind::Peony | Kind::Chrysanthemum => Voice::Single(h),
            Kind::Ring => Voice::Arpeggio(h),
            Kind::Crackle => Voice::Sparkle,
            Kind::Comet => Voice::Run,
            Kind::Willow => Voice::Low,
            Kind::Heart => Voice::Chord,
        }
    }
}

/// Each seat's firework colours (linear, HDR-friendly): the stars, the
/// inner stars, the embers they fade to. Red, Blue, Green, Purple.
pub fn player_colours(slot: usize) -> [Vec3; 3] {
    match slot % 4 {
        0 => [
            Vec3::new(1.0, 0.1, 0.07),
            Vec3::new(1.0, 0.62, 0.2),
            Vec3::new(0.7, 0.08, 0.03),
        ],
        1 => [
            Vec3::new(0.12, 0.32, 1.0),
            Vec3::new(0.85, 0.92, 1.0),
            Vec3::new(0.15, 0.2, 0.8),
        ],
        2 => [
            Vec3::new(0.15, 1.0, 0.22),
            Vec3::new(1.0, 0.85, 0.3),
            Vec3::new(0.1, 0.5, 0.08),
        ],
        _ => [
            Vec3::new(0.62, 0.18, 1.0),
            Vec3::new(1.0, 0.45, 0.78),
            Vec3::new(0.35, 0.08, 0.6),
        ],
    }
}

const GOLD: [Vec3; 3] = [
    Vec3::new(1.0, 0.6, 0.2),
    Vec3::new(1.0, 0.85, 0.5),
    Vec3::new(0.6, 0.18, 0.03),
];
const SILVER: [Vec3; 3] = [
    Vec3::new(0.9, 0.92, 1.0),
    Vec3::new(1.0, 0.8, 0.5),
    Vec3::new(0.5, 0.45, 0.6),
];

/// A kind's colours for a seat (the willow is always gold, comets silver).
pub fn colours(kind: Kind, slot: Option<usize>) -> [Vec3; 3] {
    match (kind, slot) {
        (Kind::Willow, _) => GOLD,
        (Kind::Comet, _) => SILVER,
        (Kind::Crackle, Some(s)) => [
            Vec3::new(1.0, 0.9, 0.7),
            player_colours(s)[0],
            Vec3::new(1.0, 0.7, 0.4),
        ],
        (_, Some(s)) => player_colours(s),
        (_, None) => GOLD,
    }
}

#[derive(Clone, Debug)]
pub struct Shell {
    pub kind: Kind,
    /// Whose (None: the show's own: echoes, fans, the finale).
    pub slot: Option<usize>,
    pub launch: f32,
    pub burst: f32,
    pub from: Vec3,
    pub to: Vec3,
    pub size: f32,
    pub colours: [Vec3; 3],
    pub seed: f32,
    pub active: bool,
    /// The burst's event was sent.
    pub burst_seen: bool,
    /// Bumped whenever anything above changes (the world re-sends it).
    pub version: u32,
    /// Already paired with another player's (it bursts with theirs).
    pub together: bool,
}

impl Shell {
    fn idle() -> Shell {
        Shell {
            kind: Kind::Peony,
            slot: None,
            launch: -100.0,
            burst: -99.0,
            from: Vec3::ZERO,
            to: Vec3::ZERO,
            size: 1.0,
            colours: GOLD,
            seed: 0.0,
            active: false,
            burst_seen: true,
            version: 0,
            together: false,
        }
    }

    /// When it has faded completely (stars and smoke).
    pub fn ends(&self) -> f32 {
        self.burst + self.kind.life() * 1.25 + SMOKE_SECS
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Open,
    Build,
    Finale,
    After,
    Done,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Launch {
        shell: usize,
        slot: Option<usize>,
        kind: Kind,
    },
    /// A shell still climbing became a bigger one.
    Upgrade {
        shell: usize,
        kind: Kind,
    },
    Burst {
        shell: usize,
        slot: Option<usize>,
        kind: Kind,
        pos: Vec3,
        size: f32,
        colour: Vec3,
    },
    Together {
        a: usize,
        b: usize,
    },
    Chain {
        n: u32,
    },
    Phase(Phase),
}

/// The shared counts (the end screen; never compared).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    pub fireworks: u32,
    pub mine: [u32; 4],
    /// Kinds launched, as bits of `Kind::index`, per seat and in all.
    pub kinds: [u8; 4],
    pub all_kinds: u8,
    pub together: u32,
    pub best_chain: u32,
    pub finale: u32,
}

impl Counts {
    pub fn kinds_seen(&self) -> u32 {
        self.all_kinds.count_ones()
    }
}

/// A launch the show makes itself, when it's due.
#[derive(Clone, Debug)]
struct Plan {
    launch: f32,
    burst: f32,
    kind: Kind,
    from: Vec3,
    to: Vec3,
    size: f32,
    colours: [Vec3; 3],
}

pub struct Show {
    pub shells: Vec<Shell>,
    pub clock: Clock,
    pub start: f32,
    pub time: f32,
    /// Who plays, left to right.
    pub seats: Vec<usize>,
    pub counts: Counts,
    pub phase: Phase,
    pub chain: u32,
    pub finale_power: u32,
    /// Counting (a round); off on the title, where it's a warm-up.
    pub counting: bool,
    last: [Option<(f32, usize)>; 4],
    nth: [u32; 4],
    last_any: f32,
    plans: Vec<Plan>,
    idle: f32,
    rng: Rand,
}

impl Show {
    pub fn new(seats: &[usize], clock: Clock, start: f32, seed: u32, counting: bool) -> Show {
        Show {
            shells: (0..POOL).map(|_| Shell::idle()).collect(),
            clock,
            start,
            time: start,
            seats: seats.to_vec(),
            counts: Counts::default(),
            phase: Phase::Open,
            chain: 0,
            finale_power: 0,
            counting,
            last: [None; 4],
            nth: [0; 4],
            last_any: -100.0,
            plans: Vec::new(),
            idle: 0.0,
            rng: Rand::new(seed.wrapping_add(5)),
        }
    }

    /// Seconds into the show.
    pub fn elapsed(&self) -> f32 {
        self.time - self.start
    }

    /// 0 .. 1 through the show (the HUD's track).
    pub fn progress(&self) -> f32 {
        (self.elapsed() / (OPEN_SECS + BUILD_SECS + FINALE_SECS)).clamp(0.0, 1.0)
    }

    /// Someone joined or left: the barges follow (the shells in the air
    /// fly on).
    pub fn set_seats(&mut self, seats: &[usize]) {
        self.seats = seats.to_vec();
    }

    fn seat_index(&self, slot: usize) -> (usize, usize) {
        let n = self.seats.len().max(1);
        (self.seats.iter().position(|&s| s == slot).unwrap_or(0), n)
    }

    /// A seat's barge out on the water: alone in the middle, two each in
    /// their half (Red's on the left).
    pub fn barge(&self, slot: usize) -> Vec3 {
        let (i, n) = self.seat_index(slot);
        let x = if n == 1 {
            0.0
        } else {
            (i as f32 - (n as f32 - 1.0) * 0.5) * 190.0
        };
        Vec3::new(x, 0.0, BARGE_Z)
    }

    /// How far a seat's aim reaches either side of its barge (m).
    pub fn spread(&self) -> f32 {
        if self.seats.len() > 1 { 72.0 } else { 150.0 }
    }

    /// Where a plain shell aimed at `aim` (-1 .. 1) would burst.
    pub fn aim_point(&self, slot: usize, aim: f32) -> Vec3 {
        let b = self.barge(slot);
        Vec3::new(
            b.x + aim.clamp(-1.0, 1.0) * self.spread(),
            Kind::Peony.height(),
            BARGE_Z - 25.0,
        )
    }

    fn alloc(&mut self) -> usize {
        // A free shell, else the one furthest faded (never one still to
        // burst, unless all are).
        if let Some(i) = self.shells.iter().position(|s| !s.active) {
            return i;
        }
        let now = self.time;
        (0..self.shells.len())
            .min_by(|&a, &b| {
                let key = |s: &Shell| if s.burst > now { f32::MAX } else { s.ends() };
                key(&self.shells[a]).total_cmp(&key(&self.shells[b]))
            })
            .unwrap_or(0)
    }

    fn place(
        &mut self,
        i: usize,
        kind: Kind,
        slot: Option<usize>,
        launch: f32,
        burst: f32,
        from: Vec3,
        to: Vec3,
        size: f32,
        colours: [Vec3; 3],
    ) {
        let seed = self.rng.f();
        let s = &mut self.shells[i];
        let version = s.version + 1;
        *s = Shell {
            kind,
            slot,
            launch,
            burst,
            from,
            to,
            size,
            colours,
            seed,
            active: true,
            burst_seen: false,
            version,
            together: false,
        };
    }

    /// A player's move, aimed at `aim`, now.
    pub fn launch(&mut self, slot: usize, mv: Move, aim: f32, events: &mut Vec<Event>) {
        let now = self.time;
        if self.phase == Phase::Done {
            return;
        }
        let kind = Kind::of(mv, self.nth[slot % 4]);
        // The same action read twice is one firework; a bigger one
        // upgrades the shell still climbing.
        if let Some((t, i)) = self.last[slot % 4] {
            if now - t < MERGE {
                let s = &self.shells[i];
                if s.active
                    && !s.burst_seen
                    && s.slot == Some(slot)
                    && kind.priority() > s.kind.priority()
                {
                    let burst = self.clock.next_beat(s.launch + kind.climb()).max(s.burst);
                    let off = (s.to.y - s.kind.height()).clamp(-12.0, 12.0);
                    let s = &mut self.shells[i];
                    s.kind = kind;
                    s.size = kind.size();
                    s.to.y = kind.height() + off;
                    s.colours = colours(kind, Some(slot));
                    s.burst = burst;
                    s.version += 1;
                    self.count(slot, kind, false);
                    events.push(Event::Upgrade { shell: i, kind });
                }
                return;
            }
        }
        if mv == Move::Launch {
            self.nth[slot % 4] += 1;
        }
        let b = self.barge(slot);
        let spread = self.spread();
        let to = Vec3::new(
            b.x + aim.clamp(-1.0, 1.0) * spread + self.rng.range(-8.0, 8.0),
            kind.height() + self.rng.range(-10.0, 10.0),
            BARGE_Z - 25.0 + self.rng.range(-20.0, 20.0),
        );
        let from = b + Vec3::new(self.rng.range(-2.0, 2.0), 1.5, 0.0);
        let burst = self.clock.next_beat(now + kind.climb());
        let i = self.alloc();
        self.place(
            i,
            kind,
            Some(slot),
            now,
            burst,
            from,
            to,
            kind.size(),
            colours(kind, Some(slot)),
        );
        self.last[slot % 4] = Some((now, i));
        self.count(slot, kind, true);
        self.idle = 0.0;
        events.push(Event::Launch {
            shell: i,
            slot: Some(slot),
            kind,
        });

        // Together: another player's shell launched just now bursts on the
        // same beat, and a heart in both colours follows.
        let partner = self
            .seats
            .iter()
            .copied()
            .filter(|&o| o != slot)
            .find_map(|o| {
                let (t, j) = self.last[o % 4]?;
                let s = &self.shells[j];
                (now - t < TOGETHER
                    && s.active
                    && !s.burst_seen
                    && !s.together
                    && s.slot == Some(o))
                .then_some((o, j))
            });
        if let Some((o, j)) = partner {
            let beat = self.shells[i].burst.max(self.shells[j].burst);
            for k in [i, j] {
                let s = &mut self.shells[k];
                s.burst = beat;
                s.together = true;
                s.version += 1;
            }
            let (a, bb) = (self.barge(slot.min(o)), self.barge(slot.max(o)));
            let mid = (a + bb) * 0.5;
            let heart_burst = beat + self.clock.period;
            let ca = player_colours(slot.min(o));
            let cb = player_colours(slot.max(o));
            self.plans.push(Plan {
                launch: heart_burst - Kind::Heart.climb() - 0.3,
                burst: heart_burst,
                kind: Kind::Heart,
                from: mid + Vec3::Y * 1.5,
                to: Vec3::new(mid.x, Kind::Heart.height(), BARGE_Z - 40.0),
                size: Kind::Heart.size(),
                colours: [ca[0], cb[0], (ca[2] + cb[2]) * 0.5],
            });
            if self.counting {
                self.counts.together += 1;
            }
            events.push(Event::Together {
                a: slot.min(o),
                b: slot.max(o),
            });
        }

        if !self.counting {
            return;
        }
        // A chain of quick launches.
        self.chain = if now - self.last_any < CHAIN_GAP {
            self.chain + 1
        } else {
            1
        };
        self.last_any = now;
        self.counts.best_chain = self.counts.best_chain.max(self.chain);
        if self.chain >= 4 && (self.chain - 4) % 3 == 0 {
            self.fan(now);
            events.push(Event::Chain { n: self.chain });
        }
        // Building the finale: every launch is echoed a beat later.
        if self.phase == Phase::Build {
            self.finale_power += 1;
            let echo = if kind == Kind::Peony {
                Kind::Chrysanthemum
            } else {
                Kind::Peony
            };
            let x = -to.x * 0.7 + self.rng.range(-20.0, 20.0);
            let eb = burst + self.clock.period;
            self.plans.push(Plan {
                launch: eb - echo.climb() - 0.2,
                burst: eb,
                kind: echo,
                from: Vec3::new(x * 0.6, 1.5, BARGE_Z),
                to: Vec3::new(
                    x,
                    echo.height() + self.rng.range(-15.0, 15.0),
                    BARGE_Z - 30.0,
                ),
                size: 0.9,
                colours: colours(echo, Some(slot)),
            });
        }
    }

    fn count(&mut self, slot: usize, kind: Kind, new: bool) {
        if !self.counting {
            return;
        }
        if new {
            self.counts.fireworks += 1;
            self.counts.mine[slot % 4] += 1;
            if self.phase == Phase::Build || self.phase == Phase::Finale {
                self.counts.finale += 1;
            }
        }
        self.counts.kinds[slot % 4] |= 1 << kind.index();
        self.counts.all_kinds |= 1 << kind.index();
    }

    /// A chain's reward: five little bursts sweeping low across the water
    /// on the half-beats, in everyone's colours and gold.
    fn fan(&mut self, now: f32) {
        let first = self.clock.next_beat(now + 1.2);
        let flip = self.rng.f() < 0.5;
        for k in 0..5 {
            let u = k as f32 / 4.0;
            let x = (if flip { 1.0 - u } else { u } * 2.0 - 1.0) * 170.0;
            let burst = first + k as f32 * self.clock.period * 0.5;
            let cols = if k % 2 == 1 || self.seats.is_empty() {
                GOLD
            } else {
                player_colours(self.seats[(k / 2) % self.seats.len()])
            };
            self.plans.push(Plan {
                launch: burst - 1.1,
                burst,
                kind: Kind::Peony,
                from: Vec3::new(x * 0.8, 1.0, BARGE_Z + 20.0),
                to: Vec3::new(x, 48.0 + 10.0 * (u * 3.1).sin(), BARGE_Z),
                size: 0.55,
                colours: cols,
            });
        }
    }

    /// The grand finale: a cascade over FINALE_SECS, quickening, its size
    /// what the family built, ending in giant willows (and a heart, for
    /// two) all on one beat.
    fn finale(&mut self, at: f32) {
        let half = self.clock.period * 0.5;
        let first = self.clock.next_beat(at + 1.6);
        let end = at + FINALE_SECS - 3.0;
        let n = 16 + self.finale_power.min(24) as usize;
        let kinds = [
            Kind::Chrysanthemum,
            Kind::Peony,
            Kind::Willow,
            Kind::Ring,
            Kind::Crackle,
            Kind::Peony,
            Kind::Chrysanthemum,
            Kind::Comet,
        ];
        let seats = if self.seats.is_empty() {
            vec![0]
        } else {
            self.seats.clone()
        };
        let steps = ((end - first) / half).floor().max(1.0) as usize;
        for k in 0..n {
            // Quickening: the bursts crowd towards the end.
            let u = k as f32 / n as f32;
            let step = ((1.0 - (1.0 - u).powf(1.6)) * steps as f32) as usize;
            let burst = first + step as f32 * half;
            let kind = kinds[k % kinds.len()];
            let slot = seats[k % seats.len()];
            let x = self.rng.range(-175.0, 175.0);
            let cols = if k % 3 == 2 {
                colours(kind, None)
            } else {
                colours(kind, Some(slot))
            };
            self.plans.push(Plan {
                launch: burst - kind.climb() - 0.1,
                burst,
                kind,
                from: Vec3::new(x * 0.5, 1.5, BARGE_Z),
                to: Vec3::new(
                    x,
                    kind.height() + self.rng.range(-18.0, 22.0),
                    BARGE_Z - 30.0 + self.rng.range(-30.0, 30.0),
                ),
                size: kind.size() * 0.95,
                colours: cols,
            });
        }
        // The last beat: giant willows across the sky, and a heart for two.
        let last = self.clock.next_beat(end + 0.8);
        for x in [-125.0, 0.0, 125.0] {
            self.plans.push(Plan {
                launch: last - 2.0,
                burst: last,
                kind: Kind::Willow,
                from: Vec3::new(x * 0.4, 1.5, BARGE_Z),
                to: Vec3::new(x, 104.0, BARGE_Z - 40.0),
                size: 1.45,
                colours: GOLD,
            });
        }
        let crown = if seats.len() > 1 {
            Kind::Heart
        } else {
            Kind::Ring
        };
        let cols = if seats.len() > 1 {
            [
                player_colours(seats[0])[0],
                player_colours(seats[1])[0],
                GOLD[2],
            ]
        } else {
            player_colours(seats[0])
        };
        let cb = last + self.clock.period;
        self.plans.push(Plan {
            launch: cb - 1.8,
            burst: cb,
            kind: crown,
            from: Vec3::new(0.0, 1.5, BARGE_Z),
            to: Vec3::new(0.0, 118.0, BARGE_Z - 50.0),
            size: 1.3,
            colours: cols,
        });
    }

    /// One frame at game time `now`.
    pub fn step(&mut self, now: f32, events: &mut Vec<Event>) {
        let dt = (now - self.time).max(0.0);
        self.time = now;
        if self.counting {
            let e = self.elapsed();
            let phase = if e < OPEN_SECS {
                Phase::Open
            } else if e < OPEN_SECS + BUILD_SECS {
                Phase::Build
            } else if e < OPEN_SECS + BUILD_SECS + FINALE_SECS {
                Phase::Finale
            } else if e < total_secs() {
                Phase::After
            } else {
                Phase::Done
            };
            if phase != self.phase {
                if phase == Phase::Finale {
                    // (A show started part-way through, `skip`, still
                    // gets its whole finale.)
                    let at = (self.start + OPEN_SECS + BUILD_SECS).max(now - 0.5);
                    self.finale(at);
                }
                self.phase = phase;
                events.push(Event::Phase(phase));
            }
            // A quiet sky gets a little one from the show itself.
            self.idle += dt;
            if self.phase == Phase::Open && self.idle > IDLE_SECS {
                self.idle = 0.0;
                let x = self.rng.range(-160.0, 160.0);
                let burst = self.clock.next_beat(now + 1.6);
                self.plans.push(Plan {
                    launch: now,
                    burst,
                    kind: Kind::Peony,
                    from: Vec3::new(x, 1.0, BARGE_Z - 60.0),
                    to: Vec3::new(x, 70.0, BARGE_Z - 70.0),
                    size: 0.6,
                    colours: GOLD,
                });
            }
        }
        // The show's own launches, when due.
        let mut k = 0;
        while k < self.plans.len() {
            if self.plans[k].launch <= now {
                let p = self.plans.swap_remove(k);
                let i = self.alloc();
                self.place(
                    i,
                    p.kind,
                    None,
                    now,
                    p.burst.max(now + 0.6),
                    p.from,
                    p.to,
                    p.size,
                    p.colours,
                );
                events.push(Event::Launch {
                    shell: i,
                    slot: None,
                    kind: p.kind,
                });
            } else {
                k += 1;
            }
        }
        // Bursts, and shells fading out.
        for (i, s) in self.shells.iter_mut().enumerate() {
            if !s.active {
                continue;
            }
            if !s.burst_seen && now >= s.burst {
                s.burst_seen = true;
                events.push(Event::Burst {
                    shell: i,
                    slot: s.slot,
                    kind: s.kind,
                    pos: s.to,
                    size: s.size,
                    colour: s.colours[0],
                });
            }
            if now > s.ends() {
                s.active = false;
            }
        }
    }

    /// Shells still to burst or plans waiting (the finale is still going).
    pub fn busy(&self) -> bool {
        !self.plans.is_empty() || self.shells.iter().any(|s| s.active && !s.burst_seen)
    }
}

/// A bot player (desktop autoplay): turns to an aim, then makes a move
/// every couple of seconds, every kind in turn.
#[derive(Clone, Debug)]
pub struct Autopilot {
    rng: Rand,
    wait: f32,
    want: f32,
    pub aim: f32,
    pub order: Vec<Move>,
    next: usize,
    /// The move it is making now, for the bot's arms (lib.rs).
    pub showing: Option<(Move, f32)>,
}

impl Autopilot {
    pub fn new(seed: u32) -> Autopilot {
        let mut rng = Rand::new(seed);
        let wait = rng.range(1.0, 2.5);
        let order = vec![
            Move::Launch,
            Move::Circle,
            Move::Launch,
            Move::Jump,
            Move::Clap,
            Move::Launch,
            Move::Spring,
            Move::Launch,
            Move::Circle,
        ];
        Autopilot {
            rng,
            wait,
            want: 0.0,
            aim: 0.0,
            order,
            next: 0,
            showing: None,
        }
    }

    /// One frame; `busy` (the finale's build) makes it quicker.
    pub fn step(&mut self, dt: f32, busy: bool) -> Option<Move> {
        self.aim += (self.want - self.aim) * (1.0 - (-dt / 0.35).exp());
        if let Some((_, t)) = self.showing.as_mut() {
            *t += dt;
            if *t > 0.9 {
                self.showing = None;
            }
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            // Turn to the next aim a moment before the move.
            if self.wait < 0.8 && self.wait + dt >= 0.8 {
                self.want = [-1.0, -0.5, 0.0, 0.5, 1.0][self.rng.pick(5)];
            }
            return None;
        }
        self.wait = if busy {
            self.rng.range(0.8, 1.4)
        } else {
            self.rng.range(1.6, 3.0)
        };
        let m = self.order[self.next % self.order.len()];
        self.next += 1;
        self.showing = Some((m, 0.0));
        Some(m)
    }
}

/// What the guide suggests to a player next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hint {
    Launch,
    Aim,
    Circle,
    Clap,
    Jump,
    Spring,
    Together,
    Chain,
}

impl Hint {
    pub fn text(self) -> &'static str {
        match self {
            Hint::Launch => "Arms down... then throw them up high: launch!",
            Hint::Aim => "Turn your body to aim left or right",
            Hint::Circle => "Draw a big circle with both arms: a ring!",
            Hint::Clap => "Clap your hands: crackles!",
            Hint::Jump => "Jump: shooting comets!",
            Hint::Spring => "Crouch down low... then spring up: a GIANT one!",
            Hint::Together => "Launch together: a heart!",
            Hint::Chain => "Launch again and again: a chain!",
        }
    }
}

/// One player's guide: the next thing to try, until they've tried it (or
/// a while has passed), then the next.
#[derive(Clone, Debug)]
pub struct Guide {
    pub hint: Hint,
    pub since: f32,
    aims: u8,
    turn: usize,
}

impl Default for Guide {
    fn default() -> Self {
        Guide {
            hint: Hint::Launch,
            since: 0.0,
            aims: 0,
            turn: 0,
        }
    }
}

/// How long a hint stays before the next (s).
const HINT_SECS: f32 = 13.0;

impl Guide {
    /// One frame for `slot`: its aim now and the show's counts. Returns
    /// true when the hint changed because they did it (praise them).
    pub fn step(&mut self, slot: usize, aim: f32, show: &Show, dt: f32) -> bool {
        self.since += dt;
        // Aimed left and right, at least once each.
        if aim < -0.45 {
            self.aims |= 1;
        }
        if aim > 0.45 {
            self.aims |= 2;
        }
        let kinds = show.counts.kinds[slot % 4];
        let tried = |k: Kind| kinds & (1 << k.index()) != 0;
        let done = |h: Hint| match h {
            Hint::Launch => tried(Kind::Peony) || tried(Kind::Chrysanthemum),
            Hint::Aim => self.aims == 3,
            Hint::Circle => tried(Kind::Ring),
            Hint::Clap => tried(Kind::Crackle),
            Hint::Jump => tried(Kind::Comet),
            Hint::Spring => tried(Kind::Willow),
            Hint::Together | Hint::Chain => false,
        };
        let did = done(self.hint);
        if did || self.since > HINT_SECS {
            let order = [
                Hint::Launch,
                Hint::Aim,
                Hint::Circle,
                Hint::Clap,
                Hint::Jump,
                Hint::Spring,
            ];
            let combo = if show.seats.len() > 1 {
                Hint::Together
            } else {
                Hint::Chain
            };
            let next = order.iter().copied().find(|&h| h != self.hint && !done(h));
            let hint = match next {
                Some(h) => h,
                None => {
                    // All tried: the combo, now and then a favourite.
                    self.turn += 1;
                    if self.turn % 2 == 1 {
                        combo
                    } else {
                        [Hint::Spring, Hint::Circle, Hint::Jump][self.turn / 2 % 3]
                    }
                }
            };
            let changed = hint != self.hint;
            self.hint = hint;
            self.since = 0.0;
            return did && changed;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(seats: &[usize]) -> Show {
        Show::new(seats, Clock::new(0.0), 0.0, 1, true)
    }

    fn run(s: &mut Show, from: f32, secs: f32, ev: &mut Vec<Event>) {
        let n = (secs * 30.0) as usize;
        for k in 0..n {
            s.step(from + k as f32 / 30.0, ev);
        }
    }

    #[test]
    fn a_launch_bursts_on_a_beat_where_it_was_aimed_in_its_colour() {
        let mut s = show(&[0]);
        let mut ev = Vec::new();
        s.step(10.0, &mut ev);
        s.launch(0, Move::Launch, -1.0, &mut ev);
        let Some(&Event::Launch {
            shell,
            slot: Some(0),
            kind: Kind::Peony,
        }) = ev.last()
        else {
            panic!("{ev:?}")
        };
        let sh = s.shells[shell].clone();
        assert!(
            sh.burst >= 10.0 + Kind::Peony.climb()
                && sh.burst <= 10.0 + Kind::Peony.climb() + s.clock.period + 1e-3
        );
        let k = sh.burst / s.clock.period;
        assert!((k - k.round()).abs() < 1e-3, "on the beat: {}", sh.burst);
        assert!(sh.to.x < -100.0, "aimed left: {}", sh.to.x);
        assert_eq!(sh.colours, player_colours(0));
        // The next launch is the other shell, aimed right.
        s.step(13.0, &mut ev);
        s.launch(0, Move::Launch, 1.0, &mut ev);
        let Some(&Event::Launch {
            shell,
            kind: Kind::Chrysanthemum,
            ..
        }) = ev.last()
        else {
            panic!("{ev:?}")
        };
        assert!(s.shells[shell].to.x > 100.0);
        // It bursts, once (the first one already has).
        ev.clear();
        run(&mut s, 13.0, 4.0, &mut ev);
        assert_eq!(
            ev.iter()
                .filter(|e| matches!(e, Event::Burst { slot: Some(0), .. }))
                .count(),
            1
        );
    }

    #[test]
    fn every_move_has_its_own_firework() {
        let kinds: Vec<Kind> = Move::ALL.iter().map(|&m| Kind::of(m, 0)).collect();
        for (i, a) in kinds.iter().enumerate() {
            for b in &kinds[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(Kind::of(Move::Spring, 0), Kind::Willow);
        assert!(
            Kind::Willow.size() > Kind::Peony.size() * 1.3,
            "the giant one is bigger"
        );
    }

    #[test]
    fn alone_the_barge_is_centred_and_two_have_a_half_each() {
        let s = show(&[1]);
        assert_eq!(s.barge(1).x, 0.0);
        assert!(s.aim_point(1, -1.0).x < -120.0 && s.aim_point(1, 1.0).x > 120.0);
        let s = show(&[0, 1]);
        let (red, blue) = (s.barge(0), s.barge(1));
        assert!(red.x < -60.0 && blue.x > 60.0 && (red.x + blue.x).abs() < 1e-3);
        // Each one's aim stays on their own side.
        assert!(s.aim_point(0, 1.0).x < 0.0 && s.aim_point(1, -1.0).x > 0.0);
    }

    #[test]
    fn one_action_read_twice_is_one_firework_and_a_spring_upgrades() {
        let mut s = show(&[0]);
        let mut ev = Vec::new();
        s.step(5.0, &mut ev);
        s.launch(0, Move::Launch, 0.0, &mut ev);
        s.step(5.2, &mut ev);
        s.launch(0, Move::Clap, 0.0, &mut ev);
        assert_eq!(
            ev.iter()
                .filter(|e| matches!(e, Event::Launch { .. }))
                .count(),
            1
        );
        s.launch(0, Move::Spring, 0.0, &mut ev);
        assert!(
            matches!(
                ev.last(),
                Some(Event::Upgrade {
                    kind: Kind::Willow,
                    ..
                })
            ),
            "{ev:?}"
        );
        let w = s.shells.iter().find(|x| x.active).unwrap();
        assert_eq!(w.kind, Kind::Willow);
        assert!(w.burst >= 5.0 + Kind::Willow.climb() - 1e-3);
        assert_eq!(s.counts.fireworks, 1);
        assert_eq!(
            s.counts.kinds[0],
            (1 << Kind::Peony.index()) | (1 << Kind::Willow.index())
        );
        // A while later it's a new one.
        s.step(6.0, &mut ev);
        s.launch(0, Move::Clap, 0.0, &mut ev);
        assert_eq!(s.counts.fireworks, 2);
    }

    #[test]
    fn launching_together_bursts_together_and_makes_a_heart() {
        let mut s = show(&[0, 1]);
        let mut ev = Vec::new();
        s.step(20.0, &mut ev);
        s.launch(0, Move::Launch, 0.0, &mut ev);
        s.step(20.5, &mut ev);
        s.launch(1, Move::Jump, 0.0, &mut ev);
        assert!(ev.contains(&Event::Together { a: 0, b: 1 }), "{ev:?}");
        let mine: Vec<&Shell> = s
            .shells
            .iter()
            .filter(|x| x.active && x.slot.is_some())
            .collect();
        assert_eq!(mine.len(), 2);
        assert!((mine[0].burst - mine[1].burst).abs() < 1e-4, "same beat");
        ev.clear();
        run(&mut s, 20.5, 6.0, &mut ev);
        let heart = ev.iter().find_map(|e| match e {
            Event::Burst {
                kind: Kind::Heart,
                pos,
                ..
            } => Some(*pos),
            _ => None,
        });
        let heart = heart.expect("a heart");
        assert!(heart.x.abs() < 1.0, "between them: {heart}");
        assert_eq!(s.counts.together, 1);
        // Far apart in time: not together.
        s.launch(0, Move::Launch, 0.0, &mut ev);
        s.step(30.0, &mut ev);
        s.launch(1, Move::Launch, 0.0, &mut ev);
        assert_eq!(s.counts.together, 1);
    }

    #[test]
    fn a_chain_of_quick_launches_sends_a_fan() {
        let mut s = show(&[0]);
        let mut ev = Vec::new();
        for k in 0..4 {
            s.step(10.0 + k as f32 * 1.5, &mut ev);
            s.launch(0, [Move::Launch, Move::Clap][k % 2], 0.0, &mut ev);
        }
        assert!(ev.contains(&Event::Chain { n: 4 }), "{ev:?}");
        ev.clear();
        run(&mut s, 14.6, 6.0, &mut ev);
        let show_bursts = ev
            .iter()
            .filter(|e| matches!(e, Event::Burst { slot: None, .. }))
            .count();
        assert!(show_bursts >= 5, "{show_bursts}");
        assert_eq!(s.counts.best_chain, 4);
        // A pause breaks it.
        s.step(30.0, &mut ev);
        s.launch(0, Move::Launch, 0.0, &mut ev);
        assert_eq!(s.chain, 1);
    }

    #[test]
    fn the_pool_never_drops_a_shell_still_climbing() {
        let mut s = show(&[0, 1]);
        let mut ev = Vec::new();
        // A frantic finale: far more launches than shells.
        let mut t = 50.0;
        for k in 0..200 {
            t += 0.12;
            s.step(t, &mut ev);
            // A shell still climbing keeps its flight, unless every shell
            // is climbing.
            let climbing: Vec<(usize, f32)> = s
                .shells
                .iter()
                .enumerate()
                .filter(|(_, x)| x.active && !x.burst_seen)
                .map(|(i, x)| (i, x.launch))
                .collect();
            s.launch(k % 2, Move::ALL[k % 5], 0.0, &mut ev);
            if climbing.len() < POOL {
                for (i, launch) in climbing {
                    assert_eq!(s.shells[i].launch, launch, "shell {i} replaced in flight");
                }
            }
        }
        let mut seen = std::collections::HashMap::new();
        for e in &ev {
            if let Event::Launch { shell, .. } = e {
                *seen.entry(*shell).or_insert(0) += 1;
            }
        }
        assert!(seen.len() == POOL, "every shell used: {}", seen.len());
    }

    #[test]
    fn a_whole_show_builds_to_its_finale_and_ends() {
        for seats in [vec![0], vec![0, 1]] {
            let mut s = Show::new(&seats, Clock::new(1.0), 1.0, 3, true);
            let mut pilots: Vec<Autopilot> = seats
                .iter()
                .map(|&k| Autopilot::new(k as u32 + 1))
                .collect();
            let mut ev = Vec::new();
            let mut phases = Vec::new();
            let mut finale_bursts = 0;
            let mut t = 1.0;
            while s.phase != Phase::Done && t < 400.0 {
                t += 1.0 / 30.0;
                s.step(t, &mut ev);
                let busy = s.phase == Phase::Build;
                for (p, &slot) in pilots.iter_mut().zip(&seats) {
                    if let Some(m) = p.step(1.0 / 30.0, busy) {
                        let aim = p.aim;
                        s.launch(slot, m, aim, &mut ev);
                    }
                }
                for e in ev.drain(..) {
                    match e {
                        Event::Phase(p) => phases.push(p),
                        Event::Burst { .. }
                            if s.phase == Phase::Finale || s.phase == Phase::After =>
                        {
                            finale_bursts += 1
                        }
                        _ => {}
                    }
                }
            }
            assert_eq!(
                phases,
                vec![Phase::Build, Phase::Finale, Phase::After, Phase::Done],
                "{seats:?}"
            );
            assert!((t - 1.0 - total_secs()).abs() < 0.1, "{t}");
            assert!(finale_bursts >= 20, "{seats:?}: {finale_bursts}");
            assert!(s.finale_power >= 8, "{}", s.finale_power);
            assert!(s.counts.fireworks >= 40, "{}", s.counts.fireworks);
            // Peony, chrysanthemum, ring, crackle, comets, willow.
            assert_eq!(s.counts.kinds_seen(), 6, "{:b}", s.counts.all_kinds);
            assert_eq!(s.counts.mine.iter().sum::<u32>(), s.counts.fireworks);
            assert!(s.counts.finale > 0);
        }
    }

    #[test]
    fn a_quiet_sky_gets_a_little_one_that_nobody_is_counted_for() {
        let mut s = show(&[0]);
        let mut ev = Vec::new();
        run(&mut s, 0.0, 12.0, &mut ev);
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::Launch { slot: None, .. }))
        );
        assert_eq!(s.counts.fireworks, 0);
    }

    #[test]
    fn the_title_is_a_warm_up_that_counts_nothing() {
        let mut s = Show::new(&[0, 1], Clock::new(0.0), 0.0, 1, false);
        let mut ev = Vec::new();
        s.step(3.0, &mut ev);
        s.launch(0, Move::Circle, 0.0, &mut ev);
        s.launch(1, Move::Launch, 0.0, &mut ev);
        run(&mut s, 3.0, 300.0, &mut ev);
        assert_eq!(s.counts, Counts::default());
        assert_eq!(s.phase, Phase::Open);
        assert!(
            ev.iter().any(|e| matches!(e, Event::Together { .. })),
            "a heart still appears"
        );
    }

    #[test]
    fn the_guide_suggests_what_is_left_to_try() {
        let mut s = show(&[0]);
        let mut g = Guide::default();
        let mut ev = Vec::new();
        assert_eq!(g.hint, Hint::Launch);
        s.step(1.0, &mut ev);
        s.launch(0, Move::Launch, 0.0, &mut ev);
        assert!(g.step(0, 0.0, &s, 0.1), "praised");
        assert_eq!(g.hint, Hint::Aim);
        g.step(0, -0.8, &s, 0.1);
        assert!(g.step(0, 0.8, &s, 0.1));
        assert_eq!(g.hint, Hint::Circle);
        // Not done for a while: the next one, and back round later.
        g.step(0, 0.0, &s, HINT_SECS + 0.1);
        assert_eq!(g.hint, Hint::Clap);
        for m in [Move::Circle, Move::Clap, Move::Jump, Move::Spring] {
            s.step(s.time + 1.0, &mut ev);
            s.launch(0, m, 0.0, &mut ev);
        }
        g.step(0, 0.0, &s, 0.1);
        assert_eq!(g.hint, Hint::Chain, "alone, all tried: a chain");
        let s2 = show(&[0, 1]);
        let mut g2 = Guide {
            hint: Hint::Spring,
            ..Guide::default()
        };
        g2.aims = 3;
        let mut s2 = s2;
        s2.counts.kinds[0] = 0x7f;
        g2.step(0, 0.0, &s2, HINT_SECS + 1.0);
        assert_eq!(g2.hint, Hint::Together);
    }

    #[test]
    fn every_hint_has_words_and_no_number() {
        for h in [
            Hint::Launch,
            Hint::Aim,
            Hint::Circle,
            Hint::Clap,
            Hint::Jump,
            Hint::Spring,
            Hint::Together,
            Hint::Chain,
        ] {
            assert!(!h.text().is_empty());
            assert!(!h.text().chars().any(|c| c.is_ascii_digit()));
        }
    }
}
