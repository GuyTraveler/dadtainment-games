//! The rules of the arena: two heavy combat machines, their weapons, the
//! power meters, launches and self-righting, and how a bout and a match of
//! three bouts run. Pure logic (no drawing), so the bots, the AI's
//! fairness and the timing are tested here.
//!
//! Units: the rules work in "arena units"; the drawing scales them by
//! `world::WORLD` (0.66) into metres, so a machine is about a metre long
//! and the steel pit about 10 m across.
//!
//! - **Driving:** a bot is a low wheeled or tracked machine, not a
//!   figure: the builder's body drives it. A body turn steers it, marching
//!   in place drives it forward. Kids get help while they march: when the
//!   other bot is roughly ahead the bot turns gently onto it (aim assist).
//!   A player's machine never moves or rams on its own (standing still,
//!   it stands still); the computer's machine creeps in to meet them.
//! - **Weapons**, one per bot, each fired by its own two-armed gesture
//!   (classic robot-combat weapons, all toy-safe: nothing cuts or burns):
//!   the **hammer** tank chops (both hands up, then down together), the
//!   **drum** buggy spins its drum (arms out wide), the **flipper** pad
//!   launches the other bot up (a scoop), the **wedge** rams (march into
//!   the other bot) and the **claw** shell grabs and lifts (a hug). Every
//!   bot **braces** (a squat) behind a shield bubble that takes most of a
//!   hit.
//! - **Power:** hits drain the other bot's power meter (knocking off bolts
//!   and panels: the drawing's job). Nobody is ever knocked out: power
//!   never drops below one segment (`FLOOR`). At the floor a machine
//!   overheats: it vents steam behind its brace plate (no hits land) for
//!   `VENT_SECS`, then rejoins with a segment back. Every bout ends on the
//!   bell, to the machine with more power (or even), and that is only ever
//!   a small muted detail.
//! - **Launches and self-righting:** a flip (and, less, a drum's
//!   uppercut) throws the other machine up tumbling. If it comes down on
//!   its back it rests a moment, then kicks itself back onto its wheels:
//!   nobody is ever left stranded.
//! - The pit is a plain steel square; nothing in it drains power.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::Vec3;

/// The bots' centres stay within this square (the kerb is further out).
pub const ARENA_HALF: f32 = 7.3;
/// Kept for the drawing and the AI (the square's inner radius).
pub const ARENA_R: f32 = ARENA_HALF;
/// On its back this long before it starts to right itself; the kick takes
/// RIGHT_ANIM.
pub const RIGHT_DELAY: f32 = 0.8;
pub const RIGHT_ANIM: f32 = 0.7;
/// The rail's radius (drawn), and the floor's.
pub const RAIL_R: f32 = 7.9;
/// Bots' centres never come closer than this (their bodies touch).
pub const CONTACT: f32 = 1.75;
pub const START_Z: f32 = 3.0;
pub const BOUT_SECS: f32 = 45.0;
pub const BOUTS: usize = 3;
pub const FULL: f32 = 100.0;
/// Within this much power at the bell, a bout is even.
pub const EVEN_WITHIN: f32 = 3.0;

const ROLL_SPEED: f32 = 2.6;
/// A full body turn steers this fast (rad/s): 75 degrees a second (was
/// 2.2, 126 degrees a second: too aggressive). Pet Pals' calm figure.
pub const STEER_RATE: f32 = 1.3;
/// Steering and the aim assist together never turn faster than a full
/// body turn (was 1.5, 86 degrees a second).
pub const MAX_TURN: f32 = STEER_RATE;
/// Aim assist: within this angle of the other bot, the bot turns onto it
/// by itself at up to this rate (rad/s): 45 degrees a second, 0.6 of a
/// full body turn, so the view never swings by itself faster than the
/// child turns it (at 1.5 rad/s, 86 degrees a second, the view swung by
/// itself and the steering felt aggressive).
pub const ASSIST_TURN: f32 = 0.6 * STEER_RATE;
const ASSIST_CONE: f32 = 1.05;
/// Facing the other bot (within this angle) and apart, the computer's
/// machine creeps in by itself at this speed. A player's machine never
/// moves on its own (it must never seem to play by itself): it
/// drives only while the player marches, the aim assist helps only while
/// they march, and the rammer rams only when marched in.
const CREEP_CONE: f32 = 0.6;
/// A player's marching drive over this: they are driving (the aim assist
/// at full help from here, and the rammer's ram).
const DRIVING: f32 = 0.3;
/// A player's steer over this towards the other bot: they are turning to
/// it, and the aim assist helps in full (a small body turn already gives
/// about 0.1 after the calm steering's dead zone and curve).
const TURNING: f32 = 0.08;
const CREEP_SPEED: f32 = 0.9;
/// A move asked for while another plays waits this long for its turn.
const BUFFER: f32 = 0.45;
const GRAVITY: f32 = 15.0;
pub const WHEEL_R: f32 = 0.3;
pub const TWIRL_ANIM: f32 = 0.9;
/// A shield held this long takes less of a hit (a squat is not a fortress).
const SHIELD_TIRES: f32 = 3.0;

/// Bumpers round the rail, floor spinners and floor flippers.
pub const BUMPERS: [Vec2; 4] = [
    Vec2::new(4.95, 4.95),
    Vec2::new(-4.95, 4.95),
    Vec2::new(-4.95, -4.95),
    Vec2::new(4.95, -4.95),
];
pub const BUMPER_R: f32 = 0.6;
pub const SPINNERS: [Vec2; 2] = [Vec2::new(-4.0, 0.0), Vec2::new(4.0, 0.0)];
pub const SPINNER_R: f32 = 1.05;
pub const FLOOR_FLIPS: [Vec2; 2] = [Vec2::new(0.0, -5.4), Vec2::new(0.0, 5.4)];
pub const FLOOR_FLIP_R: f32 = 0.95;
const HAZARD_COOL: f32 = 2.5;

/// A small deterministic random source (xorshift).
#[derive(Clone, Debug)]
pub struct Rand(u64);

impl Rand {
    pub fn new(seed: u64) -> Rand {
        Rand(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn u(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// 0..1
    pub fn f(&mut self) -> f32 {
        (self.u() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// The bots, each built round its weapon (picked on the title).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    /// A boxy tracked tank with a big hammer arm over its back.
    Hammer,
    /// A low four-wheeled buggy with a spinning drum across its nose.
    Drum,
    /// A flat, wide pad whose whole lid flips up.
    Flipper,
    /// A ramp-shaped wedge with a push plate: it rams.
    Wedge,
    /// A round shell on tracks with two big grabber claws.
    Claw,
}

/// The weapons' moves.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Move {
    Chop,
    Spin,
    Flip,
    Ram,
    Grab,
}

/// A weapon's numbers.
#[derive(Clone, Copy, Debug)]
pub struct Weapon {
    pub damage: f32,
    pub reach: f32,
    /// The cosine of how far round the front it reaches.
    pub cone: f32,
    pub cool: f32,
    pub anim: f32,
    pub strike: f32,
    pub knock: f32,
    /// Lift given to the other bot (a launch, a grab).
    pub lift: f32,
}

impl Tool {
    pub const ALL: [Tool; 5] = [
        Tool::Hammer,
        Tool::Drum,
        Tool::Flipper,
        Tool::Wedge,
        Tool::Claw,
    ];
    /// The machines on the pick plates.
    pub const PICKS: [Tool; 5] = [
        Tool::Drum,
        Tool::Flipper,
        Tool::Hammer,
        Tool::Wedge,
        Tool::Claw,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
    pub fn pick_index(self) -> usize {
        Tool::PICKS.iter().position(|&t| t == self).unwrap_or(0)
    }
    pub fn name(self) -> &'static str {
        match self {
            Tool::Hammer => "Hammer",
            Tool::Drum => "Drum Spinner",
            Tool::Flipper => "Flipper",
            Tool::Wedge => "Rammer",
            Tool::Claw => "Grabber",
        }
    }
    /// Its own gesture, for its card and the prompts.
    pub fn how(self) -> &'static str {
        match self {
            Tool::Hammer => "Both hands up, then SLAM!",
            Tool::Drum => "Arms out wide to SPIN UP!",
            Tool::Flipper => "Scoop up to FLIP!",
            Tool::Wedge => "March in to RAM!",
            Tool::Claw => "Hug to GRAB!",
        }
    }
    pub fn weapon_move(self) -> Move {
        match self {
            Tool::Hammer => Move::Chop,
            Tool::Drum => Move::Spin,
            Tool::Flipper => Move::Flip,
            Tool::Wedge => Move::Ram,
            Tool::Claw => Move::Grab,
        }
    }
    pub fn weapon(self) -> Weapon {
        match self {
            Tool::Hammer => Weapon {
                damage: 9.0,
                reach: 2.9,
                cone: 0.5,
                cool: 1.1,
                anim: 0.6,
                strike: 0.3,
                knock: 2.0,
                lift: 0.0,
            },
            Tool::Drum => Weapon {
                damage: 9.0,
                reach: 2.6,
                cone: 0.45,
                cool: 1.1,
                anim: 0.8,
                strike: 0.25,
                knock: 4.5,
                lift: 2.6,
            },
            Tool::Flipper => Weapon {
                damage: 9.0,
                reach: 2.5,
                cone: 0.55,
                cool: 1.2,
                anim: 0.75,
                strike: 0.2,
                knock: 1.5,
                lift: 7.0,
            },
            Tool::Wedge => Weapon {
                damage: 9.0,
                reach: CONTACT + 0.45,
                cone: 0.6,
                cool: 1.3,
                anim: 0.5,
                strike: 0.12,
                knock: 6.0,
                lift: 0.0,
            },
            Tool::Claw => Weapon {
                damage: 9.0,
                reach: 2.5,
                cone: 0.55,
                cool: 1.2,
                anim: 0.9,
                strike: 0.25,
                knock: -0.8,
                lift: 4.8,
            },
        }
    }
}

/// What a bot's driver (a player, the AI or a bot) wants this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// Driving forward: 0 .. ~1.1 (marching).
    pub drive: f32,
    /// Steering: -1 (left) .. 1 (right) (a body turn).
    pub steer: f32,
    /// Gestures this frame (each fires only its own bot's weapon).
    pub chop: bool,
    pub spin: bool,
    pub flip: bool,
    pub grab: bool,
    /// Held: the shield is up.
    pub shield: bool,
    /// Wind-ups, for the drawing (0..1): the drum revving as the arms go
    /// wide, the hammer rising as the arms go up.
    pub charge: f32,
    pub raise: f32,
}

impl Intent {
    /// Does this frame's gesture fire this weapon? (The wedge rams by
    /// driving into the other bot, not a gesture.)
    pub fn fires(&self, m: Move) -> bool {
        match m {
            Move::Chop => self.chop,
            Move::Spin => self.spin,
            Move::Flip => self.flip,
            Move::Grab => self.grab,
            Move::Ram => false,
        }
    }
}

/// A move playing (its time in).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Weapon {
        kind: Move,
        t: f32,
        power: f32,
    },
    /// A floor spinner's twirl (no hit).
    Twirl {
        t: f32,
    },
}

impl Act {
    pub fn t(&self) -> f32 {
        match *self {
            Act::Weapon { t, .. } | Act::Twirl { t } => t,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub hits: u32,
    pub blocks: u32,
    pub moves: u32,
    /// Throws that put the other machine in the air.
    pub launches: u32,
    /// Times it got itself back on its wheels.
    pub rights: u32,
    /// Times it vented at the floor and came back into the bout.
    pub rejoins: u32,
    /// Co-op: tag-team hits (straight after a teammate's hit on the same
    /// machine).
    pub tags: u32,
}

/// Co-op: a second player's hit on the same machine within this long of
/// the first is a tag-team hit, and lands harder.
pub const TAG_WINDOW: f32 = 1.0;
/// The boss's second wind: hit down to this share of its power before
/// SECOND_WIND_BEFORE of a bout's length, it powers back up to
/// SECOND_WIND_TO (once), and slams faster after: the finale stays the
/// biggest fight for quick players too.
pub const SECOND_WIND_AT: f32 = FULL * 0.3;
pub const SECOND_WIND_TO: f32 = FULL * 0.65;
pub const SECOND_WIND_BEFORE: f32 = 0.75;
pub const TAG_BONUS: f32 = 1.3;
/// The boss after its slam: open this long (no front plate, hits land
/// harder), venting steam from its sides.
pub const OPEN_SECS: f32 = 2.2;
pub const OPEN_BONUS: f32 = 1.5;
/// The computer turns to the other player after this long on one (co-op
/// two-player), so each gets a turn at its back.
pub const SWITCH_SECS: f32 = 7.0;
/// The final co-op bout runs until the boss powers down; after 0.9 of a
/// bout's length it tires (takes one more share of every hit each
/// TIRE_RAMP), so it always does. (15, was 20: a player's machine no
/// longer creeps in by itself, so two calm drivers reach it later.)
pub const TIRE_RAMP: f32 = 15.0;
/// The bout ends this long after the last of the computer's machines
/// powers down (its slow-motion moment and steam first).
pub const CLEARED_AFTER: f32 = 1.0;
/// At most this many machines in the pit (two players and the computer's).
pub const MAX_ROBOTS: usize = 3;

/// Power never drops below one segment of the bar.
pub const FLOOR: f32 = FULL * 0.1;
/// An overheated machine vents this long, then rejoins with REJOIN power.
pub const VENT_SECS: f32 = 2.0;
pub const REJOIN: f32 = FULL * 0.12;

#[derive(Clone, Debug)]
pub struct Robot {
    /// The player's seat; None for the AI.
    pub slot: Option<usize>,
    pub tool: Tool,
    pub paint: usize,
    pub pos: Vec2,
    pub yaw: f32,
    /// Knock-back and bounces (decays).
    pub vel: Vec2,
    /// The driven motion this frame (for the wheels), and its forward speed.
    pub moving: Vec2,
    pub speed: f32,
    pub power: f32,
    pub act: Option<Act>,
    pub cool: f32,
    /// 0..1, eased; held for.
    pub shield: f32,
    pub shield_held: f32,
    /// Off the ground (a flip) and its vertical speed.
    pub lift: f32,
    pub lift_v: f32,
    /// A hit's flash (1 -> 0) and where it came from.
    pub flash: f32,
    pub hurt_dir: Vec2,
    /// Out of power: how long ago.
    pub out: Option<f32>,
    pub charge: f32,
    pub raise: f32,
    pub wheel: f32,
    /// Damage dealt is multiplied by this (the AI's difficulty; 1 for players).
    pub dmg_mult: f32,
    pub stats: Stats,
    /// Tumble: pitch about its own axle (rad; 0 upright, PI on its back)
    /// and its rate while in the air.
    pub roll: f32,
    pub roll_v: f32,
    /// On its back: how long (it rights itself after RIGHT_DELAY).
    pub upside: Option<f32>,
    /// Overheated at the power floor: venting for how long.
    pub overheat: Option<f32>,
    hazard_cool: f32,
    /// A weapon asked for while busy, and how long it may still wait.
    queued: Option<f32>,
    // ---- teams and co-op
    /// Its side: 0 for the first player (and, co-op, both players); the
    /// other driver's in versus, and the computer's in co-op, 1.
    pub team: u8,
    /// The computer's machines' names (players are named by colour).
    pub name: &'static str,
    /// Drawn and collided at this size (the boss is bigger).
    pub size: f32,
    /// Damage it takes is multiplied by this (co-op: the computer's
    /// machines against one or two players).
    pub armor: f32,
    /// Hits from in front of it are multiplied by this too (the boss's
    /// plated face; 1 for every other machine).
    pub front_armor: f32,
    /// How fast it turns, against a player's machine (the boss is slow,
    /// so two can get round it).
    pub turn: f32,
    /// Co-op: the computer's machine powers down at the bottom of its
    /// power instead of venting (players always vent and rejoin).
    pub beatable: bool,
    /// Powered down: for how long.
    pub beaten: Option<f32>,
    /// The boss after its slam: open for how long.
    pub open: Option<f32>,
    /// The machine it's after now (the bout keeps it up to date).
    pub target: usize,
    target_t: f32,
    /// The last machine whose hit landed on it (for the calls).
    pub hit_by: Option<usize>,
    /// The last player's hit on it: who and when (bout clock), for the
    /// tag team.
    last_hit: Option<(usize, f32)>,
    /// The boss has had its second wind (once a fight).
    pub second_wind: bool,
}

impl Robot {
    pub fn new(slot: Option<usize>, tool: Tool, paint: usize) -> Robot {
        Robot {
            team: 0,
            name: "",
            size: 1.0,
            armor: 1.0,
            front_armor: 1.0,
            turn: 1.0,
            beatable: false,
            beaten: None,
            open: None,
            target: 0,
            target_t: 0.0,
            hit_by: None,
            last_hit: None,
            second_wind: false,
            slot,
            tool,
            paint,
            pos: Vec2::ZERO,
            yaw: 0.0,
            vel: Vec2::ZERO,
            moving: Vec2::ZERO,
            speed: 0.0,
            power: FULL,
            act: None,
            cool: 0.0,
            shield: 0.0,
            shield_held: 0.0,
            lift: 0.0,
            lift_v: 0.0,
            flash: 0.0,
            hurt_dir: Vec2::ZERO,
            out: None,
            charge: 0.0,
            raise: 0.0,
            wheel: 0.0,
            dmg_mult: 1.0,
            stats: Stats::default(),
            roll: 0.0,
            roll_v: 0.0,
            upside: None,
            overheat: None,
            hazard_cool: 0.0,
            queued: None,
        }
    }

    pub fn forward(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), -self.yaw.cos())
    }

    /// Back to the start of a bout at `pos` facing `yaw`: full power, still.
    pub fn reset(&mut self, pos: Vec2, yaw: f32) {
        let old = self.clone();
        *self = Robot::new(old.slot, old.tool, old.paint);
        self.dmg_mult = old.dmg_mult;
        self.stats = old.stats;
        self.team = old.team;
        self.name = old.name;
        self.size = old.size;
        self.armor = old.armor;
        self.front_armor = old.front_armor;
        self.turn = old.turn;
        self.beatable = old.beatable;
        self.pos = pos;
        self.yaw = yaw;
    }

    /// Still in the bout (not powered down).
    pub fn active(&self) -> bool {
        self.beaten.is_none()
    }

    /// The boss (drawn and fought differently: a slow slam that hits all
    /// round its front, then a moment open).
    pub fn is_boss(&self) -> bool {
        self.size > 1.2
    }

    /// The angle (rad, signed: + to its right) from its heading to `p`.
    pub fn bearing(&self, p: Vec2) -> f32 {
        let d = p - self.pos;
        wrap(d.x.atan2(-d.y) - self.yaw)
    }
}

/// How close two machines' centres come (their bodies touch).
pub fn contact(a: &Robot, b: &Robot) -> f32 {
    CONTACT * 0.5 * (a.size + b.size)
}

/// How far `me`'s weapon reaches `foe` (centre to centre): a bigger
/// machine reaches further, and a bigger target is reached sooner.
pub fn reach(me: &Robot, foe: &Robot) -> f32 {
    let w = me.tool.weapon();
    w.reach * 0.5 * (1.0 + me.size) + (foe.size - 1.0) * CONTACT * 0.5
}

/// What happened (for sounds, effects and calls).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A weapon fired.
    Swing {
        by: usize,
        kind: Move,
    },
    /// `combo`: a co-op tag-team hit (straight after a teammate's on the
    /// same machine).
    Hit {
        by: usize,
        on: usize,
        kind: Move,
        damage: f32,
        blocked: bool,
        at: Vec3,
        dir: Vec2,
        combo: bool,
    },
    Whiff {
        by: usize,
        kind: Move,
    },
    Bumper {
        robot: usize,
        which: usize,
    },
    Spinner {
        robot: usize,
        which: usize,
    },
    FloorFlip {
        robot: usize,
        which: usize,
    },
    Landed {
        robot: usize,
        speed: f32,
    },
    /// Came down on its back.
    Overturned {
        robot: usize,
    },
    /// Kicked itself back onto its wheels.
    Righted {
        robot: usize,
    },
    /// At the power floor: venting steam (no hits land).
    Overheat {
        robot: usize,
    },
    /// Back in the bout after venting.
    Rejoin {
        robot: usize,
    },
    Out {
        robot: usize,
    },
    /// Co-op: the computer's machine powered down (`by` landed the last
    /// hit).
    Beaten {
        robot: usize,
        by: usize,
    },
    /// The boss slammed and is open for a moment.
    Open {
        robot: usize,
    },
    /// The boss powered back up (its second wind).
    SecondWind {
        robot: usize,
    },
}

/// How a bout ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Winner {
    Robot(usize),
    Even,
    /// Co-op: every one of the computer's machines powered down, together.
    Cleared,
}

/// The floor's moving parts (for the drawing): bumper flashes, the floor
/// flippers' pops (time since), the spinners' turn.
#[derive(Clone, Debug, Default)]
pub struct Hazards {
    pub bumper: [f32; 4],
    pub flipped: [f32; 2],
    pub spin_angle: f32,
    flip_cool: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct Bout {
    /// The machines: the players' first (Red, then Blue), then the
    /// computer's.
    pub robots: Vec<Robot>,
    pub clock: f32,
    /// The bout's length (s).
    pub length: f32,
    pub hazards: Hazards,
    /// Co-op: the players together against the computer's machines; the
    /// bout ends early when every one of those has powered down.
    pub coop: bool,
    /// The final co-op bout: it ends when the boss powers down (no bell),
    /// and the boss tires after most of a bout's length, so it always does.
    pub endless: bool,
}

fn approach(cur: f32, target: f32, step: f32) -> f32 {
    if cur < target {
        (cur + step).min(target)
    } else {
        (cur - step).max(target)
    }
}

pub fn wrap(a: f32) -> f32 {
    let mut a = a % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// Two different machines, both mutable.
fn two(robots: &mut [Robot], i: usize, j: usize) -> (&mut Robot, &mut Robot) {
    assert_ne!(i, j);
    if i < j {
        let (a, b) = robots.split_at_mut(j);
        (&mut a[i], &mut b[0])
    } else {
        let (a, b) = robots.split_at_mut(i);
        (&mut b[0], &mut a[j])
    }
}

/// Does `me`'s weapon land on `foe` now (in reach, in front, and the other
/// machine able to take it)? The boss's slam lands all round its front.
fn lands(me: &Robot, foe: &Robot, kind: Move) -> bool {
    let w = me.tool.weapon();
    let d = foe.pos - me.pos;
    let dist = d.length().max(1e-3);
    let facing = me.forward().dot(d / dist);
    let cone = if me.is_boss() && kind == Move::Chop {
        0.2
    } else {
        w.cone
    };
    dist <= reach(me, foe)
        && facing >= cone
        && foe.overheat.is_none()
        && foe.active()
        && (!matches!(kind, Move::Flip | Move::Grab) || foe.lift < 0.3)
}

impl Bout {
    /// A new bout, full power. In versus the first machine starts at the
    /// south end facing north and the second at the north end facing
    /// south. In co-op (any machine `beatable`) the players' machines start
    /// side by side at the south end, the computer's at the north.
    pub fn new(robots: impl Into<Vec<Robot>>) -> Bout {
        let mut robots: Vec<Robot> = robots.into();
        let coop = robots.iter().any(|r| r.beatable);
        for (i, r) in robots.iter_mut().enumerate() {
            r.team = if coop {
                r.beatable as u8
            } else {
                i.min(1) as u8
            };
        }
        let n0 = robots.iter().filter(|r| r.team == 0).count();
        let n1 = robots.len() - n0;
        let (mut k0, mut k1) = (0, 0);
        for r in robots.iter_mut() {
            let (k, n, z, yaw) = if r.team == 0 {
                k0 += 1;
                (k0 - 1, n0, START_Z, 0.0)
            } else {
                k1 += 1;
                (k1 - 1, n1, -START_Z, std::f32::consts::PI)
            };
            let x = (k as f32 - (n as f32 - 1.0) * 0.5) * 2.4;
            r.reset(Vec2::new(x, z), yaw);
        }
        let mut b = Bout {
            robots,
            clock: 0.0,
            length: BOUT_SECS,
            hazards: Hazards::default(),
            coop,
            endless: false,
        };
        b.aim(0.0);
        b
    }

    /// How much more the boss takes once it tires (the final co-op bout,
    /// after most of a bout's length): 1, rising by 1 every TIRE_RAMP.
    pub fn tire(&self) -> f32 {
        if self.endless {
            1.0 + ((self.clock - self.length * 0.9) / TIRE_RAMP).max(0.0)
        } else {
            1.0
        }
    }

    /// The machine `i` is after: its target, or else the first of the
    /// other side (always another machine when there is one).
    pub fn foe_of(&self, i: usize) -> usize {
        let n = self.robots.len();
        let Some(me) = self.robots.get(i) else {
            return 0;
        };
        if me.target < n && me.target != i && self.robots[me.target].team != me.team {
            return me.target;
        }
        (0..n)
            .find(|&j| j != i && self.robots[j].team != me.team && self.robots[j].active())
            .or_else(|| (0..n).find(|&j| j != i && self.robots[j].team != me.team))
            .or_else(|| (0..n).find(|&j| j != i))
            .unwrap_or(i)
    }

    /// The players' machines (indices), in seat order.
    pub fn players(&self) -> Vec<usize> {
        (0..self.robots.len())
            .filter(|&i| self.robots[i].slot.is_some())
            .collect()
    }

    /// How it ended, once it has. Versus: only the bell (nobody is ever
    /// out), to the machine with more power or even. Co-op: every one of
    /// the computer's machines powered down (together), or the bell; the
    /// final co-op bout has no bell.
    pub fn decided(&self) -> Option<Winner> {
        if self.coop {
            // Every one powered down: a moment later (its last hit, the
            // steam), cleared, together.
            let mut foes = self.robots.iter().filter(|r| r.beatable).peekable();
            if foes.peek().is_some()
                && self
                    .robots
                    .iter()
                    .filter(|r| r.beatable)
                    .all(|r| !r.active())
            {
                let since = foes.filter_map(|r| r.beaten).fold(f32::MAX, f32::min);
                return (since >= CLEARED_AFTER).then_some(Winner::Cleared);
            }
            // (The final bout: a safety stop long after the boss has tired.)
            // (80 s: four of the old 20 s ramps, kept when the ramp quickened.)
            let end = if self.endless {
                self.length * 0.9 + 80.0
            } else {
                self.length
            };
            return (self.clock >= end).then_some(Winner::Even);
        }
        if self.clock < self.length {
            return None;
        }
        let d = self.robots[0].power - self.robots[1].power;
        Some(if d.abs() < EVEN_WITHIN {
            Winner::Even
        } else if d > 0.0 {
            Winner::Robot(0)
        } else {
            Winner::Robot(1)
        })
    }

    /// One frame of play (an intent per machine; missing ones are idle).
    pub fn step(&mut self, intents: impl AsRef<[Intent]>, dt: f32, ev: &mut Vec<Event>) {
        let intents = intents.as_ref();
        self.clock += dt;
        self.tick(dt);
        self.aim(dt);
        let n = self.robots.len();
        for i in 0..n {
            let it = intents.get(i).copied().unwrap_or_default();
            self.control(i, &it, dt, ev);
        }
        for i in 0..n {
            self.acts(i, dt, ev);
        }
        self.separate();
        for i in 0..n {
            self.physics(i, dt, ev);
        }
    }

    /// A frame with nobody driving (the countdown, the bout's end, the
    /// repairs): moves finish, flips land, the out bot rests.
    pub fn idle(&mut self, dt: f32, ev: &mut Vec<Event>) {
        self.tick(dt);
        for r in &mut self.robots {
            r.moving = Vec2::ZERO;
            r.speed = 0.0;
            r.shield = approach(r.shield, 0.0, dt * 6.0);
            r.charge = approach(r.charge, 0.0, dt * 4.0);
            r.raise = approach(r.raise, 0.0, dt * 4.0);
            if let Some(o) = r.out.as_mut() {
                *o += dt;
            }
        }
        let n = self.robots.len();
        for i in 0..n {
            self.acts(i, dt, ev);
        }
        self.separate();
        for i in 0..n {
            self.physics(i, dt, ev);
        }
    }

    fn tick(&mut self, dt: f32) {
        let h = &mut self.hazards;
        h.spin_angle = (h.spin_angle + dt * 2.2) % std::f32::consts::TAU;
        for b in &mut h.bumper {
            *b = (*b - dt * 3.0).max(0.0);
        }
        for (f, c) in h.flipped.iter_mut().zip(h.flip_cool.iter_mut()) {
            *f += dt;
            *c -= dt;
        }
        for r in &mut self.robots {
            r.cool -= dt;
            r.flash = (r.flash - dt * 3.0).max(0.0);
            r.hazard_cool -= dt;
            if let Some(t) = r.beaten.as_mut() {
                *t += dt;
            }
            if let Some(t) = r.open.as_mut() {
                *t += dt;
                if *t >= OPEN_SECS {
                    r.open = None;
                }
            }
        }
    }

    /// Each machine's target: the nearest of the other side still in the
    /// bout, by distance and how far it must turn (a player keeps theirs
    /// unless another is clearly nearer). The computer's machine against
    /// two players turns to the other after SWITCH_SECS, and leaves one
    /// that is venting or on its back for the other: each player gets a
    /// turn at its back, and nobody is picked on while they're down.
    fn aim(&mut self, dt: f32) {
        for i in 0..self.robots.len() {
            let me = &self.robots[i];
            let enemies: Vec<usize> = (0..self.robots.len())
                .filter(|&j| j != i && self.robots[j].team != me.team && self.robots[j].active())
                .collect();
            let Some(&first) = enemies.first() else {
                continue;
            };
            let cur = me.target;
            let valid = enemies.contains(&cur);
            let score = |j: usize| {
                let o = &self.robots[j];
                me.pos.distance(o.pos) + 2.0 * me.bearing(o.pos).abs()
            };
            let best = enemies
                .iter()
                .copied()
                .min_by(|&a, &b| score(a).total_cmp(&score(b)))
                .unwrap_or(first);
            let resting = |j: usize| {
                let o = &self.robots[j];
                o.overheat.is_some() || o.upside.is_some()
            };
            let (target, t) = if me.slot.is_none() && enemies.len() >= 2 {
                let t = me.target_t + dt;
                if !valid {
                    (best, 0.0)
                } else if t > SWITCH_SECS || resting(cur) {
                    match enemies.iter().copied().find(|&j| j != cur && !resting(j)) {
                        Some(j) => (j, 0.0),
                        None => (cur, t),
                    }
                } else {
                    (cur, t)
                }
            } else if !valid || score(best) < score(cur) - 1.5 {
                (best, 0.0)
            } else {
                (cur, me.target_t + dt)
            };
            let r = &mut self.robots[i];
            r.target = target;
            r.target_t = t;
        }
    }

    fn control(&mut self, i: usize, it: &Intent, dt: f32, ev: &mut Vec<Event>) {
        let j = self.robots[i].target;
        if j == i || j >= self.robots.len() {
            let me = &mut self.robots[i];
            me.moving = Vec2::ZERO;
            me.speed = 0.0;
            return;
        }
        let (me, foe) = two(&mut self.robots, i, j);
        if let Some(o) = me.out.as_mut() {
            *o += dt;
            me.moving = Vec2::ZERO;
            me.speed = 0.0;
            me.shield = approach(me.shield, 0.0, dt * 6.0);
            return;
        }
        if me.beaten.is_some() || me.open.is_some() {
            // Powered down (co-op), or the boss open after its slam: still,
            // no plate up, no weapon.
            me.moving = Vec2::ZERO;
            me.speed = 0.0;
            me.shield = approach(me.shield, 0.0, dt * 6.0);
            me.raise = approach(me.raise, 0.0, dt * 3.0);
            me.queued = None;
            return;
        }
        if let Some(t) = me.overheat.as_mut() {
            // Venting behind the brace plate; then back in with a segment.
            *t += dt;
            let done = *t >= VENT_SECS;
            me.moving = Vec2::ZERO;
            me.speed = 0.0;
            me.shield = approach(me.shield, 1.0, dt * 6.0);
            me.queued = None;
            if done {
                me.overheat = None;
                me.stats.rejoins += 1;
                me.power = (me.power + REJOIN).min(FULL);
                ev.push(Event::Rejoin { robot: i });
            }
            return;
        }
        if me.upside.is_some() {
            // On its back: no driving or weapons until it has righted itself.
            me.moving = Vec2::ZERO;
            me.speed = 0.0;
            me.shield = approach(me.shield, 0.0, dt * 6.0);
            me.queued = None;
            return;
        }
        // The shield: up while squatting (not mid-move, not in the air).
        let want = it.shield && me.act.is_none() && me.lift <= 0.05;
        me.shield_held = if want { me.shield_held + dt } else { 0.0 };
        me.shield = approach(
            me.shield,
            want as u8 as f32,
            dt * if want { 10.0 } else { 6.0 },
        );
        let ease = 1.0 - (-dt / 0.08).exp();
        me.charge += (it.charge.clamp(0.0, 1.0) - me.charge) * ease;
        me.raise += (it.raise.clamp(0.0, 1.0) - me.raise) * ease;
        // Steering: the body turn, plus the aim assist when the other bot
        // is roughly ahead: all of it while the child turns towards it
        // (the calmer steer rate needs the help), less the harder they
        // turn away. Together never past MAX_TURN.
        let bearing = me.bearing(foe.pos);
        let steer = it.steer.clamp(-1.0, 1.0);
        let lifted = if me.lift > 0.05 { 0.3 } else { 1.0 };
        let player = me.slot.is_some();
        // (A player's help only while they march, or turn towards the other
        // machine: standing still, their machine stands still.)
        let toward = if steer * bearing > 0.0 {
            (steer.abs() / TURNING).min(1.0)
        } else {
            0.0
        };
        let help = if player {
            (it.drive / DRIVING).clamp(0.0, 1.0).max(toward)
        } else {
            1.0
        };
        let mut turn = steer * STEER_RATE;
        if bearing.abs() < ASSIST_CONE {
            let away = if steer * bearing < 0.0 {
                steer.abs()
            } else {
                0.0
            };
            turn += bearing.signum()
                * (bearing.abs() * 3.0).min(1.0)
                * ASSIST_TURN
                * (1.0 - away)
                * help;
        }
        me.yaw = wrap(me.yaw + turn.clamp(-MAX_TURN, MAX_TURN) * lifted * me.turn * dt);
        // Driving: marching (the computer's machine also creeps in when
        // facing the other bot).
        let dist = me.pos.distance(foe.pos);
        let mut speed = it.drive.clamp(0.0, 1.2) * ROLL_SPEED;
        if !player && bearing.abs() < CREEP_CONE && dist > contact(me, foe) + 0.4 {
            speed = speed.max(CREEP_SPEED);
        }
        let slow = (1.0 - 0.8 * me.shield)
            * if me.act.is_some_and(|a| {
                matches!(
                    a,
                    Act::Weapon {
                        kind: Move::Ram,
                        ..
                    }
                )
            }) {
                1.6
            } else if me.act.is_some() {
                0.5
            } else {
                1.0
            }
            * lifted;
        me.speed = speed * slow;
        me.moving = me.forward() * me.speed;
        // The weapon: its own gesture (the wedge: driving into the other
        // bot), buffered while busy, never behind the shield or in the air.
        let w = me.tool.weapon();
        let kind = me.tool.weapon_move();
        if it.fires(kind) {
            me.queued = Some(BUFFER);
        }
        let ram = kind == Move::Ram
            && dist <= reach(me, foe)
            && bearing.abs() < 0.7
            && me.speed > 0.3
            && (!player || it.drive > DRIVING);
        let free = me.act.is_none() && me.shield < 0.3 && me.lift <= 0.3 && me.cool <= 0.0;
        if free && (me.queued.is_some() || ram) {
            let power = if kind == Move::Ram {
                (0.6 + 0.5 * it.drive.clamp(0.0, 1.0)).min(1.1)
            } else {
                1.0
            };
            me.act = Some(Act::Weapon {
                kind,
                t: 0.0,
                power,
            });
            me.cool = w.cool;
            me.stats.moves += 1;
            me.queued = None;
            ev.push(Event::Swing { by: i, kind });
        } else if let Some(left) = me.queued {
            me.queued = (left - dt > 0.0).then_some(left - dt);
        }
    }

    /// Moves play on; each strikes once, at its moment: on its target if
    /// it lands there, else on the nearest other it lands on (the boss's
    /// slam: on every one it lands on).
    fn acts(&mut self, i: usize, dt: f32, ev: &mut Vec<Event>) {
        let me = &mut self.robots[i];
        let Some(act) = me.act else { return };
        let t0 = act.t();
        let t1 = t0 + dt;
        let w = me.tool.weapon();
        let (len, next) = match act {
            Act::Weapon { kind, power, .. } => (w.anim, Act::Weapon { kind, t: t1, power }),
            Act::Twirl { .. } => (TWIRL_ANIM, Act::Twirl { t: t1 }),
        };
        me.act = if t1 >= len { None } else { Some(next) };
        if me.out.is_some() || me.beaten.is_some() {
            me.act = None;
            return;
        }
        let Act::Weapon { kind, power, .. } = act else {
            return;
        };
        if !(t0 < w.strike && t1 >= w.strike) {
            return;
        }
        let slam = me.is_boss() && kind == Move::Chop;
        if slam {
            me.open = Some(0.0);
            ev.push(Event::Open { robot: i });
        }
        let me = &self.robots[i];
        let hit: Vec<usize> = (0..self.robots.len())
            .filter(|&j| {
                j != i && self.robots[j].team != me.team && lands(me, &self.robots[j], kind)
            })
            .collect();
        let victims: Vec<usize> = if slam {
            hit
        } else if hit.contains(&me.target) {
            vec![me.target]
        } else {
            hit.iter()
                .copied()
                .min_by(|&a, &b| {
                    me.pos
                        .distance(self.robots[a].pos)
                        .total_cmp(&me.pos.distance(self.robots[b].pos))
                })
                .into_iter()
                .collect()
        };
        if victims.is_empty() {
            ev.push(Event::Whiff { by: i, kind });
            return;
        }
        for j in victims {
            self.strike(i, j, kind, power, ev);
        }
    }

    /// `i`'s weapon lands on `j`.
    fn strike(&mut self, i: usize, j: usize, kind: Move, power: f32, ev: &mut Vec<Event>) {
        let clock = self.clock;
        let tire = self.tire();
        let wind_before = self.length * SECOND_WIND_BEFORE;
        let by_player = self.robots[i].slot.is_some();
        // A teammate's hit on the same machine just before: a tag team.
        let partner = self.robots[j].last_hit.is_some_and(|(k, t)| {
            k != i
                && k < self.robots.len()
                && self.robots[k].slot.is_some()
                && clock - t <= TAG_WINDOW
        });
        let (me, foe) = two(&mut self.robots, i, j);
        let w = me.tool.weapon();
        let d = foe.pos - me.pos;
        let dist = d.length().max(1e-3);
        let dir = d / dist;
        let blocked = foe.shield > 0.5;
        let mut dmg = w.damage * me.dmg_mult * power * foe.armor;
        if foe.beatable {
            dmg *= tire;
        }
        // The boss's plated face takes less, unless it's open.
        if foe.open.is_some() {
            dmg *= OPEN_BONUS;
        } else if foe.forward().dot(-dir) > 0.55 {
            dmg *= foe.front_armor;
        }
        let combo = !blocked && by_player && foe.beatable && partner;
        if combo {
            dmg *= TAG_BONUS;
            me.stats.tags += 1;
        }
        if blocked {
            dmg *= if foe.shield_held > SHIELD_TIRES {
                0.45
            } else {
                0.2
            };
            foe.stats.blocks += 1;
        } else {
            me.stats.hits += 1;
            foe.hit_by = Some(i);
            if by_player && foe.beatable {
                foe.last_hit = Some((i, clock));
            }
        }
        let floor = if foe.beatable { 0.0 } else { FLOOR };
        foe.power = (foe.power - dmg).max(floor);
        // A bigger machine is harder to shove and to throw.
        let heavy = foe.size * foe.size;
        foe.vel += dir * w.knock * power * me.size * if blocked { 0.4 } else { 1.0 } / heavy;
        let mut launched = false;
        if w.lift > 0.0 {
            let lv = w.lift * if blocked { 0.45 } else { 1.0 } / heavy;
            foe.lift_v = foe.lift_v.max(lv);
            foe.lift = foe.lift.max(0.01);
            launched = lv > 2.0;
            // A launch tumbles it backwards (a flip hard enough to land it
            // on its back; a drum's uppercut only tips it).
            // Only a worn machine (under 60% power) goes right over; a
            // fresh one is tipped and lands on its wheels, so a bout isn't
            // a churn of flips and self-rights.
            if kind != Move::Grab && foe.upside.is_none() {
                let k = match kind {
                    Move::Flip if foe.power < FULL * 0.6 => 0.62,
                    Move::Flip => 0.24,
                    _ => 0.4,
                };
                foe.roll_v = -lv * k;
            }
        }
        foe.flash = 1.0;
        foe.hurt_dir = dir;
        let at = foe.pos - dir * 0.6 * foe.size;
        ev.push(Event::Hit {
            by: i,
            on: j,
            kind,
            damage: dmg,
            blocked,
            at: Vec3::new(at.x, 0.8 + foe.lift, at.y),
            dir,
            combo,
        });
        if !blocked && launched && kind != Move::Grab {
            me.stats.launches += 1;
        }
        if foe.beatable {
            // The boss's second wind: knocked low early, it powers back up
            // once (steam, its lamp), and fights on faster.
            if foe.is_boss()
                && !foe.second_wind
                && foe.power < SECOND_WIND_AT
                && clock < wind_before
            {
                foe.second_wind = true;
                foe.power = SECOND_WIND_TO;
                foe.open = None;
                foe.act = None;
                ev.push(Event::SecondWind { robot: j });
            }
            if foe.power <= 0.01 && foe.beaten.is_none() {
                foe.beaten = Some(0.0);
                foe.act = None;
                foe.open = None;
                ev.push(Event::Beaten { robot: j, by: i });
            }
        } else if foe.power <= FLOOR + 0.01 && foe.overheat.is_none() {
            foe.overheat = Some(0.0);
            foe.act = None;
            ev.push(Event::Overheat { robot: j });
        }
    }

    /// Bodies never overlap: pushed apart (a bigger machine moves less).
    fn separate(&mut self) {
        let n = self.robots.len();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = two(&mut self.robots, i, j);
                let c = contact(a, b);
                let d = b.pos - a.pos;
                let dist = d.length();
                if dist < c {
                    let nrm = if dist > 1e-4 { d / dist } else { Vec2::X };
                    let push = c - dist;
                    let (ma, mb) = (a.size * a.size, b.size * b.size);
                    let ka = mb / (ma + mb);
                    a.pos -= nrm * push * ka;
                    b.pos += nrm * push * (1.0 - ka);
                }
            }
        }
    }

    fn physics(&mut self, i: usize, dt: f32, ev: &mut Vec<Event>) {
        let r = &mut self.robots[i];
        let step = r.moving + r.vel;
        r.pos += step * dt;
        r.vel *= (-3.5 * dt).exp();
        r.wheel += step.dot(r.forward()) * dt / WHEEL_R;
        if r.lift > 0.0 || r.lift_v > 0.0 {
            r.lift_v -= GRAVITY * dt;
            r.lift += r.lift_v * dt;
            r.roll += r.roll_v * dt;
            if r.lift <= 0.0 {
                if r.lift_v < -2.5 {
                    ev.push(Event::Landed {
                        robot: i,
                        speed: -r.lift_v,
                    });
                }
                r.lift = 0.0;
                r.lift_v = 0.0;
                r.roll_v = 0.0;
                // Wheels down or on its back, whichever it is nearer.
                let a = wrap(r.roll);
                if a.abs() > 1.75 && r.out.is_none() {
                    r.roll = std::f32::consts::PI;
                    r.upside = Some(0.0);
                    r.act = None;
                    ev.push(Event::Overturned { robot: i });
                } else {
                    r.roll = 0.0;
                }
            }
        } else if r.upside.is_none() {
            // Settle any tip back onto the wheels.
            r.roll = approach(wrap(r.roll), 0.0, dt * 6.0);
        }
        if let Some(t) = r.upside.as_mut() {
            *t += dt;
            let k = ((*t - RIGHT_DELAY) / RIGHT_ANIM).clamp(0.0, 1.0);
            // The kick: on over the back, all the way round onto the wheels.
            r.roll = std::f32::consts::PI * (1.0 + k);
            if k >= 1.0 {
                r.upside = None;
                r.roll = 0.0;
                r.stats.rights += 1;
                ev.push(Event::Righted { robot: i });
            }
        }
        // The kerb: back inside the square, the outward speed bounced off
        // (a bigger machine stops sooner).
        let lim = ARENA_HALF - (r.size - 1.0) * 0.6;
        for axis in 0..2 {
            let p = if axis == 0 {
                &mut r.pos.x
            } else {
                &mut r.pos.y
            };
            if p.abs() > lim {
                let s = p.signum();
                *p = s * lim;
                let v = if axis == 0 {
                    &mut r.vel.x
                } else {
                    &mut r.vel.y
                };
                if *v * s > 0.0 {
                    *v = -*v * 0.6;
                }
            }
        }
    }

    /// Toy floor hazards (bumpers, spinners, floor flippers); this arena has none (kept for a
    /// later arena that wants them).
    #[allow(dead_code)]
    fn hazards_for(&mut self, i: usize, ev: &mut Vec<Event>) {
        let r = &mut self.robots[i];
        if r.out.is_some() || r.lift > 0.2 {
            return;
        }
        for (k, b) in BUMPERS.iter().enumerate() {
            let d = r.pos - *b;
            let dist = d.length();
            if dist < BUMPER_R + 0.95 {
                let n = if dist > 1e-3 {
                    d / dist
                } else {
                    -r.pos.normalize_or_zero()
                };
                r.pos = *b + n * (BUMPER_R + 0.95);
                if self.hazards.bumper[k] <= 0.2 {
                    r.vel = n * 5.5 - b.normalize_or_zero() * 1.5;
                    self.hazards.bumper[k] = 1.0;
                    ev.push(Event::Bumper { robot: i, which: k });
                }
            }
        }
        if r.hazard_cool > 0.0 {
            return;
        }
        for (k, s) in SPINNERS.iter().enumerate() {
            if r.pos.distance(*s) < SPINNER_R && r.act.is_none() {
                r.act = Some(Act::Twirl { t: 0.0 });
                let d = r.pos - *s;
                r.vel +=
                    Vec2::new(-d.y, d.x).normalize_or_zero() * 2.5 + d.normalize_or_zero() * 1.5;
                r.hazard_cool = HAZARD_COOL;
                ev.push(Event::Spinner { robot: i, which: k });
                return;
            }
        }
        for (k, f) in FLOOR_FLIPS.iter().enumerate() {
            if r.pos.distance(*f) < FLOOR_FLIP_R && self.hazards.flip_cool[k] <= 0.0 {
                r.lift_v = 4.6;
                r.lift = 0.01;
                r.vel += -f.normalize_or_zero() * 2.0;
                r.hazard_cool = HAZARD_COOL;
                self.hazards.flip_cool[k] = 3.0;
                self.hazards.flipped[k] = 0.0;
                ev.push(Event::FloorFlip { robot: i, which: k });
                return;
            }
        }
    }
}

// ---------------------------------------------------------------- a match

/// Where a match is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// "Bout 2!" and 3-2-1 (the bots at their marks).
    Countdown,
    Fight,
    /// The call: the out bot rests and waves its flag, the other twirls.
    BoutEnd,
    /// Between bouts: repairs (bolts fly back, the power refills).
    Repair,
    /// All three bouts done: the celebration (the game's results).
    Done,
}

pub const COUNTDOWN_SECS: f32 = 3.2;
pub const BOUT_END_SECS: f32 = 3.6;
pub const REPAIR_SECS: f32 = 4.4;

/// Co-op: how many players' machines lead the line-up, and the skill the
/// computer's machines are set at (the game's coach keeps it up to date).
/// Each bout's machines come from `coop::lineup`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub players: usize,
    pub skill: f32,
}

/// Three bouts: countdown, fight, the call, repairs between.
#[derive(Clone, Debug)]
pub struct Match {
    pub phase: Phase,
    /// Time in this phase.
    pub t: f32,
    /// 0-based.
    pub bout_no: usize,
    pub results: Vec<Winner>,
    pub bout: Bout,
    /// The whole match's time so far.
    pub total: f32,
    /// Co-op ("Team up"); None in versus.
    pub plan: Option<Plan>,
}

impl Match {
    /// Versus (or any fixed line-up).
    pub fn new(robots: impl Into<Vec<Robot>>) -> Match {
        Match {
            phase: Phase::Countdown,
            t: 0.0,
            bout_no: 0,
            results: Vec::new(),
            bout: Bout::new(robots),
            total: 0.0,
            plan: None,
        }
    }

    /// Co-op: these players' machines (one or two) together against the
    /// computer's, bout by bout, the boss in the final bout.
    pub fn coop(players: Vec<Robot>, skill: f32) -> Match {
        let plan = Plan {
            players: players.len(),
            skill,
        };
        let mut m = Match::new(Vec::new());
        m.plan = Some(plan);
        m.renew(players);
        m
    }

    /// A fresh bout with these machines (co-op: the players' kept, the
    /// computer's for this bout added).
    fn renew(&mut self, robots: Vec<Robot>) {
        let len = self.bout.length;
        let robots = match self.plan {
            Some(p) => {
                let mut v = robots;
                v.retain(|r| !r.beatable);
                v.truncate(p.players.max(1));
                crate::coop::lineup(v, self.bout_no, p.skill)
            }
            None => robots,
        };
        self.bout = Bout::new(robots);
        self.bout.length = len;
        self.bout.endless = self.plan.is_some() && self.bout_no + 1 >= BOUTS;
    }

    /// Bouts each machine took (versus only).
    pub fn wins(&self) -> [u32; MAX_ROBOTS] {
        let mut w = [0; MAX_ROBOTS];
        for r in &self.results {
            if let Winner::Robot(i) = r {
                w[(*i).min(MAX_ROBOTS - 1)] += 1;
            }
        }
        w
    }

    pub fn last(&self) -> Option<Winner> {
        self.results.last().copied()
    }

    /// One frame (an intent per machine). Returns the phase entered this
    /// frame, if it changed.
    pub fn step(
        &mut self,
        intents: impl AsRef<[Intent]>,
        dt: f32,
        ev: &mut Vec<Event>,
    ) -> Option<Phase> {
        self.t += dt;
        if self.phase != Phase::Done {
            self.total += dt;
        }
        let next = match self.phase {
            Phase::Countdown => {
                self.bout.idle(dt, ev);
                (self.t >= COUNTDOWN_SECS).then_some(Phase::Fight)
            }
            Phase::Fight => {
                self.bout.step(intents, dt, ev);
                self.bout.decided().map(|w| {
                    self.results.push(w);
                    Phase::BoutEnd
                })
            }
            Phase::BoutEnd => {
                self.bout.idle(dt, ev);
                (self.t >= BOUT_END_SECS).then_some(if self.bout_no + 1 < BOUTS {
                    Phase::Repair
                } else {
                    Phase::Done
                })
            }
            Phase::Repair => {
                self.bout.idle(dt, ev);
                // The power refills over the repairs.
                let k = (dt / (REPAIR_SECS * 0.7)) * FULL;
                for r in &mut self.bout.robots {
                    r.power = (r.power + k).min(FULL);
                    if r.out.is_some() && self.t > REPAIR_SECS * 0.5 {
                        r.out = None;
                    }
                }
                (self.t >= REPAIR_SECS).then_some(Phase::Countdown)
            }
            Phase::Done => {
                self.bout.idle(dt, ev);
                None
            }
        };
        if let Some(p) = next {
            if p == Phase::Countdown {
                self.bout_no += 1;
                let robots = self.bout.robots.clone();
                self.renew(robots);
            }
            self.phase = p;
            self.t = 0.0;
        }
        next
    }

    /// Starts this bout again (someone joined or left mid-bout), with
    /// these machines (co-op: the players' machines; the computer's for
    /// this bout are added).
    pub fn restart_bout(&mut self, robots: impl Into<Vec<Robot>>) {
        let robots: Vec<Robot> = robots.into();
        if let Some(p) = self.plan.as_mut() {
            p.players = robots.iter().filter(|r| !r.beatable).count().max(1);
        }
        if self.phase == Phase::Fight || self.phase == Phase::Countdown {
            self.renew(robots);
            self.phase = Phase::Countdown;
            self.t = 0.0;
        } else if self.plan.is_some() {
            // Between bouts: the next countdown builds the line-up; keep
            // the computer's machine where it rests.
            let foes: Vec<Robot> = self
                .bout
                .robots
                .iter()
                .filter(|r| r.beatable)
                .cloned()
                .collect();
            let mut v: Vec<Robot> = robots.into_iter().filter(|r| !r.beatable).collect();
            v.extend(foes);
            self.bout.robots = v;
        } else {
            self.bout.robots = robots;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bots(a: Tool, b: Tool) -> [Robot; 2] {
        [Robot::new(Some(0), a, 0), Robot::new(None, b, 1)]
    }

    fn run(b: &mut Bout, secs: f32, f: impl Fn(usize, f32) -> [Intent; 2]) -> Vec<Event> {
        let mut ev = Vec::new();
        let dt = 1.0 / 30.0;
        let (mut t, mut i) = (0.0, 0);
        while t < secs {
            let it = f(i, t);
            b.step(it, dt, &mut ev);
            t += dt;
            i += 1;
        }
        ev
    }

    fn fire(m: Move) -> Intent {
        Intent {
            chop: m == Move::Chop,
            spin: m == Move::Spin,
            flip: m == Move::Flip,
            grab: m == Move::Grab,
            ..Intent::default()
        }
    }

    /// The player in bot 0 marches in until the two machines nearly touch
    /// (a player's machine never creeps in by itself), then both stand.
    fn close_in(b: &mut Bout) {
        let mut ev = Vec::new();
        let mut t = 0.0;
        while t < 6.0
            && b.robots[0].pos.distance(b.robots[1].pos) > contact(&b.robots[0], &b.robots[1]) + 0.3
        {
            b.step(
                [
                    Intent {
                        drive: 0.6,
                        ..Intent::default()
                    },
                    Intent::default(),
                ],
                1.0 / 30.0,
                &mut ev,
            );
            t += 1.0 / 30.0;
        }
        run(b, 0.5, |_, _| [Intent::default(); 2]);
    }

    #[test]
    fn the_computer_creeps_in_and_a_still_player_stays_put() {
        let mut b = Bout::new(bots(Tool::Hammer, Tool::Claw));
        let (p0, y0) = (b.robots[0].pos, b.robots[0].yaw);
        run(&mut b, 8.0, |_, _| [Intent::default(); 2]);
        let d = b.robots[0].pos.distance(b.robots[1].pos);
        assert!(
            d < CONTACT + 0.5,
            "the computer came to meet them: distance {d}"
        );
        // (Only knock-back may move it: no driving, no turning by itself.)
        assert!(
            b.robots[0].pos.distance(p0) < 0.3,
            "a still player's machine drove: {:?}",
            b.robots[0].pos
        );
        assert!(
            (b.robots[0].yaw - y0).abs() < 0.05,
            "a still player's machine turned: {}",
            b.robots[0].yaw
        );
    }

    /// Standing still, a player's rammer never drives in and rams by
    /// itself.
    #[test]
    fn a_still_player_never_rams_by_itself() {
        let mut b = Bout::new([
            Robot::new(Some(0), Tool::Wedge, 0),
            Robot::new(Some(1), Tool::Hammer, 1),
        ]);
        let ev = run(&mut b, 8.0, |_, _| [Intent::default(); 2]);
        assert!(
            !ev.iter()
                .any(|e| matches!(e, Event::Swing { .. } | Event::Hit { .. })),
            "{ev:?}"
        );
    }

    #[test]
    fn a_body_turn_steers_and_marching_drives() {
        let mut b = Bout::new(bots(Tool::Hammer, Tool::Claw));
        // Hard right for a second and a half: the bot turns well right
        // (past the aim assist), then marches off that way.
        run(&mut b, 1.5, |_, _| {
            [
                Intent {
                    steer: 1.0,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        assert!(b.robots[0].yaw > 1.5, "yaw {}", b.robots[0].yaw);
        let x0 = b.robots[0].pos.x;
        run(&mut b, 1.0, |_, _| {
            [
                Intent {
                    drive: 1.0,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        assert!(
            b.robots[0].pos.x > x0 + 1.5,
            "drove right: {:?}",
            b.robots[0].pos
        );
    }

    #[test]
    fn the_aim_assist_turns_onto_a_bot_roughly_ahead() {
        let mut b = Bout::new(bots(Tool::Hammer, Tool::Claw));
        b.robots[0].yaw = 0.6;
        // (While marching: the assist helps a driving player.)
        run(&mut b, 1.5, |_, _| {
            [
                Intent {
                    drive: 0.5,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        assert!(
            b.robots[0].bearing(b.robots[1].pos).abs() < 0.1,
            "{}",
            b.robots[0].bearing(b.robots[1].pos)
        );
    }

    /// A small body turn towards the other bot, standing: the assist helps
    /// (the turn answers the player), more than the turn alone would.
    #[test]
    fn a_small_turn_towards_the_other_bot_gets_the_assist() {
        let turn_by = |assisted: bool| {
            let mut b = Bout::new(bots(Tool::Hammer, Tool::Claw));
            b.robots[0].yaw = 0.6;
            let bearing = b.robots[0].bearing(b.robots[1].pos);
            let steer = 0.1 * bearing.signum() * if assisted { 1.0 } else { -1.0 };
            let y0 = b.robots[0].yaw;
            run(&mut b, 0.5, |_, _| {
                [
                    Intent {
                        steer,
                        ..Intent::default()
                    },
                    Intent::default(),
                ]
            });
            (b.robots[0].yaw - y0).abs()
        };
        assert!(
            turn_by(true) > turn_by(false) * 2.0,
            "towards {} vs away {}",
            turn_by(true),
            turn_by(false)
        );
    }

    #[test]
    fn each_bot_fires_only_its_own_weapon_and_it_lands_in_reach() {
        for t in Tool::ALL {
            let mut b = Bout::new(bots(t, Tool::Claw));
            run(&mut b, 3.0, |_, _| {
                [
                    Intent {
                        drive: 0.6,
                        ..Intent::default()
                    },
                    Intent::default(),
                ]
            });
            let mut ev = Vec::new();
            let mut high: f32 = 0.0;
            for k in 0..45 {
                // Every gesture at once: only the bot's own fires.
                let it = if k == 0 {
                    Intent {
                        chop: true,
                        spin: true,
                        flip: true,
                        grab: true,
                        drive: 1.0,
                        ..Intent::default()
                    }
                } else {
                    Intent {
                        drive: 1.0,
                        ..Intent::default()
                    }
                };
                b.step([it, Intent::default()], 1.0 / 30.0, &mut ev);
                high = high.max(b.robots[1].lift);
            }
            let kinds: Vec<Move> = ev
                .iter()
                .filter_map(|e| {
                    if let Event::Swing { by: 0, kind } = e {
                        Some(*kind)
                    } else {
                        None
                    }
                })
                .collect();
            assert!(
                !kinds.is_empty() && kinds.iter().all(|&k| k == t.weapon_move()),
                "{t:?}: {kinds:?}"
            );
            assert!(
                ev.iter().any(|e| matches!(
                    e,
                    Event::Hit {
                        by: 0,
                        blocked: false,
                        ..
                    }
                )),
                "{t:?} lands"
            );
            if matches!(t, Tool::Flipper | Tool::Claw) {
                assert!(high > 0.5, "{t:?} lifts: {high}");
            }
        }
    }

    #[test]
    fn the_wedge_rams_by_driving_in_and_harder_when_marching() {
        let mut slow = Bout::new(bots(Tool::Wedge, Tool::Hammer));
        let ev = run(&mut slow, 4.0, |_, _| {
            [
                Intent {
                    drive: 0.35,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        let soft: f32 = ev
            .iter()
            .filter_map(|e| {
                if let Event::Hit { by: 0, damage, .. } = e {
                    Some(*damage)
                } else {
                    None
                }
            })
            .next()
            .expect("marching in slowly rams");
        let mut fast = Bout::new(bots(Tool::Wedge, Tool::Hammer));
        let ev = run(&mut fast, 4.0, |_, _| {
            [
                Intent {
                    drive: 1.0,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        let hard: f32 = ev
            .iter()
            .filter_map(|e| {
                if let Event::Hit { by: 0, damage, .. } = e {
                    Some(*damage)
                } else {
                    None
                }
            })
            .next()
            .unwrap();
        assert!(hard > soft, "{hard} vs {soft}");
    }

    #[test]
    fn out_of_reach_a_weapon_whiffs() {
        let mut b = Bout::new(bots(Tool::Hammer, Tool::Claw));
        let ev = run(&mut b, 0.7, |i, _| {
            [
                Intent {
                    chop: i == 0,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        assert!(ev.iter().any(|e| matches!(e, Event::Whiff { by: 0, .. })));
        assert_eq!(b.robots[1].power, FULL);
    }

    #[test]
    fn the_shield_takes_most_of_a_hit() {
        let mut b = Bout::new(bots(Tool::Hammer, Tool::Claw));
        close_in(&mut b);
        run(&mut b, 0.3, |_, _| {
            [
                Intent::default(),
                Intent {
                    shield: true,
                    ..Intent::default()
                },
            ]
        });
        let before = b.robots[1].power;
        let ev = run(&mut b, 0.7, |i, _| {
            [
                fire(if i == 0 { Move::Chop } else { Move::Ram }),
                Intent {
                    shield: true,
                    ..Intent::default()
                },
            ]
        });
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::Hit { blocked: true, .. }))
        );
        let lost = before - b.robots[1].power;
        assert!(
            lost > 0.0 && lost < Tool::Hammer.weapon().damage * 0.3,
            "lost {lost}"
        );
        assert_eq!(b.robots[1].stats.blocks, 1);
    }

    #[test]
    fn nobody_is_ever_out_at_the_floor_it_vents_and_rejoins() {
        let mut b = Bout::new(bots(Tool::Hammer, Tool::Claw));
        b.robots[1].power = FLOOR + 3.0;
        close_in(&mut b);
        let ev = run(&mut b, 0.7, |i, _| {
            [
                Intent {
                    chop: i == 0,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        assert!(ev.iter().any(|e| matches!(e, Event::Overheat { robot: 1 })));
        assert!(b.robots[1].power >= FLOOR, "never below the floor");
        assert_eq!(b.decided(), None, "only the bell ends a bout");
        // Venting: no hits land on it, and it makes no moves.
        let ev = run(&mut b, 1.0, |i, _| {
            [
                Intent {
                    chop: i % 25 == 0,
                    ..Intent::default()
                },
                Intent {
                    grab: true,
                    ..Intent::default()
                },
            ]
        });
        assert!(!ev.iter().any(|e| matches!(e, Event::Hit { on: 1, .. })));
        assert!(!ev.iter().any(|e| matches!(e, Event::Swing { by: 1, .. })));
        let ev = run(&mut b, VENT_SECS, |_, _| [Intent::default(); 2]);
        assert!(ev.iter().any(|e| matches!(e, Event::Rejoin { robot: 1 })));
        assert!(b.robots[1].overheat.is_none() && b.robots[1].power > FLOOR + 5.0);
    }

    #[test]
    fn the_bell_goes_to_more_power_or_even() {
        let mut b = Bout::new(bots(Tool::Hammer, Tool::Claw));
        b.clock = b.length;
        assert_eq!(b.decided(), Some(Winner::Even));
        b.robots[0].power = 50.0;
        assert_eq!(b.decided(), Some(Winner::Robot(1)));
    }

    #[test]
    fn the_weapons_are_balanced_within_a_band() {
        // Damage per second of cooldown: no bot is more than a third
        // stronger than another (the wedge at a march).
        let dps: Vec<f32> = Tool::ALL
            .iter()
            .map(|t| {
                let w = t.weapon();
                w.damage * if *t == Tool::Wedge { 1.1 } else { 1.0 } / w.cool.max(w.anim)
            })
            .collect();
        let (lo, hi) = (
            dps.iter().cloned().fold(f32::MAX, f32::min),
            dps.iter().cloned().fold(0.0, f32::max),
        );
        assert!(hi / lo < 1.35, "{dps:?}");
    }

    #[test]
    fn a_flip_overturns_and_the_bot_rights_itself() {
        let mut b = Bout::new(bots(Tool::Flipper, Tool::Hammer));
        // A worn machine goes right over (a fresh one only tips).
        b.robots[1].power = FULL * 0.5;
        run(&mut b, 3.0, |_, _| {
            [
                Intent {
                    drive: 0.6,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        let mut ev = run(&mut b, 0.2, |i, _| {
            [
                Intent {
                    flip: i == 0,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        ev.extend(run(&mut b, 1.4, |_, _| [Intent::default(); 2]));
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::Overturned { robot: 1 })),
            "{ev:?}"
        );
        // On its back it can't fire.
        let ev = run(&mut b, 0.3, |_, _| [Intent::default(), fire(Move::Chop)]);
        assert!(!ev.iter().any(|e| matches!(e, Event::Swing { by: 1, .. })));
        let ev = run(&mut b, RIGHT_DELAY + RIGHT_ANIM + 0.2, |_, _| {
            [Intent::default(); 2]
        });
        assert!(ev.iter().any(|e| matches!(e, Event::Righted { robot: 1 })));
        assert!(b.robots[1].upside.is_none() && b.robots[1].roll == 0.0);
    }

    #[test]
    fn a_drum_uppercut_only_tips_it() {
        let mut b = Bout::new(bots(Tool::Drum, Tool::Hammer));
        run(&mut b, 3.0, |_, _| {
            [
                Intent {
                    drive: 0.6,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        let ev = run(&mut b, 1.5, |i, _| {
            [
                Intent {
                    spin: i == 0,
                    ..Intent::default()
                },
                Intent::default(),
            ]
        });
        assert!(ev.iter().any(|e| matches!(e, Event::Hit { by: 0, .. })));
        assert!(!ev.iter().any(|e| matches!(e, Event::Overturned { .. })));
    }

    #[test]
    fn bots_stay_inside_the_kerb() {
        let mut b = Bout::new(bots(Tool::Hammer, Tool::Claw));
        run(&mut b, 20.0, |_, _| {
            [
                Intent {
                    steer: 0.4,
                    drive: 1.0,
                    ..Intent::default()
                },
                Intent {
                    steer: -1.0,
                    drive: 1.0,
                    ..Intent::default()
                },
            ]
        });
        assert!(
            b.robots
                .iter()
                .all(|r| r.pos.x.abs() <= ARENA_HALF + 1e-3 && r.pos.y.abs() <= ARENA_HALF + 1e-3)
        );
    }

    #[test]
    fn a_match_runs_three_bouts_with_repairs_between() {
        let mut m = Match::new(bots(Tool::Drum, Tool::Flipper));
        let mut ev = Vec::new();
        let mut seen = Vec::new();
        let mut guard = 0;
        while m.phase != Phase::Done && guard < 30 * 400 {
            if let Some(p) = m.step([Intent::default(); 2], 1.0 / 30.0, &mut ev) {
                seen.push(p);
            }
            guard += 1;
        }
        assert_eq!(m.results.len(), BOUTS);
        assert_eq!(
            seen.iter().filter(|&&p| p == Phase::Repair).count(),
            BOUTS - 1
        );
        // Nobody fired: three even bouts on the bell.
        assert!(m.results.iter().all(|&w| w == Winner::Even));
        assert!(m.bout.robots.iter().all(|r| r.power == FULL));
    }
}
