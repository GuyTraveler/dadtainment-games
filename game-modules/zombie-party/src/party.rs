//! The party's rules: the sleepy zombies who shuffle up to the players,
//! what each one wants, and waking them up.
//!
//! The players stand in place, each in their own lane (alone: the middle;
//! two: Red on the left, Blue on the right). Zombies come to each lane one
//! at a time: one asks (it stands in front of the player with a thought
//! bubble saying what it wants), the next waits a little behind. Doing
//! what it wants wakes it up: its colour warms, it celebrates, and it goes
//! to dance at the back. A zombie nobody reaches wanders off happy after a
//! while; nothing is ever missed or failed.
//!
//! Each street spot (the square, the bakery street, the park bandstand)
//! has a plan of requests per lane, a little over half a minute of them.
//! Then the band leader (a tuba player without a tuba) comes to the
//! middle and wants everyone's double high five together: he wakes up, his
//! tuba appears, every zombie still sleeping there wakes with him, and the
//! spot is a full block party. The game then glides to the next spot.
//!
//! The count is the zombies woken up together, all players' alike.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::Vec3;

use crate::creature::Creature;
use crate::gesture::{Move, Reader, Side};

/// At most two players (the house rule: every game but Popcorn Party is two at most).
pub const MAX_LANES: usize = 2;
/// The street spots, before the rooftop.
pub const SPOTS: usize = 3;
/// Characters, reused: the queues, the dancers, the sleepers, the conga.
/// (The fiesta: room for everyone a round can wake, so the parade is as
/// big as the round; the queue uses the first QUEUE_POOL.)
pub const POOL: usize = 32;
const QUEUE_POOL: usize = 16;
/// Two players' lanes are this far either side of the middle (m).
pub const LANE_X: f32 = 2.0;
/// Where a zombie asks: this far in front of its player (m).
pub const ASK_DIST: f32 = 2.4;
const ASK_OUT: f32 = 0.35;
/// The next one waits here: further on, a little outside the lane.
const QUEUE_DIST: f32 = 3.7;
const QUEUE_OUT: f32 = 0.9;
/// New zombies come out of the fog from this far; a spot's first ones are
/// already near when it begins (they came during the glide).
const ENTRY_DIST: f32 = 9.0;
const NEAR_DIST: f32 = 4.4;
/// The band leader steps in from behind the dancers.
const LEADER_DIST: f32 = 7.0;
/// The comic shuffle (m/s), and the step up from the queue.
pub const SHUFFLE: f32 = 1.05;
const STEP_UP: f32 = 1.25;
/// A zombie waits this long for its move, then wanders off happy (s).
pub const PATIENCE: f32 = 12.0;
/// After this long the guide leads more (the prompt repeats, the spark
/// grows).
pub const GUIDE_MORE: f32 = 6.0;
/// A dance-off: this long copying the move wakes it; any dancing fills
/// it at DANCE_ANY of the rate, and stopping lets it fall back slowly.
pub const DANCE_SECS: f32 = 3.0;
/// Holding still this long answers a freeze.
pub const FREEZE_SECS: f32 = 1.5;
const DANCE_ANY: f32 = 0.55;
const DANCE_FALL: f32 = 0.08;
/// A conga: turned towards the line by this much (Turning's -1..1), held
/// this long.
pub const CONGA_TURN: f32 = 0.35;
pub const CONGA_HOLD: f32 = 0.6;
/// The conga line (leader and two followers) is this long (zombies).
pub const CONGA_LEN: usize = 3;
/// A woken zombie celebrates on the spot this long, then goes to dance.
pub const CELEBRATE: f32 = 1.3;
/// No new zombie sets off after this long at a spot, and the band leader
/// comes once the lanes are clear (or at SPOT_CAP).
const LAST_CALL: f32 = 24.0;
const SPOT_CAP: f32 = 30.0;
/// The leader waits this long for everyone, and once one player has
/// done it, this long for the other; then he wakes up anyway.
pub const LEADER_PATIENCE: f32 = 14.0;
const LEADER_LENIENT: f32 = 5.0;
/// After the leader wakes, the party plays this long before the glide.
pub const DONE_SECS: f32 = 3.6;
/// Sleepy zombies standing about at a spot when it begins.
const SLEEPERS: usize = 3;
/// A popped hat flies to the player's hands this long before it can be
/// caught (s).
pub const HAT_FLIGHT: f32 = 1.3;
/// A freeze: the music plays this long, then stops (s); stillness counts
/// from then.
pub const FREEZE_CUE: f32 = 1.8;
/// The ghosts' hiding places at a spot: behind the topiary on each side
/// (from the spot's middle; m). The topiaries stand a little nearer; the
/// hiding place is a little further out than the topiary, on the
/// camera's line of sight past it (the camera stands 5-5.6 m behind the
/// spot's middle), so the topiary covers the ghost on screen. The ghosts
/// behind the first carry on out along that line (`HIDE_STEP`).
pub const HIDE: (f32, f32) = (5.3, -4.25);
pub const HIDE_HEDGE: (f32, f32) = (4.7, -3.2);
/// Each ghost further back in the hiding line: this far out, this far back.
pub const HIDE_STEP: (f32, f32) = (0.26, 0.45);
/// The tomb wall's poses for "strike the wall's pose", in order: the
/// glyph tiles light them one by one and the players repeat them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    /// Arms out wide, held.
    Wide,
    /// Both hands forward (the double high five's).
    Front,
}
pub const GLYPHS: [Glyph; 3] = [Glyph::Wide, Glyph::Front, Glyph::Wide];

impl Glyph {
    /// The glyph to strike at a sequence's progress (`meter` 0..1).
    pub fn at(meter: f32) -> (usize, Glyph) {
        let k = ((meter * GLYPHS.len() as f32 + 0.01) as usize).min(GLYPHS.len() - 1);
        (k, GLYPHS[k])
    }
}

/// What a zombie wants.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    High(Side),
    Double,
    Low(Side),
    Hug,
    Dance(Move),
    /// A conga line coming from that side: turn to face it.
    Conga(Side),
    /// The band leader: everyone's double high five together.
    Together,
    /// Stomps (a few, to the beat): the Day of the Dead's zapateado.
    Stomp,
    /// A clap (the monsters' bats).
    Clap,
    /// Freeze! Hold still while the music stops (the monsters).
    Freeze,
    /// Twist one way then the other, again (unwinding a mummy).
    Twist,
    /// Both hands forward, then pull down (a mummy's bandage).
    Pull,
    /// The tomb wall's poses in turn (arms out wide, both hands forward,
    /// arms out wide), as its glyph tiles light them.
    Wide,
    /// Catch the hat a zombie popped: hands cupped together in front.
    Catch,
}

impl Want {
    /// The same move on the other side (a mirrored plan).
    pub fn mirrored(self) -> Want {
        match self {
            Want::High(s) => Want::High(s.other()),
            Want::Low(s) => Want::Low(s.other()),
            Want::Conga(s) => Want::Conga(s.other()),
            w => w,
        }
    }

    /// What it is called in the prompt and the bubble.
    #[allow(dead_code)]
    pub fn name(self) -> &'static str {
        match self {
            Want::High(_) => "High five!",
            Want::Double => "Double high five!",
            Want::Low(_) => "Low five!",
            Want::Hug => "Big hug!",
            Want::Dance(Move::Wiggle) => "Wiggle your arms!",
            Want::Dance(Move::Hips) => "Shake your hips!",
            Want::Dance(Move::Chicken) => "Chicken wings!",
            Want::Conga(_) => "Conga line!",
            Want::Together => "Together: double high five!",
            Want::Stomp => "Stomp to the beat!",
            Want::Clap => "Clap!",
            Want::Freeze => "Freeze!",
            Want::Twist => "Twist and turn!",
            Want::Pull => "Pull!",
            Want::Wide => "Strike the poses!",
            Want::Catch => "Catch the hat!",
        }
    }

    /// The move this counts as, for each player's favourite (the end).
    pub fn kind(self) -> usize {
        match self {
            Want::High(_) | Want::Low(_) => 0,
            Want::Double | Want::Together => 1,
            Want::Hug => 2,
            Want::Dance(_) => 3,
            Want::Conga(_) => 4,
            Want::Stomp => 5,
            Want::Clap => 6,
            Want::Freeze => 7,
            Want::Twist => 8,
            Want::Pull => 9,
            Want::Wide => 10,
            Want::Catch => 11,
        }
    }

    /// Filled over time (a meter), not done in one go.
    pub fn fills(self) -> bool {
        matches!(
            self,
            Want::Dance(_) | Want::Conga(_) | Want::Stomp | Want::Freeze | Want::Twist | Want::Wide
        )
    }
}

/// Each player's own cheer at the end, by the move they did most (Want's
/// kind): never compared, never a rank.
pub const CHEERS: [&str; KIND_COUNT] = [
    "High-five hero!",
    "Double-five champ!",
    "Best hugger!",
    "Dance-off star!",
    "Conga captain!",
    "Stomp star!",
    "Clap champion!",
    "Statue star!",
    "Super spinner!",
    "Strong puller!",
    "Pose perfect!",
    "Hat catcher!",
];
pub const KIND_COUNT: usize = 12;

/// The street spots' plans for one lane (alone, or the right lane; the
/// left lane mirrors it, so a pair moves as mirror images and their conga
/// lines come from the outsides). The first teaches the basics; then
/// dance-offs and conga lines join in.
pub fn plan(spot: usize) -> &'static [Want] {
    plan_of(crate::creature::Creature::now(), spot)
}

pub fn plan_of(c: crate::creature::Creature, spot: usize) -> &'static [Want] {
    use Side::{Left as L, Right as R};
    // Each creature plays its own way (creature.rs): the plaza keeps the
    // beat and lights candles; the garden finds hiding ghosts (turn to
    // them) and mirrors them slowly; the tomb unwinds and pulls bandages
    // and strikes the wall's poses; the ballroom freezes, claps the bats
    // and copies the monsters' dances.
    match (c, spot) {
        (Creature::Skeletons, 0) => {
            return &[
                Want::Stomp,
                Want::High(R),
                Want::Dance(Move::Hips),
                Want::High(L),
                Want::Stomp,
                Want::Double,
            ];
        }
        (Creature::Skeletons, 1) => {
            return &[
                Want::Dance(Move::Hips),
                Want::Stomp,
                Want::Low(R),
                Want::Hug,
                Want::Stomp,
                Want::High(L),
            ];
        }
        (Creature::Skeletons, _) => {
            return &[
                Want::Stomp,
                Want::High(R),
                Want::Dance(Move::Wiggle),
                Want::Stomp,
                Want::Dance(Move::Hips),
                Want::Hug,
            ];
        }
        (Creature::Ghosts, 0) => {
            return &[
                Want::Conga(R),
                Want::Dance(Move::Wiggle),
                Want::Hug,
                Want::Conga(L),
                Want::Double,
                Want::Dance(Move::Wiggle),
            ];
        }
        (Creature::Ghosts, 1) => {
            return &[
                Want::Conga(L),
                Want::High(R),
                Want::Dance(Move::Hips),
                Want::Conga(R),
                Want::Hug,
                Want::Low(L),
            ];
        }
        (Creature::Ghosts, _) => {
            return &[
                Want::Dance(Move::Wiggle),
                Want::Conga(R),
                Want::Double,
                Want::Conga(L),
                Want::Dance(Move::Wiggle),
                Want::Hug,
            ];
        }
        (Creature::Mummies, 0) => {
            return &[
                Want::Twist,
                Want::Pull,
                Want::Wide,
                Want::Twist,
                Want::Double,
                Want::Pull,
            ];
        }
        (Creature::Mummies, 1) => {
            return &[
                Want::Pull,
                Want::Wide,
                Want::Twist,
                Want::Low(R),
                Want::Pull,
                Want::Hug,
            ];
        }
        (Creature::Mummies, _) => {
            return &[
                Want::Twist,
                Want::Double,
                Want::Pull,
                Want::Wide,
                Want::Twist,
                Want::Hug,
            ];
        }
        (Creature::Monsters, 0) => {
            return &[
                Want::Freeze,
                Want::Clap,
                Want::Dance(Move::Hips),
                Want::Clap,
                Want::Freeze,
                Want::Double,
            ];
        }
        (Creature::Monsters, 1) => {
            return &[
                Want::Clap,
                Want::Dance(Move::Wiggle),
                Want::Freeze,
                Want::High(R),
                Want::Clap,
                Want::Dance(Move::Chicken),
            ];
        }
        (Creature::Monsters, _) => {
            return &[
                Want::Freeze,
                Want::Clap,
                Want::Hug,
                Want::Dance(Move::Hips),
                Want::Clap,
                Want::Freeze,
            ];
        }
        _ => {}
    }
    match spot {
        0 => &[
            Want::High(R),
            Want::High(L),
            Want::Double,
            Want::Catch,
            Want::Low(R),
            Want::Hug,
        ],
        1 => &[
            Want::High(R),
            Want::Dance(Move::Wiggle),
            Want::Low(L),
            Want::Conga(R),
            Want::Catch,
            Want::Hug,
        ],
        _ => &[
            Want::Dance(Move::Hips),
            Want::High(L),
            Want::Conga(R),
            Want::Dance(Move::Chicken),
            Want::Catch,
            Want::Double,
        ],
    }
}

/// What a frame's poses say, for one lane (from the gesture reader or the
/// autopilot).
#[derive(Clone, Copy, Debug, Default)]
pub struct Intent {
    pub high: [bool; 2],
    pub low: [bool; 2],
    pub double: bool,
    pub hug: bool,
    pub dance: [f32; 3],
    pub lively: f32,
    pub turn: f32,
    pub stomp: bool,
    pub clap: bool,
    pub still: f32,
    pub twist: bool,
    pub pull: bool,
    pub wide: bool,
    /// Hands cupped together in front now (held: a catch).
    pub cupped: bool,
    /// Both arms thrown up together (the parade's bursts).
    pub launch: bool,
}

impl Intent {
    pub fn of(r: &Reader) -> Intent {
        Intent {
            high: r.high_five,
            low: r.low_five,
            double: r.double,
            hug: r.hug,
            dance: r.dance,
            lively: r.lively,
            turn: r.turn,
            stomp: r.stomp,
            clap: r.clap,
            still: r.still,
            twist: r.twist,
            pull: r.pull,
            wide: r.wide_pose,
            cupped: r.cupped,
            launch: r.launch,
        }
    }

    /// Does this frame's move match `want` (one-shot moves; dances and
    /// conga lines fill over time instead)?
    pub fn does(&self, want: Want) -> bool {
        match want {
            Want::High(s) => self.high[s.index()],
            Want::Double | Want::Together => self.double,
            Want::Low(s) => self.low[s.index()],
            Want::Hug => self.hug,
            Want::Clap => self.clap,
            Want::Pull => self.pull,
            Want::Catch => self.cupped,
            Want::Dance(_)
            | Want::Conga(_)
            | Want::Stomp
            | Want::Freeze
            | Want::Twist
            | Want::Wide => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// Not in the scene.
    Free,
    /// Standing about half asleep (the title, a spot's start).
    Sleeping,
    /// Shuffling up to a lane (to wait, or to ask).
    Coming,
    /// Waiting its turn behind the one asking.
    Waiting,
    /// In front of its player, asking.
    Asking,
    /// Just woken: celebrating on the spot.
    Woken,
    /// Dancing at the party (walks to its place first).
    Dancing,
    /// In a conga line, dancing off to the party.
    Conga,
    /// Nobody came: wandering off happily into the fog.
    Wandering,
    /// Cheering the fireworks (on the rooftops, in the park below).
    Cheering,
}

#[derive(Clone, Copy, Debug)]
pub struct Zombie {
    /// Its look: outfit colours, build, hat (the world reads it).
    pub look: u32,
    pub state: State,
    /// Time in this state (s).
    pub t: f32,
    pub pos: Vec3,
    /// Facing (radians about +Y; 0 faces +Z, towards the players).
    pub yaw: f32,
    /// Where it is walking to, and what it then faces.
    pub to: Vec3,
    pub face: Vec3,
    /// Walking this frame (the shuffle animates).
    pub walking: bool,
    pub lane: usize,
    pub want: Option<Want>,
    /// 0 sleepy .. 1 awake (eased: the colour warms into it).
    pub wake: f32,
    pub awake: bool,
    /// A dance-off's or a conga's progress, 0..1.
    pub meter: f32,
    /// The move it dances at the party.
    pub dance: Move,
    /// Seconds since it was slapped (the recoil), or a big number.
    pub slapped: f32,
    pub leader: bool,
    /// Its place in a conga line (0 leads).
    pub conga: usize,
    /// The spot it belongs to.
    pub spot: usize,
    /// When it took its place (the oldest dancer is reused first).
    pub since: f32,
    /// Wake the Fiesta (wake.rs): what it adds when it wakes, where it
    /// dozes, how far it sits (0 standing .. 1 sitting on the ground),
    /// whose lantern is on it, a giant puppet (the Big Sleeper), and it
    /// walks back to its place (a lantern turned to another).
    pub role: crate::wake::Role,
    pub seat: Vec3,
    pub sit: f32,
    pub lit_by: Option<usize>,
    pub big: bool,
    pub back: bool,
    /// Left playing at an earlier spot, out of the scene (the fiesta: it
    /// comes back for the parade).
    pub away: bool,
    /// This round's surprise (wake.rs `Surprise::mark`; 0: none).
    pub surprise: u8,
}

impl Zombie {
    fn new(look: u32) -> Zombie {
        Zombie {
            look,
            state: State::Free,
            t: 0.0,
            pos: Vec3::new(0.0, -50.0, 0.0),
            yaw: 0.0,
            to: Vec3::ZERO,
            face: Vec3::ZERO,
            walking: false,
            lane: 0,
            want: None,
            wake: 0.0,
            awake: false,
            meter: 0.0,
            dance: Move::Wiggle,
            slapped: 99.0,
            leader: false,
            conga: 0,
            spot: 0,
            since: 0.0,
            role: crate::wake::Role::None,
            seat: Vec3::ZERO,
            sit: 0.0,
            lit_by: None,
            big: false,
            back: false,
            away: false,
            surprise: 0,
        }
    }

    pub fn shown(&self) -> bool {
        self.state != State::Free && !self.away
    }

    fn arrived(&self) -> bool {
        (self.to - self.pos).length() < 0.05
    }
}

/// A player's lane.
#[derive(Clone, Debug)]
pub struct Lane {
    pub slot: usize,
    /// Across the spot (m, from its middle).
    pub x: f32,
    pub plan: Vec<Want>,
    pub next: usize,
    pub asking: Option<usize>,
    pub queued: Option<usize>,
    /// Turned towards a conga line this long.
    pub conga_hold: f32,
    /// Did the leader's move.
    pub together: bool,
    /// Wake the Fiesta (wake.rs): the lantern's aim (rad, + right), the
    /// sleeper under it and how long it has rested there, the help for a
    /// slower player (0..1, from how long since their last wake), and
    /// the Big Sleeper's steps for this player and how far through.
    pub aim: f32,
    pub target: Option<usize>,
    pub dwell: f32,
    pub since: f32,
    pub help: f32,
    pub steps: Vec<Want>,
    pub step: usize,
    pub step_t: f32,
    pub meter: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// The lanes' plans.
    Play,
    /// The band leader in the middle.
    Leader,
    /// Everyone's awake: the party plays a moment before the glide.
    Done,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// A zombie stepped up and asks.
    Ask {
        z: usize,
        lane: usize,
    },
    /// A move landed on it (the thwap): who, what, where its hand is.
    Slap {
        z: usize,
        slot: usize,
        want: Want,
    },
    /// It woke up (`slot`: who woke it; None: the leader woke it).
    Wake {
        z: usize,
        slot: Option<usize>,
    },
    /// A dance-off went on (for a little sound now and then).
    Dancing {
        z: usize,
        slot: usize,
    },
    /// A conga line joined (three wake at once).
    Conga {
        z: usize,
        slot: usize,
    },
    /// Nobody came: it wanders off happy.
    Wander {
        z: usize,
    },
    /// The band leader comes to the middle.
    LeaderIn {
        z: usize,
    },
    /// One player did the leader's move (waiting for the other).
    LeaderHalf {
        slot: usize,
    },
    /// The leader woke: his tuba appears, everyone wakes (the fiesta: the
    /// Big Sleeper woke, and only he).
    LeaderWake {
        z: usize,
        together: bool,
    },
    /// The fiesta (wake.rs): a lantern chose a sleeper; a stomp thumped;
    /// a wake added its part (a stem, lights, candles); a player did a
    /// step of the Big Sleeper's combo (`done`: all theirs); a burst of
    /// petals (both arms up); a friend by the way joined the parade; the
    /// parade arrived.
    Chosen {
        z: usize,
        lane: usize,
    },
    Thump {
        slot: usize,
    },
    Gift {
        z: usize,
        slot: Option<usize>,
        role: crate::wake::Role,
    },
    BigStep {
        slot: usize,
        done: bool,
    },
    Burst {
        slot: usize,
    },
    Joined {
        z: usize,
        slot: usize,
    },
    Arrived,
    /// The round's surprise woke (who woke it).
    Surprise {
        kind: crate::wake::Surprise,
        slot: Option<usize>,
    },
}

/// A small fixed-seed random source.
#[derive(Clone, Copy, Debug)]
pub struct Rand(u32);

impl Rand {
    pub fn new(seed: u32) -> Rand {
        Rand(seed.wrapping_mul(2_654_435_761).wrapping_add(0x9E37_79B9) | 1)
    }
    /// 0..1.
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn u32(&mut self) -> u32 {
        self.f();
        self.0
    }
}

/// Where the woken dance at a spot (from its middle; m).
pub const DANCE_SPOTS: [(f32, f32); 10] = [
    (-3.5, -5.2),
    (3.5, -5.2),
    (-5.2, -7.6),
    (5.2, -7.6),
    (-2.2, -8.8),
    (2.2, -8.8),
    (-6.0, -4.4),
    (6.0, -4.4),
    (0.0, -10.5),
    (-4.2, -10.6),
];

#[derive(Clone)]
pub struct Party {
    pub spot: usize,
    /// The spot's middle (the players stand here, facing -Z).
    pub origin: Vec3,
    pub phase: Phase,
    /// Time at this spot (s).
    pub time: f32,
    /// Time in the round (s).
    pub clock: f32,
    pub lanes: Vec<Lane>,
    pub zombies: Vec<Zombie>,
    /// Woken up together, in the round.
    pub woken: u32,
    /// Each player's moves by kind (for their cheer at the end).
    pub moves: [[u32; KIND_COUNT]; MAX_LANES],
    /// Woken at each spot, and how lit each spot is (0..1).
    pub here: [u32; SPOTS],
    pub lit: [f32; SPOTS],
    /// The least a spot is lit (pictures: `awake=1`).
    pub lit_floor: [f32; SPOTS],
    pub leader: Option<usize>,
    leader_first: f32,
    pub(crate) mirror: bool,
    pub(crate) rng: Rand,
    /// Whose party it is (its plans, its hiding places).
    pub creature: Creature,
    /// The Day of the Dead: how many of each spot's ofrenda candles are
    /// lit (0..1), each candle asked lighting more.
    pub candles: [f32; SPOTS],
    /// The dance crew's mirror: each lane's player's wrists from their
    /// shoulders (torso lengths, x out, y up) while they move their arms;
    /// the woken zombies copy it (and the ghost mirror).
    pub crew: [Option<[Vec2; 2]>; MAX_LANES],
    /// The procession is walking (the dancers keep its pace).
    pub parade: bool,
    /// Which loop: the queue (the other creatures) or Wake the Fiesta (the
    /// Day of the Dead, wake.rs), and the fiesta's state.
    pub mode: Mode,
    pub fiesta: crate::wake::Fiesta,
}

/// The party's loop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Zombies walk up to the players one at a time, each asking.
    Queue,
    /// Sleepers placed round the spot; the players choose whom to wake
    /// with a lantern turned by the body (wake.rs).
    Fiesta,
}

impl Party {
    /// A round for these seats (by slot, left to right).
    pub fn new(round: u32, slots: &[usize], origin: Vec3) -> Party {
        let mut rng = Rand::new(round * 31 + 7);
        let zombies = (0..POOL).map(|_| Zombie::new(rng.u32())).collect();
        let mut p = Party {
            spot: 0,
            origin,
            phase: Phase::Play,
            time: 0.0,
            clock: 0.0,
            lanes: Vec::new(),
            zombies,
            woken: 0,
            moves: [[0; KIND_COUNT]; MAX_LANES],
            here: [0; SPOTS],
            lit: [0.0; SPOTS],
            lit_floor: [0.0; SPOTS],
            leader: None,
            leader_first: -1.0,
            mirror: round % 2 == 1,
            rng,
            creature: Creature::now(),
            candles: [0.0; SPOTS],
            crew: [None; MAX_LANES],
            parade: false,
            mode: if Creature::now().fiesta() {
                Mode::Fiesta
            } else {
                Mode::Queue
            },
            fiesta: crate::wake::Fiesta::for_round(round),
        };
        p.lanes = p.lay_out(slots);
        p
    }

    /// A round of Wake the Fiesta whatever the creature now (tests).
    #[cfg(test)]
    /// The old queue loop, kept for its tests (every place plays the
    /// fiesta now).
    #[cfg(test)]
    pub(crate) fn new_queue(round: u32, slots: &[usize], origin: Vec3) -> Party {
        let mut p = Party::new(round, slots, origin);
        p.mode = Mode::Queue;
        p.creature = Creature::Zombies;
        p.lanes = p.lay_out(slots);
        p
    }

    pub fn new_fiesta(round: u32, slots: &[usize], origin: Vec3) -> Party {
        let mut p = Party::new(round, slots, origin);
        p.mode = Mode::Fiesta;
        p.creature = Creature::Skeletons;
        p.lanes = p.lay_out(slots);
        p
    }

    /// Wake the Fiesta's loop (the Day of the Dead).
    pub fn is_fiesta(&self) -> bool {
        self.mode == Mode::Fiesta
    }

    /// How many can play this loop.
    pub fn lane_cap(&self) -> usize {
        MAX_LANES
    }

    /// The lanes for these seats: a lone player in the middle, a pair
    /// either side of it, each with its plan (the left one mirrored).
    pub(crate) fn lay_out(&self, slots: &[usize]) -> Vec<Lane> {
        let n = slots.len().clamp(1, self.lane_cap());
        let slots: Vec<usize> = if slots.is_empty() {
            vec![0]
        } else {
            slots[..n].to_vec()
        };
        let half = if self.mode == Mode::Fiesta {
            crate::wake::LANE_X2
        } else {
            LANE_X
        };
        slots
            .iter()
            .enumerate()
            .map(|(i, &slot)| {
                let x = if self.mode == Mode::Fiesta {
                    crate::wake::lane_x(i, n)
                } else if n == 1 {
                    0.0
                } else {
                    (i as f32 - 0.5) * 2.0 * half
                };
                let plan = if self.mode == Mode::Fiesta {
                    Vec::new()
                } else {
                    self.lane_plan(x)
                };
                Lane {
                    slot,
                    x,
                    plan,
                    next: 0,
                    asking: None,
                    queued: None,
                    conga_hold: 0.0,
                    together: false,
                    aim: 0.0,
                    target: None,
                    dwell: 0.0,
                    since: 0.0,
                    help: 0.0,
                    steps: Vec::new(),
                    step: 0,
                    step_t: 0.0,
                    meter: 0.0,
                }
            })
            .collect()
    }

    fn lane_plan(&self, x: f32) -> Vec<Want> {
        let flip = (x < 0.0) ^ self.mirror;
        plan_of(self.creature, self.spot)
            .iter()
            .map(|&w| if flip { w.mirrored() } else { w })
            .collect()
    }

    /// Where a lane's player stands.
    pub fn player_pos(&self, lane: usize) -> Vec3 {
        self.origin + Vec3::new(self.lanes.get(lane).map_or(0.0, |l| l.x), 0.0, 0.0)
    }

    /// Where a lane's zombie asks (for a conga line: its leader, off to
    /// the side the line comes from). With two players each zombie stands
    /// a little to its player's outside, so the figure in front of the
    /// camera never hides it.
    pub fn ask_pos(&self, lane: usize, want: Option<Want>) -> Vec3 {
        let x = self.lanes.get(lane).map_or(0.0, |l| l.x);
        let out = if x == 0.0 { 0.0 } else { x.signum() * ASK_OUT };
        match want {
            // The ghosts hide behind the topiary on that side.
            Some(Want::Conga(s)) if self.creature == Creature::Ghosts => {
                self.origin + Vec3::new(s.sign() * HIDE.0, 0.0, HIDE.1)
            }
            Some(Want::Conga(s)) => self.origin + Vec3::new(x + s.sign() * 1.9, 0.0, -1.2),
            Some(Want::Together) => self.origin + Vec3::new(0.0, 0.0, -ASK_DIST - 0.35),
            _ => self.origin + Vec3::new(x + out, 0.0, -ASK_DIST),
        }
    }

    fn queue_pos(&self, lane: usize) -> Vec3 {
        let x = self.lanes[lane].x;
        let out = if x < 0.0 {
            -1.0
        } else if x > 0.0 {
            1.0
        } else if lane % 2 == 0 {
            -0.6
        } else {
            0.6
        };
        self.origin + Vec3::new(x + out * QUEUE_OUT, 0.0, -QUEUE_DIST)
    }

    fn entry_pos(&mut self, x: f32, dist: f32) -> Vec3 {
        let dx = self.rng.range(-2.5, 2.5) * (dist / ENTRY_DIST);
        self.origin + Vec3::new(x * 1.6 + dx, 0.0, -dist - self.rng.range(0.0, 1.5))
    }

    /// A free character, reusing the oldest dancer of another spot, then
    /// of this one, if every one is out.
    pub(crate) fn take(&mut self) -> usize {
        let limit = if self.mode == Mode::Fiesta {
            POOL
        } else {
            QUEUE_POOL
        };
        let zs = &self.zombies[..limit.min(self.zombies.len())];
        if let Some(i) = zs.iter().position(|z| z.state == State::Free) {
            return i;
        }
        let spot = self.spot;
        let pick = |zs: &[Zombie], other: bool| {
            zs.iter()
                .enumerate()
                .filter(|(_, z)| {
                    matches!(
                        z.state,
                        State::Dancing | State::Wandering | State::Cheering | State::Sleeping
                    ) && (z.spot != spot) == other
                        && !z.leader
                })
                .min_by(|a, b| a.1.since.total_cmp(&b.1.since))
                .map(|(i, _)| i)
        };
        let found = pick(zs, true)
            .or_else(|| pick(zs, false))
            .or_else(|| {
                zs.iter()
                    .position(|z| z.state != State::Asking && z.state != State::Coming)
            })
            .unwrap_or(0);
        self.zombies[found].away = false;
        found
    }

    /// Puts a character in the scene at `at`.
    pub(crate) fn spawn(&mut self, at: Vec3, state: State) -> usize {
        let i = self.take();
        let look = self.rng.u32();
        let dance = Move::ALL[(self.rng.f() * 3.0) as usize % 3];
        let clock = self.clock;
        let spot = self.spot;
        let z = &mut self.zombies[i];
        *z = Zombie {
            look,
            state,
            pos: at,
            to: at,
            face: at + Vec3::Z,
            dance,
            spot,
            since: clock,
            ..Zombie::new(look)
        };
        i
    }

    pub(crate) fn set(&mut self, i: usize, state: State) {
        let z = &mut self.zombies[i];
        z.state = state;
        z.t = 0.0;
    }

    /// Starts a street spot (the round begins at spot 0): sleepers stand
    /// about, and the first zombies set off towards the lanes.
    pub fn begin_spot(&mut self, spot: usize, origin: Vec3) {
        self.spot = spot.min(SPOTS - 1);
        self.origin = origin;
        self.phase = Phase::Play;
        self.time = 0.0;
        self.leader = None;
        self.leader_first = -1.0;
        self.parade = false;
        let slots: Vec<usize> = self.lanes.iter().map(|l| l.slot).collect();
        self.lanes = self.lay_out(&slots);
        if self.mode == Mode::Fiesta {
            self.fiesta_begin();
            return;
        }
        for k in 0..SLEEPERS {
            let (x, z) = DANCE_SPOTS[[6, 7, 8][k % 3]];
            let at = origin + Vec3::new(x * 1.1, 0.0, z - 1.5);
            let i = self.spawn(at, State::Sleeping);
            self.zombies[i].face = origin;
            self.zombies[i].yaw = (origin.x - at.x).atan2(origin.z - at.z);
        }
        for lane in 0..self.lanes.len() {
            // The first two of each lane are already on their way.
            self.call_from(lane, true, NEAR_DIST);
            self.call_from(lane, false, NEAR_DIST + 2.6);
        }
    }

    /// Sends the lane's next zombie out of the fog: to ask (`front`), or
    /// to wait behind.
    fn call(&mut self, lane: usize, front: bool) {
        self.call_from(lane, front, ENTRY_DIST);
    }

    fn call_from(&mut self, lane: usize, front: bool, dist: f32) {
        let l = &self.lanes[lane];
        if l.next >= l.plan.len() {
            return;
        }
        let want = if front { Some(l.plan[l.next]) } else { None };
        let x = l.x;
        let from = self.entry_pos(x, dist);
        let i = self.spawn(from, State::Coming);
        let to = if front {
            self.ask_pos(lane, want)
        } else {
            self.queue_pos(lane)
        };
        let player = self.player_pos(lane);
        let z = &mut self.zombies[i];
        z.lane = lane;
        z.to = to;
        z.face = player;
        if front {
            z.want = want;
            self.lanes[lane].next += 1;
            self.lanes[lane].asking = Some(i);
            if let Some(Want::Conga(_)) = want {
                self.conga_line(lane, i);
            }
        } else {
            self.lanes[lane].queued = Some(i);
        }
    }

    /// Two followers line up behind a conga leader, further out.
    fn conga_line(&mut self, lane: usize, lead: usize) {
        let Some(Want::Conga(s)) = self.zombies[lead].want else {
            return;
        };
        let base = self.ask_pos(lane, Some(Want::Conga(s)));
        let player = self.player_pos(lane);
        let ghosts = self.creature == Creature::Ghosts;
        for k in 1..CONGA_LEN {
            // (The ghosts all hide behind the one topiary, one behind the
            // other along the camera's line of sight past it.)
            let at = if ghosts {
                base + Vec3::new(
                    s.sign() * HIDE_STEP.0 * k as f32,
                    0.0,
                    -HIDE_STEP.1 * k as f32,
                )
            } else {
                base + Vec3::new(s.sign() * 0.75 * k as f32, 0.0, -0.55 * k as f32)
            };
            let from = at + Vec3::new(s.sign() * 1.5, 0.0, -2.5);
            let i = self.spawn(from, State::Coming);
            let z = &mut self.zombies[i];
            z.lane = lane;
            z.to = at;
            z.face = player;
            z.conga = k;
        }
    }

    /// Someone joined or left: the lanes are laid out again. A lane that
    /// goes sends its zombies off happy; a new one starts its plan.
    pub fn set_players(&mut self, slots: &[usize], events: &mut Vec<Event>) {
        let now: Vec<usize> = self.lanes.iter().map(|l| l.slot).collect();
        if now == slots || slots.is_empty() {
            return;
        }
        if self.mode == Mode::Fiesta {
            self.fiesta_players(slots);
            return;
        }
        let old = std::mem::take(&mut self.lanes);
        let mut lanes = self.lay_out(slots);
        // Keep each staying player's progress; zombies follow their lane.
        let mut moved = vec![None; old.len()];
        for (j, l) in lanes.iter_mut().enumerate() {
            if let Some(i) = old.iter().position(|o| o.slot == l.slot) {
                let o = &old[i];
                l.next = o.next.min(l.plan.len());
                l.asking = o.asking;
                l.queued = o.queued;
                l.together = o.together;
                moved[i] = Some(j);
            }
        }
        self.lanes = lanes;
        for (i, o) in old.iter().enumerate() {
            for z in [o.asking, o.queued].into_iter().flatten() {
                match moved[i] {
                    Some(j) => self.zombies[z].lane = j,
                    None => self.wander(z, events),
                }
            }
        }
        // Everyone heads for their lane's new places.
        for lane in 0..self.lanes.len() {
            if let Some(i) = self.lanes[lane].asking {
                let want = self.zombies[i].want;
                self.zombies[i].to = self.ask_pos(lane, want);
                self.zombies[i].face = self.player_pos(lane);
            }
            if let Some(i) = self.lanes[lane].queued {
                self.zombies[i].to = self.queue_pos(lane);
                self.zombies[i].face = self.player_pos(lane);
            }
            if self.phase == Phase::Play
                && self.lanes[lane].asking.is_none()
                && self.time < LAST_CALL
            {
                self.call(lane, true);
            }
        }
        if let Some(l) = self.leader {
            self.zombies[l].to = self.ask_pos(0, Some(Want::Together));
        }
    }

    fn wander(&mut self, i: usize, events: &mut Vec<Event>) {
        let z = &mut self.zombies[i];
        // Conga followers of a line nobody joined go with their leader.
        let side = if z.pos.x < self.origin.x { -1.0 } else { 1.0 };
        z.state = State::Wandering;
        z.t = 0.0;
        z.want = None;
        z.to = z.pos + Vec3::new(side * 6.0, 0.0, -9.0);
        z.face = z.to;
        events.push(Event::Wander { z: i });
    }

    /// The followers of the conga line led by `lead`.
    fn followers(&self, lead: usize) -> Vec<usize> {
        let l = &self.zombies[lead];
        (0..self.zombies.len())
            .filter(|&i| {
                i != lead
                    && self.zombies[i].conga > 0
                    && self.zombies[i].lane == l.lane
                    && matches!(self.zombies[i].state, State::Coming | State::Waiting)
            })
            .collect()
    }

    /// Wakes zombie `i` (woken by `slot`).
    pub(crate) fn wake(&mut self, i: usize, slot: Option<usize>, events: &mut Vec<Event>) {
        let spot = self.spot;
        let z = &mut self.zombies[i];
        if z.awake {
            return;
        }
        z.awake = true;
        z.want = None;
        z.state = State::Woken;
        z.t = 0.0;
        z.spot = spot;
        self.woken += 1;
        self.here[spot] += 1;
        events.push(Event::Wake { z: i, slot });
    }

    /// One frame: each lane's intent (by lane), `dt` seconds.
    pub fn step(&mut self, intents: &[Intent], dt: f32, events: &mut Vec<Event>) {
        self.time += dt;
        self.clock += dt;
        if self.mode == Mode::Fiesta {
            self.fiesta_step(intents, dt, events);
            self.move_zombies(dt, events);
            return;
        }
        let lanes = self.lanes.len();
        for lane in 0..lanes {
            let it = intents.get(lane).copied().unwrap_or_default();
            self.step_lane(lane, it, dt, events);
        }
        if self.phase == Phase::Leader {
            self.step_leader(intents, dt, events);
        }
        if self.phase == Phase::Play {
            let clear = self
                .lanes
                .iter()
                .all(|l| l.asking.is_none() && l.queued.is_none() && l.next >= l.plan.len());
            let late = self.time > SPOT_CAP && self.lanes.iter().all(|l| l.asking.is_none());
            if clear || late {
                self.call_leader(events);
            }
        }
        if self.phase == Phase::Done {
            self.lit[self.spot] = 1.0;
        } else {
            let expected = (plan(self.spot).len() * self.lanes.len()).max(1) as f32;
            self.lit[self.spot] = (self.here[self.spot] as f32 / expected)
                .min(0.85)
                .max(self.lit_floor[self.spot]);
        }
        self.move_zombies(dt, events);
    }

    fn step_lane(&mut self, lane: usize, it: Intent, dt: f32, events: &mut Vec<Event>) {
        let slot = self.lanes[lane].slot;
        // The asking one: does the move match?
        if let Some(i) = self.lanes[lane].asking {
            let (state, want, t) = (
                self.zombies[i].state,
                self.zombies[i].want,
                self.zombies[i].t,
            );
            if state == State::Asking {
                let want = want.unwrap_or(Want::Hug);
                let done = match want {
                    Want::Dance(m) => {
                        let z = &mut self.zombies[i];
                        let rate = if it.dance[m.index()] >= 0.5 {
                            1.0
                        } else if it.lively >= 0.5 || it.dance.iter().any(|&d| d >= 0.5) {
                            DANCE_ANY
                        } else {
                            -DANCE_FALL * DANCE_SECS
                        };
                        let before = z.meter;
                        z.meter = (z.meter + rate * dt / DANCE_SECS).clamp(0.0, 1.0);
                        if (before * 4.0).floor() < (z.meter * 4.0).floor() {
                            events.push(Event::Dancing { z: i, slot });
                        }
                        z.meter >= 1.0
                    }
                    Want::Stomp | Want::Twist => {
                        // Three stomps (or twists), each one a step on.
                        let z = &mut self.zombies[i];
                        let hit = if want == Want::Stomp {
                            it.stomp
                        } else {
                            it.twist
                        };
                        if hit {
                            z.meter = (z.meter + 0.34).min(1.0);
                            events.push(Event::Dancing { z: i, slot });
                        }
                        z.meter >= 1.0
                    }
                    Want::Freeze => {
                        // The music plays a moment, then stops: held still
                        // for a moment and a half (moving only lets it slip
                        // back a little).
                        let z = &mut self.zombies[i];
                        if t >= FREEZE_CUE {
                            let rate = if it.still > 0.65 {
                                1.0 / FREEZE_SECS
                            } else {
                                -0.3
                            };
                            z.meter = (z.meter + rate * dt).clamp(0.0, 1.0);
                        }
                        z.meter >= 1.0
                    }
                    Want::Wide => {
                        // The wall's poses in turn, as its tiles light them.
                        let z = &mut self.zombies[i];
                        let hit = match Glyph::at(z.meter).1 {
                            Glyph::Wide => it.wide,
                            Glyph::Front => it.double,
                        };
                        if hit {
                            z.meter = (z.meter + 1.0 / GLYPHS.len() as f32 + 0.001).min(1.0);
                            events.push(Event::Dancing { z: i, slot });
                        }
                        z.meter >= 1.0
                    }
                    // The hat flies to the hands first.
                    Want::Catch => t >= HAT_FLIGHT && it.cupped,
                    Want::Conga(s) => {
                        let l = &mut self.lanes[lane];
                        if it.turn * s.sign() > CONGA_TURN {
                            l.conga_hold += dt;
                        } else {
                            l.conga_hold = (l.conga_hold - dt * 0.5).max(0.0);
                        }
                        self.zombies[i].meter = (l.conga_hold / CONGA_HOLD).min(1.0);
                        l.conga_hold >= CONGA_HOLD
                    }
                    w => it.does(w),
                };
                if done {
                    self.lanes[lane].conga_hold = 0.0;
                    self.lanes[lane].asking = None;
                    self.moves[slot.min(MAX_LANES - 1)][want.kind()] += 1;
                    self.zombies[i].slapped = 0.0;
                    events.push(Event::Slap { z: i, slot, want });
                    if want == Want::High(Side::Left) || want == Want::High(Side::Right) {
                        // (The Day of the Dead's candles: each lights more.)
                        let highs = plan_of(self.creature, self.spot)
                            .iter()
                            .filter(|w| matches!(w, Want::High(_)))
                            .count()
                            .max(1);
                        let sp = self.spot;
                        self.candles[sp] =
                            (self.candles[sp] + 0.85 / (highs * self.lanes.len()) as f32).min(1.0);
                    }
                    if let Want::Conga(_) = want {
                        events.push(Event::Conga { z: i, slot });
                        let line = self.followers(i);
                        self.wake(i, Some(slot), events);
                        self.zombies[i].state = State::Conga;
                        for f in line {
                            self.wake(f, Some(slot), events);
                            self.zombies[f].state = State::Conga;
                        }
                    } else {
                        self.wake(i, Some(slot), events);
                    }
                } else if t > PATIENCE {
                    self.lanes[lane].asking = None;
                    self.lanes[lane].conga_hold = 0.0;
                    let line = if matches!(want, Want::Conga(_)) {
                        self.followers(i)
                    } else {
                        Vec::new()
                    };
                    self.wander(i, events);
                    for f in line {
                        self.wander(f, events);
                    }
                }
            }
        }
        // The next steps up once the lane is free.
        if self.lanes[lane].asking.is_none() && self.phase == Phase::Play {
            let l = &self.lanes[lane];
            if let Some(q) = l.queued.filter(|_| l.next < l.plan.len()) {
                let want = l.plan[l.next];
                self.lanes[lane].next += 1;
                self.lanes[lane].queued = None;
                self.lanes[lane].asking = Some(q);
                let to = self.ask_pos(lane, Some(want));
                let z = &mut self.zombies[q];
                z.want = Some(want);
                z.to = to;
                z.state = State::Coming;
                z.t = 0.0;
                if let Want::Conga(_) = want {
                    self.conga_line(lane, q);
                }
            } else if l.queued.is_none() && l.next < l.plan.len() && self.time < LAST_CALL {
                self.call(lane, true);
            } else if l.queued.is_some() && l.next >= l.plan.len() {
                // (A plan cut short by a re-lay-out: the waiting one joins
                // the party as a sleeper for the leader to wake.)
                let q = l.queued.unwrap();
                self.lanes[lane].queued = None;
                self.set(q, State::Sleeping);
            }
        }
        // A free queue place: the one after sets off.
        let l = &self.lanes[lane];
        if self.phase == Phase::Play
            && l.queued.is_none()
            && l.asking.is_some()
            && l.next < l.plan.len()
            && self.time < LAST_CALL
        {
            self.call(lane, false);
        }
    }

    fn call_leader(&mut self, events: &mut Vec<Event>) {
        self.phase = Phase::Leader;
        for l in &mut self.lanes {
            l.together = false;
        }
        // Whoever still waits in a queue joins the sleepers.
        for lane in 0..self.lanes.len() {
            if let Some(q) = self.lanes[lane].queued.take() {
                self.set(q, State::Sleeping);
            }
        }
        let at = self.ask_pos(0, Some(Want::Together));
        let from = self.origin + Vec3::new(0.0, 0.0, -LEADER_DIST);
        let i = self.spawn(from, State::Coming);
        let z = &mut self.zombies[i];
        z.leader = true;
        z.want = Some(Want::Together);
        z.to = at;
        z.face = self.origin;
        self.leader = Some(i);
        self.leader_first = -1.0;
        events.push(Event::LeaderIn { z: i });
    }

    fn step_leader(&mut self, intents: &[Intent], _dt: f32, events: &mut Vec<Event>) {
        let Some(i) = self.leader else { return };
        if self.zombies[i].state != State::Asking {
            return;
        }
        let t = self.zombies[i].t;
        for lane in 0..self.lanes.len() {
            let it = intents.get(lane).copied().unwrap_or_default();
            if !self.lanes[lane].together && (it.double || it.hug) {
                self.lanes[lane].together = true;
                let slot = self.lanes[lane].slot;
                self.moves[slot.min(MAX_LANES - 1)][Want::Together.kind()] += 1;
                if self.leader_first < 0.0 {
                    self.leader_first = t;
                }
                events.push(Event::Slap {
                    z: i,
                    slot,
                    want: Want::Together,
                });
                if self.lanes.iter().any(|l| !l.together) {
                    events.push(Event::LeaderHalf { slot });
                }
            }
        }
        let all = self.lanes.iter().all(|l| l.together);
        let lenient = self.leader_first >= 0.0 && t - self.leader_first > LEADER_LENIENT;
        if all || lenient || t > LEADER_PATIENCE {
            let together = all && self.lanes.len() > 1;
            self.zombies[i].slapped = 0.0;
            let who = if all && self.lanes.len() == 1 {
                Some(self.lanes[0].slot)
            } else {
                None
            };
            self.wake(i, who, events);
            events.push(Event::LeaderWake { z: i, together });
            // Every zombie still sleepy here wakes with him.
            for k in 0..self.zombies.len() {
                let z = &self.zombies[k];
                if z.spot == self.spot
                    && !z.awake
                    && matches!(z.state, State::Sleeping | State::Waiting | State::Coming)
                    && !z.leader
                {
                    self.wake(k, None, events);
                }
            }
            self.phase = Phase::Done;
            self.time = 0.0;
            self.candles[self.spot] = 1.0;
        }
    }

    /// The music stops for a freeze: someone is asked to freeze now.
    pub fn music_stopped(&self) -> bool {
        (0..self.lanes.len()).any(|l| {
            self.asked(l).is_some_and(|(i, w)| {
                w == Want::Freeze && self.zombies[i].t >= FREEZE_CUE && self.zombies[i].meter < 1.0
            })
        })
    }

    /// The Day of the Dead's finale: everyone woken at the spot walks in
    /// procession round the kiosk (`round`: its middle), candles in hand,
    /// spaced along the way, `time` into it.
    pub fn procession(&mut self, round: Vec3, time: f32) {
        let spot = self.spot;
        let walkers: Vec<usize> = (0..self.zombies.len())
            .filter(|&i| {
                let z = &self.zombies[i];
                z.spot == spot
                    && z.awake
                    && matches!(z.state, State::Dancing | State::Cheering)
                    && !z.leader
            })
            .collect();
        self.parade = true;
        let n = walkers.len().max(1) as f32;
        let (rx, rz) = (7.0, 7.0);
        let lap = std::f32::consts::TAU * (rx + rz) * 0.5;
        for (k, &i) in walkers.iter().enumerate() {
            // Anticlockwise seen from above, from the near side.
            let u = (time * 1.0 / lap + k as f32 / n).fract() * std::f32::consts::TAU;
            let a = std::f32::consts::FRAC_PI_2 - u;
            let at = round + Vec3::new(a.cos() * rx, 0.0, a.sin() * rz);
            // (Its place a little ahead: it walks on steadily behind it.)
            let lead = a - 0.08;
            let ahead = round + Vec3::new(lead.cos() * rx, 0.0, lead.sin() * rz);
            let z = &mut self.zombies[i];
            z.to = ahead;
            z.face = ahead;
            let _ = at;
        }
    }

    /// Wakes the sleepers standing about this spot (pictures: `awake=1`).
    pub fn wake_sleepers(&mut self) {
        let mut events = Vec::new();
        for i in 0..self.zombies.len() {
            if self.zombies[i].state == State::Sleeping && self.zombies[i].spot == self.spot {
                self.wake(i, None, &mut events);
            }
        }
    }

    /// Only the characters move (the title, the rooftop): nobody is called
    /// to the lanes.
    pub fn idle(&mut self, dt: f32) {
        self.time += dt;
        self.clock += dt;
        let mut events = Vec::new();
        self.move_zombies(dt, &mut events);
    }

    /// The spot is over (the party played on after the leader).
    pub fn spot_done(&self) -> bool {
        let secs = if self.mode == Mode::Fiesta {
            crate::wake::DONE_SECS
        } else {
            DONE_SECS
        };
        self.phase == Phase::Done && self.time > secs
    }

    pub(crate) fn dance_spot(&mut self, i: usize) -> Vec3 {
        // The first free place at this spot (the dancers spread out; the
        // fiesta's band stands together behind the sleepers).
        let spot = self.spot;
        let taken: Vec<Vec3> = self
            .zombies
            .iter()
            .enumerate()
            .filter(|&(k, z)| {
                k != i && z.spot == spot && matches!(z.state, State::Dancing | State::Conga)
            })
            .map(|(_, z)| z.to)
            .collect();
        let origin = self.origin;
        let places: &[(f32, f32)] = if self.mode == Mode::Fiesta {
            &crate::wake::BAND_SPOTS
        } else {
            &DANCE_SPOTS
        };
        let free = places
            .iter()
            .map(|&(x, z)| origin + Vec3::new(x, 0.0, z))
            .find(|p| taken.iter().all(|q| q.distance(*p) > 0.8));
        free.unwrap_or_else(|| {
            origin + Vec3::new(self.rng.range(-6.0, 6.0), 0.0, self.rng.range(-11.0, -5.0))
        })
    }

    /// Walking, arriving, celebrating, the leader taking his place.
    fn move_zombies(&mut self, dt: f32, events: &mut Vec<Event>) {
        for i in 0..self.zombies.len() {
            let z = self.zombies[i];
            if !z.shown() {
                continue;
            }
            {
                let z = &mut self.zombies[i];
                z.t += dt;
                z.slapped += dt;
                let target = if z.awake { 1.0 } else { 0.0 };
                z.wake += (target - z.wake) * (1.0 - (-dt / 0.45).exp());
                if (target - z.wake).abs() < 0.002 {
                    z.wake = target;
                }
            }
            match z.state {
                State::Woken if z.t > CELEBRATE => {
                    let fiesta = self.mode == Mode::Fiesta;
                    let to = self.dance_spot(i);
                    let clock = self.clock;
                    let origin = self.origin;
                    let z = &mut self.zombies[i];
                    z.state = State::Dancing;
                    z.t = 0.0;
                    z.since = clock;
                    if !z.leader {
                        z.to = to;
                    } else if fiesta {
                        // The Big Sleeper steps back to the head of its band.
                        z.to = origin + Vec3::new(0.0, 0.0, crate::wake::BIG_HOME);
                    }
                    z.face = origin;
                }
                State::Conga if z.t > 4.0 => {
                    let to = self.dance_spot(i);
                    let origin = self.origin;
                    let z = &mut self.zombies[i];
                    z.state = State::Dancing;
                    z.t = 0.0;
                    z.to = to;
                    z.face = origin;
                }
                State::Wandering if z.t > 9.0 => {
                    self.zombies[i].state = State::Free;
                    self.zombies[i].pos.y = -50.0;
                }
                _ => {}
            }
            // The conga line snakes off sideways to the party, in a line.
            if self.zombies[i].state == State::Conga {
                let lane_x = self.lanes.get(self.zombies[i].lane).map_or(0.0, |l| l.x);
                let s = if self.zombies[i].pos.x >= self.origin.x + lane_x {
                    1.0
                } else {
                    -1.0
                };
                let k = self.zombies[i].conga as f32;
                let t = self.zombies[i].t;
                let o = self.origin;
                let z = &mut self.zombies[i];
                z.to = o + Vec3::new(s * (2.6 + 0.6 * k + t * 0.5), 0.0, -2.0 - 0.7 * k - t * 0.9);
            }
            let parade = self.parade;
            let fiesta = self.mode == Mode::Fiesta;
            let z = &mut self.zombies[i];
            // The fiesta's sleepers sit dozing on the ground; one chosen
            // gets up first, then walks (and sits again back at its place).
            let sit = if fiesta && z.state == State::Sleeping && !z.awake {
                1.0
            } else {
                0.0
            };
            z.sit += (sit - z.sit) * (1.0 - (-dt / 0.3).exp());
            if (sit - z.sit).abs() < 0.003 {
                z.sit = sit;
            }
            let d = z.to - z.pos;
            let len = d.length();
            let speed = match z.state {
                _ if z.sit > 0.3 => 0.0,
                State::Coming if fiesta && !z.big => crate::wake::RISE_SPEED,
                State::Coming if fiesta => 2.2,
                State::Coming if z.leader || (z.want.is_some() && z.pos.distance(z.to) < 2.6) => {
                    STEP_UP
                }
                State::Woken => 0.0,
                State::Dancing if parade && fiesta => (0.6 + 1.6 * (len - 0.3).max(0.0)).min(3.2),
                // In the procession: the pace of the walk, a little quicker
                // when behind (never catching its place up: no stop-start).
                State::Dancing if parade && !z.leader => {
                    (0.9 + 1.2 * (len - 0.5).max(0.0)).min(1.8)
                }
                State::Dancing | State::Conga => 1.4,
                State::Wandering => 0.8,
                _ => SHUFFLE,
            };
            z.walking = len > 0.05 && speed > 0.0;
            if z.walking {
                let step = (speed * dt).min(len);
                z.pos += d / len * step;
                let want_yaw = d.x.atan2(d.z);
                z.yaw = turn_towards(z.yaw, want_yaw, dt * 4.0);
            } else {
                let f = z.face - z.pos;
                if f.length() > 0.1 {
                    z.yaw = turn_towards(z.yaw, f.x.atan2(f.z), dt * 3.0);
                }
            }
            if z.state == State::Coming && z.arrived() {
                if z.back {
                    // Back at its place: it sits down again, content.
                    z.back = false;
                    z.state = State::Sleeping;
                    z.t = 0.0;
                } else if z.want.is_some() {
                    z.state = State::Asking;
                    z.t = 0.0;
                    z.meter = 0.0;
                    let lane = z.lane;
                    if !z.leader && z.conga == 0 {
                        events.push(Event::Ask { z: i, lane });
                    }
                } else if z.conga > 0 {
                    z.state = State::Waiting;
                    z.t = 0.0;
                } else {
                    z.state = State::Waiting;
                    z.t = 0.0;
                }
            }
        }
    }
    /// Sleepers for the title: a few half-asleep zombies at the spot.
    pub fn title_sleepers(&mut self, n: usize) {
        for k in 0..n {
            let (x, z) = DANCE_SPOTS[k % DANCE_SPOTS.len()];
            let at = self.origin + Vec3::new(x * 0.9, 0.0, z * 0.7 - 0.5);
            let i = self.spawn(at, State::Sleeping);
            let o = self.origin;
            let z = &mut self.zombies[i];
            z.face = o;
            z.yaw = (o.x - at.x).atan2(o.z - at.z) + (k as f32 * 1.7).sin() * 0.5;
            z.seat = at;
        }
        if self.mode == Mode::Fiesta {
            for z in self
                .zombies
                .iter_mut()
                .filter(|z| z.state == State::Sleeping)
            {
                z.sit = 1.0;
            }
        }
    }

    /// What lane `lane` is asked now (its zombie asking, or the leader).
    pub fn asked(&self, lane: usize) -> Option<(usize, Want)> {
        if self.mode == Mode::Fiesta {
            return self.fiesta_asked(lane);
        }
        if let Some(i) = self.lanes.get(lane)?.asking {
            let z = &self.zombies[i];
            if z.state == State::Asking {
                return z.want.map(|w| (i, w));
            }
        }
        if let Some(i) = self.leader {
            let z = &self.zombies[i];
            if z.state == State::Asking && !self.lanes[lane].together {
                return Some((i, Want::Together));
            }
        }
        None
    }
}

/// Turns `yaw` towards `want` by at most `step` radians.
pub fn turn_towards(yaw: f32, want: f32, step: f32) -> f32 {
    let mut d = (want - yaw) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    } else if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    yaw + d.clamp(-step, step)
}

/// What a bot's hands do now (the desktop's simulated players reach for
/// these, so the 3D figures act it out).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hands {
    Rest,
    High(Side),
    Double,
    Low(Side),
    Wide,
    Closed,
    Dance(Move),
    /// The fireworks: arms down, or thrust up.
    Down,
    Up,
    /// Cupped together in front (catching a hat).
    Cup,
}

/// Where the hands go for a move (the bots act it out).
pub fn hands_for(w: Want) -> Hands {
    match w {
        Want::High(s) => Hands::High(s),
        Want::Low(s) => Hands::Low(s),
        Want::Double | Want::Together => Hands::Double,
        Want::Hug => Hands::Wide,
        Want::Dance(m) => Hands::Dance(m),
        Want::Conga(_) | Want::Stomp | Want::Freeze | Want::Twist => Hands::Rest,
        Want::Clap | Want::Pull => Hands::Double,
        Want::Wide => Hands::Wide,
        Want::Catch => Hands::Cup,
    }
}

/// Plays a lane for the desktop's bots (autoplay): it answers each zombie
/// after a child-like moment, with the right move.
#[derive(Clone, Debug)]
pub struct Autopilot {
    pub(crate) rng: Rand,
    /// The zombie being answered, and how long since it asked.
    on: Option<usize>,
    wait: f32,
    react: f32,
    done: bool,
    /// A pose sequence: the step, and how long at it.
    seq: (usize, f32),
    pub hands: Hands,
    /// The fiesta: the turn it holds, which sleeper it goes for, the ask
    /// it answers (character, step), its own clock (the parade).
    pub turn: f32,
    pick: u32,
    key: (usize, usize),
    clock: f32,
}

impl Autopilot {
    pub fn new(seed: u32) -> Autopilot {
        Autopilot {
            rng: Rand::new(seed),
            on: None,
            wait: 0.0,
            react: 1.5,
            done: false,
            seq: (usize::MAX, 0.0),
            hands: Hands::Rest,
            turn: 0.0,
            pick: seed.wrapping_mul(7),
            key: (usize::MAX, 0),
            clock: 0.0,
        }
    }

    /// The fiesta (wake.rs): turn the lantern to a sleeper and rest on it
    /// (as a child would, a moment), then answer it as the queue's asks.
    pub fn fiesta_intent(&mut self, party: &Party, lane: usize, dt: f32) -> Intent {
        let step = party.lanes.get(lane).map_or(0, |l| l.step);
        if let Some((z, _)) = party.asked(lane) {
            if self.key != (z, step) {
                self.key = (z, step);
                self.on = None;
            }
            let mut it = self.intent(party, lane, dt);
            // (The lantern's turn held, but hide and seek turns the body.)
            if !party
                .asked(lane)
                .is_some_and(|(_, w)| matches!(w, Want::Conga(_)))
            {
                it.turn = self.turn;
            }
            return it;
        }
        if self.key.0 != usize::MAX {
            // Done with that one: another next time.
            self.key = (usize::MAX, 0);
            self.pick = self.rng.u32();
        }
        self.on = None;
        self.hands = Hands::Rest;
        let busy = party.lanes.get(lane).is_some_and(|l| l.asking.is_some());
        let want = if busy {
            self.turn
        } else {
            crate::wake::bot_turn(party, lane, self.pick).unwrap_or(0.0)
        };
        self.turn = crate::gesture::ema(self.turn, want, dt, 0.35);
        Intent {
            turn: self.turn,
            ..Intent::default()
        }
    }

    /// The parade: marching in place, turning towards the next sleepy
    /// friend by the way, both arms up now and then.
    pub fn parade_intent(&mut self, party: &Party, lane: usize, dt: f32) -> Intent {
        self.clock += dt;
        let mut it = Intent::default();
        let beat = |t: f32| (t / 0.55).floor();
        it.stomp = beat(self.clock) != beat(self.clock - dt);
        let p = &party.fiesta.parade;
        let next = p
            .friends
            .iter()
            .filter(|f| !party.zombies[f.0].awake && f.1 > p.s - 0.5)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let (sin, sout) = crate::wake::steer_of(p.centre);
        let want = next
            .filter(|f| f.1 - p.s < 9.0)
            .map_or(0.0, |f| if f.2 > 0.0 { f.2 / sout } else { f.2 / sin });
        self.turn = crate::gesture::ema(self.turn, want.clamp(-1.0, 1.0), dt, 0.3);
        it.turn = self.turn;
        it.lively = 0.6;
        let ph = |t: f32| ((t + lane as f32 * 1.3) / 6.5).fract();
        let (now, before) = (ph(self.clock), ph(self.clock - dt));
        self.hands = if now > 0.86 {
            Hands::Up
        } else if now > 0.72 {
            Hands::Down
        } else {
            Hands::Rest
        };
        it.launch = now > 0.86 && before <= 0.86;
        it
    }

    pub fn intent(&mut self, party: &Party, lane: usize, dt: f32) -> Intent {
        let mut it = Intent::default();
        let Some((z, want)) = party.asked(lane) else {
            self.on = None;
            self.hands = Hands::Rest;
            return it;
        };
        if self.on != Some(z) || (want == Want::Together && !self.done && self.wait == 0.0) {
            self.on = Some(z);
            self.wait = 0.0;
            self.react = self.rng.range(1.2, 2.6);
            self.done = false;
        }
        self.wait += dt;
        let go = self.wait - self.react;
        if go < 0.0 {
            self.hands = Hands::Rest;
            return it;
        }
        match want {
            Want::Dance(m) => {
                it.dance[m.index()] = 1.0;
                it.lively = 1.0;
                self.hands = Hands::Dance(m);
            }
            Want::Conga(s) if party.is_fiesta() => {
                // Hide and seek: turn away to that side, then back.
                it.turn = if party.zombies[z].meter < 0.5 {
                    s.sign() * 0.9
                } else {
                    0.0
                };
                self.hands = Hands::Rest;
            }
            Want::Conga(s) => {
                it.turn = s.sign() * 0.8;
                self.hands = Hands::Rest;
            }
            Want::Stomp | Want::Twist => {
                // A stomp or a twist every two thirds of a second.
                let beat = (go / 0.65) as u32;
                let prev = ((go - dt) / 0.65) as u32;
                if go >= 0.0 && beat != prev {
                    if want == Want::Stomp {
                        it.stomp = true;
                    } else {
                        it.twist = true;
                    }
                }
                it.turn = if want == Want::Twist {
                    if beat % 2 == 0 { 0.7 } else { -0.7 }
                } else {
                    0.0
                };
                self.hands = Hands::Rest;
            }
            Want::Freeze => {
                it.still = 1.0;
                self.hands = Hands::Rest;
            }
            Want::Wide if party.is_fiesta() => {
                // The tomb's pose: arms out wide, held.
                self.hands = Hands::Wide;
                it.wide = go > 0.5;
            }
            Want::Wide => {
                // The wall's poses in turn, each held a moment.
                let (k, g) = Glyph::at(party.zombies[z].meter);
                if self.seq.0 != k {
                    self.seq = (k, 0.0);
                }
                self.seq.1 += dt;
                self.hands = match g {
                    Glyph::Wide => Hands::Wide,
                    Glyph::Front => Hands::Double,
                };
                if self.seq.1 >= 0.7 && self.seq.1 - dt < 0.7 {
                    it.wide = g == Glyph::Wide;
                    it.double = g == Glyph::Front;
                }
            }
            Want::Catch => {
                // Hands ready under the falling hat.
                self.hands = Hands::Cup;
                it.cupped = go > 0.3;
            }
            Want::Clap | Want::Pull => {
                self.hands = if go < 0.4 { Hands::Wide } else { Hands::Double };
                if go >= 0.6 && !self.done {
                    self.done = true;
                    it.clap = want == Want::Clap;
                    it.pull = want == Want::Pull;
                }
                if go > 1.1 {
                    self.hands = Hands::Rest;
                }
            }
            Want::Hug => {
                // Arms wide a moment, then the hug.
                self.hands = if go < 0.6 { Hands::Wide } else { Hands::Closed };
                if go >= 0.6 && !self.done {
                    self.done = true;
                    it.hug = true;
                }
            }
            w => {
                self.hands = match w {
                    Want::High(s) => Hands::High(s),
                    Want::Low(s) => Hands::Low(s),
                    _ => Hands::Double,
                };
                if go >= 0.35 && !self.done {
                    self.done = true;
                    it.high = [w == Want::High(Side::Left), w == Want::High(Side::Right)];
                    it.low = [w == Want::Low(Side::Left), w == Want::Low(Side::Right)];
                    it.double = matches!(w, Want::Double | Want::Together);
                }
                if go > 0.9 {
                    self.hands = Hands::Rest;
                }
            }
        }
        it
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn run(
        p: &mut Party,
        secs: f32,
        f: &mut dyn FnMut(&Party, usize, f32) -> Intent,
    ) -> Vec<Event> {
        let mut all = Vec::new();
        for _ in 0..(secs / DT) as usize {
            let intents: Vec<Intent> = (0..p.lanes.len()).map(|l| f(p, l, DT)).collect();
            let mut ev = Vec::new();
            p.step(&intents, DT, &mut ev);
            all.extend(ev);
        }
        all
    }

    fn idle(_: &Party, _: usize, _: f32) -> Intent {
        Intent::default()
    }

    /// The asking zombie of `lane` once it's there.
    fn wait_ask(p: &mut Party, lane: usize) -> (usize, Want) {
        for _ in 0..600 {
            if let Some(a) = p.asked(lane) {
                return a;
            }
            run(p, DT, &mut idle);
        }
        panic!("nobody came to lane {lane}");
    }

    fn party(lanes: &[usize]) -> Party {
        let mut p = Party::new_queue(0, lanes, Vec3::ZERO);
        p.begin_spot(0, Vec3::ZERO);
        p
    }

    fn answer(w: Want) -> Intent {
        let mut it = Intent::default();
        match w {
            Want::High(s) => it.high[s.index()] = true,
            Want::Low(s) => it.low[s.index()] = true,
            Want::Double | Want::Together => it.double = true,
            Want::Hug => it.hug = true,
            Want::Dance(m) => {
                it.dance[m.index()] = 1.0;
                it.lively = 1.0;
            }
            Want::Conga(s) => it.turn = s.sign(),
            Want::Stomp => it.stomp = true,
            Want::Twist => it.twist = true,
            Want::Freeze => it.still = 1.0,
            Want::Clap => it.clap = true,
            Want::Pull => it.pull = true,
            Want::Wide => it.wide = true,
            Want::Catch => it.cupped = true,
        }
        it
    }

    #[test]
    fn every_kind_of_move_is_asked_in_a_round() {
        let all: Vec<Want> = (0..SPOTS).flat_map(|s| plan(s).iter().copied()).collect();
        for w in [
            Want::High(Side::Left),
            Want::High(Side::Right),
            Want::Double,
            Want::Low(Side::Left),
            Want::Low(Side::Right),
            Want::Hug,
            Want::Conga(Side::Right),
        ] {
            assert!(all.contains(&w), "{w:?}");
        }
        for m in Move::ALL {
            assert!(all.contains(&Want::Dance(m)), "{m:?}");
        }
        for s in 0..SPOTS {
            assert!((5..=7).contains(&plan(s).len()));
        }
    }

    #[test]
    fn a_lone_player_stands_in_the_middle_and_a_pair_either_side() {
        let p = party(&[0]);
        assert_eq!(p.lanes.len(), 1);
        assert_eq!(p.lanes[0].x, 0.0);
        let p = party(&[0, 1]);
        assert_eq!((p.lanes[0].slot, p.lanes[1].slot), (0, 1));
        assert!(p.lanes[0].x < 0.0 && p.lanes[1].x > 0.0);
        assert_eq!(p.lanes[0].x, -p.lanes[1].x);
        // Mirror images, the conga lines from the outsides.
        for (a, b) in p.lanes[0].plan.iter().zip(&p.lanes[1].plan) {
            assert_eq!(a.mirrored(), *b);
        }
        let mut p = Party::new_queue(0, &[0, 1], Vec3::ZERO);
        p.begin_spot(1, Vec3::ZERO);
        let conga = |l: &Lane| {
            l.plan.iter().find_map(|w| {
                if let Want::Conga(s) = w {
                    Some(*s)
                } else {
                    None
                }
            })
        };
        assert_eq!(conga(&p.lanes[0]), Some(Side::Left));
        assert_eq!(conga(&p.lanes[1]), Some(Side::Right));
    }

    #[test]
    fn the_right_move_wakes_the_zombie_and_counts_it() {
        let mut p = party(&[0]);
        let (z, want) = wait_ask(&mut p, 0);
        assert_eq!(want, Want::High(Side::Right));
        // The wrong hand does nothing (and nothing bad).
        let ev = run(&mut p, DT, &mut |_, _, _| answer(Want::High(Side::Left)));
        assert!(ev.is_empty(), "{ev:?}");
        let ev = run(&mut p, DT, &mut |_, _, _| answer(want));
        assert!(ev.contains(&Event::Slap { z, slot: 0, want }));
        assert!(ev.contains(&Event::Wake { z, slot: Some(0) }));
        assert_eq!(p.woken, 1);
        assert!(p.zombies[z].awake);
        // It celebrates, then goes to dance; the next steps up.
        run(&mut p, 3.0, &mut idle);
        assert_eq!(p.zombies[z].state, State::Dancing);
        let (z2, w2) = wait_ask(&mut p, 0);
        assert_ne!(z2, z);
        assert_eq!(w2, Want::High(Side::Left));
    }

    #[test]
    fn a_zombie_nobody_reaches_wanders_off_happy() {
        let mut p = party(&[0]);
        let (z, _) = wait_ask(&mut p, 0);
        let ev = run(&mut p, PATIENCE + 0.5, &mut idle);
        assert!(ev.contains(&Event::Wander { z }));
        assert_eq!(p.woken, 0);
        // And the next one comes all the same.
        let (z2, _) = wait_ask(&mut p, 0);
        assert_ne!(z2, z);
        run(&mut p, 10.0, &mut idle);
        assert_eq!(p.zombies[z].state, State::Free);
    }

    #[test]
    fn a_dance_off_fills_with_the_move_and_more_slowly_with_any_dancing() {
        let mut p = Party::new_queue(0, &[0], Vec3::ZERO);
        p.begin_spot(1, Vec3::ZERO);
        // Through the first (a high five) to the dance-off.
        let (_, w) = wait_ask(&mut p, 0);
        run(&mut p, DT, &mut |_, _, _| answer(w));
        let (z, w) = wait_ask(&mut p, 0);
        assert_eq!(w, Want::Dance(Move::Wiggle));
        run(&mut p, DANCE_SECS * 0.5, &mut |_, _, _| answer(w));
        assert!(
            (p.zombies[z].meter - 0.5).abs() < 0.05,
            "{}",
            p.zombies[z].meter
        );
        // Standing still, it falls back slowly.
        run(&mut p, 1.0, &mut idle);
        assert!(p.zombies[z].meter > 0.3);
        // Another lively move fills it too, more slowly.
        let other = Intent {
            dance: [0.0, 1.0, 0.0],
            lively: 1.0,
            ..Intent::default()
        };
        let ev = run(&mut p, DANCE_SECS * 1.5, &mut |_, _, _| other);
        assert!(
            ev.contains(&Event::Wake { z, slot: Some(0) }),
            "{}",
            p.zombies[z].meter
        );
    }

    #[test]
    fn turning_to_the_conga_line_wakes_all_three() {
        let mut p = Party::new_queue(0, &[0], Vec3::ZERO);
        p.begin_spot(1, Vec3::ZERO);
        let mut seen = 0;
        loop {
            let (z, w) = wait_ask(&mut p, 0);
            if let Want::Conga(s) = w {
                // Turning the other way does nothing.
                run(&mut p, 2.0, &mut |_, _, _| answer(Want::Conga(s.other())));
                assert_eq!(p.zombies[z].state, State::Asking);
                let before = p.woken;
                let ev = run(&mut p, CONGA_HOLD + 0.2, &mut |_, _, _| answer(w));
                assert!(ev.contains(&Event::Conga { z, slot: 0 }));
                assert_eq!(p.woken - before, CONGA_LEN as u32);
                assert_eq!(
                    p.zombies.iter().filter(|z| z.state == State::Conga).count(),
                    CONGA_LEN
                );
                break;
            }
            // Answered (a dance-off takes a few seconds).
            while p.asked(0).is_some_and(|a| a.0 == z) {
                run(&mut p, DT, &mut |_, _, _| answer(w));
            }
            seen += 1;
            assert!(seen < 6);
        }
    }

    #[test]
    fn the_band_leader_wakes_everyone_together() {
        let mut p = party(&[0, 1]);
        // Both lanes play through their plans.
        let mut left = 0;
        while p.phase == Phase::Play {
            run(&mut p, DT, &mut |p, l, _| {
                p.asked(l).map_or(Intent::default(), |(_, w)| answer(w))
            });
            left += 1;
            assert!(left < 30 * 120);
        }
        assert_eq!(p.phase, Phase::Leader);
        let leader = p.leader.unwrap();
        wait_ask(&mut p, 0);
        // Red does it: he waits for Blue.
        let ev = run(&mut p, DT, &mut |_, l, _| {
            if l == 0 {
                answer(Want::Together)
            } else {
                Intent::default()
            }
        });
        assert!(ev.contains(&Event::LeaderHalf { slot: 0 }));
        assert_eq!(p.phase, Phase::Leader);
        let ev = run(&mut p, DT, &mut |_, l, _| {
            if l == 1 {
                answer(Want::Together)
            } else {
                Intent::default()
            }
        });
        assert!(
            ev.contains(&Event::LeaderWake {
                z: leader,
                together: true
            }),
            "{ev:?}"
        );
        assert!(
            p.zombies
                .iter()
                .filter(|z| z.spot == 0 && z.shown() && z.state != State::Wandering)
                .all(|z| z.awake)
        );
        assert_eq!(p.lit[0], 1.0);
        run(&mut p, DONE_SECS + 0.1, &mut idle);
        assert!(p.spot_done());
    }

    #[test]
    fn the_leader_wakes_up_anyway_if_nobody_comes() {
        let mut p = party(&[0]);
        let ev = run(&mut p, 120.0, &mut idle);
        assert!(ev.iter().any(|e| matches!(e, Event::LeaderWake { .. })));
        assert!(p.spot_done());
        assert_eq!(p.woken, 1 + SLEEPERS as u32);
    }

    #[test]
    fn the_lights_come_on_as_zombies_wake() {
        let mut p = party(&[0]);
        assert_eq!(p.lit[0], 0.0);
        for _ in 0..3 {
            let (_, w) = wait_ask(&mut p, 0);
            run(&mut p, DT, &mut |_, _, _| answer(w));
        }
        assert!(p.lit[0] > 0.3 && p.lit[0] < 0.9, "{}", p.lit[0]);
    }

    #[test]
    fn the_bots_play_each_spot_in_about_half_a_minute() {
        for lanes in [vec![0], vec![0, 1]] {
            let mut p = Party::new_queue(3, &lanes, Vec3::ZERO);
            let mut pilots: Vec<Autopilot> = (0..lanes.len())
                .map(|k| Autopilot::new(k as u32 + 1))
                .collect();
            for spot in 0..SPOTS {
                p.begin_spot(spot, Vec3::new(0.0, 0.0, -40.0 * spot as f32));
                let mut secs = 0.0;
                while !p.spot_done() {
                    let intents: Vec<Intent> = (0..p.lanes.len())
                        .map(|l| pilots[l].intent(&p, l, DT))
                        .collect();
                    let mut ev = Vec::new();
                    p.step(&intents, DT, &mut ev);
                    assert!(
                        !ev.iter().any(|e| matches!(e, Event::Wander { .. })),
                        "the bots reach everyone"
                    );
                    secs += DT;
                    assert!(secs < 70.0, "spot {spot} with {lanes:?}");
                }
                assert!(
                    (25.0..55.0).contains(&secs),
                    "spot {spot} with {lanes:?}: {secs:.0} s"
                );
            }
            // Everyone asked was woken, and more besides (conga lines,
            // sleepers, the leaders).
            let asked: usize = (0..SPOTS).map(|s| plan(s).len()).sum::<usize>() * lanes.len();
            assert!(p.woken as usize > asked, "{} of {asked}", p.woken);
        }
    }

    #[test]
    fn a_player_joining_mid_spot_gets_a_lane_and_one_leaving_sends_theirs_off() {
        let mut p = party(&[0]);
        let (z, _) = wait_ask(&mut p, 0);
        let mut ev = Vec::new();
        p.set_players(&[0, 1], &mut ev);
        assert_eq!(p.lanes.len(), 2);
        assert_eq!(p.lanes[0].asking, Some(z));
        assert!(p.lanes[0].x < 0.0);
        // Red's zombie walks over to Red's new place; Blue's comes.
        run(&mut p, 5.0, &mut idle);
        let want = p.zombies[z].want;
        assert!(p.zombies[z].pos.distance(p.ask_pos(0, want)) < 0.1);
        wait_ask(&mut p, 1);
        // Red leaves: Red's zombies wander off, Blue is in the middle.
        let mut ev = Vec::new();
        p.set_players(&[1], &mut ev);
        assert!(ev.iter().any(|e| matches!(e, Event::Wander { .. })));
        assert_eq!((p.lanes.len(), p.lanes[0].slot, p.lanes[0].x), (1, 1, 0.0));
    }

    #[test]
    fn the_pool_never_runs_dry() {
        let mut p = Party::new_queue(1, &[0, 1], Vec3::ZERO);
        let mut pilots = [Autopilot::new(5), Autopilot::new(6)];
        for spot in 0..SPOTS {
            p.begin_spot(spot, Vec3::new(0.0, 0.0, -38.0 * spot as f32));
            while !p.spot_done() {
                let intents: Vec<Intent> = (0..2).map(|l| pilots[l].intent(&p, l, DT)).collect();
                let mut ev = Vec::new();
                p.step(&intents, DT, &mut ev);
                // Nobody asking or coming is ever taken for someone else.
                for l in &p.lanes {
                    if let Some(a) = l.asking {
                        assert!(
                            matches!(p.zombies[a].state, State::Coming | State::Asking),
                            "{:?}",
                            p.zombies[a].state
                        );
                    }
                }
            }
        }
        assert!(p.woken > 0);
    }

    #[test]
    fn every_creatures_moves_can_be_done_and_each_plays_its_own_way() {
        use crate::creature::Creature;
        for c in Creature::ALL {
            let mut kinds = std::collections::BTreeSet::new();
            for spot in 0..SPOTS {
                let p = plan_of(c, spot);
                assert!(p.len() >= 5, "{c:?} {spot}");
                for &w in p {
                    kinds.insert(w.kind());
                    let it = answer(w);
                    assert!(w.fills() || it.does(w), "{c:?}: {w:?}");
                }
            }
            // The new moves belong to their own creatures.
            let has = |k: usize| kinds.contains(&k);
            match c {
                Creature::Skeletons => assert!(has(Want::Stomp.kind())),
                Creature::Mummies => assert!(
                    has(Want::Twist.kind()) && has(Want::Pull.kind()) && has(Want::Wide.kind())
                ),
                Creature::Monsters => assert!(has(Want::Freeze.kind()) && has(Want::Clap.kind())),
                Creature::Ghosts => assert!(has(Want::Conga(Side::Left).kind())),
                Creature::Zombies => assert!(!has(Want::Stomp.kind())),
            }
        }
    }

    #[test]
    fn turning_finds_the_short_way_round() {
        let y = turn_towards(3.0, -3.0, 1.0);
        assert!(y > 3.0, "{y}");
        assert!((turn_towards(0.0, 0.5, 1.0) - 0.5).abs() < 1e-6);
    }
}
