//! Pet Paradise's rules, apart from drawing (mod.rs draws them), so the
//! tests can walk the paradise: the players walking at their own pace,
//! the animals' lives and how they meet people, the discoveries, the
//! gentle goals, the friendship meter and the sunset picnic.
//!
//! **Walking.** March on the spot to walk (the comfortable march is
//! `WALK_SPEED`, marching harder a little faster); a body turn steers, more
//! gently while standing; standing still, the world waits for you.
//!
//! **The animals' lives.** Each has a home and idle behaviours of its own:
//! napping in the shade, chasing butterflies, playing with each other,
//! splashing in the pond, digging, nibbling the flowers, wandering. They
//! notice people and come over, each its own way:
//! - playful (Biscuit, Sunny): from far off, bounding straight over;
//! - curious (Peanut, Pepper): a peek first, then trotting over;
//! - shy (Clover, the babies): only while you stand still, slowly, with a
//!   pause on the way; once they're your friends they come like the rest.
//!
//! **Meeting.** With an animal in front of you, the care moves work as in
//! the visits, its reactions from react.rs: pat or stroke to pet, offer a
//! treat, throw for fetch, wiggle the feather toy, hug for a cuddle,
//! tickle. Each counts as hello; enough care and it's your friend, and a
//! friend follows you when you walk on: a little parade.
//!
//! **Discoveries** (each wants its own move, hints, and in the end helps
//! itself): Pepper up the big tree (both arms up to help her down),
//! Clover and her babies hiding in the burrow (hold out a treat), the
//! ducklings' nest by the pond (scoop up some peas), and Biscuit's tug toy
//! (both hands tugging side to side).
//!
//! **Goals**, gentle and never failed: say hello to every animal, find the
//! hidden bunny, make a pet parade. The friendship meter only fills.
//!
//! **The end**: at `EXPLORE_SECS` the sun sets and everyone gathers for a
//! picnic on the blanket.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::Vec3;

use super::map::{self, Foot};
use crate::gesture::Gesture;
use crate::pets3d::{Move, Species};
use crate::react::{Care, Director, done as done_moves};

/// How long the exploring goes on (s), before the sunset picnic.
pub const EXPLORE_SECS: f32 = 160.0;
/// From the picnic's start until everyone has gathered (the end choice).
pub const GATHER_SECS: f32 = 8.0;
/// The comfortable march's walking speed (m/s), and the most.
pub const WALK_SPEED: f32 = 1.9;
pub const MAX_SPEED: f32 = 2.4;
/// Turning at a full body turn (rad/s).
pub const TURN_RATE: f32 = 1.3;
/// An animal in front within this is the one you're with (m).
pub const MEET_R: f32 = 2.6;
/// Where an animal sits in front of you (m).
pub const GAP: f32 = 1.15;
/// Friendship at which an animal follows you.
pub const FOLLOW_AT: f32 = 1.0;
/// A parade: this many animals following one player.
pub const PARADE: usize = 3;
/// A discovery waiting this long with someone by it starts helping itself.
pub const HELP_SECS: f32 = 15.0;

// ---- who's who ------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    Biscuit,
    Pepper,
    Clover,
    Peanut,
    Sunny,
    /// Clover's two babies.
    Kit(u8),
    /// The three ducklings from the nest.
    Chick(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nature {
    Playful,
    Curious,
    Shy,
}

impl Who {
    pub const ALL: [Who; 10] = [
        Who::Biscuit,
        Who::Pepper,
        Who::Clover,
        Who::Peanut,
        Who::Sunny,
        Who::Kit(0),
        Who::Kit(1),
        Who::Chick(0),
        Who::Chick(1),
        Who::Chick(2),
    ];

    pub fn species(self) -> Species {
        match self {
            Who::Biscuit => Species::Puppy,
            Who::Pepper => Species::Kitten,
            Who::Clover | Who::Kit(_) => Species::Bunny,
            Who::Peanut => Species::GuineaPig,
            Who::Sunny | Who::Chick(_) => Species::Duckling,
        }
    }

    /// How big it's shown (the visits' animals are 0.42 m at 1).
    pub fn scale(self) -> f32 {
        match self {
            Who::Kit(_) => 0.95,
            Who::Chick(_) => 0.85,
            _ => 1.6,
        }
    }

    pub fn nature(self) -> Nature {
        match self {
            Who::Biscuit | Who::Sunny => Nature::Playful,
            Who::Pepper | Who::Peanut => Nature::Curious,
            _ => Nature::Shy,
        }
    }

    pub fn foot(self) -> Foot {
        if self.species() == Species::Duckling {
            Foot::Swimmer
        } else {
            Foot::Animal
        }
    }

    pub fn baby(self) -> bool {
        matches!(self, Who::Kit(_) | Who::Chick(_))
    }

    /// Hello, said the first time each is met.
    pub fn hello(self) -> &'static str {
        match self {
            Who::Biscuit => HELLO[0],
            Who::Pepper => HELLO[1],
            Who::Clover => HELLO[2],
            Who::Peanut => HELLO[3],
            Who::Sunny => HELLO[4],
            Who::Kit(_) => HELLO[5],
            Who::Chick(_) => HELLO[6],
        }
    }

    /// Its group on the hello row (the babies with their family).
    pub fn group(self) -> usize {
        match self {
            Who::Biscuit => 0,
            Who::Pepper => 1,
            Who::Clover | Who::Kit(_) => 2,
            Who::Peanut => 3,
            Who::Sunny | Who::Chick(_) => 4,
        }
    }
}

// ---- the spoken lines -----------------------------------------------------------------

pub const WELCOME: &str =
    "Welcome to Pet Paradise! March on the spot to walk, and turn your body to steer.";
pub const GOALS: &str = "Say hello to every animal, find the hidden bunny, and make a pet parade!";
pub const HELLO: [&str; 7] = [
    "Hello, Biscuit!",
    "Hello, Pepper!",
    "Hello, Clover!",
    "Hello, Peanut!",
    "Hello, Sunny!",
    "Hello, little bunnies!",
    "Hello, little ducklings!",
];
pub const TREE_PROMPT: &str = "Pepper is up in the tree! Raise both arms up high to help her down.";
pub const TREE_DONE: &str = "Hooray, Pepper is down! She loves you!";
pub const BURROW_PROMPT: &str = "Someone is hiding in the burrow! Hold out a treat.";
pub const BURROW_DONE: &str = "You found Clover and her babies!";
pub const NEST_PROMPT: &str = "A nest of baby ducklings! Scoop up some peas for them.";
pub const NEST_DONE: &str = "The ducklings are off for a swim with Sunny!";
pub const TUG_PROMPT: &str =
    "Biscuit wants to play tug! Hold the rope with both hands and tug side to side.";
pub const TUG_DONE: &str = "What a great game of tug! Biscuit loves it!";
pub const PARADE_LINE: &str = "A pet parade! Your friends love following you!";
pub const ALL_HELLO: &str = "You said hello to every animal!";
pub const PICNIC_LINE: &str = "The sun is setting. Time for a picnic with all your friends!";
pub const END_LINE: &str = "What a perfect day in Pet Paradise!";
/// The gentle hints, when nothing new has happened for a while.
pub const HINTS: [&str; 4] = [
    "Someone is meowing by the big tree.",
    "Listen... little peeps by the pond!",
    "There's a burrow over the bridge.",
    "Walk over to an animal and say hello!",
];

/// Said in the bright voice: hellos and cheers. (The guide's prompts are calm.)
pub fn bright(l: &str) -> bool {
    l.starts_with("Hello")
        || l.starts_with("Hooray")
        || l.starts_with("What a")
        || l.starts_with("A pet parade")
        || l.starts_with("You ")
}

/// Every line the game speaks (say-lines.txt; the pre-rendered clips).
#[cfg(test)]
pub fn all_spoken() -> Vec<&'static str> {
    let mut v = vec![WELCOME, GOALS];
    v.extend(HELLO);
    v.extend([
        TREE_PROMPT,
        TREE_DONE,
        BURROW_PROMPT,
        BURROW_DONE,
        NEST_PROMPT,
        NEST_DONE,
        TUG_PROMPT,
        TUG_DONE,
        PARADE_LINE,
        ALL_HELLO,
        PICNIC_LINE,
        END_LINE,
    ]);
    v.extend(HINTS);
    v
}

// ---- input ----------------------------------------------------------------------------

/// A move going on (from the reader, or the autopilot).
#[derive(Clone, Copy, Debug)]
pub struct Doing {
    pub g: Gesture,
    pub active: bool,
    pub fired: bool,
    pub strength: f32,
    pub vigor: f32,
    pub beat: bool,
}

impl Doing {
    pub fn hold(g: Gesture) -> Doing {
        Doing {
            g,
            active: true,
            fired: false,
            strength: 0.8,
            vigor: 1.0,
            beat: false,
        }
    }
}

/// What a player is doing this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Intent {
    pub march: bool,
    /// Marching vigour (1 the comfortable march).
    pub pace: f32,
    /// The body's turn, -1 (their left) .. 1 (their right).
    pub turn: f32,
    pub doing: Option<Doing>,
}

/// The care moves an animal answers.
pub const CARE: [Gesture; 7] = [
    Gesture::Pat,
    Gesture::Stroke,
    Gesture::Offer,
    Gesture::Throw,
    Gesture::Wiggle,
    Gesture::Hug,
    Gesture::Tickle,
];

pub fn care_of(g: Gesture) -> Option<Care> {
    Some(match g {
        Gesture::Pat => Care::Pet,
        Gesture::Stroke => Care::Groom,
        Gesture::Offer => Care::Feed,
        Gesture::Throw => Care::Fetch,
        Gesture::Wiggle => Care::Feather,
        Gesture::Hug => Care::Cuddle,
        Gesture::Tickle => Care::Tickle,
        _ => return None,
    })
}

// ---- the people -----------------------------------------------------------------------

/// Forward on the ground for a heading (0: north, -z; + turns right, east).
pub fn fwd(heading: f32) -> Vec2 {
    Vec2::new(heading.sin(), -heading.cos())
}

/// The autopilot's memory.
#[derive(Clone, Debug, Default)]
pub struct Bot {
    t: f32,
    pub claim: Option<Target>,
    fire_t: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Pal(usize),
    Find(usize),
    Place(Vec2),
}

#[derive(Clone, Debug)]
pub struct Walker {
    pub slot: usize,
    pub pos: Vec2,
    pub y: f32,
    pub heading: f32,
    pub speed: f32,
    /// Marching, smoothed 0..1.
    pub moving: f32,
    /// Seconds since they last marched.
    pub calm: f32,
    /// Where they've walked (newest last), for the parade.
    trail: Vec<Vec2>,
    pub doing: Option<Doing>,
    /// The animal they're with (it answers the care).
    pub focus: Option<usize>,
    leaving: f32,
    pub bot: Bot,
}

impl Walker {
    fn new(slot: usize, pos: Vec2) -> Walker {
        Walker {
            slot,
            pos,
            y: 0.0,
            heading: 0.0,
            speed: 0.0,
            moving: 0.0,
            calm: 5.0,
            trail: vec![pos],
            doing: None,
            focus: None,
            leaving: 0.0,
            bot: Bot::default(),
        }
    }

    pub fn fwd(&self) -> Vec2 {
        fwd(self.heading)
    }

    /// Their head in the world (what the animals look at).
    pub fn head(&self) -> Vec3 {
        Vec3::new(self.pos.x, self.y + 1.1, self.pos.y)
    }

    /// The point `back` metres behind them along where they walked.
    fn behind(&self, back: f32) -> Vec2 {
        let mut left = back;
        let mut at = self.pos;
        for p in self.trail.iter().rev() {
            let d = at.distance(*p);
            if d >= left {
                return at + (*p - at) * (left / d.max(1e-5));
            }
            left -= d;
            at = *p;
        }
        // Not walked that far yet: straight behind.
        at - self.fwd() * left
    }
}

// ---- the animals ----------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// Placed by a discovery (up the tree, in the burrow, in the nest).
    Held,
    Idle,
    Notice {
        slot: usize,
    },
    Come {
        slot: usize,
    },
    With {
        slot: usize,
    },
    Follow {
        slot: usize,
    },
    Fetch {
        slot: usize,
        phase: u8,
    },
    /// A hop through the air (down from the tree, out of the burrow).
    Jump {
        from: Vec3,
        to: Vec3,
        len: f32,
        slot: Option<usize>,
    },
    Picnic {
        seat: Vec2,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Idle {
    Wander,
    Sit,
    Butterflies(usize),
    Nap,
    Play(usize),
    Splash,
    Dig,
    Nibble,
    /// Babies follow their mum in a line.
    Tag(usize, usize),
}

/// A one-off for the animal to play now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Do(Move),
    Happy,
    Special,
    Pounce,
}

/// Its feelings, smoothed (the rig shows them: pets3d's fields).
#[derive(Clone, Copy, Debug, Default)]
pub struct Feel {
    pub bliss: f32,
    pub joy: f32,
    pub wag: f32,
    pub nuzzle: f32,
    pub purr: f32,
    pub munch: f32,
    /// A dip of the head now (a pat's beat).
    pub beat: f32,
}

#[derive(Clone, Debug)]
pub struct Pal {
    pub who: Who,
    pub sp: Species,
    pub scale: f32,
    pub pos: Vec2,
    pub y: f32,
    pub yaw: f32,
    pub mode: Mode,
    mode_t: f32,
    pub idle: Idle,
    idle_t: f32,
    target: Vec2,
    home: Vec2,
    /// Moving along (hopping, or paddling in the pond).
    pub hopping: bool,
    pub swimming: bool,
    pub met: bool,
    pub friend: f32,
    care_t: f32,
    director: Director,
    pub cue: Option<Cue>,
    pub feel: Feel,
    pub look: Option<Vec3>,
    /// Carrying the ball back, holding the tug rope.
    pub ball: bool,
    pub rope: bool,
    /// Its place in someone's parade (slot, rank).
    pub parade: Option<(usize, u32)>,
    rng: u32,
    voice_t: f32,
    fx_t: f32,
    cooldown: f32,
    feed_t: f32,
}

impl Pal {
    fn new(who: Who, pos: Vec2, seed: u32) -> Pal {
        Pal {
            who,
            sp: who.species(),
            scale: who.scale(),
            pos,
            y: 0.0,
            yaw: 0.0,
            mode: Mode::Idle,
            mode_t: 0.0,
            idle: Idle::Sit,
            idle_t: 1.0 + seed as f32 % 3.0,
            target: pos,
            home: pos,
            hopping: false,
            swimming: false,
            met: false,
            friend: 0.0,
            care_t: 0.0,
            director: Director::new(seed * 7 + 3),
            cue: None,
            feel: Feel {
                joy: 0.5,
                ..Feel::default()
            },
            look: None,
            ball: false,
            rope: false,
            parade: None,
            rng: seed.wrapping_mul(2_654_435_761).max(1),
            voice_t: 0.0,
            fx_t: 0.0,
            cooldown: 0.0,
            feed_t: 0.0,
        }
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn at(&self) -> Vec3 {
        Vec3::new(self.pos.x, self.y, self.pos.y)
    }

    /// Its forward on the ground (models face +z at yaw 0).
    pub fn facing(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    fn face(&mut self, dir: Vec2, dt: f32, rate: f32) {
        if dir.length_squared() < 1e-6 {
            return;
        }
        let want = dir.x.atan2(dir.y);
        let mut d = want - self.yaw;
        while d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        while d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        self.yaw += d * (1.0 - (-dt * rate).exp());
    }

    /// Walks (hops, paddles) towards `to` at `speed`: true once there.
    fn go(&mut self, to: Vec2, speed: f32, dt: f32) -> bool {
        let d = to - self.pos;
        let dist = d.length();
        if dist < 0.12 {
            self.hopping = false;
            return true;
        }
        let step = d / dist * (speed * dt).min(dist);
        let before = self.pos;
        self.pos = map::slide(self.pos, step, self.who.foot());
        self.hopping = self.pos.distance(before) > 0.2 * speed * dt;
        self.face(d, dt, 7.0);
        false
    }

    fn set(&mut self, mode: Mode) {
        self.mode = mode;
        self.mode_t = 0.0;
    }

    pub fn attentive(&self) -> bool {
        matches!(
            self.mode,
            Mode::With { .. } | Mode::Come { .. } | Mode::Notice { .. }
        )
    }

    pub fn with_slot(&self) -> Option<usize> {
        match self.mode {
            Mode::With { slot }
            | Mode::Come { slot }
            | Mode::Notice { slot }
            | Mode::Fetch { slot, .. }
            | Mode::Follow { slot } => Some(slot),
            _ => None,
        }
    }
}

/// Where the butterflies flutter at `t` (each its own loop over the
/// meadow and the gardens).
pub fn butterfly(i: usize, t: f32) -> Vec3 {
    const C: [(f32, f32); 6] = [
        (-2.0, 2.0),
        (8.0, 4.0),
        (5.0, 6.0),
        (-10.0, 6.0),
        (15.0, 5.0),
        (-6.0, -13.0),
    ];
    let (cx, cz) = C[i % C.len()];
    let k = i as f32 * 1.7;
    let a = t * (0.35 + 0.05 * i as f32) + k;
    Vec3::new(
        cx + 2.6 * a.sin() + 0.6 * (a * 2.3).sin(),
        0.75 + 0.3 * (t * 1.9 + k).sin().abs() + 0.15 * (t * 7.0 + k).sin(),
        cz + 1.8 * (a * 0.8).cos(),
    )
}
pub const BUTTERFLIES: usize = 6;

// ---- the discoveries ------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindKind {
    Tree,
    Burrow,
    Nest,
    Tug,
}

impl FindKind {
    pub const ALL: [FindKind; 4] = [
        FindKind::Tree,
        FindKind::Burrow,
        FindKind::Nest,
        FindKind::Tug,
    ];

    pub fn gesture(self) -> Gesture {
        match self {
            FindKind::Tree => Gesture::ArmsUp,
            FindKind::Burrow => Gesture::Offer,
            FindKind::Nest => Gesture::Scoop,
            FindKind::Tug => Gesture::Towel,
        }
    }

    pub fn prompt(self) -> &'static str {
        match self {
            FindKind::Tree => TREE_PROMPT,
            FindKind::Burrow => BURROW_PROMPT,
            FindKind::Nest => NEST_PROMPT,
            FindKind::Tug => TUG_PROMPT,
        }
    }

    /// The short line under its picture.
    pub fn short(self) -> &'static str {
        match self {
            FindKind::Tree => "Both arms up high!",
            FindKind::Burrow => "Hold out a treat",
            FindKind::Nest => "Scoop up some peas",
            FindKind::Tug => "Tug side to side!",
        }
    }

    fn done_line(self) -> &'static str {
        match self {
            FindKind::Tree => TREE_DONE,
            FindKind::Burrow => BURROW_DONE,
            FindKind::Nest => NEST_DONE,
            FindKind::Tug => TUG_DONE,
        }
    }

    /// Where it is, and how close someone must be to see it and to help.
    fn place(self) -> (Vec2, f32, f32) {
        match self {
            FindKind::Tree => (map::KITTEN_TREE, 7.0, 4.2),
            FindKind::Burrow => (map::BURROW, 5.5, 4.0),
            FindKind::Nest => (map::NEST, 5.5, 4.5),
            FindKind::Tug => (Vec2::ZERO, 0.0, 0.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindState {
    Waiting,
    Shown,
    Done,
}

#[derive(Clone, Debug)]
pub struct Find {
    pub kind: FindKind,
    pub state: FindState,
    /// Since it was shown (s).
    pub t: f32,
    /// 0..1 done.
    pub progress: f32,
    /// Who's helping (the nearest to it when it was shown).
    pub by: Option<usize>,
    scoops: u32,
    help_t: f32,
}

// ---- the ball -------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BallState {
    Flying { from: Vec3, to: Vec3, t: f32 },
    Ground,
    Carried(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub slot: usize,
    pub pos: Vec3,
    pub state: BallState,
}

pub const BALL_FLIGHT: f32 = 0.9;

// ---- events for the screen and the speakers -------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ev {
    Sound(&'static str, f32),
    Say(&'static str),
    /// Little hearts over an animal (the player who made it happy).
    Hearts(Vec3, usize),
    Twinkle(Vec3, usize),
    Splash(Vec3),
    Dirt(Vec3),
    Peas(Vec3, usize),
    Zzz(Vec3),
    Hello(usize),
    Found(FindKind),
    Parade(usize),
    Picnic,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Explore,
    Picnic(f32),
}

/// The three goals (latched once met).
#[derive(Clone, Copy, Debug, Default)]
pub struct Goals {
    pub hello_all: bool,
    pub bunny: bool,
    pub parade: bool,
}

pub struct Sim {
    pub t: f32,
    pub explore_secs: f32,
    pub phase: Phase,
    pub walkers: Vec<Walker>,
    pub pals: Vec<Pal>,
    pub finds: Vec<Find>,
    pub balls: Vec<Ball>,
    pub goals: Goals,
    /// The friendship meter, 0..1 (it only fills).
    pub meter: f32,
    pub events: Vec<Ev>,
    /// Since something new last happened (for the hints).
    quiet: f32,
    hint: usize,
}

impl Sim {
    pub fn new(slots: &[usize]) -> Sim {
        let mut pals = Vec::new();
        let place = |w: Who| -> Vec2 {
            match w {
                Who::Biscuit => Vec2::new(9.5, 3.2),
                Who::Pepper => map::KITTEN_TREE + Vec2::new(1.0, 0.45),
                Who::Clover => map::BURROW + Vec2::new(0.0, 0.3),
                Who::Peanut => Vec2::new(-2.6, 3.2),
                Who::Sunny => Vec2::new(-8.0, -2.2),
                Who::Kit(k) => map::BURROW + Vec2::new(if k == 0 { -0.45 } else { 0.45 }, 0.1),
                Who::Chick(k) => {
                    map::NEST
                        + Vec2::new(-0.18 + 0.18 * k as f32, if k == 1 { -0.12 } else { 0.06 })
                }
            }
        };
        for (i, w) in Who::ALL.into_iter().enumerate() {
            let mut p = Pal::new(w, place(w), 11 + i as u32 * 17);
            match w {
                Who::Pepper => {
                    p.mode = Mode::Held;
                    p.y = map::BRANCH_Y;
                    p.yaw = 1.2;
                }
                Who::Clover | Who::Kit(_) => {
                    p.mode = Mode::Held;
                    p.y = -0.3 * p.scale;
                }
                Who::Chick(_) => {
                    p.mode = Mode::Held;
                    p.y = 0.07;
                    p.yaw = 0.9;
                }
                Who::Biscuit => p.idle = Idle::Butterflies(1),
                Who::Peanut => p.idle = Idle::Nibble,
                Who::Sunny => {
                    p.idle = Idle::Splash;
                    p.y = map::WATER_Y;
                    p.swimming = true;
                }
            }
            pals.push(p);
        }
        let finds = FindKind::ALL
            .into_iter()
            .map(|kind| Find {
                kind,
                state: FindState::Waiting,
                t: 0.0,
                progress: 0.0,
                by: None,
                scoops: 0,
                help_t: 0.0,
            })
            .collect();
        let mut sim = Sim {
            t: 0.0,
            explore_secs: EXPLORE_SECS,
            phase: Phase::Explore,
            walkers: Vec::new(),
            pals,
            finds,
            balls: Vec::new(),
            goals: Goals::default(),
            meter: 0.0,
            events: Vec::new(),
            quiet: 0.0,
            hint: 0,
        };
        sim.set_slots(slots);
        sim
    }

    /// The players changed: those still here keep their place; a newcomer
    /// starts beside the first; someone who left lets their parade go.
    pub fn set_slots(&mut self, slots: &[usize]) {
        let gone: Vec<usize> = self
            .walkers
            .iter()
            .map(|w| w.slot)
            .filter(|s| !slots.contains(s))
            .collect();
        self.walkers.retain(|w| slots.contains(&w.slot));
        for p in &mut self.pals {
            if p.with_slot().is_some_and(|s| gone.contains(&s)) {
                p.parade = None;
                p.set(Mode::Idle);
                p.idle = Idle::Sit;
                p.idle_t = 1.0;
            }
        }
        self.balls.retain(|b| slots.contains(&b.slot));
        for (i, &s) in slots.iter().enumerate() {
            if self.walkers.iter().any(|w| w.slot == s) {
                continue;
            }
            let pos = match self.walkers.first() {
                Some(w) => map::nearest_walkable(w.pos - w.fwd().perp() * 1.4, Foot::Person),
                None => map::START[i.min(1)],
            };
            let mut w = Walker::new(s, pos);
            if let Some(f) = self.walkers.first() {
                w.heading = f.heading;
            }
            self.walkers.push(w);
        }
        self.walkers
            .sort_by_key(|w| slots.iter().position(|s| *s == w.slot));
        // Two starting side by side: Red on the left.
        if self.t == 0.0 && self.walkers.len() == 2 {
            self.walkers[0].pos = map::START[0];
            self.walkers[1].pos = map::START[1];
        } else if self.t == 0.0 && self.walkers.len() == 1 {
            self.walkers[0].pos = Vec2::new(0.0, map::START[0].y);
        }
    }

    pub fn walker(&self, slot: usize) -> Option<&Walker> {
        self.walkers.iter().find(|w| w.slot == slot)
    }

    fn walker_index(&self, slot: usize) -> Option<usize> {
        self.walkers.iter().position(|w| w.slot == slot)
    }

    /// The gestures to listen for, for this player now.
    pub fn listen(&self, slot: usize) -> Vec<Gesture> {
        let mut v = vec![Gesture::March];
        let Some(w) = self.walker(slot) else { return v };
        if matches!(self.phase, Phase::Picnic(_)) {
            return CARE.to_vec();
        }
        if self
            .pals
            .iter()
            .any(|p| p.with_slot() == Some(slot) && p.pos.distance(w.pos) < MEET_R + 1.0)
        {
            v.extend(CARE);
        }
        for f in &self.finds {
            if f.state == FindState::Shown
                && self.near_find(f.kind, w)
                && !v.contains(&f.kind.gesture())
            {
                v.push(f.kind.gesture());
            }
        }
        v
    }

    fn near_find(&self, kind: FindKind, w: &Walker) -> bool {
        match kind {
            FindKind::Tug => self.finds[3].by == Some(w.slot),
            _ => {
                let (at, _, reach) = kind.place();
                w.pos.distance(at) < reach
            }
        }
    }

    /// The prompt for this player now, if any (the discovery near them).
    pub fn prompt(&self, slot: usize) -> Option<(FindKind, f32)> {
        let w = self.walker(slot)?;
        self.finds
            .iter()
            .find(|f| f.state == FindState::Shown && self.near_find(f.kind, w))
            .map(|f| (f.kind, f.progress))
    }

    /// How many follow this player.
    pub fn parade_len(&self, slot: usize) -> usize {
        self.pals
            .iter()
            .filter(|p| p.parade.is_some_and(|(s, _)| s == slot))
            .count()
    }

    pub fn groups_met(&self) -> [bool; 5] {
        let mut g = [true; 5];
        for p in &self.pals {
            if !p.met {
                g[p.who.group()] = false;
            }
        }
        g
    }

    pub fn finished(&self) -> bool {
        matches!(self.phase, Phase::Picnic(t) if t >= GATHER_SECS)
    }

    fn say(&mut self, line: &'static str) {
        self.events.push(Ev::Say(line));
        self.quiet = 0.0;
    }

    // ---- one frame ---------------------------------------------------------------------

    /// One frame: each player's intent by slot.
    pub fn step(&mut self, dt: f32, intents: &[(usize, Intent)]) {
        self.t += dt;
        if self.t - dt <= 0.0 {
            self.say(WELCOME);
        }
        if (self.t - dt..self.t).contains(&5.0) && self.phase == Phase::Explore {
            self.say(GOALS);
        }
        match self.phase {
            Phase::Explore => {
                for (slot, i) in intents {
                    self.walk(*slot, *i, dt);
                }
                self.finds_step(dt);
                for k in 0..self.pals.len() {
                    self.pal_step(k, dt);
                }
                self.care_step(dt);
                self.balls_step(dt);
                self.goals_step(dt);
                if self.t >= self.explore_secs {
                    self.start_picnic();
                }
            }
            Phase::Picnic(t) => {
                let t = t + dt;
                self.phase = Phase::Picnic(t);
                for (slot, i) in intents {
                    if let Some(w) = self.walker_index(*slot) {
                        self.walkers[w].doing = i.doing;
                        self.walkers[w].calm += dt;
                    }
                }
                for k in 0..self.pals.len() {
                    self.picnic_pal(k, t, dt);
                }
                self.care_step(dt);
                self.meter = (self.meter + dt / GATHER_SECS).min(1.0);
                if t - dt < GATHER_SECS && t >= GATHER_SECS {
                    self.say(END_LINE);
                }
            }
        }
    }

    fn walk(&mut self, slot: usize, i: Intent, dt: f32) {
        let Some(wi) = self.walker_index(slot) else {
            return;
        };
        let w = &mut self.walkers[wi];
        let march = i.march;
        w.moving += ((march as u8 as f32) - w.moving) * (1.0 - (-dt * 4.0).exp());
        w.calm = if march { 0.0 } else { w.calm + dt };
        w.doing = i.doing.filter(|d| d.g != Gesture::March);
        let interacting = !march && w.doing.is_some_and(|d| d.active);
        // A body turn steers; standing still it turns more gently (a look
        // round); never while caring for an animal.
        let rate = if interacting {
            0.0
        } else {
            TURN_RATE * (0.45 + 0.55 * w.moving)
        };
        w.heading += i.turn.clamp(-1.0, 1.0) * rate * dt;
        let want = if march {
            WALK_SPEED + (MAX_SPEED - WALK_SPEED) * (i.pace - 1.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // (Easing in gently, and to a stop a little quicker.)
        let ease = if want > w.speed { 3.0 } else { 5.5 };
        w.speed += (want - w.speed) * (1.0 - (-dt * ease).exp());
        let step = w.fwd() * w.speed * dt;
        let before = w.pos;
        w.pos = map::slide(w.pos, step, Foot::Person);
        // (Blocked ahead: slow, so the speed doesn't build against a hedge.)
        if w.pos.distance(before) < step.length() * 0.3 {
            w.speed *= 0.9;
        }
        let gy = map::ground_y(w.pos);
        w.y += (gy - w.y) * (1.0 - (-dt * 10.0).exp());
        if w.trail.last().is_none_or(|l| l.distance(w.pos) > 0.3) {
            w.trail.push(w.pos);
            if w.trail.len() > 80 {
                w.trail.remove(0);
            }
        }
        w.leaving = if w.speed > 0.6 { w.leaving + dt } else { 0.0 };
    }

    fn finds_step(&mut self, dt: f32) {
        for fi in 0..self.finds.len() {
            let kind = self.finds[fi].kind;
            if self.finds[fi].state == FindState::Done {
                continue;
            }
            // Who is near it.
            let near: Option<(usize, f32)> = match kind {
                FindKind::Tug => self.pals[0]
                    .with_slot()
                    .filter(|_| matches!(self.pals[0].mode, Mode::With { .. }))
                    .and_then(|s| {
                        self.walker(s)
                            .map(|w| (s, w.pos.distance(self.pals[0].pos)))
                    }),
                _ => {
                    let (at, _, _) = kind.place();
                    self.walkers
                        .iter()
                        .map(|w| (w.slot, w.pos.distance(at)))
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                }
            };
            let (_, see, reach) = kind.place();
            let mut f = self.finds[fi].clone();
            let done = self.find_step(&mut f, kind, near, see, reach, dt);
            self.finds[fi] = f;
            if done {
                let by = self.finds[fi].by;
                self.found(kind, by);
            }
        }
    }

    /// One discovery's frame (on a copy): true when it's just done.
    fn find_step(
        &mut self,
        f: &mut Find,
        kind: FindKind,
        near: Option<(usize, f32)>,
        see: f32,
        reach: f32,
        dt: f32,
    ) -> bool {
        {
            match f.state {
                FindState::Waiting => {
                    let shows = match kind {
                        FindKind::Tug => near.is_some(),
                        _ => near.is_some_and(|(_, d)| d < see),
                    };
                    if shows {
                        f.state = FindState::Shown;
                        f.t = 0.0;
                        f.by = near.map(|n| n.0);
                        self.say(kind.prompt());
                        match kind {
                            FindKind::Tree => self.events.push(Ev::Sound("meow.wav", 0.5)),
                            FindKind::Burrow => self.events.push(Ev::Sound("squeak.wav", 0.5)),
                            FindKind::Nest => self.events.push(Ev::Sound("peep.wav", 0.5)),
                            FindKind::Tug => {
                                self.pals[0].rope = true;
                                self.pals[0].cue = Some(Cue::Do(Move::Bow));
                                self.events.push(Ev::Sound("yip.wav", 0.5));
                            }
                        }
                    }
                }
                FindState::Shown => {
                    f.t += dt;
                    // Tug: Biscuit's player walked away: he waits for the next.
                    if kind == FindKind::Tug && near.is_none() {
                        f.state = FindState::Waiting;
                        f.progress = 0.0;
                        self.pals[0].rope = false;
                        return false;
                    }
                    let close = match kind {
                        FindKind::Tug => near.is_some(),
                        _ => near.is_some_and(|(_, d)| d < reach),
                    };
                    if let Some((s, _)) = near.filter(|_| close) {
                        f.by = Some(s);
                    }
                    // Anyone near doing its move helps.
                    let g = kind.gesture();
                    let mut push = 0.0f32;
                    let mut scooped = false;
                    for w in &self.walkers {
                        let by_it = match kind {
                            FindKind::Tug => f.by == Some(w.slot),
                            _ => w.pos.distance(kind.place().0) < reach,
                        };
                        let Some(d) = w.doing.filter(|d| d.g == g && by_it) else {
                            continue;
                        };
                        if kind == FindKind::Nest {
                            scooped |= d.fired;
                        } else if d.active {
                            let need = match kind {
                                FindKind::Tree => 1.0,
                                FindKind::Burrow => 1.4,
                                _ => 2.4,
                            };
                            push = push.max((0.7 + 0.45 * d.strength.clamp(0.0, 1.0)) / need);
                        }
                    }
                    if scooped {
                        f.scoops += 1;
                        f.progress = f.scoops as f32 / 2.0;
                        let at = Vec3::new(map::NEST.x, 0.2, map::NEST.y);
                        self.events.push(Ev::Peas(at, f.by.unwrap_or(0)));
                        self.events.push(Ev::Sound("peep.wav", 0.45));
                    }
                    f.progress = (f.progress + push * dt).min(1.0);
                    // Waiting a long while with someone by it: it helps itself.
                    if close {
                        f.help_t += dt;
                        if f.help_t > HELP_SECS {
                            if kind == FindKind::Nest {
                                if (f.help_t - HELP_SECS) % 5.0 < dt {
                                    f.scoops += 1;
                                    f.progress = f.scoops as f32 / 2.0;
                                }
                            } else {
                                f.progress = (f.progress + dt * 0.15).min(1.0);
                            }
                        }
                    }
                    if f.progress >= 1.0 {
                        f.state = FindState::Done;
                        return true;
                    }
                }
                FindState::Done => {}
            }
        }
        false
    }

    /// A discovery done: its animals come out, and say hello.
    fn found(&mut self, kind: FindKind, by: Option<usize>) {
        self.events.push(Ev::Found(kind));
        self.events.push(Ev::Sound("chime.wav", 0.5));
        self.say(kind.done_line());
        let front = by
            .and_then(|s| self.walker(s))
            .map(|w| (w.pos + w.fwd() * GAP, w.slot, w.fwd()));
        match kind {
            FindKind::Tree => {
                let p = &mut self.pals[1];
                let land = front.map_or(map::KITTEN_TREE + Vec2::new(1.8, 0.5), |f| f.0);
                let land = map::nearest_walkable(land, Foot::Animal);
                p.set(Mode::Jump {
                    from: p.at(),
                    to: Vec3::new(land.x, 0.0, land.y),
                    len: 1.1,
                    slot: front.map(|f| f.1),
                });
                p.friend += 0.6;
                p.cue = Some(Cue::Do(Move::Stretch));
            }
            FindKind::Burrow => {
                for (k, idx) in [2usize, 5, 6].into_iter().enumerate() {
                    let side = [0.0f32, -0.9, 0.9][k];
                    let base = front.map_or(map::BURROW + Vec2::new(0.0, 1.6), |f| {
                        f.0 + f.2.perp() * side - f.2 * (k.min(1) as f32 * 0.5)
                    });
                    let land = map::nearest_walkable(base, Foot::Animal);
                    let p = &mut self.pals[idx];
                    let slot = if k == 0 { front.map(|f| f.1) } else { None };
                    p.set(Mode::Jump {
                        from: p.at() + Vec3::Y * 0.2,
                        to: Vec3::new(land.x, 0.0, land.y),
                        len: 0.8 + 0.15 * k as f32,
                        slot,
                    });
                    p.friend += 0.5;
                    if k > 0 {
                        p.idle = Idle::Tag(2, k - 1);
                    }
                }
            }
            FindKind::Nest => {
                for k in 0..3 {
                    let idx = 7 + k;
                    let to = map::nearest_walkable(
                        map::NEST + Vec2::new(0.6 + 0.4 * k as f32, 0.6),
                        Foot::Swimmer,
                    );
                    let p = &mut self.pals[idx];
                    p.set(Mode::Jump {
                        from: p.at(),
                        to: Vec3::new(to.x, 0.0, to.y),
                        len: 0.7 + 0.12 * k as f32,
                        slot: None,
                    });
                    p.idle = Idle::Tag(4, k);
                    p.friend += 0.5;
                }
                // Sunny comes to fetch her ducklings (if she's free).
                let sunny = &mut self.pals[4];
                if matches!(sunny.mode, Mode::Idle) {
                    sunny.idle = Idle::Splash;
                    sunny.target = map::NEST + Vec2::new(2.2, 1.6);
                    sunny.idle_t = 6.0;
                }
            }
            FindKind::Tug => {
                let p = &mut self.pals[0];
                p.rope = false;
                p.friend += 0.6;
                p.cue = Some(Cue::Do(Move::Spin));
            }
        }
        // The animals that came out say hello.
        let hello: Vec<usize> = match kind {
            FindKind::Tree => vec![1],
            FindKind::Burrow => vec![2, 5, 6],
            FindKind::Nest => vec![7, 8, 9],
            FindKind::Tug => vec![0],
        };
        for i in hello {
            self.met(i, by.unwrap_or(0));
        }
    }

    fn met(&mut self, i: usize, slot: usize) {
        if self.pals[i].met {
            return;
        }
        self.pals[i].met = true;
        self.events.push(Ev::Hello(i));
        self.events
            .push(Ev::Hearts(self.pals[i].at() + Vec3::Y * 0.5, slot));
        let who = self.pals[i].who;
        // One hello a family (the babies together).
        let first_of_kind = !self
            .pals
            .iter()
            .enumerate()
            .any(|(j, p)| j != i && p.met && p.who.hello() == who.hello());
        if first_of_kind {
            self.say(who.hello());
        }
    }

    // ---- the animals ---------------------------------------------------------------------

    fn pal_step(&mut self, k: usize, dt: f32) {
        let walkers: Vec<(usize, Vec2, Vec2, f32, f32, f32)> = self
            .walkers
            .iter()
            .map(|w| (w.slot, w.pos, w.fwd(), w.moving, w.speed, w.leaving))
            .collect();
        let lead_pos: Vec<(Vec2, Vec2, f32, bool)> = self
            .pals
            .iter()
            .map(|p| (p.pos, p.facing(), p.y, p.swimming))
            .collect();
        let n_with: Vec<usize> = self
            .walkers
            .iter()
            .map(|w| {
                self.pals
                    .iter()
                    .filter(|p| p.with_slot() == Some(w.slot) && p.attentive())
                    .count()
            })
            .collect();
        let ranks = self.pals_snapshot_ranks();
        let t = self.t;
        let mut events = Vec::new();
        let p = &mut self.pals[k];
        p.mode_t += dt;
        p.cooldown -= dt;
        p.voice_t -= dt;
        p.fx_t -= dt;
        p.feel.beat = 0.0;
        let walker = |slot: usize| walkers.iter().find(|w| w.0 == slot).copied();
        match p.mode {
            Mode::Held => {
                // Babies and the hidden peek about a little.
                p.hopping = false;
            }
            Mode::Idle => {
                let my_idle = p.idle;
                Self::idle_step(p, dt, t, &lead_pos, &mut events);
                // Noticing someone.
                if p.cooldown <= 0.0 && !matches!(my_idle, Idle::Tag(..)) {
                    let nature = if p.friend >= 0.5 {
                        Nature::Curious
                    } else {
                        p.who.nature()
                    };
                    let see = match nature {
                        Nature::Playful => 9.0,
                        Nature::Curious => 7.0,
                        Nature::Shy => 5.5,
                    };
                    let best = walkers
                        .iter()
                        .enumerate()
                        .filter(|(i, w)| w.1.distance(p.pos) < see && n_with[*i] < 2)
                        .min_by(|a, b| a.1.1.distance(p.pos).total_cmp(&b.1.1.distance(p.pos)));
                    if let Some((_, w)) = best {
                        // A friend runs to join the parade.
                        if p.friend >= FOLLOW_AT {
                            p.set(Mode::Follow { slot: w.0 });
                        } else {
                            p.set(Mode::Notice { slot: w.0 });
                            p.cue = Some(match nature {
                                Nature::Playful => Cue::Do(Move::Bow),
                                Nature::Curious => Cue::Do(Move::Peek),
                                Nature::Shy => Cue::Do(Move::Peek),
                            });
                            if p.voice_t <= 0.0 {
                                events.push(Ev::Sound(p.sp.sound(), 0.35));
                                p.voice_t = 3.0;
                            }
                        }
                        if matches!(p.idle, Idle::Nap) {
                            p.cue = Some(Cue::Do(Move::Stretch));
                        }
                        p.feel.bliss = 0.0;
                    }
                }
            }
            Mode::Notice { slot } => {
                p.hopping = false;
                let Some(w) = walker(slot) else {
                    p.set(Mode::Idle);
                    return;
                };
                p.face(w.1 - p.pos, dt, 6.0);
                p.look = Some(Vec3::new(w.1.x, 1.0, w.1.y));
                let shy = p.who.nature() == Nature::Shy && p.friend < 0.5;
                if p.mode_t > 0.7 && (!shy || w.3 < 0.3) {
                    p.set(Mode::Come { slot });
                } else if p.mode_t > 6.0 {
                    p.set(Mode::Idle);
                    p.cooldown = 4.0;
                }
            }
            Mode::Come { slot } => {
                let Some(w) = walker(slot) else {
                    p.set(Mode::Idle);
                    return;
                };
                let spot = Self::front_spot(w.1, w.2, k, slot, &ranks, p.who.foot());
                let d = p.pos.distance(w.1);
                let nature = if p.friend >= 0.5 {
                    Nature::Curious
                } else {
                    p.who.nature()
                };
                let (speed, see) = match nature {
                    Nature::Playful => (2.3, 9.0),
                    Nature::Curious => (1.4, 7.0),
                    Nature::Shy => (0.9, 5.5),
                };
                p.look = Some(Vec3::new(w.1.x, 1.0, w.1.y));
                if d > see * 1.8 || p.mode_t > 14.0 {
                    p.set(Mode::Idle);
                    p.cooldown = 3.0;
                } else if nature == Nature::Shy && (w.3 > 0.3 || (d > 2.0 && p.mode_t % 2.6 < 0.7))
                {
                    // Shy: waits while you move, and stops to look on the way.
                    p.hopping = false;
                    p.face(w.1 - p.pos, dt, 5.0);
                } else if p.go(spot, speed, dt) || p.pos.distance(spot) < 0.3 {
                    p.set(Mode::With { slot });
                    p.cue = Some(if p.who.nature() == Nature::Playful {
                        Cue::Do(Move::Wiggle)
                    } else {
                        Cue::Happy
                    });
                    events.push(Ev::Sound(p.sp.sound(), 0.4));
                }
            }
            Mode::With { slot } => {
                let Some(w) = walker(slot) else {
                    p.set(Mode::Idle);
                    return;
                };
                let spot = Self::front_spot(w.1, w.2, k, slot, &ranks, p.who.foot());
                if p.pos.distance(spot) > 0.18 {
                    p.go(spot, 1.6 + w.4, dt);
                } else {
                    p.hopping = false;
                }
                if !p.hopping {
                    p.face(w.1 - p.pos, dt, 6.0);
                }
                p.look = Some(Vec3::new(w.1.x, 1.0, w.1.y));
                // Walking on: a friend follows, the rest stay and watch.
                if w.5 > 0.5 {
                    if p.friend >= FOLLOW_AT {
                        p.set(Mode::Follow { slot });
                    } else {
                        p.set(Mode::Idle);
                        p.idle = Idle::Sit;
                        p.idle_t = 2.0;
                        p.cooldown = 5.0;
                        p.cue = Some(Cue::Do(Move::Peek));
                    }
                }
            }
            Mode::Follow { slot } => {
                let Some(wi) = self.walkers.iter().position(|w| w.slot == slot) else {
                    p.set(Mode::Idle);
                    p.parade = None;
                    return;
                };
                if p.parade.is_none_or(|(s, _)| s != slot) {
                    let rank = self.pals_parade_next(slot);
                    let p = &mut self.pals[k];
                    p.parade = Some((slot, rank));
                    if rank as usize + 1 >= PARADE {
                        events.push(Ev::Parade(slot));
                    }
                }
                let p = &mut self.pals[k];
                let rank = p.parade.map_or(0, |r| r.1);
                let w = &self.walkers[wi];
                // Beside and a little behind, one side then the other,
                // never in the line between the camera and the player
                // (there, giant cropped heads filled the picture).
                let f = w.fwd();
                let side = if rank % 2 == 0 { 1.0 } else { -1.0 };
                let spot = w.behind(0.7 + 0.55 * rank as f32)
                    + Vec2::new(-f.y, f.x) * side * (1.15 + 0.3 * (rank / 2) as f32);
                let spot = map::nearest_walkable(spot, p.who.foot());
                let far = p.pos.distance(spot);
                let speed = (w.speed * 1.2 + 0.6).max(if far > 3.0 { 2.6 } else { 0.8 });
                if far > 0.25 {
                    p.go(spot, speed, dt);
                } else {
                    p.hopping = false;
                    p.face(w.pos - p.pos, dt, 4.0);
                }
                p.look = Some(w.head());
            }
            Mode::Fetch { slot, phase } => {
                let Some(w) = walker(slot) else {
                    p.set(Mode::Idle);
                    return;
                };
                let Some(bi) = self.balls.iter().position(|b| b.slot == slot) else {
                    p.set(Mode::With { slot });
                    return;
                };
                let ball = self.balls[bi];
                let p = &mut self.pals[k];
                match phase {
                    0 => {
                        p.face(Vec2::new(ball.pos.x, ball.pos.z) - p.pos, dt, 6.0);
                        p.look = Some(ball.pos);
                        if p.mode_t > 0.45 {
                            p.mode = Mode::Fetch { slot, phase: 1 };
                            p.mode_t = 0.0;
                        }
                    }
                    1 => {
                        let to = Vec2::new(ball.pos.x, ball.pos.z);
                        if matches!(ball.state, BallState::Ground)
                            && (p.go(to, 2.8, dt) || p.pos.distance(to) < 0.35)
                        {
                            p.mode = Mode::Fetch { slot, phase: 2 };
                            p.mode_t = 0.0;
                            self.balls[bi].state = BallState::Carried(k);
                            self.pals[k].ball = true;
                        } else if !matches!(ball.state, BallState::Ground) {
                            p.go(to, 2.0, dt);
                        }
                    }
                    _ => {
                        let spot = map::nearest_walkable(w.1 + w.2 * GAP, p.who.foot());
                        p.look = Some(Vec3::new(w.1.x, 1.0, w.1.y));
                        if p.go(spot, 2.4, dt) || p.pos.distance(spot) < 0.3 {
                            p.ball = false;
                            self.balls.remove(bi);
                            let p = &mut self.pals[k];
                            p.set(Mode::With { slot });
                            p.friend += 0.45;
                            let m =
                                p.director
                                    .pick(&[Move::Bow, Move::Wiggle, Move::Hop, Move::Spin]);
                            p.cue = Some(Cue::Do(m));
                            events.push(Ev::Twinkle(p.at() + Vec3::Y * 0.5, slot));
                            events.push(Ev::Sound(p.sp.sound(), 0.45));
                            let i = k;
                            self.events.extend(events.drain(..));
                            self.met(i, slot);
                            return;
                        }
                    }
                }
            }
            Mode::Jump {
                from,
                to,
                len,
                slot,
            } => {
                let u = (p.mode_t / len).min(1.0);
                let flat = from.lerp(to, u);
                let arc =
                    (u * std::f32::consts::PI).sin() * (0.5 + 0.25 * (from.y - to.y).max(0.0));
                p.pos = Vec2::new(flat.x, flat.z);
                p.y = flat.y + arc;
                p.hopping = true;
                p.face(Vec2::new(to.x - from.x, to.z - from.z), dt, 8.0);
                if u >= 1.0 {
                    p.y = 0.0;
                    p.hopping = false;
                    p.cue = Some(Cue::Happy);
                    match slot {
                        Some(s) => p.set(Mode::With { slot: s }),
                        None => {
                            p.set(Mode::Idle);
                            p.idle_t = 0.5;
                        }
                    }
                }
            }
            Mode::Picnic { .. } => {}
        }
        // Swimming: on the water (ducklings), else on the ground (the bridge).
        let p = &mut self.pals[k];
        if !matches!(p.mode, Mode::Jump { .. } | Mode::Held) {
            p.swimming = p.who.foot() == Foot::Swimmer && map::in_pond(p.pos, -0.2);
            let gy = if p.swimming {
                map::WATER_Y - 0.03
            } else {
                map::ground_y(p.pos)
            };
            p.y += (gy - p.y) * (1.0 - (-dt * 8.0).exp());
        }
        if !matches!(
            p.mode,
            Mode::With { .. }
                | Mode::Come { .. }
                | Mode::Notice { .. }
                | Mode::Follow { .. }
                | Mode::Fetch { .. }
        ) {
            p.look = None;
        }
        // Feelings relax when nothing's going on.
        if !matches!(p.mode, Mode::With { .. }) {
            let k1 = 1.0 - (-dt * 2.0).exp();
            let nap = matches!((p.mode, p.idle), (Mode::Idle, Idle::Nap));
            p.feel.bliss += ((if nap { 1.0 } else { 0.0 }) - p.feel.bliss) * k1;
            p.feel.nuzzle -= p.feel.nuzzle * k1;
            p.feel.purr += ((if nap && p.sp == Species::Kitten {
                0.6
            } else {
                0.0
            }) - p.feel.purr)
                * k1;
            let nibble = matches!((p.mode, p.idle), (Mode::Idle, Idle::Nibble));
            p.feel.munch += ((if nibble { 1.0 } else { 0.0 }) - p.feel.munch) * k1;
            let joy = if p.hopping || matches!(p.mode, Mode::Follow { .. } | Mode::Fetch { .. }) {
                0.9
            } else {
                0.5
            };
            p.feel.joy += (joy - p.feel.joy) * k1;
            p.feel.wag += ((if p.hopping { 1.0 } else { 0.0 }) - p.feel.wag) * k1;
        }
        self.events.extend(events);
    }

    /// Where an animal with `slot` stands: in front of them a little to
    /// one side (so the camera behind them sees it past their avatar), any
    /// others on the other side and further out.
    fn front_spot(
        pos: Vec2,
        f: Vec2,
        k: usize,
        slot: usize,
        with: &[(usize, Option<usize>)],
        foot: Foot,
    ) -> Vec2 {
        const SIDES: [f32; 4] = [-0.55, 0.6, -1.3, 1.35];
        let others: Vec<usize> = with
            .iter()
            .filter(|(_, s)| *s == Some(slot))
            .map(|(i, _)| *i)
            .collect();
        let i = others.iter().position(|&i| i == k).unwrap_or(0);
        let side = SIDES[i % SIDES.len()];
        let spot = pos + f * (GAP - 0.1 * side.abs()) + f.perp() * side;
        map::nearest_walkable(spot, foot)
    }

    /// Which animals are in front of whom (With or Come).
    fn pals_snapshot_ranks(&self) -> Vec<(usize, Option<usize>)> {
        self.pals
            .iter()
            .enumerate()
            .map(|(i, p)| {
                (
                    i,
                    match p.mode {
                        Mode::With { slot } | Mode::Come { slot } => Some(slot),
                        _ => None,
                    },
                )
            })
            .collect()
    }

    fn pals_parade_next(&self, slot: usize) -> u32 {
        (0..)
            .find(|r| !self.pals.iter().any(|p| p.parade == Some((slot, *r))))
            .unwrap_or(0)
    }

    fn idle_step(
        p: &mut Pal,
        dt: f32,
        t: f32,
        others: &[(Vec2, Vec2, f32, bool)],
        events: &mut Vec<Ev>,
    ) {
        p.idle_t -= dt;
        match p.idle {
            Idle::Tag(lead, k) => {
                let (lp, lf, _, _) = others[lead];
                let spot = lp - lf * (0.75 + 0.55 * k as f32)
                    + lf.perp() * (0.18 * if k % 2 == 0 { 1.0 } else { -1.0 });
                let spot = map::nearest_walkable(spot, p.who.foot());
                if p.pos.distance(spot) > 0.2 {
                    p.go(spot, 1.6, dt);
                } else {
                    p.hopping = false;
                    p.face(lp - p.pos, dt, 3.0);
                }
                return;
            }
            Idle::Wander | Idle::Splash => {
                let speed = if p.idle == Idle::Splash { 0.55 } else { 0.8 };
                if p.go(p.target, speed, dt) {
                    p.idle_t = p.idle_t.min(0.0);
                }
                if p.idle == Idle::Splash && p.fx_t <= 0.0 {
                    p.fx_t = 2.0 + p.rand() * 1.5;
                    let m = p
                        .director
                        .pick(&[Move::Shake, Move::Chirp, Move::Nod, Move::Fluff]);
                    p.cue = Some(Cue::Do(m));
                    events.push(Ev::Splash(p.at()));
                }
            }
            Idle::Butterflies(i) => {
                let b = butterfly(i, t);
                let to =
                    map::nearest_walkable(Vec2::new(b.x, b.z) - Vec2::new(0.0, 0.4), p.who.foot());
                p.go(to, 1.5, dt);
                p.look = Some(b);
                if p.fx_t <= 0.0 {
                    p.fx_t = 1.4 + p.rand();
                    let m = p
                        .director
                        .pick(&[Move::Swat, Move::Spin, Move::Hop, Move::Bow]);
                    p.cue = Some(if p.sp == Species::Kitten && m == Move::Swat {
                        Cue::Pounce
                    } else {
                        Cue::Do(m)
                    });
                }
            }
            Idle::Play(j) => {
                let (op, _, _, _) = others[j];
                let a = t * 1.6
                    + if p.who == Who::Biscuit {
                        0.0
                    } else {
                        std::f32::consts::PI
                    };
                let to = map::nearest_walkable(op + Vec2::from_angle(a) * 1.1, p.who.foot());
                p.go(to, 1.8, dt);
                if p.fx_t <= 0.0 {
                    p.fx_t = 1.6 + p.rand();
                    let m = p
                        .director
                        .pick(&[Move::Bow, Move::Spin, Move::Hop, Move::Wiggle]);
                    p.cue = Some(Cue::Do(m));
                }
            }
            Idle::Nap => {
                p.hopping = false;
                if p.fx_t <= 0.0 {
                    p.fx_t = 2.4;
                    events.push(Ev::Zzz(p.at() + Vec3::Y * 0.6 * p.scale));
                }
            }
            Idle::Dig => {
                p.hopping = false;
                if p.fx_t <= 0.0 {
                    p.fx_t = 1.1;
                    p.cue = Some(Cue::Do(Move::Bow));
                    events.push(Ev::Dirt(
                        p.at() + (p.facing() * 0.25 * p.scale).extend(0.0).xzy(),
                    ));
                }
            }
            Idle::Nibble => {
                p.hopping = false;
                if p.fx_t <= 0.0 {
                    p.fx_t = 2.2 + p.rand();
                    p.cue = Some(Cue::Do(Move::Nod));
                }
            }
            Idle::Sit => {
                p.hopping = false;
                if p.fx_t <= 0.0 {
                    p.fx_t = 2.0 + p.rand() * 2.0;
                    let m = p
                        .director
                        .pick(&[Move::Peek, Move::Blink, Move::Stretch, Move::Fluff]);
                    p.cue = Some(Cue::Do(m));
                }
            }
        }
        if p.idle_t <= 0.0 {
            Self::next_idle(p, others);
        }
    }

    fn next_idle(p: &mut Pal, others: &[(Vec2, Vec2, f32, bool)]) {
        let r = p.rand();
        let pick = match p.who {
            Who::Biscuit => [Idle::Butterflies(1), Idle::Play(3), Idle::Dig, Idle::Wander]
                [(r * 4.0) as usize % 4],
            Who::Pepper => {
                [Idle::Nap, Idle::Butterflies(3), Idle::Wander, Idle::Sit][(r * 4.0) as usize % 4]
            }
            Who::Clover => [Idle::Dig, Idle::Nibble, Idle::Wander][(r * 3.0) as usize % 3],
            Who::Peanut => {
                [Idle::Nibble, Idle::Play(0), Idle::Wander, Idle::Sit][(r * 4.0) as usize % 4]
            }
            Who::Sunny => Idle::Splash,
            _ => Idle::Wander,
        };
        // (Playing needs the other free nearby; else wander.)
        let pick = match pick {
            Idle::Play(j) if others[j].0.distance(p.pos) > 6.0 => Idle::Wander,
            x => x,
        };
        p.idle = if pick == p.idle && pick != Idle::Splash {
            Idle::Sit
        } else {
            pick
        };
        p.idle_t = match p.idle {
            Idle::Nap => 9.0,
            Idle::Butterflies(_) | Idle::Play(_) => 7.0,
            Idle::Splash => 4.0,
            _ => 4.0 + p.rand() * 2.0,
        };
        let foot = p.who.foot();
        p.target = match p.idle {
            Idle::Splash => {
                let a = p.rand() * std::f32::consts::TAU;
                map::POND_C
                    + Vec2::new(
                        a.cos() * map::POND_R.x * 0.55,
                        a.sin() * map::POND_R.y * 0.55,
                    )
            }
            _ => {
                let a = p.rand() * std::f32::consts::TAU;
                map::nearest_walkable(p.home + Vec2::from_angle(a) * (1.0 + 2.5 * p.rand()), foot)
            }
        };
    }

    // ---- the care --------------------------------------------------------------------------

    /// The care going on: each player's move answered by the animal in
    /// front of them.
    fn care_step(&mut self, dt: f32) {
        for wi in 0..self.walkers.len() {
            let (slot, pos, f, doing, calm) = {
                let w = &self.walkers[wi];
                (w.slot, w.pos, w.fwd(), w.doing, w.calm)
            };
            // The animal in front: the one with them nearest straight ahead,
            // else a follower close by steps forward.
            let mut focus = self
                .pals
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    matches!(p.mode, Mode::With { slot: s } if s == slot)
                        && p.pos.distance(pos) < MEET_R + 0.6
                })
                .min_by(|a, b| {
                    let s = |p: &Pal| (p.pos - pos).normalize_or_zero().dot(f);
                    s(b.1).total_cmp(&s(a.1))
                })
                .map(|(i, _)| i);
            let picnic = matches!(self.phase, Phase::Picnic(_));
            if focus.is_none() && doing.is_some_and(|d| d.active || d.fired) && calm > 0.3 {
                let near = self
                    .pals
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| {
                        (matches!(p.mode, Mode::Follow { slot: s } if s == slot)
                            || (picnic && matches!(p.mode, Mode::Picnic { .. })))
                            && p.pos.distance(pos) < MEET_R + 0.5
                    })
                    .min_by(|a, b| a.1.pos.distance(pos).total_cmp(&b.1.pos.distance(pos)))
                    .map(|(i, _)| i);
                if let Some(i) = near {
                    if !picnic {
                        self.pals[i].set(Mode::With { slot });
                    }
                    focus = Some(i);
                }
            }
            self.walkers[wi].focus = focus;
            let Some(i) = focus else { continue };
            let d = doing.filter(|_| calm > 0.25);
            let care = d.and_then(|d| care_of(d.g));
            // The tug is Biscuit's own game.
            let tugging = d.is_some_and(|d| d.g == Gesture::Towel && d.active) && i == 0;
            let k = 1.0 - (-dt * 5.0).exp();
            if let (Some(d), Some(care)) = (d, care) {
                if care == Care::Fetch {
                    if d.fired && !self.balls.iter().any(|b| b.slot == slot) && !picnic {
                        self.throw(slot, i);
                    }
                    continue;
                }
                let p = &mut self.pals[i];
                let active = d.active;
                let strength = d.strength.clamp(0.0, 1.0);
                let held = if active { strength.max(0.5) } else { 0.0 };
                if active {
                    p.care_t += dt;
                    p.friend += dt * 0.34;
                }
                let bliss = if care.soothing() { held } else { 0.3 * held };
                p.feel.bliss += (bliss - p.feel.bliss) * k;
                p.feel.joy += ((if active { 1.0 } else { 0.5 }) - p.feel.joy) * k * 0.5;
                let nuzzle = if matches!(care, Care::Pet | Care::Cuddle)
                    || (care == Care::Feed && p.feed_t < 0.3)
                {
                    held
                } else {
                    0.0
                };
                p.feel.nuzzle += (nuzzle - p.feel.nuzzle) * k;
                let wag = match care {
                    Care::Pet | Care::Groom => d.vigor.clamp(0.0, 2.0) * held,
                    Care::Tickle | Care::Feather => 1.6 * held.max(0.3),
                    _ => 0.3 * held,
                };
                p.feel.wag += (wag - p.feel.wag) * k;
                let purr = if p.sp == Species::Kitten && care.soothing() {
                    held
                } else {
                    0.0
                };
                p.feel.purr += (purr - p.feel.purr) * k;
                p.feed_t = if active && care == Care::Feed {
                    p.feed_t + dt
                } else {
                    0.0
                };
                p.feel.munch += ((if p.feed_t > 0.3 { 1.0 } else { 0.0 }) - p.feel.munch) * k;
                if d.beat && matches!(care, Care::Pet | Care::Groom | Care::Tickle) {
                    p.feel.beat = 0.4 + 0.5 * strength;
                }
                let busy = matches!(p.cue, Some(Cue::Special));
                if let Some(m) = p
                    .director
                    .update(dt, care, p.sp, d.g, active, d.vigor, d.beat)
                    && !busy
                {
                    p.cue = Some(
                        if care == Care::Feather
                            && p.sp == Species::Kitten
                            && p.care_t as u32 % 2 == 0
                        {
                            Cue::Pounce
                        } else {
                            Cue::Do(m)
                        },
                    );
                    if p.voice_t <= 0.0 && crate::care::voiced(m) {
                        let v = crate::care::voice(p.sp, m);
                        self.events.push(Ev::Sound(v, 0.32));
                        self.pals[i].voice_t = 1.6;
                    }
                }
                let p = &mut self.pals[i];
                if active && p.fx_t <= 0.0 {
                    p.fx_t = 0.45;
                    let at = p.at() + Vec3::Y * 0.55 * p.scale;
                    self.events
                        .push(if matches!(care, Care::Pet | Care::Cuddle | Care::Groom) {
                            Ev::Hearts(at, slot)
                        } else {
                            Ev::Twinkle(at, slot)
                        });
                    if care == Care::Feed && self.pals[i].feed_t > 0.3 {
                        self.events.push(Ev::Sound("munch.wav", 0.35));
                    } else if care == Care::Tickle {
                        self.events.push(Ev::Sound("core:pop", 0.2));
                    } else if self.pals[i].sp == Species::Kitten && care.soothing() {
                        self.events.push(Ev::Sound("purr.wav", 0.3));
                    }
                }
                let p = &self.pals[i];
                let hello = p.care_t >= 0.9 || (care == Care::Cuddle && d.fired);
                if hello && !p.met {
                    self.met(i, slot);
                }
                // A little cheer now and then as it becomes your friend.
                if active
                    && self.pals[i].friend >= FOLLOW_AT
                    && self.pals[i].friend - dt * 0.34 < FOLLOW_AT
                {
                    let p = &mut self.pals[i];
                    p.cue = Some(Cue::Do(p.director.pick(done_moves(care, p.sp))));
                    self.events.push(Ev::Sound("sparkle.wav", 0.35));
                }
            } else {
                let p = &mut self.pals[i];
                p.feel.bliss -= p.feel.bliss * k * 0.6;
                p.feel.nuzzle -= p.feel.nuzzle * k;
                p.feel.purr -= p.feel.purr * k;
                p.feel.munch -= p.feel.munch * k;
                p.feel.wag += (0.6 - p.feel.wag) * k * 0.5;
                p.feed_t = 0.0;
                let _ = p
                    .director
                    .update(dt, Care::Pet, p.sp, Gesture::Pat, false, 0.0, false);
            }
            if tugging {
                let p = &mut self.pals[0];
                p.feel.wag += (2.0 - p.feel.wag) * k;
                p.feel.joy = 1.0;
                if p.fx_t <= 0.0 {
                    p.fx_t = 0.5;
                    p.cue = Some(Cue::Do(Move::Shake));
                    self.events.push(Ev::Sound("yip.wav", 0.3));
                }
            }
        }
    }

    fn throw(&mut self, slot: usize, pal: usize) {
        let Some(w) = self.walker(slot) else { return };
        let from = Vec3::new(w.pos.x, w.y + 1.5, w.pos.y) + (w.fwd() * 0.3).extend(0.0).xzy();
        let mut land = w.pos + w.fwd() * 5.5;
        for _ in 0..8 {
            if map::walkable(land, Foot::Animal) {
                break;
            }
            land = w.pos + (land - w.pos) * 0.8;
        }
        let land = map::nearest_walkable(land, Foot::Animal);
        self.balls.push(Ball {
            slot,
            pos: from,
            state: BallState::Flying {
                from,
                to: Vec3::new(land.x, 0.12, land.y),
                t: 0.0,
            },
        });
        self.events.push(Ev::Sound("toss.wav", 0.5));
        let p = &mut self.pals[pal];
        p.set(Mode::Fetch { slot, phase: 0 });
        p.feel.joy = 1.0;
        let m = p.director.pick(&[Move::Spin, Move::Bow, Move::Wiggle]);
        p.cue = Some(Cue::Do(m));
    }

    fn balls_step(&mut self, dt: f32) {
        for b in &mut self.balls {
            match b.state {
                BallState::Flying { from, to, t } => {
                    let t = t + dt;
                    let u = (t / BALL_FLIGHT).min(1.0);
                    b.pos = from.lerp(to, u) + Vec3::Y * (u * std::f32::consts::PI).sin() * 1.6;
                    b.state = if u >= 1.0 {
                        BallState::Ground
                    } else {
                        BallState::Flying { from, to, t }
                    };
                }
                BallState::Ground => {}
                BallState::Carried(i) => {
                    let p = &self.pals[i];
                    b.pos = p.at()
                        + (p.facing() * 0.2 * p.scale).extend(0.0).xzy()
                        + Vec3::Y * 0.2 * p.scale;
                }
            }
        }
        // A ball nobody fetches (the animal was called away): it fades.
        let pals = &self.pals;
        self.balls.retain(|b| match b.state {
            BallState::Ground | BallState::Flying { .. } => pals
                .iter()
                .any(|p| matches!(p.mode, Mode::Fetch { slot, .. } if slot == b.slot)),
            BallState::Carried(i) => matches!(pals[i].mode, Mode::Fetch { .. }),
        });
    }

    fn goals_step(&mut self, dt: f32) {
        let all = self.pals.iter().all(|p| p.met);
        if all && !self.goals.hello_all {
            self.goals.hello_all = true;
            self.say(ALL_HELLO);
        }
        if self.finds[1].state == FindState::Done {
            self.goals.bunny = true;
        }
        if !self.goals.parade
            && self
                .walkers
                .iter()
                .any(|w| self.parade_len(w.slot) >= PARADE)
        {
            self.goals.parade = true;
            self.say(PARADE_LINE);
            self.events.push(Ev::Sound("chime.wav", 0.45));
        }
        // The meter: friendships and discoveries (it only ever fills).
        let n = self.pals.len() as f32;
        let friends: f32 = self
            .pals
            .iter()
            .map(|p| p.friend.min(1.5) / 1.5)
            .sum::<f32>()
            / n;
        let finds = self
            .finds
            .iter()
            .filter(|f| f.state == FindState::Done)
            .count() as f32
            / self.finds.len() as f32;
        let goals = [self.goals.hello_all, self.goals.bunny, self.goals.parade]
            .iter()
            .filter(|g| **g)
            .count() as f32
            / 3.0;
        let want = (0.6 * friends + 0.25 * finds + 0.15 * goals).min(1.0);
        if want > self.meter {
            self.meter += (want - self.meter) * (1.0 - (-dt * 2.0).exp());
        }
        // A gentle hint now and then when nothing new has happened.
        self.quiet += dt;
        let busy = self
            .events
            .iter()
            .any(|e| matches!(e, Ev::Hello(_) | Ev::Found(_)));
        if busy {
            self.quiet = 0.0;
        }
        if self.quiet > 25.0 {
            let open = [
                self.finds[0].state != FindState::Done,
                self.finds[2].state != FindState::Done,
                self.finds[1].state != FindState::Done,
                !self.goals.hello_all,
            ];
            for k in 0..4 {
                let h = (self.hint + k) % 4;
                if open[h] {
                    self.say(HINTS[h]);
                    self.hint = h + 1;
                    break;
                }
            }
            self.quiet = 0.0;
        }
    }

    // ---- the picnic ------------------------------------------------------------------------

    /// Where everyone sits at the picnic: the animals round the blanket's
    /// far (north-west) side, the babies in front of the grown-ups, all
    /// turned to the players at its east side (and the picnic's camera,
    /// which looks past the players' shoulders at them and the sunset).
    pub fn picnic_seats(n: usize) -> Vec<Vec2> {
        (0..n)
            .map(|i| {
                // The five friends behind, the five babies in front.
                let (row, k) = if i < 5 { (1.0, i) } else { (0.0, i - 5) };
                let a = -2.65 + k as f32 * 0.5 + 0.2 * row;
                map::PICNIC + Vec2::from_angle(a) * (0.85 + 0.95 * row)
            })
            .collect()
    }

    /// Where the animals at the picnic look: the players' side.
    pub fn picnic_focus() -> Vec2 {
        map::PICNIC + Vec2::new(1.3, 0.8)
    }

    pub fn picnic_people(n: usize) -> Vec<Vec2> {
        match n {
            1 => vec![map::PICNIC + Vec2::new(1.95, 0.45)],
            _ => (0..n)
                .map(|i| map::PICNIC + Vec2::new(2.0 - 0.3 * i as f32, -0.25 + 1.4 * i as f32))
                .collect(),
        }
    }

    fn start_picnic(&mut self) {
        self.phase = Phase::Picnic(0.0);
        self.events.push(Ev::Picnic);
        self.say(PICNIC_LINE);
        self.balls.clear();
        let people = Self::picnic_people(self.walkers.len());
        for (w, at) in self.walkers.iter_mut().zip(people) {
            w.pos = at;
            w.y = 0.0;
            // Facing the animals across the blanket (west).
            w.heading = -std::f32::consts::FRAC_PI_2 - 0.15;
            w.speed = 0.0;
            w.moving = 0.0;
            w.trail = vec![at];
        }
        let seats = Self::picnic_seats(self.pals.len());
        for (p, seat) in self.pals.iter_mut().zip(seats) {
            p.rope = false;
            p.ball = false;
            p.parade = None;
            p.cue = Some(Cue::Happy);
            // Far away (or still hiding): they come from just beyond.
            if p.pos.distance(seat) > 6.0 || matches!(p.mode, Mode::Held | Mode::Jump { .. }) {
                let from = map::nearest_walkable(
                    seat + (seat - map::PICNIC).normalize_or_zero() * 2.5,
                    Foot::Animal,
                );
                p.pos = from;
                p.y = 0.0;
            }
            p.set(Mode::Picnic { seat });
            p.met = true;
            p.swimming = false;
        }
    }

    fn picnic_pal(&mut self, k: usize, t: f32, dt: f32) {
        let centre = Self::picnic_focus();
        let p = &mut self.pals[k];
        let Mode::Picnic { seat } = p.mode else {
            return;
        };
        p.mode_t += dt;
        p.fx_t -= dt;
        p.feel.beat = 0.0;
        // They come in one after another.
        if p.mode_t > 0.25 * k as f32 && p.pos.distance(seat) > 0.12 {
            p.go(seat, 1.4, dt);
        } else {
            p.hopping = false;
            p.face(centre - p.pos, dt, 4.0);
        }
        p.y += (0.0 - p.y) * (1.0 - (-dt * 8.0).exp());
        p.look = Some(Vec3::new(centre.x, 1.0, centre.y));
        let k1 = 1.0 - (-dt * 2.0).exp();
        p.feel.joy += (1.0 - p.feel.joy) * k1;
        p.feel.wag += (1.0 - p.feel.wag) * k1;
        p.feel.bliss += (0.35 - p.feel.bliss) * k1;
        // Now and then one does a happy hop.
        if t > 2.0 && p.fx_t <= 0.0 && !p.hopping {
            p.fx_t = 3.0 + p.rand() * 3.0;
            let m = p.director.pick(&[
                Move::Hop,
                Move::Wiggle,
                Move::Nuzzle,
                Move::Blink,
                Move::Chirp,
                Move::Spin,
            ]);
            p.cue = Some(if p.rand() < 0.2 {
                Cue::Special
            } else {
                Cue::Do(m)
            });
        }
    }

    // ---- the autopilot (desktop autoplay and the tests) ----------------------------------

    /// What the bot in `slot` does now: it walks to whatever it hasn't met
    /// or found yet (the other bot takes something else), helps at each
    /// discovery with its move, and cares for each animal until it's a
    /// friend.
    pub fn autopilot(&mut self, slot: usize, dt: f32) -> Intent {
        let Some(wi) = self.walker_index(slot) else {
            return Intent::default();
        };
        self.walkers[wi].bot.t += dt;
        self.walkers[wi].bot.fire_t += dt;
        let (bt, fire_t, heading, pos, focus) = {
            let w = &self.walkers[wi];
            (w.bot.t, w.bot.fire_t, w.heading, w.pos, w.focus)
        };
        if matches!(self.phase, Phase::Picnic(_)) {
            let d = if (bt % 6.0) < 2.5 {
                Some(Doing::hold(Gesture::Pat))
            } else {
                None
            };
            return Intent {
                march: false,
                pace: 1.0,
                turn: 0.0,
                doing: d,
            };
        }
        // 1. A discovery right here: its move.
        if let Some((kind, _)) = self.prompt(slot) {
            let g = kind.gesture();
            let doing = if kind == FindKind::Nest {
                let fire = fire_t > 1.3;
                if fire {
                    self.walkers[wi].bot.fire_t = 0.0;
                }
                Doing {
                    g,
                    active: fire,
                    fired: fire,
                    strength: 0.9,
                    vigor: 1.0,
                    beat: false,
                }
            } else {
                Doing::hold(g)
            };
            // Face it first.
            let (at, _, _) = kind.place();
            let turn = if kind == FindKind::Tug {
                0.0
            } else {
                steer(heading, at - pos)
            };
            return Intent {
                march: false,
                pace: 1.0,
                turn: if turn.abs() > 0.3 { turn } else { 0.0 },
                doing: Some(doing),
            };
        }
        // 2. An animal with them that isn't a friend yet: care for it.
        if let Some(i) = focus
            && (self.pals[i].friend < FOLLOW_AT + 0.15 || !self.pals[i].met)
        {
            if self.balls.iter().any(|b| b.slot == slot) {
                return Intent::default();
            }
            const SEQ: [(Gesture, f32); 6] = [
                (Gesture::Pat, 2.0),
                (Gesture::Offer, 1.8),
                (Gesture::Throw, 0.5),
                (Gesture::Hug, 1.4),
                (Gesture::Wiggle, 1.6),
                (Gesture::Tickle, 1.6),
            ];
            let total: f32 = SEQ.iter().map(|s| s.1).sum();
            let mut u = (bt + slot as f32 * 1.3) % total;
            let mut pick = SEQ[0];
            for s in SEQ {
                if u < s.1 {
                    pick = s;
                    break;
                }
                u -= s.1;
            }
            let doing = if pick.0 == Gesture::Throw {
                let fire = fire_t > 6.0;
                if fire {
                    self.walkers[wi].bot.fire_t = 0.0;
                }
                Some(Doing {
                    g: Gesture::Throw,
                    active: fire,
                    fired: fire,
                    strength: 1.0,
                    vigor: 1.0,
                    beat: false,
                })
            } else {
                Some(Doing {
                    beat: (bt * 2.0).fract() < dt * 2.0,
                    ..Doing::hold(pick.0)
                })
            };
            return Intent {
                march: false,
                pace: 1.0,
                turn: 0.0,
                doing,
            };
        }
        // 3. Somewhere to go.
        let other: Vec<Target> = self
            .walkers
            .iter()
            .filter(|o| o.slot != slot)
            .filter_map(|o| o.bot.claim)
            .collect();
        let target = self.next_target(slot, &other);
        self.walkers[wi].bot.claim = target;
        let w = &self.walkers[wi];
        let (goal, stop) = match target {
            Some(Target::Pal(i)) => (self.pals[i].pos, 1.9),
            Some(Target::Find(fi)) => match self.finds[fi].kind {
                FindKind::Tree => (map::KITTEN_TREE + Vec2::new(2.4, -0.6), 0.6),
                FindKind::Burrow => (map::BURROW + Vec2::new(-0.6, 2.3), 0.6),
                FindKind::Nest => (map::NEST + Vec2::new(1.8, -1.6), 0.6),
                FindKind::Tug => (self.pals[0].pos, 1.9),
            },
            Some(Target::Place(p)) => (p, 1.0),
            None => (map::PICNIC, 1.5),
        };
        // Waiting for an animal on its way over (stand still for the shy).
        let coming = self.pals.iter().any(
            |p| matches!(p.mode, Mode::Come { slot: s } | Mode::Notice { slot: s } if s == slot),
        );
        let dist = w.pos.distance(goal);
        if coming && dist < 6.0 {
            return Intent {
                march: false,
                pace: 1.0,
                turn: steer(w.heading, goal - w.pos) * 0.6,
                doing: None,
            };
        }
        if dist < stop {
            return Intent {
                march: false,
                pace: 1.0,
                turn: steer(w.heading, goal - w.pos),
                doing: None,
            };
        }
        let next = map::next_on_way(w.pos, goal);
        let turn = steer(w.heading, next - w.pos);
        let facing = (next - w.pos).normalize_or_zero().dot(w.fwd());
        Intent {
            march: facing > 0.2,
            pace: 1.0,
            turn,
            doing: None,
        }
    }

    fn next_target(&self, slot: usize, taken: &[Target]) -> Option<Target> {
        let w = self.walker(slot)?;
        let mut options: Vec<(Target, Vec2)> = Vec::new();
        for (fi, f) in self.finds.iter().enumerate() {
            if f.state == FindState::Done {
                continue;
            }
            let at = match f.kind {
                FindKind::Tug => self.pals[0].pos,
                k => k.place().0,
            };
            options.push((Target::Find(fi), at));
        }
        for (i, p) in self.pals.iter().enumerate() {
            let free = !matches!(p.mode, Mode::Held | Mode::Jump { .. })
                && p.with_slot().is_none_or(|s| s == slot);
            if free && (!p.met || (p.friend < FOLLOW_AT && !p.baby())) && i != 0 {
                options.push((Target::Pal(i), p.pos));
            }
        }
        // Not everything at once: the parade too.
        if options.is_empty() && self.parade_len(slot) < PARADE {
            if let Some((i, p)) = self
                .pals
                .iter()
                .enumerate()
                .filter(|(_, p)| p.with_slot().is_none() && !matches!(p.mode, Mode::Held))
                .min_by(|a, b| a.1.pos.distance(w.pos).total_cmp(&b.1.pos.distance(w.pos)))
            {
                options.push((Target::Pal(i), p.pos));
            }
        }
        if options.is_empty() {
            // A stroll round the gardens with the parade.
            let loop_pts = [map::WAYS[2], map::WAYS[4], map::WAYS[1], map::WAYS[13]];
            let k = ((self.t / 14.0) as usize + slot) % loop_pts.len();
            return Some(Target::Place(loop_pts[k]));
        }
        let free: Vec<&(Target, Vec2)> = options.iter().filter(|o| !taken.contains(&o.0)).collect();
        let pool: Vec<&(Target, Vec2)> = if free.is_empty() {
            options.iter().collect()
        } else {
            free
        };
        // Keep the current target while it's still wanted (no dithering).
        if let Some(c) = w.bot.claim
            && pool.iter().any(|o| o.0 == c)
        {
            return Some(c);
        }
        pool.into_iter()
            .min_by(|a, b| a.1.distance(w.pos).total_cmp(&b.1.distance(w.pos)))
            .map(|o| o.0)
    }
}

impl Pal {
    pub fn baby(&self) -> bool {
        self.who.baby()
    }
}

/// The turn that steers from `heading` towards `dir` (-1..1).
pub fn steer(heading: f32, dir: Vec2) -> f32 {
    if dir.length_squared() < 1e-6 {
        return 0.0;
    }
    let want = dir.x.atan2(-dir.y);
    let mut d = want - heading;
    while d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    while d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    (d * 1.6).clamp(-1.0, 1.0)
}

trait Xzy {
    fn xzy(self) -> Vec3;
}

impl Xzy for Vec3 {
    /// (x, y, z) from a ground point extended with 0: (x, 0, y).
    fn xzy(self) -> Vec3 {
        Vec3::new(self.x, self.z, self.y)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Plays the paradise with bots in `slots` for `secs` at 30 fps.
    pub fn play(slots: &[usize], secs: f32) -> Sim {
        let mut s = Sim::new(slots);
        let dt = 1.0 / 30.0;
        while s.t < secs {
            let intents: Vec<(usize, Intent)> =
                slots.iter().map(|&k| (k, s.autopilot(k, dt))).collect();
            s.step(dt, &intents);
            s.events.clear();
        }
        s
    }

    #[test]
    fn the_autopilot_meets_every_animal_and_finishes_alone_and_together() {
        for slots in [vec![0usize], vec![0, 1], vec![1]] {
            let mut s = Sim::new(&slots);
            let dt = 1.0 / 30.0;
            let mut all_met_at = None;
            let mut picnic_at = None;
            while !s.finished() && s.t < 400.0 {
                let intents: Vec<(usize, Intent)> =
                    slots.iter().map(|&k| (k, s.autopilot(k, dt))).collect();
                s.step(dt, &intents);
                if all_met_at.is_none() && s.pals.iter().all(|p| p.met) {
                    all_met_at = Some(s.t);
                }
                if picnic_at.is_none() && matches!(s.phase, Phase::Picnic(_)) {
                    picnic_at = Some(s.t);
                }
                s.events.clear();
            }
            let met = all_met_at.unwrap_or_else(|| {
                panic!(
                    "{slots:?}: not everyone met: {:?}",
                    s.pals
                        .iter()
                        .filter(|p| !p.met)
                        .map(|p| p.who)
                        .collect::<Vec<_>>()
                )
            });
            assert!(
                met < EXPLORE_SECS,
                "{slots:?}: everyone met only at {met:.0} s"
            );
            assert!(
                s.finds.iter().all(|f| f.state == FindState::Done),
                "{slots:?}: {:?}",
                s.finds
                    .iter()
                    .map(|f| (f.kind, f.state))
                    .collect::<Vec<_>>()
            );
            assert!(
                s.goals.hello_all && s.goals.bunny && s.goals.parade,
                "{slots:?}: {:?}",
                s.goals
            );
            assert!(s.finished(), "{slots:?}: never finished");
            assert!((EXPLORE_SECS - 0.1..EXPLORE_SECS + 0.1).contains(&picnic_at.unwrap()));
            eprintln!(
                "{slots:?}: everyone met at {met:.0} s, the picnic at {:.0} s",
                picnic_at.unwrap()
            );
        }
    }

    #[test]
    fn it_takes_about_three_minutes() {
        // The countdown (3.4 s), the exploring, then the gathering to the
        // end choice: about three minutes, whatever the players do.
        let total = 3.4 + EXPLORE_SECS + GATHER_SECS;
        assert!((160.0..=200.0).contains(&total), "{total}");
        // Standing still the whole time: the picnic still comes.
        let mut s = Sim::new(&[0]);
        let dt = 1.0 / 30.0;
        while !s.finished() && s.t < 400.0 {
            s.step(dt, &[(0, Intent::default())]);
            s.events.clear();
        }
        assert!((s.t - (EXPLORE_SECS + GATHER_SECS)).abs() < 0.1, "{}", s.t);
        assert!(s.pals.iter().all(|p| matches!(p.mode, Mode::Picnic { .. })));
        assert!(
            (s.meter - 1.0).abs() < 1e-3,
            "the meter fills at the picnic"
        );
    }

    #[test]
    fn the_meter_only_fills() {
        let mut s = Sim::new(&[0]);
        let dt = 1.0 / 30.0;
        let mut last = 0.0;
        while s.t < 120.0 {
            let i = s.autopilot(0, dt);
            s.step(dt, &[(0, i)]);
            s.events.clear();
            assert!(s.meter >= last - 1e-6);
            last = s.meter;
        }
        assert!(last > 0.3, "{last}");
    }

    #[test]
    fn marching_walks_and_a_turn_steers_and_still_waits() {
        let mut s = Sim::new(&[0]);
        let start = s.walkers[0].pos;
        let dt = 1.0 / 30.0;
        for _ in 0..90 {
            s.step(
                dt,
                &[(
                    0,
                    Intent {
                        march: true,
                        pace: 1.0,
                        turn: 0.0,
                        doing: None,
                    },
                )],
            );
        }
        let w = &s.walkers[0];
        assert!(
            w.pos.y < start.y - 3.5 && (w.pos.x - start.x).abs() < 0.1,
            "walked north: {:?}",
            w.pos
        );
        let p = w.pos;
        for _ in 0..60 {
            s.step(dt, &[(0, Intent::default())]);
        }
        assert!(
            s.walkers[0].pos.distance(p) < 0.6,
            "standing still, it stops"
        );
        let h = s.walkers[0].heading;
        for _ in 0..30 {
            s.step(
                dt,
                &[(
                    0,
                    Intent {
                        march: true,
                        pace: 1.0,
                        turn: 1.0,
                        doing: None,
                    },
                )],
            );
        }
        assert!(
            s.walkers[0].heading > h + 0.5,
            "a turn to the right steers right"
        );
    }

    /// Puts a player in front of `pal` and lets it come over.
    fn meet(s: &mut Sim, pal: usize) {
        let to = s.pals[pal].pos + Vec2::new(0.0, 2.2);
        s.walkers[0].pos = map::nearest_walkable(to, Foot::Person);
        s.walkers[0].heading = steer(0.0, s.pals[pal].pos - s.walkers[0].pos) / 1.6;
        let dt = 1.0 / 30.0;
        for _ in 0..150 {
            s.step(dt, &[(0, Intent::default())]);
            s.events.clear();
            if matches!(s.pals[pal].mode, Mode::With { .. }) {
                break;
            }
        }
        assert!(
            matches!(s.pals[pal].mode, Mode::With { slot: 0 }),
            "{:?} came over: {:?}",
            s.pals[pal].who,
            s.pals[pal].mode
        );
    }

    #[test]
    fn each_care_move_is_answered_and_counts_as_hello() {
        for g in [
            Gesture::Pat,
            Gesture::Stroke,
            Gesture::Offer,
            Gesture::Wiggle,
            Gesture::Hug,
            Gesture::Tickle,
        ] {
            let mut s = Sim::new(&[0]);
            meet(&mut s, 3);
            let dt = 1.0 / 30.0;
            let mut cues = 0;
            for k in 0..60 {
                s.step(
                    dt,
                    &[(
                        0,
                        Intent {
                            doing: Some(Doing {
                                beat: k % 10 == 0,
                                ..Doing::hold(g)
                            }),
                            ..Intent::default()
                        },
                    )],
                );
                cues += s.pals[3].cue.take().is_some() as u32;
                s.events.clear();
            }
            assert!(s.pals[3].met, "{g:?}: hello");
            assert!(cues >= 1, "{g:?}: Peanut answered");
            assert!(s.pals[3].friend > 0.5, "{g:?}");
        }
        // A throw: the ball flies and Peanut fetches it back.
        let mut s = Sim::new(&[0]);
        meet(&mut s, 3);
        let dt = 1.0 / 30.0;
        s.step(
            dt,
            &[(
                0,
                Intent {
                    doing: Some(Doing {
                        g: Gesture::Throw,
                        active: true,
                        fired: true,
                        strength: 1.0,
                        vigor: 1.0,
                        beat: false,
                    }),
                    ..Intent::default()
                },
            )],
        );
        assert!(matches!(s.pals[3].mode, Mode::Fetch { .. }) && s.balls.len() == 1);
        for _ in 0..300 {
            s.step(dt, &[(0, Intent::default())]);
        }
        assert!(
            matches!(s.pals[3].mode, Mode::With { slot: 0 }) && s.balls.is_empty() && s.pals[3].met
        );
    }

    #[test]
    fn each_discovery_wants_its_own_move_then_helps_itself() {
        let dt = 1.0 / 30.0;
        for (kind, stand) in [
            (FindKind::Tree, map::KITTEN_TREE + Vec2::new(2.4, -0.6)),
            (FindKind::Burrow, map::BURROW + Vec2::new(-0.6, 2.3)),
            (FindKind::Nest, map::NEST + Vec2::new(1.8, -1.6)),
        ] {
            // Its own move does it quickly; another move doesn't.
            let mut s = Sim::new(&[0]);
            s.walkers[0].pos = stand;
            let wrong = if kind == FindKind::Tree {
                Gesture::Offer
            } else {
                Gesture::ArmsUp
            };
            for _ in 0..90 {
                s.step(
                    dt,
                    &[(
                        0,
                        Intent {
                            doing: Some(Doing::hold(wrong)),
                            ..Intent::default()
                        },
                    )],
                );
            }
            let fi = kind as usize;
            assert_eq!(s.finds[fi].state, FindState::Shown, "{kind:?}");
            assert!(s.finds[fi].progress < 0.3, "{kind:?}: the wrong move");
            let g = kind.gesture();
            for k in 0..120 {
                let fire = k % 40 == 0;
                let d = if g == Gesture::Scoop {
                    Doing {
                        g,
                        active: fire,
                        fired: fire,
                        strength: 1.0,
                        vigor: 1.0,
                        beat: false,
                    }
                } else {
                    Doing::hold(g)
                };
                s.step(
                    dt,
                    &[(
                        0,
                        Intent {
                            doing: Some(d),
                            ..Intent::default()
                        },
                    )],
                );
            }
            assert_eq!(s.finds[fi].state, FindState::Done, "{kind:?}");
            // Standing by it doing nothing: it helps itself.
            let mut s = Sim::new(&[0]);
            s.walkers[0].pos = stand;
            for _ in 0..(30.0 * (HELP_SECS + 12.0)) as usize {
                s.step(dt, &[(0, Intent::default())]);
            }
            assert_eq!(s.finds[fi].state, FindState::Done, "{kind:?} helps itself");
        }
    }

    #[test]
    fn biscuit_wants_to_play_tug() {
        let mut s = Sim::new(&[0]);
        meet(&mut s, 0);
        let dt = 1.0 / 30.0;
        s.step(dt, &[(0, Intent::default())]);
        assert_eq!(s.finds[3].state, FindState::Shown);
        assert!(s.pals[0].rope);
        assert!(s.listen(0).contains(&Gesture::Towel));
        for _ in 0..120 {
            s.step(
                dt,
                &[(
                    0,
                    Intent {
                        doing: Some(Doing::hold(Gesture::Towel)),
                        ..Intent::default()
                    },
                )],
            );
        }
        assert_eq!(s.finds[3].state, FindState::Done);
        assert!(!s.pals[0].rope && s.pals[0].met);
    }

    #[test]
    fn a_friend_follows_in_a_parade() {
        let mut s = Sim::new(&[0]);
        let dt = 1.0 / 30.0;
        meet(&mut s, 3);
        for _ in 0..120 {
            s.step(
                dt,
                &[(
                    0,
                    Intent {
                        doing: Some(Doing::hold(Gesture::Pat)),
                        ..Intent::default()
                    },
                )],
            );
        }
        assert!(s.pals[3].friend >= FOLLOW_AT);
        for _ in 0..150 {
            s.step(
                dt,
                &[(
                    0,
                    Intent {
                        march: true,
                        pace: 1.0,
                        turn: 0.2,
                        doing: None,
                    },
                )],
            );
        }
        assert!(
            matches!(s.pals[3].mode, Mode::Follow { slot: 0 }),
            "{:?}",
            s.pals[3].mode
        );
        assert!(s.pals[3].pos.distance(s.walkers[0].pos) < 4.0);
    }

    #[test]
    fn shy_animals_come_only_while_you_stand_still() {
        let mut s = Sim::new(&[0]);
        let dt = 1.0 / 30.0;
        // Clover out of her burrow, met by nobody yet.
        s.pals[2].mode = Mode::Idle;
        s.pals[2].y = 0.0;
        s.pals[2].pos = Vec2::new(-4.0, 6.0);
        s.pals[2].home = s.pals[2].pos;
        s.walkers[0].pos = Vec2::new(-4.0, 9.5);
        // Marching on the spot facing a hedge... walking about: she waits.
        for _ in 0..90 {
            s.step(
                dt,
                &[(
                    0,
                    Intent {
                        march: true,
                        pace: 1.0,
                        turn: 1.0,
                        doing: None,
                    },
                )],
            );
            s.walkers[0].pos = Vec2::new(-4.0, 9.5);
        }
        assert!(!matches!(s.pals[2].mode, Mode::With { .. }));
        for _ in 0..300 {
            s.step(dt, &[(0, Intent::default())]);
        }
        assert!(
            matches!(s.pals[2].mode, Mode::With { slot: 0 }),
            "{:?}",
            s.pals[2].mode
        );
    }

    #[test]
    fn the_players_leaving_lets_their_parade_go() {
        let mut s = play(&[0, 1], 100.0);
        s.set_slots(&[0]);
        assert!(s.pals.iter().all(|p| p.with_slot() != Some(1)));
        assert_eq!(s.walkers.len(), 1);
        s.set_slots(&[0, 1]);
        assert_eq!(s.walkers.len(), 2);
    }

    #[test]
    fn every_spoken_line_is_listed() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/say-lines.txt");
        let lines = all_spoken();
        let mut want = String::from(
            "# Pet Pals' spoken lines (paradise::sim::all_spoken), for DadTainment's tools/tts.\n",
        );
        for l in &lines {
            want.push_str(&if bright(l) {
                format!("bright|{l}\n")
            } else {
                format!("{l}\n")
            });
        }
        if std::env::var("SAY_LINES").is_ok() {
            std::fs::write(path, &want).unwrap();
        }
        let have = std::fs::read_to_string(path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert_eq!(
            have, want,
            "say-lines.txt is out of date: SAY_LINES=1 cargo test -p pet-pals every_spoken_line_is_listed"
        );
    }

    /// Every spoken line has its pre-rendered clip (DadTainment's tools/tts:
    /// say-lines.txt assets), so the phone's own text-to-speech never reads one.
    #[test]
    fn every_spoken_line_has_a_clip() {
        use dadtainment_sdk::{Voice, speech::clip_name};
        for l in all_spoken() {
            let name = clip_name(
                l,
                if bright(l) {
                    Voice::Bright
                } else {
                    Voice::Guide
                },
            );
            let path = format!("{}/assets/{name}", env!("CARGO_MANIFEST_DIR"));
            assert!(
                std::path::Path::new(&path).exists(),
                "no clip for {l:?} ({name}): cargo run --release --manifest-path <dadtainment>/tools/tts/Cargo.toml -- say-lines.txt assets"
            );
        }
    }
}
