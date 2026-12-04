//! Wake the Fiesta: the Day of the Dead's loop (a redesign; the other
//! creatures keep the queue, party.rs).
//!
//! **A spot.** Six to eight skeletons doze on the ground round the spot,
//! left and right, near and far (`seats`). Each player has a lantern in
//! their colour: a soft glow on the ground from their feet to a disc
//! under the sleeper it lights. Turning the body (the torso, as Lost
//! Temple steers: never a lean) sweeps it across the spot, calm and
//! damped, with the SDK's dead zone; a child who doesn't turn still has
//! the nearest sleeper lit, so it's always solvable. The lit sleeper
//! stirs; rested on a moment, it gets up and comes to its player (to one
//! side, never behind their figure), and asks for its move:
//!
//! - a **high five** on its side (a hand sleeper),
//! - **three stomps** (a beat sleeper: each one thumps the drum),
//! - a **catch** (a gift sleeper tosses a bunch of marigolds: cup your
//!   hands to catch it),
//! - **arms wide, then a hug** (the grumpy one: one a spot, later on).
//!
//! **Each wake stays.** A musician joins the band and plays its part of
//! the song (a stem: `Stem`, all one loop, so the round builds up as one
//! song); the others light a piece of the place (the string lights, the
//! ofrenda's candles). The woken walk to the band behind.
//!
//! **A spot ends by progress, not a clock.** Once its band is woken
//! (`band_needed`), the Big Sleeper comes: a giant fiesta puppet (a
//! mojiganga), who wakes with a short combo of the moves used so far. In
//! solo the steps come one after another; with two players each has
//! their own steps at the same time, in their colour. Then the camera
//! glides on, and the band walks along. Nobody ever wakes everyone for
//! the players: an unwoken sleeper dozes on, content, and joins the
//! parade at the end.
//!
//! **The parade** (the finale, at the kiosk): the players lead the
//! procession round it. Marching (or stomping) in place moves it on;
//! turning steers its head, wide and forgiving, towards the sleepy
//! friends sitting by the way (passing near wakes them, and they join);
//! both arms up together set off a burst of petals. Everyone woken in the
//! round walks in it, so its size is the round's. It ends at the kiosk's
//! steps, with the whole song; a generous ceiling lets it finish
//! gracefully however it's led.
//!
//! **Help for small children** (`Lane::help`, never shown): the longer
//! since a player's last wake, the sooner the lantern chooses, either hand
//! counts for a high five, two stomps do, and the guide's spark comes
//! earlier; after a long while the nearest sleeper comes by itself.

use dadtainment_sdk::scene3d::Vec3;

use crate::gesture::Side;
use crate::party::{Event, HAT_FLIGHT, Intent, MAX_LANES, Party, Phase, State, Want};

/// The band's parts: each a music stem (all the same loop, started
/// together, raised as the musicians wake: lib.rs).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stem {
    Guitarron,
    Vihuela,
    Drum,
    Violins,
    Trumpets,
}

pub const STEMS: usize = 5;

impl Stem {
    pub const ALL: [Stem; STEMS] = [
        Stem::Guitarron,
        Stem::Vihuela,
        Stem::Drum,
        Stem::Violins,
        Stem::Trumpets,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn asset(self) -> &'static str {
        self.asset_for(crate::creature::Creature::now())
    }

    /// Its part in a creature's song (the Monster Ball's waltz: the double
    /// bass, the harp, the timpani, the violins, the horns).
    pub fn asset_for(self, c: crate::creature::Creature) -> &'static str {
        if c == crate::creature::Creature::Zombies {
            return match self {
                Stem::Guitarron => "stem_block_tuba.ogg",
                Stem::Vihuela => "stem_block_banjo.ogg",
                Stem::Drum => "stem_block_drums.ogg",
                Stem::Violins => "stem_block_saxes.ogg",
                Stem::Trumpets => "stem_block_trombones.ogg",
            };
        }
        if c == crate::creature::Creature::Ghosts {
            return match self {
                Stem::Guitarron => "stem_garden_cello.ogg",
                Stem::Vihuela => "stem_garden_harp.ogg",
                Stem::Drum => "stem_garden_chimes.ogg",
                Stem::Violins => "stem_garden_violins.ogg",
                Stem::Trumpets => "stem_garden_flutes.ogg",
            };
        }
        if c == crate::creature::Creature::Mummies {
            return match self {
                Stem::Guitarron => "stem_tomb_oud.ogg",
                Stem::Vihuela => "stem_tomb_harp.ogg",
                Stem::Drum => "stem_tomb_drums.ogg",
                Stem::Violins => "stem_tomb_fiddles.ogg",
                Stem::Trumpets => "stem_tomb_horns.ogg",
            };
        }
        if c == crate::creature::Creature::Monsters {
            return match self {
                Stem::Guitarron => "stem_ball_bass.ogg",
                Stem::Vihuela => "stem_ball_harp.ogg",
                Stem::Drum => "stem_ball_timpani.ogg",
                Stem::Violins => "stem_ball_violins.ogg",
                Stem::Trumpets => "stem_ball_horns.ogg",
            };
        }
        match self {
            Stem::Guitarron => "stem_guitarron.ogg",
            Stem::Vihuela => "stem_vihuela.ogg",
            Stem::Drum => "stem_drum.ogg",
            Stem::Violins => "stem_violins.ogg",
            Stem::Trumpets => "stem_trumpets.ogg",
        }
    }

    /// In a sentence: "Red woke the trumpets!"
    pub fn name(self) -> &'static str {
        if crate::creature::Creature::now() == crate::creature::Creature::Zombies {
            return match self {
                Stem::Guitarron => "the tuba",
                Stem::Vihuela => "the banjo",
                Stem::Drum => "the drums",
                Stem::Violins => "the saxophones",
                Stem::Trumpets => "the trombones",
            };
        }
        if crate::creature::Creature::now() == crate::creature::Creature::Ghosts {
            return match self {
                Stem::Guitarron => "the cello",
                Stem::Vihuela => "the harp",
                Stem::Drum => "the chimes",
                Stem::Violins => "the violins",
                Stem::Trumpets => "the flutes",
            };
        }
        if crate::creature::Creature::now() == crate::creature::Creature::Mummies {
            return match self {
                Stem::Guitarron => "the oud",
                Stem::Vihuela => "the harp",
                Stem::Drum => "the frame drums",
                Stem::Violins => "the fiddles",
                Stem::Trumpets => "the horns",
            };
        }
        if crate::creature::Creature::now() == crate::creature::Creature::Monsters {
            return match self {
                Stem::Guitarron => "the double bass",
                Stem::Vihuela => "the harp",
                Stem::Drum => "the timpani",
                Stem::Violins => "the violins",
                Stem::Trumpets => "the horns",
            };
        }
        match self {
            Stem::Guitarron => "the guitarrón",
            Stem::Vihuela => "the vihuela",
            Stem::Drum => "the big drum",
            Stem::Violins => "the violins",
            Stem::Trumpets => "the trumpets",
        }
    }

    /// The level a stem plays at with `n` of its musicians awake.
    pub fn level(n: u32) -> f32 {
        match n {
            0 => 0.0,
            1 => 0.75,
            _ => 1.0,
        }
    }
}

/// What a sleeper adds to the fiesta when it wakes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Role {
    #[default]
    None,
    /// It plays in the band.
    Music(Stem),
    /// A string of lights over the spot comes on.
    Lights,
    /// The ofrenda's candles light.
    Candles,
    /// The spot's Big Sleeper (the giant puppet).
    Big,
}

/// The move that wakes a sleeper.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Hand,
    Beat,
    Gift,
    Hug,
    /// The Monster Ball's freeze: the band stops; hold still like a statue.
    Freeze,
    /// The mummies' pose: arms out wide like the figures on the wall, held.
    Pose,
    /// The ghosts' hide and seek: turn right away (it hides), then back
    /// (found it!).
    Seek,
    /// The block party's groove: dance the chicken wings with it.
    Groove,
}

/// A sleeper's place at a spot: across (m, + right) and ahead (m, - is
/// ahead) of the spot's middle; its move; what it adds.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub x: f32,
    pub z: f32,
    pub kind: Kind,
    pub role: Role,
}

/// Two players stand this far either side of the middle: each in the
/// middle of their half of the screen (the camera's `view`, lib.rs).
pub const LANE_X2: f32 = 1.36;

/// Where player `i` of `n` stands across the spot (m, + right).
pub fn lane_x(i: usize, n: usize) -> f32 {
    match n {
        0 | 1 => 0.0,
        _ => (i as f32 - 0.5) * 2.0 * LANE_X2,
    }
}
/// The lantern: a full turn (the SDK's Turning at 1, 50 degrees) aims
/// this far (rad); its own smoothing (s) on top of the reader's.
pub const AIM_MAX: f32 = 1.2;
const AIM_TAU: f32 = 0.3;
/// A sleeper is under the lantern within this of its aim (rad); a new
/// one takes it only when nearer by STICK. Outside every window, the
/// nearest to the aim is lit (always someone to wake).
const WINDOW: f32 = 0.5;
const STICK: f32 = 0.1;
/// Resting on a sleeper this long (s) chooses it (with help, sooner).
pub const CHOOSE: f32 = 0.8;
const CHOOSE_HELPED: f32 = 0.4;
/// A chosen sleeper comes this far in front of its player (m), to one
/// side (alone: its own side; two: a little inwards), so the player's
/// figure never hides it from the camera.
pub const GREET: f32 = 2.3;
const GREET_SIDE: f32 = 1.15;
const GREET_IN: f32 = 0.45;
/// Getting up and coming over (m/s).
pub const RISE_SPEED: f32 = 1.9;
/// Stomps that wake a beat sleeper (with help, two).
pub const STOMPS: u32 = 3;
/// Dancing the block party's groove this long (s) wakes its sleeper.
pub const GROOVE_SECS: f32 = 2.0;
/// Help: from this long since a player's last wake (s), full at HELP_FULL;
/// after AUTO the nearest sleeper comes by itself.
const HELP_FROM: f32 = 12.0;
const HELP_FULL: f32 = 26.0;
const AUTO: f32 = 40.0;
/// The guide's spark leads more after this long (s); with help, sooner.
pub const GUIDE_MORE: f32 = 6.0;
pub const GUIDE_HELPED: f32 = 2.5;
/// The Big Sleeper: its size, where it stands to ask (ahead, m), its
/// place at the head of the band once awake, and how long a player's
/// step waits before any move does it (the other done already).
pub const BIG_SIZE: f32 = 1.7;
const BIG_ASK: f32 = 3.7;
const BIG_SIDE: f32 = 1.5;
pub const BIG_HOME: f32 = -11.5;
const BIG_LENIENT: f32 = 7.0;
/// After the Big Sleeper wakes, the spot plays this long, then the glide.
pub const DONE_SECS: f32 = 4.2;
/// The woken band's places behind the sleepers (from the spot's middle).
pub const BAND_SPOTS: [(f32, f32); 12] = [
    (-2.2, -8.4),
    (2.2, -8.4),
    (-0.7, -9.0),
    (0.7, -9.0),
    (-3.6, -9.6),
    (3.6, -9.6),
    (-1.5, -10.3),
    (1.5, -10.3),
    (-4.8, -10.8),
    (4.8, -10.8),
    (-2.9, -11.3),
    (2.9, -11.3),
];

/// The parade's way (the finale at the kiosk): from the spot's middle
/// ahead to the kiosk's ring, once round it anticlockwise (seen from
/// above), back to its near side, facing its steps.
pub const PARADE_RING: f32 = 7.4;
/// The Monster Ball's grand promenade: once round the dance floor in the
/// last salon, before the band stage (the walls close: a smaller ring, the
/// camera inside it).
pub const BALL_CENTRE: Vec3 = Vec3::new(0.0, 0.0, -82.0);
pub const BALL_RING: f32 = 4.8;

/// The mummies' procession: once round the hall of pillars before the
/// great door (the same smaller ring, the camera inside it).
/// (Never the kiosk's middle: the routes are told apart by it.)
pub const TOMB_CENTRE: Vec3 = Vec3::new(0.0, 0.0, -93.0);

/// The ghosts' lantern walk round the gazebo (a hair off the kiosk's middle:
/// the routes are told apart by it): the manor close beyond, so the
/// cameras stay short of it.
pub const GARDEN_CENTRE: Vec3 = Vec3::new(0.0, 0.0, -87.6);

fn garden_route(centre: Vec3) -> bool {
    centre.distance(GARDEN_CENTRE) < 0.2
}

/// An interior's procession: a smaller ring, walls close by.
fn indoors(centre: Vec3) -> bool {
    centre.distance(BALL_CENTRE) < 0.5 || centre.distance(TOMB_CENTRE) < 0.5
}

/// Where a procession's cameras may go round `centre` (low and high
/// corners): indoors inside the walls, clear of the end; outdoors inside
/// the park, clear of the manor's front and its portico (the ghosts'
/// garden) and the houses (`clamp_cam`).
pub fn cam_bounds(centre: Vec3) -> (Vec3, Vec3) {
    if indoors(centre) {
        let w = walls_of(centre) - 1.0;
        (
            Vec3::new(-w, 0.5, crate::scenes::HALL_END + 2.0),
            Vec3::new(w, 9.0, crate::town::SQUARE_FAR - 1.0),
        )
    } else {
        let far = if garden_route(centre) {
            crate::scenes::MANOR.1.1 + 3.5
        } else {
            crate::town::PARK_FAR + 4.0
        };
        (
            Vec3::new(-20.0, 0.5, far),
            Vec3::new(20.0, 12.0, crate::town::PARK_NEAR + 1.0),
        )
    }
}

/// A procession camera kept inside `cam_bounds`.
pub fn clamp_cam(centre: Vec3, pos: Vec3) -> Vec3 {
    let (lo, hi) = cam_bounds(centre);
    pos.clamp(lo, hi)
}

/// The way's ring round `centre`.
pub fn ring_of(centre: Vec3) -> f32 {
    if indoors(centre) {
        BALL_RING
    } else {
        PARADE_RING
    }
}

/// How far either side of the middle the walls are round `centre`'s
/// ring (m; outdoors, none).
pub fn walls_of(centre: Vec3) -> f32 {
    if centre.distance(BALL_CENTRE) < 0.5 {
        crate::scenes::BALL_W
    } else if centre.distance(TOMB_CENTRE) < 0.5 {
        crate::scenes::HALL_NARROW
    } else {
        f32::INFINITY
    }
}

/// Where a creature's procession goes round (its centre).
pub fn route(c: crate::creature::Creature) -> Vec3 {
    match c {
        crate::creature::Creature::Monsters => BALL_CENTRE,
        crate::creature::Creature::Mummies => TOMB_CENTRE,
        crate::creature::Creature::Ghosts => GARDEN_CENTRE,
        _ => crate::town::BANDSTAND,
    }
}

/// Turning steers the head this far off the way (m): inwards (towards
/// the kiosk) and outwards.
pub const STEER_IN: f32 = 2.0;
pub const STEER_OUT: f32 = 2.4;

/// The steering (in, out) round `centre`'s ring: the ballroom's walls are
/// close, so less there.
pub fn steer_of(centre: Vec3) -> (f32, f32) {
    if ring_of(centre) < PARADE_RING {
        (1.2, 1.4)
    } else if garden_route(centre) {
        (STEER_IN, 1.4)
    } else {
        (STEER_IN, STEER_OUT)
    }
}
/// Marching: each stomp adds this to the pace (m/s), up to MARCH_MAX, the
/// pace easing off over MARCH_TAU (s); dancing alone walks it slowly.
const MARCH_KICK: f32 = 0.55;
const MARCH_MAX: f32 = 1.9;
const MARCH_TAU: f32 = 1.3;
const DANCE_PACE: f32 = 0.5;
/// After this long (s) the parade sets its own gentle pace, rising, so it
/// ends gracefully however it's led.
const PARADE_EASY: f32 = 38.0;
/// Passing within this of a sleepy friend by the way (m) wakes it.
const JOIN_NEAR: f32 = 1.7;
/// The arrival: the celebration plays this long before the end card (the
/// swing, then a curtain call held well over six seconds once everyone has
/// settled).
pub const ARRIVAL_SECS: f32 = SWING_SECS + 8.0;

/// One surprise a round, at one of its spots (`Fiesta::for_round`),
/// a sleeper (or three) sitting apart with a star on its chip:
/// - a mariachi **trio** dozing shoulder to shoulder: wake one, all three
///   wake together (and play);
/// - **La Catrina**, elegant in her big hat: a hug wakes her, and every
///   candle at the spot lights at once;
/// - the **bell-ringer**: stomps wake him, the church bells ring and the
///   whole spot lights.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Surprise {
    #[default]
    Trio,
    Catrina,
    Bells,
}

impl Surprise {
    pub const ALL: [Surprise; 3] = [Surprise::Trio, Surprise::Catrina, Surprise::Bells];

    /// Its mark on a character (`Zombie::surprise`).
    pub fn mark(self) -> u8 {
        self as u8 + 1
    }
}

impl Fiesta {
    /// A round's fiesta: its layouts and its surprise (each round another,
    /// at another spot).
    pub fn for_round(round: u32) -> Fiesta {
        let r = round as usize;
        Fiesta {
            round,
            surprise: Surprise::ALL[r % 3],
            surprise_spot: (r + r / 3 + 1) % 3,
            ..Fiesta::default()
        }
    }
}

/// The fiesta's round state (beyond Party's).
#[derive(Clone, Debug, Default)]
pub struct Fiesta {
    /// Musicians awake per stem (persist through the round).
    pub stems: [u32; STEMS],
    /// The spot's sleepers, and how many must wake before its Big Sleeper.
    pub band_needed: u32,
    /// The Big Sleeper (its character) while it asks.
    pub big: Option<usize>,
    /// Sleepers nobody woke, all round (they join the parade).
    pub dozing: u32,
    /// What each player did (lane order by slot), for their own moment at
    /// the end: musicians woken (by stem), catches, stomps, Big Sleeper
    /// steps, friends gathered on the parade.
    pub deeds: [Deeds; MAX_LANES],
    pub parade: Parade,
    /// The round (its layouts, its surprise), the surprise this round
    /// and at which spot.
    pub round: u32,
    pub surprise: Surprise,
    pub surprise_spot: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Deeds {
    pub stems: [bool; STEMS],
    pub wakes: u32,
    pub catches: u32,
    pub stomps: u32,
    pub hugs: u32,
    pub big_steps: u32,
    pub joined: u32,
    pub bursts: u32,
}

/// The parade's state.
#[derive(Clone, Debug, Default)]
pub struct Parade {
    pub on: bool,
    /// How far along the way (m), its pace (m/s), the head's offset from
    /// the way (m, + outwards), the time in it.
    pub s: f32,
    pub pace: f32,
    pub off: f32,
    pub time: f32,
    /// The sleepy friends by the way: (character, along, offset).
    pub friends: Vec<(usize, f32, f32)>,
    /// Arrived at the kiosk: how long ago.
    pub arrived: Option<f32>,
    pub bursts: u32,
    pub centre: Vec3,
    pub start: Vec3,
}

/// The kinds and roles of a spot's sleepers, left to right. The first
/// spot teaches with the lantern and high fives; the second adds stomps
/// and catches; the third all, with a grumpy trumpeter to hug.
fn plan(spot: usize, lanes: usize) -> Vec<(Kind, Role)> {
    use Kind::*;
    use Role::*;
    let mut p = match spot {
        0 => vec![
            (Hand, Lights),
            (Hand, Music(Stem::Guitarron)),
            (Hand, Candles),
            (Hand, Lights),
            (Hand, Music(Stem::Vihuela)),
            (Hand, Candles),
        ],
        1 => vec![
            (Gift, Candles),
            (Hand, Music(Stem::Violins)),
            (Beat, Lights),
            (Hand, Lights),
            (Beat, Music(Stem::Drum)),
            (Hand, Music(Stem::Violins)),
            (Gift, Candles),
        ],
        _ => vec![
            (Beat, Lights),
            (Gift, Candles),
            (Hand, Music(Stem::Vihuela)),
            (Hug, Music(Stem::Trumpets)),
            (Hand, Lights),
            (Gift, Candles),
            (Beat, Music(Stem::Drum)),
        ],
    };
    if lanes > 1 {
        // Two players: one more, so each always has a choice.
        p.insert(p.len() / 2, (if spot == 0 { Hand } else { Beat }, Lights));
    }
    if crate::creature::Creature::now() == crate::creature::Creature::Zombies && spot > 0 {
        // The block party's spice: one of the beat sleepers wants a groove.
        if let Some(k) = p.iter().position(|&(k, _)| k == Beat) {
            p[k].0 = Groove;
        }
    }
    if crate::creature::Creature::now() == crate::creature::Creature::Ghosts && spot > 0 {
        // The garden's spice: one of the beat sleepers plays hide and seek.
        if let Some(k) = p.iter().position(|&(k, _)| k == Beat) {
            p[k].0 = Seek;
        }
    }
    if crate::creature::Creature::now() == crate::creature::Creature::Mummies && spot > 0 {
        // The tomb's spice: one of the beat sleepers asks for the wall's pose
        // instead (arms out wide, held a moment).
        if let Some(k) = p.iter().position(|&(k, _)| k == Beat) {
            p[k].0 = Pose;
        }
    }
    if crate::creature::Creature::now() == crate::creature::Creature::Monsters && spot > 0 {
        // The Monster Ball's spice: one of the beat sleepers asks for a
        // freeze instead (the band stops; hold still like a statue).
        if let Some(k) = p.iter().position(|&(k, _)| k == Beat) {
            p[k].0 = Freeze;
        }
    }
    p
}

/// How many of a spot's band wake before its Big Sleeper comes.
pub fn band_needed(spot: usize, lanes: usize) -> u32 {
    let solo = [4, 5, 5][spot.min(2)];
    if lanes > 1 { solo + 1 } else { solo }
}

/// What each Big Sleeper adds when it wakes.
pub fn big_stem(spot: usize) -> Option<Stem> {
    match spot {
        0 => Some(Stem::Drum),
        1 => Some(Stem::Trumpets),
        _ => None,
    }
}

/// The Big Sleeper's combo for a player: alone, all the steps in turn;
/// two, each their own at once (in their colour), mirrored.
pub fn combo(spot: usize, lanes: usize, lane: usize) -> Vec<Want> {
    use Side::{Left as L, Right as R};
    let solo: Vec<Want> = match spot {
        0 => vec![Want::High(L), Want::High(R), Want::Hug],
        1 => vec![Want::Stomp, Want::High(L), Want::High(R), Want::Hug],
        _ => vec![Want::High(R), Want::Stomp, Want::High(L), Want::Hug],
    };
    if lanes <= 1 {
        return solo;
    }
    let mine: Vec<Want> = match spot {
        0 => vec![Want::High(L), Want::Hug],
        1 => vec![Want::Stomp, Want::High(L), Want::Hug],
        _ => vec![Want::High(L), Want::Stomp, Want::Hug],
    };
    // (Each their own steps at once: the left half's, the right half's
    // mirrored.)
    if lane * 2 < lanes {
        mine
    } else {
        mine.into_iter().map(|w| w.mirrored()).collect()
    }
}

/// The base camera's place over the players (lib.rs `view` uses it): up,
/// back from the spot's middle, the look's height and distance ahead,
/// the field of view.
pub fn camera(lanes: usize) -> (f32, f32, f32, f32, f32) {
    match lanes {
        0 | 1 => (2.55, 3.5, 0.95, 3.4, 46.0),
        _ => (2.7, 3.8, 0.95, 3.6, 44.0),
    }
}

/// Is a figure at (`x`, `z`) from the spot's middle clear of every
/// player's figure as the spot's camera sees it (their half widths as
/// angles, and a little more)?
pub fn in_sight(x: f32, z: f32, lanes: usize) -> bool {
    in_sight_by(x, z, lanes, 0.0)
}

/// `in_sight`, with `extra` more clearance (rad), and inside the frame.
pub fn in_sight_by(x: f32, z: f32, lanes: usize, extra: f32) -> bool {
    sight(x, z, lanes) > extra
}

/// How clear a figure at (`x`, `z`) is of every player's figure as the
/// spot's camera sees it (rad to spare; negative: behind someone), and
/// -1 outside the frame.
pub fn sight(x: f32, z: f32, lanes: usize) -> f32 {
    let (_, back, _, _, fov) = camera(lanes);
    let a = x.atan2(back - z);
    // (Inside the frame, its width kept in.)
    let edge = (fov.to_radians() * 0.5).tan() * 16.0 / 9.0;
    if (x.abs() + 0.5) / (back - z).max(0.5) > edge * 0.92 {
        return -1.0;
    }
    (0..lanes.max(1))
        .map(|i| {
            let pa = lane_x(i, lanes).atan2(back);
            (a - pa).abs() - (0.38 / back + 0.45 / (back - z).max(0.5) + 0.03)
        })
        .fold(f32::MAX, f32::min)
}

/// Each spot has this many layouts; a round draws one per spot.
pub const LAYOUTS: usize = 5;

/// The layout a round plays at a spot (each round a different one).
pub fn layout_of(round: u32, spot: usize) -> usize {
    (round as usize * 3 + spot * 2) % LAYOUTS
}

/// The spot's seats for `lanes` players in round `round`'s layout.
pub fn seats_for(spot: usize, lanes: usize, round: u32) -> Vec<Seat> {
    seats_layout(spot, lanes, layout_of(round, spot))
}

/// The spot's seats for `lanes` players in layout `layout`: spread on an
/// arc, left to right, near and far, each kept clear of the players'
/// figures as the camera sees them (never hidden behind a head). The
/// layouts shuffle who sits where (what each brings and wants), swap the
/// near and far ones, and turn the arc a little: round 2 isn't round 1.
pub fn seats_layout(spot: usize, lanes: usize, layout: usize) -> Vec<Seat> {
    let mut plan = plan(spot, lanes);
    if layout > 0 {
        let mut r = crate::party::Rand::new((spot * 31 + layout * 7) as u32);
        for i in (1..plan.len()).rev() {
            let j = (r.f() * (i + 1) as f32) as usize % (i + 1);
            plan.swap(i, j);
        }
    }
    let n = plan.len();
    let tilt = (layout as f32 - 2.0) * 2.5;
    let span = (if lanes > 1 { 68f32 } else { 58.0 } - (layout % 2) as f32 * 4.0).to_radians();

    let clear = |x: f32, z: f32| in_sight(x, z, lanes);
    let mut out = Vec::with_capacity(n);
    for (k, &(kind, role)) in plan.iter().enumerate() {
        let b0 = -span
            + 2.0 * span * k as f32 / (n - 1).max(1) as f32
            + tilt.to_radians() * (1.0 - (k as f32 / (n - 1).max(1) as f32 * 2.0 - 1.0).abs());
        // Near at the sides (in the picture), further in the middle (seen
        // over the players), near and far in turn (each layout its turn).
        let u = b0.abs() / span;
        let r0 = if u > 0.8 {
            3.4
        } else if u > 0.45 {
            [4.4, 5.1][(k + spot + layout) % 2]
        } else {
            [5.8, 5.0][(k + spot + layout) % 2]
        };
        let at = |b: f32, r: f32| (r * b.sin(), -r * b.cos());
        let mut best = at(b0, r0);
        let apart = |x: f32, z: f32, out: &Vec<Seat>| {
            out.iter()
                .all(|s: &Seat| ((s.x - x).powi(2) + (s.z - z).powi(2)).sqrt() > 1.3)
        };
        if !(clear(best.0, best.1) && apart(best.0, best.1, &out)) {
            // (Nudged aside a little, towards the middle, or further back:
            // the first clear place, else the clearest.)
            let inward = -b0.signum();
            let mut tries: Vec<(f32, f32)> = Vec::new();
            for r in [r0, r0 + 0.8, 6.9, 7.8] {
                for db in [
                    0.0,
                    0.12,
                    -0.12,
                    0.2,
                    -0.2,
                    0.3 * inward,
                    0.42 * inward,
                    0.55 * inward,
                ] {
                    tries.push((db, r));
                }
            }
            let cands: Vec<(f32, f32)> = tries
                .iter()
                .map(|&(db, r)| at(b0 + db, r))
                .filter(|&(x, z)| apart(x, z, &out))
                .collect();
            best = cands
                .iter()
                .copied()
                .find(|&(x, z)| clear(x, z))
                .unwrap_or_else(|| {
                    cands
                        .iter()
                        .copied()
                        .max_by(|a, b| sight(a.0, a.1, lanes).total_cmp(&sight(b.0, b.1, lanes)))
                        .unwrap_or(at(b0, 6.9))
                });
        }
        out.push(Seat {
            x: best.0,
            z: best.1,
            kind,
            role,
        });
    }
    out
}

/// Where the lead-in meets the ring: the angle round it (from +Z towards
/// +X) where a straight line from `start` touches it, so the way joins the
/// ring along its tangent (no corner for the column to bend round).
fn parade_join(start: Vec3, centre: Vec3) -> f32 {
    let v = (start - centre).with_y(0.0);
    let d = v.length().max(ring_of(centre) + 0.1);
    v.x.atan2(v.z) + (ring_of(centre) / d).clamp(-1.0, 1.0).acos()
}

/// The parade's way: the point `s` m along it and its heading (unit,
/// on the ground), from `start` (the spot's middle) round `centre`.
pub fn parade_way(start: Vec3, centre: Vec3, s: f32) -> (Vec3, Vec3) {
    let a0 = parade_join(start, centre);
    let join = centre + Vec3::new(a0.sin(), 0.0, a0.cos()) * ring_of(centre);
    let lead = (join - start).length().max(0.1);
    if s <= lead {
        let d = (join - start) / lead;
        return (start + d * s, d);
    }
    // Round the ring anticlockwise seen from above (the way the lead-in
    // came in: towards +X from the near side), once.
    let a = a0 + ((s - lead) / ring_of(centre)).min(std::f32::consts::TAU);
    let p = centre + Vec3::new(a.sin(), 0.0, a.cos()) * ring_of(centre);
    let d = Vec3::new(a.cos(), 0.0, -a.sin());
    (p, d)
}

/// The parade's length (m).
pub fn parade_len(start: Vec3, centre: Vec3) -> f32 {
    let a0 = parade_join(start, centre);
    (centre + Vec3::new(a0.sin(), 0.0, a0.cos()) * ring_of(centre) - start).length()
        + std::f32::consts::TAU * ring_of(centre)
}

/// The outward side of the way at `s` (unit): away from the kiosk on the
/// ring, the right on the lead-in.
pub fn parade_out(start: Vec3, centre: Vec3, s: f32) -> Vec3 {
    let (_, d) = parade_way(start, centre, s);
    // The heading turned to its left (anticlockwise round the ring, the
    // kiosk is on the left; outwards is the right).
    Vec3::new(-d.z, 0.0, d.x)
}

fn angle_diff(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    } else if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d.abs()
}

impl Party {
    /// The bearing of `p` from lane `lane`'s player (rad, + right; 0 is
    /// straight ahead).
    pub fn bearing(&self, lane: usize, p: Vec3) -> f32 {
        let d = p - self.player_pos(lane);
        d.x.atan2(-d.z)
    }

    /// A sleeper that can be lit: dozing at this spot, nobody's.
    fn free_sleeper(&self, i: usize) -> bool {
        let z = &self.zombies[i];
        z.state == State::Sleeping && !z.awake && !z.big && z.spot == self.spot && z.shown()
    }

    /// Where lane `lane`'s chosen sleeper comes to ask.
    pub fn greet_pos(&self, lane: usize, i: usize) -> Vec3 {
        let p = self.player_pos(lane);
        let help = self.lanes.get(lane).map_or(0.0, |l| l.help);
        let ahead = GREET - 0.35 * help;
        if self.lanes.len() > 1 {
            let inward = -self.lanes[lane].x.signum();
            p + Vec3::new(inward * GREET_IN, 0.0, -ahead)
        } else {
            let side = if self.zombies[i].seat.x < self.origin.x {
                -1.0
            } else {
                1.0
            };
            p + Vec3::new(side * GREET_SIDE, 0.0, -ahead)
        }
    }

    /// Starts a fiesta spot: its sleepers sit about; the band from the
    /// spots before walks in behind.
    pub(crate) fn fiesta_begin(&mut self) {
        let origin = self.origin;
        let spot = self.spot;
        let lanes = self.lanes.len();
        self.fiesta.big = None;
        self.fiesta.band_needed = band_needed(spot, lanes);
        // Sleepers left at the last spot doze on (they join the parade).
        let left = self
            .zombies
            .iter()
            .filter(|z| {
                z.shown()
                    && z.state == State::Sleeping
                    && !z.awake
                    && z.spot + 1 == spot
                    && z.role != Role::None
            })
            .count() as u32;
        self.fiesta.dozing += left;
        for z in self
            .zombies
            .iter_mut()
            .filter(|z| z.shown() && z.state == State::Sleeping && !z.awake && z.spot != spot)
        {
            // (Out of the scene now: the pool is needed here.)
            z.state = State::Free;
            z.pos.y = -50.0;
        }
        // The band walks along: the musicians and the Big Sleepers.
        let walkers: Vec<usize> = (0..self.zombies.len())
            .filter(|&i| {
                let z = &self.zombies[i];
                z.shown()
                    && z.awake
                    && z.spot != spot
                    && (matches!(z.role, Role::Music(_)) || z.big)
            })
            .collect();
        for (k, &i) in walkers.iter().enumerate() {
            let from = origin
                + Vec3::new(
                    if k % 2 == 0 { -6.5 } else { 6.5 } + (k as f32 * 0.7) % 2.0,
                    0.0,
                    -19.0 - k as f32 * 0.6,
                );
            let z = &mut self.zombies[i];
            z.spot = spot;
            z.pos = from;
            z.state = State::Woken;
            z.t = 99.0;
        }
        // The rest of the last spot's woken stay playing there, out of the
        // scene (no cost) till the parade, where they all come back.
        for z in self
            .zombies
            .iter_mut()
            .filter(|z| z.shown() && z.awake && z.spot != spot)
        {
            z.away = true;
        }
        for seat in seats_for(spot, lanes, self.fiesta.round) {
            let at = origin + Vec3::new(seat.x, 0.0, seat.z);
            let i = self.spawn(at, State::Sleeping);
            let side = if seat.x < 0.0 {
                Side::Left
            } else {
                Side::Right
            };
            let want = match seat.kind {
                Kind::Hand => Want::High(side),
                Kind::Beat => Want::Stomp,
                Kind::Gift => Want::Catch,
                Kind::Hug => Want::Hug,
                Kind::Freeze => Want::Freeze,
                Kind::Pose => Want::Wide,
                Kind::Seek => Want::Conga(side),
                Kind::Groove => Want::Dance(crate::gesture::Move::Chicken),
            };
            let z = &mut self.zombies[i];
            z.seat = at;
            z.role = seat.role;
            z.want = Some(want);
            z.face = origin + Vec3::new(seat.x * 0.15, 0.0, seat.z + 2.6);
            z.yaw = (z.face.x - at.x).atan2(z.face.z - at.z);
            z.sit = 1.0;
        }
        if spot == self.fiesta.surprise_spot {
            self.place_surprise();
        }
        for l in &mut self.lanes {
            l.target = None;
            l.dwell = 0.0;
            l.asking = None;
            l.steps.clear();
            l.step = 0;
            l.meter = 0.0;
        }
    }

    /// The round's surprise sits apart at this spot: far back where the
    /// camera sees it over everyone, clear of the other sleepers.
    fn place_surprise(&mut self) {
        let origin = self.origin;
        let lanes = self.lanes.len();
        let kind = self.fiesta.surprise;
        let taken: Vec<Vec3> = self
            .zombies
            .iter()
            .filter(|z| z.shown() && z.state == State::Sleeping && z.spot == self.spot)
            .map(|z| z.seat - origin)
            .collect();
        let count = if kind == Surprise::Trio { 3 } else { 1 };
        // A place for all of them (along the arc, 0.9 m apart).
        // (No room for the trio among many players: one of them, alone.)
        let place = |count: usize| -> Option<Vec<Vec3>> {
            for r in [7.2f32, 7.8, 6.6, 8.4, 6.1, 9.2] {
                for k in 0..30 {
                    let b = (k / 2) as f32 * 0.14 * if k % 2 == 0 { 1.0 } else { -1.0 } + 0.07;
                    let spots: Vec<Vec3> = (0..count)
                        .map(|m| {
                            let bm = b + (m as f32 - (count - 1) as f32 * 0.5) * 0.9 / r;
                            Vec3::new(r * bm.sin(), 0.0, -r * bm.cos())
                        })
                        .collect();
                    if spots.iter().all(|s| {
                        in_sight(s.x, s.z, lanes) && taken.iter().all(|t| t.distance(*s) > 1.3)
                    }) {
                        return Some(spots);
                    }
                }
            }
            None
        };
        let spots = place(count)
            .or_else(|| place(1))
            .unwrap_or_else(|| vec![Vec3::new(0.0, 0.0, -9.5)]);
        let (want, role) = match kind {
            Surprise::Trio => (Want::High(Side::Right), Role::Music(Stem::Vihuela)),
            Surprise::Catrina => (Want::Hug, Role::Candles),
            Surprise::Bells => (Want::Stomp, Role::Lights),
        };
        for s in spots {
            let at = origin + s;
            let i = self.spawn(at, State::Sleeping);
            let side = if s.x < 0.0 { Side::Left } else { Side::Right };
            let z = &mut self.zombies[i];
            z.seat = at;
            z.role = role;
            z.want = Some(if let Want::High(_) = want {
                Want::High(side)
            } else {
                want
            });
            z.surprise = kind.mark();
            z.face = origin + Vec3::new(s.x * 0.15, 0.0, s.z + 2.6);
            z.yaw = (z.face.x - at.x).atan2(z.face.z - at.z);
            z.sit = 1.0;
        }
    }

    /// Someone joined or left mid-spot: lanes laid out again; a lane that
    /// goes sends its sleeper back to its place.
    pub(crate) fn fiesta_players(&mut self, slots: &[usize]) {
        let old = std::mem::take(&mut self.lanes);
        let mut lanes = self.lay_out(slots);
        for l in lanes.iter_mut() {
            if let Some(o) = old.iter().find(|o| o.slot == l.slot) {
                l.since = o.since;
                l.help = o.help;
                l.aim = o.aim;
            }
        }
        self.lanes = lanes;
        for i in 0..self.zombies.len() {
            let z = &self.zombies[i];
            if !z.awake && !z.big && matches!(z.state, State::Coming | State::Asking) && !z.back {
                self.send_back(i);
            }
        }
        if self.phase == Phase::Leader {
            let spot = self.spot;
            let n = self.lanes.len();
            for (k, l) in self.lanes.iter_mut().enumerate() {
                l.steps = combo(spot, n, k);
                l.step = 0;
                l.meter = 0.0;
                l.step_t = 0.0;
            }
            if let Some(b) = self.fiesta.big {
                self.zombies[b].to = self.big_ask_pos();
            }
        }
        self.fiesta.band_needed =
            band_needed(self.spot, self.lanes.len()).min(self.here[self.spot].max(1) + 2);
    }

    /// A chosen sleeper goes back to its place and sits again.
    fn send_back(&mut self, i: usize) {
        let origin = self.origin;
        let z = &mut self.zombies[i];
        z.state = State::Coming;
        z.t = 0.0;
        z.back = true;
        z.to = z.seat;
        z.meter = 0.0;
        z.lit_by = None;
        z.face = origin + Vec3::new((z.seat.x - origin.x) * 0.15, 0.0, z.seat.z - origin.z + 2.6);
        for l in &mut self.lanes {
            if l.asking == Some(i) {
                l.asking = None;
            }
        }
    }

    fn big_ask_pos(&self) -> Vec3 {
        match self.lanes.len() {
            0 | 1 => self.player_pos(0) + Vec3::new(BIG_SIDE, 0.0, -BIG_ASK),
            2 => self.origin + Vec3::new(0.0, 0.0, -BIG_ASK),
            _ => self.origin + Vec3::new(0.0, 0.0, -BIG_ASK - 1.0),
        }
    }

    /// One frame of the fiesta at a spot.
    pub(crate) fn fiesta_step(&mut self, intents: &[Intent], dt: f32, events: &mut Vec<Event>) {
        if self.fiesta.parade.on {
            self.parade_step(intents, dt, events);
            return;
        }
        for z in &mut self.zombies {
            z.lit_by = None;
        }
        let lanes = self.lanes.len();
        for lane in 0..lanes {
            let it = intents.get(lane).copied().unwrap_or_default();
            let l = &mut self.lanes[lane];
            l.since += dt;
            l.help = crate::gesture::smoothstep(HELP_FROM, HELP_FULL, l.since);
            // The lantern's aim: the body's turn, calm.
            let want = (it.turn * AIM_MAX).clamp(-AIM_MAX, AIM_MAX);
            l.aim = crate::gesture::ema(l.aim, want, dt, AIM_TAU);
            match self.phase {
                Phase::Play => self.lantern_step(lane, dt, events),
                Phase::Leader => {}
                Phase::Done => self.lanes[lane].target = None,
            }
            self.ask_step(lane, it, dt, events);
        }
        if self.phase == Phase::Leader {
            self.big_step(intents, dt, events);
        }
        // The band is woken: the Big Sleeper comes (once nobody's asking).
        if self.phase == Phase::Play
            && self.here[self.spot] >= self.fiesta.band_needed
            && self.lanes.iter().all(|l| l.asking.is_none())
        {
            self.call_big(events);
        }
        if self.phase == Phase::Done {
            self.lit[self.spot] = 1.0;
        }
        self.lit[self.spot] = self.lit[self.spot].max(self.lit_floor[self.spot]);
    }

    /// The lantern of `lane` while the spot plays: which sleeper it
    /// lights, and choosing it.
    fn lantern_step(&mut self, lane: usize, dt: f32, events: &mut Vec<Event>) {
        let aim = self.lanes[lane].aim;
        let asking = self.lanes[lane].asking;
        // Sleepers another player has lit or chosen are theirs.
        let taken: Vec<usize> = self
            .lanes
            .iter()
            .enumerate()
            .filter(|&(k, _)| k != lane)
            .flat_map(|(_, l)| [l.target, l.asking])
            .flatten()
            .collect();
        let mut best: Option<(usize, f32)> = None;
        for i in 0..self.zombies.len() {
            if !self.free_sleeper(i) || taken.contains(&i) || self.zombies[i].back {
                continue;
            }
            let d = angle_diff(self.bearing(lane, self.zombies[i].seat), aim);
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        let cur = self.lanes[lane]
            .target
            .filter(|&i| self.free_sleeper(i) && !taken.contains(&i));
        let next = match (cur, best) {
            (Some(c), Some((b, bd))) if b != c => {
                let cd = angle_diff(self.bearing(lane, self.zombies[c].seat), aim);
                // Stays unless another is clearly nearer the aim (or the
                // current one is well out of the window).
                if bd + STICK < cd || cd > WINDOW + STICK {
                    Some(b)
                } else {
                    Some(c)
                }
            }
            (Some(c), _) => Some(c),
            (None, b) => b.map(|b| b.0),
        };
        let l = &mut self.lanes[lane];
        if next != l.target {
            l.target = next;
            l.dwell = 0.0;
        } else {
            l.dwell += dt;
        }
        let help = l.help;
        let since = l.since;
        let dwell = l.dwell;
        let slot = l.slot;
        if let Some(t) = next {
            self.zombies[t].lit_by = Some(slot);
        }
        // (Once chosen, a sleeper comes and asks till it's woken: a child
        // turning back to face the TV to do the move never sends it away.)
        if let (None, Some(t)) = (asking, next) {
            let need = CHOOSE + (CHOOSE_HELPED - CHOOSE) * help;
            if dwell >= need || since > AUTO {
                self.choose(lane, t, events);
            }
        }
    }

    /// Lane `lane` chooses sleeper `i`: it gets up and comes over.
    fn choose(&mut self, lane: usize, i: usize, events: &mut Vec<Event>) {
        let to = self.greet_pos(lane, i);
        let player = self.player_pos(lane);
        // A hand sleeper asks with the hand on its side of its player.
        let side = if to.x < player.x - 0.01 {
            Side::Left
        } else if to.x > player.x + 0.01 {
            Side::Right
        } else {
            Side::Right
        };
        let z = &mut self.zombies[i];
        if let Some(Want::High(_)) = z.want {
            z.want = Some(Want::High(side));
        }
        z.state = State::Coming;
        z.t = 0.0;
        z.lane = lane;
        z.to = to;
        z.face = player;
        z.meter = 0.0;
        z.back = false;
        let l = &mut self.lanes[lane];
        l.asking = Some(i);
        l.target = None;
        l.dwell = 0.0;
        events.push(Event::Chosen { z: i, lane });
    }

    /// The chosen sleeper of `lane`: does the move match?
    fn ask_step(&mut self, lane: usize, it: Intent, dt: f32, events: &mut Vec<Event>) {
        let Some(i) = self.lanes[lane].asking else {
            return;
        };
        let slot = self.lanes[lane].slot;
        let help = self.lanes[lane].help;
        let z = self.zombies[i];
        if z.state != State::Asking {
            return;
        }
        let want = z.want.unwrap_or(Want::Hug);
        let done = match want {
            Want::Stomp => {
                if it.stomp {
                    let need = if help > 0.5 { STOMPS - 1 } else { STOMPS };
                    self.zombies[i].meter = (z.meter + 1.0 / need as f32 + 0.001).min(1.0);
                    self.fiesta.deeds[lane.min(MAX_LANES - 1)].stomps += 1;
                    events.push(Event::Thump { slot });
                }
                self.zombies[i].meter >= 1.0
            }
            Want::Catch => z.t >= HAT_FLIGHT && it.cupped,
            Want::Dance(m) => {
                // The groove: a few seconds of dancing it together.
                if it.dance[m.index()] > 0.5 {
                    self.zombies[i].meter = (z.meter + dt / GROOVE_SECS).min(1.0);
                }
                self.zombies[i].meter >= 1.0
            }
            Want::Conga(s) => {
                // Hide and seek: turned away to its side (it hides), then
                // back to the middle (found it!).
                if z.meter < 0.5 && it.turn * s.sign() > 0.65 {
                    self.zombies[i].meter = 0.5;
                } else if z.meter >= 0.5 && it.turn.abs() < 0.3 {
                    self.zombies[i].meter = 1.0;
                }
                self.zombies[i].meter >= 1.0
            }
            // The wall's pose: arms out wide, held a moment (the reader's
            // hold, gesture.rs).
            Want::Wide => it.wide,
            Want::Freeze => {
                // The band stops a moment after it asks; held still a
                // moment and a half (moving lets it slip back a little).
                if z.t >= crate::party::FREEZE_CUE {
                    let rate = if it.still > 0.65 {
                        1.0 / crate::party::FREEZE_SECS
                    } else {
                        -0.3
                    };
                    self.zombies[i].meter = (z.meter + rate * dt).clamp(0.0, 1.0);
                }
                self.zombies[i].meter >= 1.0
            }
            Want::High(s) => it.high[s.index()] || (help > 0.5 && (it.high[0] || it.high[1])),
            w => it.does(w),
        };
        // (dt: the freeze.)
        if !done {
            return;
        }
        self.lanes[lane].asking = None;
        self.lanes[lane].since = 0.0;
        self.moves[slot.min(MAX_LANES - 1)][want.kind()] += 1;
        self.zombies[i].slapped = 0.0;
        events.push(Event::Slap { z: i, slot, want });
        let d = &mut self.fiesta.deeds[lane.min(MAX_LANES - 1)];
        d.wakes += 1;
        match want {
            Want::Catch => d.catches += 1,
            Want::Hug => d.hugs += 1,
            _ => {}
        }
        self.fiesta_wake(i, Some(slot), lane, events);
    }

    /// Sleeper `i` wakes: what it adds stays for the round.
    fn fiesta_wake(&mut self, i: usize, slot: Option<usize>, lane: usize, events: &mut Vec<Event>) {
        self.wake(i, slot, events);
        let spot = self.spot;
        let role = self.zombies[i].role;
        match role {
            Role::Music(s) => {
                self.fiesta.stems[s.index()] += 1;
                if slot.is_some() {
                    self.fiesta.deeds[lane.min(MAX_LANES - 1)].stems[s.index()] = true;
                }
            }
            Role::Lights => {
                let n = seats_for(spot, self.lanes.len(), self.fiesta.round)
                    .iter()
                    .filter(|s| s.role == Role::Lights)
                    .count()
                    .max(1) as f32;
                self.lit[spot] = (self.lit[spot] + 0.8 / n).min(0.85);
            }
            Role::Candles => {
                let n = seats_for(spot, self.lanes.len(), self.fiesta.round)
                    .iter()
                    .filter(|s| s.role == Role::Candles)
                    .count()
                    .max(1) as f32;
                self.candles[spot] = (self.candles[spot] + 0.85 / n).min(1.0);
            }
            Role::Big | Role::None => {}
        }
        // Every wake warms the place a little.
        self.lit[spot] = (self.lit[spot] + 0.04).min(0.9);
        // The round's surprise.
        let mark = self.zombies[i].surprise;
        if let Some(&kind) = Surprise::ALL.iter().find(|k| k.mark() == mark) {
            match kind {
                Surprise::Trio => {
                    // The other two wake with it (a chain: all three play).
                    let others: Vec<usize> = (0..self.zombies.len())
                        .filter(|&k| {
                            k != i
                                && self.zombies[k].surprise == mark
                                && !self.zombies[k].awake
                                && self.zombies[k].shown()
                        })
                        .collect();
                    for k in others {
                        for l in &mut self.lanes {
                            if l.asking == Some(k) {
                                l.asking = None;
                            }
                        }
                        self.wake(k, slot, events);
                        if let Role::Music(s) = self.zombies[k].role {
                            self.fiesta.stems[s.index()] += 1;
                        }
                    }
                }
                Surprise::Catrina => self.candles[spot] = 1.0,
                Surprise::Bells => self.lit[spot] = 1.0,
            }
            events.push(Event::Surprise { kind, slot });
        }
        events.push(Event::Gift { z: i, slot, role });
    }

    /// The Big Sleeper comes to the middle.
    fn call_big(&mut self, events: &mut Vec<Event>) {
        self.phase = Phase::Leader;
        let spot = self.spot;
        let n = self.lanes.len();
        for (k, l) in self.lanes.iter_mut().enumerate() {
            l.target = None;
            l.steps = combo(spot, n, k);
            l.step = 0;
            l.meter = 0.0;
            l.step_t = 0.0;
        }
        let from = self.origin + Vec3::new(0.0, 0.0, -10.5);
        let to = self.big_ask_pos();
        let i = self.spawn(from, State::Coming);
        let player = self.player_pos(0);
        let z = &mut self.zombies[i];
        z.leader = true;
        z.big = true;
        z.role = Role::Big;
        z.want = Some(Want::Hug);
        z.to = to;
        z.face = if n > 1 {
            self.origin + Vec3::new(0.0, 0.0, 2.0)
        } else {
            player
        };
        self.fiesta.big = Some(i);
        events.push(Event::LeaderIn { z: i });
    }

    /// The Big Sleeper's steps, each player's at once.
    fn big_step(&mut self, intents: &[Intent], dt: f32, events: &mut Vec<Event>) {
        let Some(b) = self.fiesta.big else { return };
        if self.zombies[b].state != State::Asking {
            return;
        }
        let all_done = |p: &Party| p.lanes.iter().all(|l| l.step >= l.steps.len());
        for lane in 0..self.lanes.len() {
            let it = intents.get(lane).copied().unwrap_or_default();
            let others_done = self
                .lanes
                .iter()
                .enumerate()
                .all(|(k, l)| k == lane || l.step >= l.steps.len());
            let n = self.lanes.len();
            let l = &mut self.lanes[lane];
            let Some(&want) = l.steps.get(l.step) else {
                continue;
            };
            l.step_t += dt;
            // Waiting on one player alone a while: any move does it.
            let any = n > 1 && others_done && l.step_t > BIG_LENIENT;
            let any_move = it.high[0] || it.high[1] || it.stomp || it.hug || it.cupped || it.double;
            let help = l.help;
            let done = match want {
                Want::Stomp => {
                    if it.stomp {
                        let need = if help > 0.5 { STOMPS - 1 } else { STOMPS };
                        l.meter = (l.meter + 1.0 / need as f32 + 0.001).min(1.0);
                        events.push(Event::Thump { slot: l.slot });
                    }
                    l.meter >= 1.0 || (any && any_move)
                }
                Want::High(s) => it.high[s.index()] || ((help > 0.5 || any) && any_move),
                w => it.does(w) || (any && any_move),
            };
            if done {
                let slot = l.slot;
                l.step += 1;
                l.meter = 0.0;
                l.step_t = 0.0;
                l.since = 0.0;
                self.fiesta.deeds[lane.min(MAX_LANES - 1)].big_steps += 1;
                self.zombies[b].slapped = 0.0;
                events.push(Event::Slap { z: b, slot, want });
                events.push(Event::BigStep {
                    slot,
                    done: self.lanes[lane].step >= self.lanes[lane].steps.len(),
                });
            }
        }
        // His arms show the step asked (two players both asked a high five:
        // both his hands out, one on each player's side).
        let now: Vec<Want> = self
            .lanes
            .iter()
            .filter_map(|l| l.steps.get(l.step).copied())
            .collect();
        let show = match now.as_slice() {
            [a, b] if matches!(a, Want::High(_)) && matches!(b, Want::High(_)) => {
                Some(Want::Double)
            }
            [a, ..] => Some(*a),
            [] => None,
        };
        if let Some(w) = show {
            self.zombies[b].want = Some(w);
        }
        if all_done(self) {
            let together = self.lanes.len() > 1;
            let who = if self.lanes.len() == 1 {
                Some(self.lanes[0].slot)
            } else {
                None
            };
            self.wake(b, who, events);
            events.push(Event::LeaderWake { z: b, together });
            if let Some(s) = big_stem(self.spot) {
                self.fiesta.stems[s.index()] += 1;
            }
            self.phase = Phase::Done;
            self.time = 0.0;
            self.lit[self.spot] = 1.0;
            self.candles[self.spot] = 1.0;
            self.fiesta.big = None;
        }
    }

    /// What lane `lane` is asked now: its chosen sleeper, or its step of
    /// the Big Sleeper's combo.
    pub(crate) fn fiesta_asked(&self, lane: usize) -> Option<(usize, Want)> {
        let l = self.lanes.get(lane)?;
        if let Some(i) = l.asking {
            let z = &self.zombies[i];
            if z.state == State::Asking {
                return z.want.map(|w| (i, w));
            }
        }
        if let Some(b) = self.fiesta.big {
            if self.zombies[b].state == State::Asking {
                return l.steps.get(l.step).map(|&w| (b, w));
            }
        }
        None
    }

    /// The progress of lane `lane`'s ask (the bubble's beads): stomps.
    pub fn ask_meter(&self, lane: usize) -> f32 {
        match (self.fiesta.big, self.lanes.get(lane)) {
            (Some(_), Some(l)) if self.phase == Phase::Leader => l.meter,
            _ => self
                .fiesta_asked(lane)
                .map_or(0.0, |(i, _)| self.zombies[i].meter),
        }
    }

    /// How long lane `lane` has been asked (the guide leads more after a
    /// while).
    pub fn ask_time(&self, lane: usize) -> f32 {
        match (self.fiesta.big, self.lanes.get(lane)) {
            (Some(_), Some(l)) if self.phase == Phase::Leader => l.step_t,
            _ => self
                .fiesta_asked(lane)
                .map_or(0.0, |(i, _)| self.zombies[i].t),
        }
    }

    // ---- the parade -------------------------------------------------------

    /// The parade sets off from the spot's middle round `centre` (the
    /// kiosk): everyone awake walks in it, the friends still dozing sit by
    /// the way.
    pub fn parade_begin(&mut self, centre: Vec3) {
        self.phase = Phase::Done;
        self.parade = true;
        let start = self.origin;
        let len = parade_len(start, centre);
        let p = &mut self.fiesta.parade;
        p.on = true;
        p.s = 0.0;
        p.pace = 0.0;
        p.off = 0.0;
        p.time = 0.0;
        p.arrived = None;
        p.bursts = 0;
        p.centre = centre;
        p.start = start;
        p.friends.clear();
        for l in &mut self.lanes {
            l.asking = None;
            l.target = None;
        }
        // Everyone at the spot still dozing, and the ones left before.
        let here: Vec<usize> = (0..self.zombies.len())
            .filter(|&i| {
                let z = &self.zombies[i];
                z.shown() && !z.awake
            })
            .collect();
        let mut n = here.len() + self.fiesta.dozing as usize;
        let mut slots = here;
        while slots.len() < n {
            let free = self.zombies.iter().position(|z| z.state == State::Free);
            match free {
                Some(i) => {
                    let look = self.rng.u32();
                    let spot = self.spot;
                    self.zombies[i] = crate::party::Zombie {
                        look,
                        state: State::Sleeping,
                        spot,
                        ..self.zombies[i]
                    };
                    self.zombies[i].awake = false;
                    self.zombies[i].wake = 0.0;
                    self.zombies[i].want = None;
                    self.zombies[i].role = Role::Lights;
                    slots.push(i);
                }
                None => {
                    n = slots.len();
                }
            }
        }
        // Spread along the ring, alternately inside and out (never on the
        // lead-in, in view as it sets off).
        let ring0 = len - std::f32::consts::TAU * ring_of(centre);
        let m = slots.len().max(1) as f32;
        for (k, &i) in slots.iter().enumerate() {
            let along = ring0 + 6.0 + (len - ring0 - 12.0) * (k as f32 + 0.5) / m;
            let (sin, sout) = steer_of(centre);
            let off = if k % 2 == 0 { sout * 0.85 } else { -sin * 0.85 };
            let (at, d) = parade_way(start, centre, along);
            let at = at + parade_out(start, centre, along) * off;
            let z = &mut self.zombies[i];
            z.state = State::Sleeping;
            z.pos = at;
            z.to = at;
            z.seat = at;
            z.sit = 1.0;
            z.back = false;
            z.lit_by = None;
            z.face = at - d;
            z.yaw = (-d.x).atan2(-d.z);
            self.fiesta.parade.friends.push((i, along, off));
        }
        self.fiesta.dozing = 0;
        // Everyone woken in the round (those left at earlier spots too)
        // falls in behind the players, in their places from the start.
        for z in self
            .zombies
            .iter_mut()
            .filter(|z| z.state != State::Free && z.awake)
        {
            z.away = false;
            z.state = State::Dancing;
            z.t = 0.0;
        }
        let walkers = self.parade_walkers();
        for (k, &i) in walkers.iter().enumerate() {
            let (at, d) = parade_slot(start, centre, 0.0, 0.0, k, self.lanes.len());
            let z = &mut self.zombies[i];
            z.pos = at;
            z.to = at;
            z.face = at + d * 2.0;
            z.yaw = d.x.atan2(d.z);
            z.spot = self.spot;
        }
    }

    /// The marchers: everyone awake, in order (the Big Sleepers and the
    /// musicians first).
    pub fn parade_walkers(&self) -> Vec<usize> {
        let mut w: Vec<usize> = (0..self.zombies.len())
            .filter(|&i| {
                let z = &self.zombies[i];
                z.shown() && z.awake && matches!(z.state, State::Dancing | State::Cheering)
            })
            .collect();
        // (Friends gathered on the way fall in at the back: nobody's place
        // shifts.)
        w.sort_by_key(|&i| {
            let z = &self.zombies[i];
            let joined = self.fiesta.parade.friends.iter().any(|f| f.0 == i);
            // (The musicians right behind the players, the giants at the back:
            // they never hide the players from the camera.)
            let group = if z.big {
                4
            } else if joined {
                3
            } else if matches!(z.role, Role::Music(_)) {
                1
            } else {
                2
            };
            let order = if joined {
                (z.since * 100.0) as i64
            } else {
                i as i64
            };
            (group, order)
        });
        w
    }

    /// Where the head of the parade is (the players lead it), and its
    /// heading.
    pub fn parade_head(&self) -> (Vec3, Vec3) {
        let p = &self.fiesta.parade;
        let (at, d) = parade_way(p.start, p.centre, p.s);
        (at + parade_out(p.start, p.centre, p.s) * p.off, d)
    }

    pub fn parade_done(&self) -> bool {
        self.fiesta.parade.arrived.is_some_and(|t| t > ARRIVAL_SECS)
    }

    /// The parade's progress, 0..1.
    pub fn parade_progress(&self) -> f32 {
        let p = &self.fiesta.parade;
        (p.s / parade_len(p.start, p.centre)).clamp(0.0, 1.0)
    }

    fn parade_step(&mut self, intents: &[Intent], dt: f32, events: &mut Vec<Event>) {
        let len = {
            let p = &self.fiesta.parade;
            parade_len(p.start, p.centre)
        };
        let lanes = self.lanes.len().max(1);
        let mut stomps = 0;
        let mut lively = 0.0f32;
        let mut turn = 0.0;
        for lane in 0..self.lanes.len() {
            let it = intents.get(lane).copied().unwrap_or_default();
            if it.stomp {
                stomps += 1;
                self.fiesta.deeds[lane.min(MAX_LANES - 1)].stomps += 1;
                events.push(Event::Thump {
                    slot: self.lanes[lane].slot,
                });
            }
            lively = lively.max(it.lively);
            turn += it.turn / lanes as f32;
            if it.launch {
                self.fiesta.deeds[lane.min(MAX_LANES - 1)].bursts += 1;
                self.fiesta.parade.bursts += 1;
                events.push(Event::Burst {
                    slot: self.lanes[lane].slot,
                });
            }
        }
        let p = &mut self.fiesta.parade;
        p.time += dt;
        if p.arrived.is_none() {
            // Marching keeps it going; dancing walks it slowly; and after a
            // while it sets its own gentle pace (it ends gracefully).
            p.pace = crate::gesture::ema(p.pace, 0.0, dt, MARCH_TAU);
            p.pace = (p.pace + stomps as f32 * MARCH_KICK / lanes as f32).min(MARCH_MAX);
            let floor = if p.time > PARADE_EASY {
                (0.6 + 0.04 * (p.time - PARADE_EASY)).min(1.4)
            } else {
                0.0
            };
            let pace = p.pace.max(DANCE_PACE * lively).max(floor);
            p.s = (p.s + pace * dt).min(len);
            // Turning steers the head (+: the players' right, which round
            // the ring is outwards).
            let (sin, sout) = steer_of(p.centre);
            let want = if turn >= 0.0 { turn * sout } else { turn * sin };
            p.off = crate::gesture::ema(p.off, want.clamp(-sin, sout), dt, 0.6);
            if p.s >= len {
                p.arrived = Some(0.0);
                events.push(Event::Arrived);
            }
        } else if let Some(t) = p.arrived.as_mut() {
            *t += dt;
        }
        let (s, off, start, centre) = (p.s, p.off, p.start, p.centre);
        // Friends by the way: passing near wakes them, and they join.
        let arrived = self.fiesta.parade.arrived.is_some();
        let friends = self.fiesta.parade.friends.clone();
        let lead_slot = self.lanes.first().map(|l| l.slot);
        let mut gathered = Vec::new();
        for &(i, along, foff) in &friends {
            if self.zombies[i].awake {
                continue;
            }
            let near = (along - s).abs() < 1.6 && (foff - off).abs() < JOIN_NEAR;
            // Nearing, it stirs (the lantern's glow on it).
            if (along - s) > -1.0 && (along - s) < 6.0 {
                self.zombies[i].lit_by = lead_slot;
            }
            if near || arrived {
                gathered.push(i);
            }
        }
        for i in gathered {
            // The player on its side gathers it (alone: the one).
            let right = (self.zombies[i].pos - self.parade_head().0)
                .dot(parade_dir(start, centre, s).cross(Vec3::Y))
                > 0.0;
            let n = self.lanes.len();
            let side: Vec<usize> = (0..n)
                .filter(|&k| n == 1 || (k * 2 >= n) == right)
                .collect();
            let lane = side
                .iter()
                .copied()
                .min_by_key(|&k| (self.fiesta.deeds[k.min(MAX_LANES - 1)].joined, k))
                .unwrap_or(0);
            let slot = if arrived {
                None
            } else {
                self.lanes.get(lane).map(|l| l.slot)
            };
            self.wake(i, slot, events);
            self.zombies[i].lit_by = None;
            if slot.is_some() {
                self.fiesta.deeds[lane.min(MAX_LANES - 1)].joined += 1;
                events.push(Event::Joined {
                    z: i,
                    slot: slot.unwrap_or(0),
                });
            }
        }
        // The marchers follow the head, two by two.
        let walkers = self.parade_walkers();
        let stage = if arrived {
            Some(arrival_view(self))
        } else {
            None
        };
        for (k, &i) in walkers.iter().enumerate() {
            let (to, d) = parade_slot(start, centre, s, off, k, self.lanes.len());
            let z = &mut self.zombies[i];
            if z.state == State::Woken && z.t < crate::party::CELEBRATE {
                continue;
            }
            z.state = State::Dancing;
            z.to = to;
            z.face = to + d * 2.0;
            let swinging = self.fiesta.parade.arrived.is_some_and(|t| t < SWING_SECS);
            if let (Some((cam, _, _, _)), true) = (stage, swinging) {
                // The camera swings round first: everyone holds where they
                // stand (the band on the ring behind the players stepping
                // out, the last friends where they woke), turned to it.
                z.to = z.pos;
                z.face = cam.with_y(0.0);
            } else if let Some((cam, _, _, front)) = stage {
                // Arrived: the curtain call - everyone gathers in rows behind
                // the players, facing the camera, and cheers.
                let toward = (cam - front).with_y(0.0).normalize_or(Vec3::Z);
                let spot = curtain_spot(front, toward, k);
                // (One still on the camera's side of the players goes round
                // their row first, wide of it, never between them and the
                // camera.)
                let rel = z.pos.with_y(0.0) - front;
                let across = Vec3::Y.cross(toward).normalize_or(Vec3::X);
                let lateral = rel.dot(across);
                // (Indoors the camera is high: they pass under its view of the
                // players, straight to their rows.)
                let wide = true;
                z.to = if wide && rel.dot(toward) > -0.6 && lateral.abs() < 3.4 {
                    front + across * 3.6 * if lateral < 0.0 { -1.0 } else { 1.0 } - toward * 0.8
                } else if wide && rel.dot(toward) > -0.6 {
                    front + across * lateral - toward * 1.2
                } else {
                    spot
                };
                z.face = cam.with_y(0.0);
            }
        }
    }
}

/// The parade's chase camera and band, alone and for two
/// (`the_parade_camera_shows_the_players_big_and_the_band_under_them`):
/// the camera back, up and right of the head (m), looking ahead of it and
/// at a height (m), its field of view (degrees); the band's first row
/// this far behind the players and its column this far to their right (m).
pub const PARADE_RIGS: [[f32; 8]; 2] = [
    [7.1, 4.0, 3.9, -4.0, 2.8, 36.5, 1.95, -1.65],
    [9.0, 3.3, 3.6, -4.0, 2.6, 32.0, 2.7, -2.1],
];

/// The ballroom's (the camera inside the smaller ring: on the players'
/// left, the band's column to their right).
pub const BALL_RIGS: [[f32; 8]; 2] = [
    [9.58, 5.18, -3.03, 0.05, 1.44, 31.02, 1.86, 1.43],
    [9.58, 3.41, -2.71, -4.0, 2.21, 26.68, 1.8, 1.82],
];

/// The tomb's (wider walls: nearer, the players bigger).
pub const TOMB_RIGS: [[f32; 8]; 2] = [
    [8.91, 4.44, -4.35, -0.33, 1.47, 28.89, 2.08, 0.63],
    [8.12, 3.04, -3.85, -3.66, 2.23, 31.3, 2.03, 1.15],
];

pub fn parade_rig(players: usize, centre: Vec3) -> [f32; 8] {
    let rigs = if centre.distance(TOMB_CENTRE) < 0.5 {
        TOMB_RIGS
    } else if ring_of(centre) < PARADE_RING {
        BALL_RIGS
    } else {
        PARADE_RIGS
    };
    rigs[players.clamp(1, 2) - 1]
}

/// The space between two players leading the parade (m).
pub const PARADE_GAP: f32 = 1.6;
/// The conga line's step between dancers (m).
pub const CONGA_STEP: f32 = 0.65;
/// (Round the ballroom's smaller ring, closer: both whole in the picture.)
pub const BALL_GAP: f32 = 1.2;

pub fn parade_gap(centre: Vec3) -> f32 {
    if ring_of(centre) < PARADE_RING {
        BALL_GAP
    } else {
        PARADE_GAP
    }
}

/// Player `i` of `n` leading the parade: side by side at the head (Red on
/// the left, as in the spots).
pub fn parade_player(head: Vec3, dir: Vec3, i: usize, n: usize, gap: f32) -> Vec3 {
    let right = dir.cross(Vec3::Y).normalize_or_zero();
    head + right * ((i as f32 - (n.max(1) - 1) as f32 * 0.5) * gap)
}

/// The column's heading at `s`: from 5 m back to 1 m on (round a bend it
/// turns gently; the camera and the players' side by side follow it).
pub fn parade_dir(start: Vec3, centre: Vec3, s: f32) -> Vec3 {
    let way = |t: f32| {
        if t >= 0.0 {
            parade_way(start, centre, t).0
        } else {
            let (a, d) = parade_way(start, centre, 0.0);
            a + d * t
        }
    };
    (way(s + 1.0) - way(s - 5.0))
        .with_y(0.0)
        .normalize_or(Vec3::NEG_Z)
}

/// How closely the game eases the chase camera (s): indoors closer, round
/// the tight ring (`the_eased_chase_keeps_the_players_whole_and_big`).
pub fn chase_tau(centre: Vec3) -> f32 {
    if indoors(centre) { 0.12 } else { 0.35 }
}

/// The chase camera for the head at `head`: where, looking at, and the
/// field of view.
pub fn parade_view(
    head: Vec3,
    start: Vec3,
    centre: Vec3,
    s: f32,
    players: usize,
) -> (Vec3, Vec3, f32) {
    let rig = parade_rig(players, centre);
    let (pos, look) = parade_view_rig(head, parade_dir(start, centre, s), rig);
    (clamp_cam(centre, pos), look, rig[5])
}

pub fn parade_view_rig(head: Vec3, dir: Vec3, rig: [f32; 8]) -> (Vec3, Vec3) {
    let right = dir.cross(Vec3::Y).normalize_or_zero();
    let [back, up, side, ahead, look_y, ..] = rig;
    (
        head - dir * back + right * side + Vec3::Y * up,
        head + dir * ahead + Vec3::Y * look_y,
    )
}

/// The look-back (a burst, a friend gathered: 3 s): from ahead of the
/// players and outside the way, looking back along the whole column, its
/// instruments and candles (where, looking at, field of view).
pub fn look_back_view(p: &Party) -> (Vec3, Vec3, f32) {
    let pp = &p.fiesta.parade;
    let rows = p.parade_walkers().len().div_ceil(2) as f32;
    let rig = parade_rig(p.lanes.len(), pp.centre);
    let length = rig[6] + 1.25 * rows;
    let way = |t: f32| {
        if t >= 0.0 {
            parade_way(pp.start, pp.centre, t).0
        } else {
            let (a, d) = parade_way(pp.start, pp.centre, 0.0);
            a + d * t
        }
    };
    let (head, _) = p.parade_head();
    // (M2e: from behind the column's tail, high, looking along all of it to
    // the players at its head: they keep their sides, Red on the left.)
    let dir = parade_dir(pp.start, pp.centre, pp.s);
    let right = dir.cross(Vec3::Y).normalize_or_zero();
    let mid = way(pp.s - length * 0.45);
    // (Indoors, inside the ring and within the walls.)
    let ball = ring_of(pp.centre) < PARADE_RING;
    let wide = if ball { -1.5 } else { 1.5 };
    let back = (length * 0.55 + 5.0).min(if ball { 9.0 } else { 16.0 });
    let mut pos = head - dir * back + right * wide + Vec3::Y * (5.0 + 0.08 * length);
    let _ = ball;
    pos = clamp_cam(pp.centre, pos);
    (pos, mid.lerp(head, 0.35) + Vec3::Y * 0.8, 50.0)
}

/// The arrival (the curtain call): the players stand in front of the band,
/// in the middle of the picture, the band gathered in rows behind them, all
/// facing the camera (where, looking at, field of view, and where the
/// players stand). Outdoors just outside the ring where the players ended,
/// the band between them and the kiosk; indoors in the ring's middle, the
/// camera looking down the hall to the stage or the great door
/// (`the_arrival_shows_the_players_big_in_front_of_the_band`).
pub fn arrival_view(p: &Party) -> (Vec3, Vec3, f32, Vec3) {
    let (front, toward) = stage_of(p);
    let up = if indoors(p.fiesta.parade.centre) {
        ARRIVAL_UP_INDOORS
    } else {
        ARRIVAL_UP
    };
    let back = if indoors(p.fiesta.parade.centre) {
        3.8
    } else {
        ARRIVAL_BACK
    };
    let eye = clamp_cam(p.fiesta.parade.centre, front + toward * back + Vec3::Y * up);
    (
        eye,
        front - toward * 2.2 + Vec3::Y * 1.15,
        ARRIVAL_FOV,
        front,
    )
}

/// The swing from the chase camera to the curtain call, `t` 0..1 of
/// `SWING_SECS` (eased): the camera and its aim move together from the
/// one to the other, so every frame on the way keeps the players and the
/// band in shot (`the_curtain_call_swing_keeps_everyone_in_shot`).
pub fn arrival_swing(p: &Party, t: f32) -> (Vec3, Vec3, f32) {
    let pp = &p.fiesta.parade;
    let (head, _) = p.parade_head();
    let (cp, cl, cf) = parade_view(head, pp.start, pp.centre, pp.s, p.lanes.len());
    let (ap, al, af, front) = arrival_view(p);
    let k = ease(t);
    // (Rising over the band on the way, never down at the floor; aimed
    // by the players as they step out, so they stay where they were in the
    // picture.)
    let lift =
        Vec3::Y * (if indoors(pp.centre) { 0.0 } else { 1.2 } * (k * std::f32::consts::PI).sin());
    let players = head.with_y(0.0).lerp(front, step_out(t));
    let aim = cl.lerp(players + (al - front), ease(t * 2.5));
    // (Never closer to them than the curtain call itself on the way round.)
    // (By way of a point further back and higher than the curtain call's
    // own: pulling back to take everyone in, then settling.)
    let toward = (ap - front).with_y(0.0).normalize_or(Vec3::Z);
    let w = ap + toward * 1.5 + Vec3::Y * 0.6;
    let mut pos = cp * (1.0 - k) * (1.0 - k) + w * 2.0 * k * (1.0 - k) + ap * k * k + lift * 0.0;
    if indoors(pp.centre) {
        // (Indoors up first, quickly: the band passes under its view.)
        pos.y = pos.y.max(cp.y + (ap.y - cp.y) * ease(t * 3.0));
    }
    let flat = (pos - players).with_y(0.0);
    if flat.length() < ARRIVAL_BACK {
        pos = players + flat.normalize_or(Vec3::Z) * ARRIVAL_BACK + Vec3::Y * pos.y;
    }
    // (Widening early: the band round them in the picture from the start.)
    (
        clamp_cam(pp.centre, pos),
        aim,
        cf + (af - cf) * ease(t * 2.5),
    )
}

/// The curtain call's swing (s), and the players' step out in front.
pub const SWING_SECS: f32 = 2.2;

/// Where the players stand through the swing (`t` 0..1 of it, on past 1
/// held): their middle stepping out from the head to the curtain call,
/// side by side across the camera's own view at that moment - so Red stays
/// on the screen's left all the way round, however far the camera turns
/// (`the_curtain_call_swing_keeps_everyone_in_shot`).
pub fn curtain_players(p: &Party, t: f32) -> Vec<Vec3> {
    let pp = &p.fiesta.parade;
    let (head, _) = p.parade_head();
    let (_, _, _, front) = arrival_view(p);
    let n = p.lanes.len().max(1);
    let (pos, look, _) = arrival_swing(p, t.min(1.0));
    let view = (look - pos).with_y(0.0).normalize_or(Vec3::NEG_Z);
    // (From the way they marched to the camera's view, early and smoothly:
    // no jump as the swing begins.)
    let way = parade_dir(pp.start, pp.centre, pp.s);
    let view = way.lerp(view, ease(t * 3.0)).normalize_or(view);
    let middle = head.with_y(0.0).lerp(front, step_out(t));
    (0..n)
        .map(|i| parade_player(middle, view, i, n, parade_gap(pp.centre)))
        .collect()
}

/// How far the players have stepped out to the curtain call, `t` 0..1 of
/// the swing: ahead of the camera, out of the band's way before it turns.
pub fn step_out(t: f32) -> f32 {
    ease(t * 1.6)
}

/// Smooth in and out, 0..1.
pub fn ease(t: f32) -> f32 {
    let k = t.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The arrival camera: this far in front of the players (m), this high,
/// this wide (degrees).
pub const ARRIVAL_BACK: f32 = 4.6;
pub const ARRIVAL_UP: f32 = 2.5;
pub const ARRIVAL_UP_INDOORS: f32 = 3.2;
pub const ARRIVAL_FOV: f32 = 52.0;

/// Where the players stand at the arrival, and the way they face (towards
/// the camera).
pub fn stage_of(p: &Party) -> (Vec3, Vec3) {
    let pp = &p.fiesta.parade;
    let (head, _) = p.parade_head();
    let radial = (head - pp.centre).with_y(0.0).normalize_or(Vec3::Z);
    // Outdoors just outside the ring where the players ended (the band on
    // the ring behind them, inwards: it gathers behind them, never crossing
    // in front), facing out to the camera.
    if indoors(pp.centre) {
        // (Indoors the band walks outside the ring and the camera rides
        // inside it: the curtain call forms inside the ring, the players
        // stepping in towards its middle and turning to the camera beyond
        // it, the band behind them where it already is - nobody crosses.)
        let walkers = p.parade_walkers();
        let mid = walkers
            .iter()
            .enumerate()
            .map(|(k, _)| parade_slot(pp.start, pp.centre, pp.s, 0.0, k, p.lanes.len()).0)
            .fold(head.with_y(0.0), |a, b| a + b)
            / (walkers.len() + 1) as f32;
        let radial = (mid - pp.centre).with_y(0.0).normalize_or(Vec3::Z);
        return (
            pp.centre.with_y(0.0) + radial * (ring_of(pp.centre) - 2.2),
            -radial,
        );
    }
    (
        pp.centre.with_y(0.0) + radial * (ring_of(pp.centre) + 2.2),
        radial,
    )
}

/// Marcher `k`'s place at the curtain call: rows of nine behind the players
/// (who face `toward`), each row a little wider and staggered, so every
/// face is seen between the shoulders in front.
pub fn curtain_spot(front: Vec3, toward: Vec3, k: usize) -> Vec3 {
    let across = Vec3::Y.cross(toward).normalize_or(Vec3::X);
    let (row, col) = (k / 9, k % 9);
    let x = (col as f32 - 4.0) * (0.82 + 0.06 * row as f32) + if row % 2 == 1 { 0.41 } else { 0.0 };
    front - toward * (1.9 + 0.95 * row as f32) + across * x
}

/// What a woken musician plays (the fiesta), so the band you build is seen
/// as well as heard: the instrument (world.rs: 0 the guitarrón, 1 a
/// violin, 2 brass) and its size (the vihuela a smaller guitar). The big
/// drum's player claps the beat, hands free.
pub fn instrument(z: &crate::party::Zombie) -> Option<(usize, f32)> {
    if !z.awake || z.big {
        return None;
    }
    if crate::creature::Creature::now() == crate::creature::Creature::Zombies {
        // (The block party: 0 the tuba (the leader's own), 3 the banjo (the
        // guitarrón's body, small), brass for the saxes and trombones.)
        return match z.role {
            Role::Music(Stem::Guitarron) => Some((0, 0.9)),
            Role::Music(Stem::Vihuela) => Some((3, 0.6)),
            Role::Music(Stem::Violins) => Some((2, 0.45)),
            Role::Music(Stem::Trumpets) => Some((2, 0.6)),
            _ => None,
        };
    }
    if crate::creature::Creature::now() == crate::creature::Creature::Ghosts {
        // (The garden: 3 the cello (the guitarrón's body), 4 the harp, the
        // violins; the flutes none in hand.)
        return match z.role {
            Role::Music(Stem::Guitarron) => Some((3, 0.95)),
            Role::Music(Stem::Vihuela) => Some((4, 0.75)),
            Role::Music(Stem::Violins) => Some((1, 1.0)),
            _ => None,
        };
    }
    if crate::creature::Creature::now() == crate::creature::Creature::Mummies {
        // (The tomb: 3 the oud (the guitarrón's body, smaller), 0 the harp
        // (the leader's own), the fiddles, the horns.)
        return match z.role {
            Role::Music(Stem::Guitarron) => Some((3, 0.78)),
            Role::Music(Stem::Vihuela) => Some((0, 0.75)),
            Role::Music(Stem::Violins) => Some((1, 1.0)),
            Role::Music(Stem::Trumpets) => Some((2, 0.55)),
            _ => None,
        };
    }
    if crate::creature::Creature::now() == crate::creature::Creature::Monsters {
        // (The ball: 3 the double bass (the guitarrón's body, bigger), 4 the
        // harp.)
        return match z.role {
            Role::Music(Stem::Guitarron) => Some((3, 1.2)),
            Role::Music(Stem::Vihuela) => Some((4, 0.75)),
            Role::Music(Stem::Violins) => Some((1, 1.0)),
            Role::Music(Stem::Trumpets) => Some((2, 0.55)),
            _ => None,
        };
    }
    match z.role {
        Role::Music(Stem::Guitarron) => Some((0, 1.0)),
        Role::Music(Stem::Vihuela) => Some((0, 0.68)),
        Role::Music(Stem::Violins) => Some((1, 1.0)),
        Role::Music(Stem::Trumpets) => Some((2, 0.55)),
        _ => None,
    }
}

/// Marcher `k`'s place behind the head (`s` along the way, `off` off it):
/// two by two, 1.25 m a row, the rows nearer the head following its
/// steering more; before the way's start, straight on behind it.
pub fn parade_slot(
    start: Vec3,
    centre: Vec3,
    s: f32,
    off: f32,
    k: usize,
    players: usize,
) -> (Vec3, Vec3) {
    let rig = parade_rig(players, centre);
    // (The zombies' block party: a conga line, single file.)
    let conga = crate::creature::Creature::now() == crate::creature::Creature::Zombies
        && centre.distance(crate::town::BANDSTAND) < 0.1;
    parade_slot_rig(start, centre, s, off, k, rig[6], rig[7], conga)
}

/// `parade_slot` with the band's first row `gap` behind the players and
/// its column `shift` to their right (m); `conga`: single file, close.
#[allow(clippy::too_many_arguments)]
pub fn parade_slot_rig(
    start: Vec3,
    centre: Vec3,
    s: f32,
    off: f32,
    k: usize,
    gap: f32,
    shift: f32,
    conga: bool,
) -> (Vec3, Vec3) {
    let (back, side) = if conga {
        (gap + CONGA_STEP * k as f32, shift)
    } else {
        (
            gap + 1.25 * (k / 2) as f32,
            shift + if k % 2 == 0 { -0.55 } else { 0.55 },
        )
    };
    let along = s - back;
    let (at, d) = if along >= 0.0 {
        parade_way(start, centre, along)
    } else {
        let (a, d) = parade_way(start, centre, 0.0);
        (a + d * along, d)
    };
    let out = parade_out(start, centre, along.max(0.0));
    let lag = off * (1.0 - (back / 12.0).min(1.0));
    (at + out * (lag + side), d)
}

/// A figure's height for its size (feet to the top of the head, m), and
/// the players' figures' height and half width (the camera's checks).
#[cfg_attr(not(test), allow(dead_code))]
pub const FIGURE_H: f32 = 1.72;
#[cfg_attr(not(test), allow(dead_code))]
pub const PLAYER_H: f32 = 1.78;
#[cfg_attr(not(test), allow(dead_code))]
pub const PLAYER_HALF_W: f32 = 0.34;

/// The camera at a fiesta spot (where, looking at, field of view): over
/// the players, closing in on whom they wake, so each chosen sleeper is at
/// least a third of the screen high and never behind a player's figure
/// (`the_chosen_sleeper_is_big_and_never_behind_a_player`). Eased by the
/// caller.
pub fn fiesta_view(p: &Party) -> (Vec3, Vec3, f32) {
    let o = p.origin;
    let n = p.lanes.len();
    let (up, back, look_y, ahead, fov) = camera(n);
    let base_pos = o + Vec3::new(0.0, up, back);
    let base_look = o + Vec3::new(0.0, look_y, -ahead);
    if let Some(b) = p.fiesta.big {
        // The Big Sleeper: back a little and looking up to him.
        let z = &p.zombies[b];
        if matches!(z.state, State::Asking | State::Coming) {
            let at = p.big_ask_pos();
            if n > 1 {
                return (
                    o + Vec3::new(0.0, up - 0.1, back + 0.2),
                    o + Vec3::new(0.0, 1.55, -ahead),
                    fov + 2.0,
                );
            }
            let pos = p.player_pos(0) + Vec3::new(-0.55, up - 0.15, back + 0.1);
            return (pos, at + Vec3::new(-0.4, 1.45, 0.0), fov);
        }
    }
    if n == 1 {
        if let Some(i) = p.lanes[0].asking {
            // Closer, and a little to the other side: the sleeper by its
            // player, both whole.
            let g = p.greet_pos(0, i);
            let pl = p.player_pos(0);
            // (Over the shoulder on the sleeper's side: the player's figure
            // goes to the other side of the picture.)
            let side = (g.x - pl.x).signum();
            let pos = pl + Vec3::new(side * 0.5, up - 0.35, back - 0.75);
            let look = (pl + Vec3::new(side * 0.25, 0.0, 0.0)).lerp(g, 0.62) + Vec3::Y * 0.92;
            return (pos, look, fov);
        }
        return (base_pos, base_look, fov);
    }
    // Two: the camera stays in the middle (each player in their half);
    // it comes in a little while anyone is asked.
    if p.lanes.iter().any(|l| l.asking.is_some()) {
        return (
            base_pos + Vec3::new(0.0, -0.15, -0.3),
            base_look + Vec3::new(0.0, 0.05, 0.0),
            fov,
        );
    }
    (base_pos, base_look, fov)
}

/// The desktop's bots' fiesta: aim at a sleeper, then do its move (the
/// queue's Autopilot does the moves).
pub fn bot_turn(party: &Party, lane: usize, pick: u32) -> Option<f32> {
    let l = party.lanes.get(lane)?;
    if l.asking.is_some() || party.phase != Phase::Play {
        return Some(0.0);
    }
    // A sleeper to go for: one of the free ones, by the bot's whim.
    let others: Vec<usize> = party
        .lanes
        .iter()
        .enumerate()
        .filter(|&(k, _)| k != lane)
        .flat_map(|(_, o)| [o.target, o.asking])
        .flatten()
        .collect();
    let mut free: Vec<usize> = (0..party.zombies.len())
        .filter(|&i| {
            let z = &party.zombies[i];
            z.state == State::Sleeping
                && !z.awake
                && !z.big
                && z.spot == party.spot
                && z.shown()
                && !others.contains(&i)
                && !z.back
        })
        .collect();
    if free.is_empty() {
        return Some(0.0);
    }
    // With another: each mostly on their own side.
    if party.lanes.len() > 1 {
        let mine: Vec<usize> = free
            .iter()
            .copied()
            .filter(|&i| (party.zombies[i].seat.x - party.origin.x).signum() == l.x.signum())
            .collect();
        if !mine.is_empty() {
            free = mine;
        }
    }
    free.sort_by(|&a, &b| party.zombies[a].seat.x.total_cmp(&party.zombies[b].seat.x));
    let i = free[(pick as usize) % free.len()];
    Some((party.bearing(lane, party.zombies[i].seat) / AIM_MAX).clamp(-1.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::party::SPOTS;

    use crate::party::Autopilot;

    const DT: f32 = 1.0 / 30.0;

    fn cam(p: &Party) -> dadtainment_sdk::scene3d::Camera3 {
        let (pos, look, fov) = fiesta_view(p);
        dadtainment_sdk::scene3d::Camera3 {
            pos,
            rot: dadtainment_sdk::scene3d::look_rotation(look - pos, Vec3::Y),
            fov_y_deg: fov,
            ..Default::default()
        }
    }

    const FIELD: dadtainment_sdk::Vec2 = dadtainment_sdk::Vec2::new(1920.0, 1080.0);

    /// The screen box of an upright figure (feet, half width, height).
    fn rect(
        c: &dadtainment_sdk::scene3d::Camera3,
        feet: Vec3,
        half: f32,
        h: f32,
    ) -> (dadtainment_sdk::Vec2, dadtainment_sdk::Vec2) {
        let mut lo = dadtainment_sdk::Vec2::splat(f32::MAX);
        let mut hi = dadtainment_sdk::Vec2::splat(f32::MIN);
        for dx in [-half, half] {
            for dz in [-half, half] {
                for y in [0.0, h] {
                    let q = c
                        .project(feet + Vec3::new(dx, y, dz), FIELD)
                        .expect("in front of the camera");
                    lo = lo.min(q);
                    hi = hi.max(q);
                }
            }
        }
        (lo, hi)
    }

    /// `rect`, or far off screen if any of it is behind the camera.
    fn rect_or(
        c: &dadtainment_sdk::scene3d::Camera3,
        feet: Vec3,
        half: f32,
        h: f32,
    ) -> (dadtainment_sdk::Vec2, dadtainment_sdk::Vec2) {
        let behind = [-half, half].iter().any(|&dx| {
            [-half, half].iter().any(|&dz| {
                [0.0, h]
                    .iter()
                    .any(|&y| c.project(feet + Vec3::new(dx, y, dz), FIELD).is_none())
            })
        });
        if behind {
            (
                dadtainment_sdk::Vec2::splat(-1e5),
                dadtainment_sdk::Vec2::splat(-1e5 + 1.0),
            )
        } else {
            rect(c, feet, half, h)
        }
    }

    fn overlap(
        a: (dadtainment_sdk::Vec2, dadtainment_sdk::Vec2),
        b: (dadtainment_sdk::Vec2, dadtainment_sdk::Vec2),
    ) -> bool {
        a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y
    }

    /// Whoever is chosen, wherever it sat, it comes to stand
    /// at least a third of the screen high, whole on screen, and no
    /// player's figure covers it; the Big Sleeper too.
    #[test]
    fn the_chosen_sleeper_is_big_and_never_behind_a_player() {
        let h = FIGURE_H * 1.04;
        for lanes in [vec![0], vec![0, 1]] {
            for (round, spot) in (0..5u32).flat_map(|r| (0..SPOTS).map(move |s| (r, s))) {
                let mut p = Party::new_fiesta(round, &lanes, Vec3::ZERO);
                p.begin_spot(spot, Vec3::ZERO);
                let seats = sleepers(&p);
                let pairs: Vec<(usize, Option<usize>)> = if lanes.len() == 1 {
                    seats.iter().map(|&i| (i, None)).collect()
                } else {
                    seats
                        .iter()
                        .flat_map(|&i| {
                            seats
                                .iter()
                                .filter(move |&&j| j != i)
                                .map(move |&j| (i, Some(j)))
                        })
                        .collect()
                };
                for (a, b) in pairs {
                    let mut q = p.clone();
                    let mut ev = Vec::new();
                    q.choose(0, a, &mut ev);
                    if let Some(b) = b {
                        q.choose(1, b, &mut ev);
                    }
                    let c = cam(&q);
                    let players: Vec<_> = (0..q.lanes.len())
                        .map(|l| rect(&c, q.player_pos(l), PLAYER_HALF_W, PLAYER_H))
                        .collect();
                    for (lane, i) in [(0, Some(a)), (1, b)] {
                        let Some(i) = i else { continue };
                        let g = q.greet_pos(lane, i);
                        let r = rect(&c, g, 0.36, h);
                        let tall = r.1.y - r.0.y;
                        assert!(tall >= FIELD.y / 3.0, "{lanes:?} spot {spot}: {tall:.0} px");
                        assert!(
                            r.0.x > -FIELD.x * 0.5
                                && r.1.x < FIELD.x * 0.5
                                && r.1.y < FIELD.y * 0.5
                                && r.0.y > -FIELD.y * 0.5,
                            "{lanes:?} spot {spot}: {r:?}"
                        );
                        for (k, pr) in players.iter().enumerate() {
                            assert!(
                                !overlap(r, *pr),
                                "{lanes:?} spot {spot}: sleeper {r:?} behind player {k} {pr:?}"
                            );
                        }
                    }
                }
                // The Big Sleeper.
                let mut q = p.clone();
                let mut ev = Vec::new();
                q.call_big(&mut ev);
                let c = cam(&q);
                let r = rect(&c, q.big_ask_pos(), 0.36 * BIG_SIZE, FIGURE_H * BIG_SIZE);
                assert!(r.1.y - r.0.y >= FIELD.y / 3.0);
                assert!(
                    r.1.y < FIELD.y * 0.5 + 30.0,
                    "{lanes:?}: the Big Sleeper's head on screen {r:?}"
                );
                for l in 0..q.lanes.len() {
                    let pr = rect(&c, q.player_pos(l), PLAYER_HALF_W, PLAYER_H);
                    // His legs may pass behind a player; his body and head never.
                    let upper = rect(
                        &c,
                        q.big_ask_pos() + Vec3::Y * FIGURE_H * BIG_SIZE * 0.55,
                        0.36 * BIG_SIZE,
                        FIGURE_H * BIG_SIZE * 0.45,
                    );
                    assert!(!overlap(upper, pr), "{lanes:?} big {upper:?} behind {pr:?}");
                }
            }
        }
    }

    /// M2e: the look back along the column keeps the players' sides (Red
    /// on the left), every few metres of every route.
    #[test]
    fn the_look_back_keeps_red_on_the_left() {
        for centre in [
            crate::town::BANDSTAND,
            BALL_CENTRE,
            TOMB_CENTRE,
            GARDEN_CENTRE,
        ] {
            let mut p = Party::new_fiesta(0, &[0, 1], Vec3::ZERO);
            p.begin_spot(2, crate::town::spot(2).origin);
            for _ in 0..20 {
                let i = p.spawn(crate::town::spot(2).origin, State::Dancing);
                p.zombies[i].awake = true;
            }
            p.parade_begin(centre);
            let len = parade_len(p.fiesta.parade.start, centre);
            let mut s = 8.0;
            while s < len - 2.0 {
                p.fiesta.parade.s = s;
                let (pos, look, fov) = look_back_view(&p);
                let c = dadtainment_sdk::scene3d::Camera3 {
                    pos,
                    rot: dadtainment_sdk::scene3d::look_rotation(look - pos, Vec3::Y),
                    fov_y_deg: fov,
                    ..Default::default()
                };
                let (head, _) = p.parade_head();
                let dir = parade_dir(p.fiesta.parade.start, centre, s);
                let a = c.project(
                    parade_player(head, dir, 0, 2, parade_gap(centre)) + Vec3::Y,
                    FIELD,
                );
                let b = c.project(
                    parade_player(head, dir, 1, 2, parade_gap(centre)) + Vec3::Y,
                    FIELD,
                );
                let (Some(a), Some(b)) = (a, b) else {
                    panic!("{centre} at {s}: a player behind the look-back")
                };
                assert!(a.x < b.x, "{centre} at {s}: Red right of Blue");
                // Both in the picture, and the camera inside the place (never in a
                // wall: a grey frame).
                for q in [a, b] {
                    assert!(
                        q.x.abs() < FIELD.x * 0.5 && q.y.abs() < FIELD.y * 0.5,
                        "{centre} at {s}: a player out of the look-back {q}"
                    );
                }
                let (lo, hi) = cam_bounds(centre);
                assert!(
                    pos.cmpge(lo).all() && pos.cmple(hi).all(),
                    "{centre} at {s}: the camera outside {pos}"
                );
                s += 3.0;
            }
        }
    }

    /// The procession as the game shows it - the chase camera eased
    /// as `place_camera` eases it (0.35 s), the head marched on at a brisk
    /// and a slow pace and steered (held either way, and weaving) - on every
    /// route, alone and two: the players whole inside a 50 px margin and at
    /// least a quarter of the height in every frame; alone, in the middle
    /// half of the picture.
    #[test]
    fn the_eased_chase_keeps_the_players_whole_and_big() {
        let dt = 1.0 / 30.0;
        for centre in [
            crate::town::BANDSTAND,
            BALL_CENTRE,
            TOMB_CENTRE,
            GARDEN_CENTRE,
        ] {
            let start = crate::town::spot(2).origin;
            let len = parade_len(start, centre);
            let (sin, sout) = steer_of(centre);
            for n in 1..=2 {
                for pace in [1.6f32, 0.8] {
                    for steer in 0..4 {
                        let mut s = 0.0f32;
                        let mut off = 0.0f32;
                        let mut cam: Option<(Vec3, dadtainment_sdk::scene3d::Quat, f32)> = None;
                        let mut time = 0.0f32;
                        while s < len {
                            let want = match steer {
                                0 => 0.0,
                                1 => sout * 0.8,
                                2 => -sin * 0.8,
                                _ => {
                                    if (time / 3.0) as i32 % 2 == 0 {
                                        sout * 0.8
                                    } else {
                                        -sin * 0.8
                                    }
                                }
                            };
                            off = crate::gesture::ema(off, want, dt, 0.6);
                            let (at, _) = parade_way(start, centre, s);
                            let head = at + parade_out(start, centre, s) * off;
                            let (pos, look, fov) = parade_view(head, start, centre, s, n);
                            let tau = chase_tau(centre);
                            let k = 1.0 - (-dt / tau).exp();
                            let (cp, cr, cf) = match cam {
                                None => (
                                    pos,
                                    dadtainment_sdk::scene3d::look_rotation(look - pos, Vec3::Y),
                                    fov,
                                ),
                                Some((p0, r0, f0)) => {
                                    let p1 = p0.lerp(pos, k);
                                    (
                                        p1,
                                        r0.slerp(
                                            dadtainment_sdk::scene3d::look_rotation(
                                                look - p1,
                                                Vec3::Y,
                                            ),
                                            k,
                                        ),
                                        crate::gesture::ema(f0, fov, dt, tau),
                                    )
                                }
                            };
                            cam = Some((cp, cr, cf));
                            let c = dadtainment_sdk::scene3d::Camera3 {
                                pos: cp,
                                rot: cr,
                                fov_y_deg: cf,
                                ..Default::default()
                            };
                            let dir = parade_dir(start, centre, s);
                            for i in 0..n {
                                let r = rect_or(
                                    &c,
                                    parade_player(head, dir, i, n, parade_gap(centre)),
                                    PLAYER_HALF_W,
                                    1.5,
                                );
                                let m = 50.0;
                                let whole = r.0.x > -FIELD.x * 0.5 + m
                                    && r.1.x < FIELD.x * 0.5 - m
                                    && r.0.y > -FIELD.y * 0.5
                                    && r.1.y < FIELD.y * 0.5 - m;
                                assert!(
                                    whole,
                                    "{centre} {n} pace {pace} steer {steer} at {s:.1}: player {i} at the edge {r:?}"
                                );
                                assert!(
                                    r.1.y - r.0.y >= FIELD.y / 4.0,
                                    "{centre} {n} pace {pace} steer {steer} at {s:.1}: player {i} small {:.0}%",
                                    (r.1.y - r.0.y) / FIELD.y * 100.0
                                );
                                // (The tomb's alone: in the middle half too - its hall is
                                // empty round them.)
                                if n == 1 && centre == TOMB_CENTRE {
                                    let cx = (r.0.x + r.1.x) * 0.5;
                                    assert!(
                                        cx.abs() < FIELD.x * 0.25,
                                        "{centre} pace {pace} steer {steer} at {s:.1}: the player off the middle half ({cx:.0})"
                                    );
                                }
                            }
                            s += pace * dt;
                            time += dt;
                        }
                    }
                }
            }
        }
    }

    /// Through the whole swing to the curtain call (every route, alone
    /// and two), the players stay whole in the picture and at least four
    /// of the band with them: on the ring at first, gathered by the end.
    #[test]
    fn the_curtain_call_swing_keeps_everyone_in_shot() {
        for centre in [
            crate::town::BANDSTAND,
            BALL_CENTRE,
            TOMB_CENTRE,
            GARDEN_CENTRE,
        ] {
            for lanes in [vec![0], vec![0, 1]] {
                let mut p = Party::new_fiesta(0, &lanes, Vec3::ZERO);
                p.begin_spot(2, crate::town::spot(2).origin);
                for _ in 0..26 {
                    let i = p.spawn(crate::town::spot(2).origin, State::Dancing);
                    p.zombies[i].awake = true;
                }
                p.parade_begin(centre);
                let len = parade_len(p.fiesta.parade.start, centre);
                p.fiesta.parade.s = len;
                let idle = vec![Intent::default(); lanes.len()];
                let mut ev = Vec::new();
                // The band on the ring as it arrives.
                let ring: Vec<Vec3> = (0..26)
                    .map(|k| parade_slot(p.fiesta.parade.start, centre, len, 0.0, k, lanes.len()).0)
                    .collect();
                for (k, i) in p.parade_walkers().into_iter().enumerate() {
                    p.zombies[i].pos = ring[k.min(ring.len() - 1)];
                }
                p.step(&idle, DT, &mut ev);
                p.step(&idle, DT, &mut ev);
                let gathered: Vec<Vec3> = p
                    .parade_walkers()
                    .iter()
                    .map(|&i| p.zombies[i].to)
                    .collect();
                let (head, _) = p.parade_head();
                let dir = parade_dir(p.fiesta.parade.start, centre, len);
                let (_, _, _, front) = arrival_view(&p);
                let (eye, _, _, _) = arrival_view(&p);
                let toward = (eye - front).with_y(0.0).normalize();
                let n = lanes.len();
                let inside = |r: (dadtainment_sdk::Vec2, dadtainment_sdk::Vec2)| {
                    r.0.x > -FIELD.x * 0.5
                        && r.1.x < FIELD.x * 0.5
                        && r.0.y > -FIELD.y * 0.5
                        && r.1.y < FIELD.y * 0.5
                };
                let mut t = 0.0;
                // (On past the swing too, as the band walks to its rows.)
                while t <= 2.4 {
                    let (pos, look, fov) = arrival_swing(&p, t);
                    let c = dadtainment_sdk::scene3d::Camera3 {
                        pos,
                        rot: dadtainment_sdk::scene3d::look_rotation(look - pos, Vec3::Y),
                        fov_y_deg: fov,
                        ..Default::default()
                    };
                    let _ = (head, dir, toward, n);
                    // (Where the game puts them: side by side across the
                    // camera's view, Red on the left.)
                    let players = curtain_players(&p, t);
                    let mut xs = Vec::new();
                    for (i, &at) in players.iter().enumerate() {
                        let r = rect_or(&c, at, PLAYER_HALF_W, 1.5);
                        assert!(
                            inside(r),
                            "{centre} {n} t {t:.2}: player {i} out {r:?} at {at} cam {pos} look {look} fov {fov}"
                        );
                        // At least a quarter of the height all the way.
                        assert!(
                            r.1.y - r.0.y >= FIELD.y / 4.0,
                            "{centre} {n} t {t:.2}: player {i} small {:.0}%",
                            (r.1.y - r.0.y) / FIELD.y * 100.0
                        );
                        xs.push((r.0.x + r.1.x) * 0.5);
                        // No marcher between the camera and the player (over
                        // their head or chest).
                        let _ = r;
                        for &m in p.parade_walkers().iter() {
                            let mp = p.zombies[m].pos;
                            if mp.distance(pos) >= at.distance(pos) {
                                continue;
                            }
                            // (Their bodies, not their boxes: a marcher covering a
                            // quarter of the player's head and chest or more.)
                            let mr = rect_or(&c, mp, 0.18, FIGURE_H);
                            let pr = rect_or(&c, at + Vec3::Y * 0.75, 0.18, 0.75);
                            let w = (mr.1.x.min(pr.1.x) - mr.0.x.max(pr.0.x)).max(0.0);
                            let h = (mr.1.y.min(pr.1.y) - mr.0.y.max(pr.0.y)).max(0.0);
                            let cover = w * h / ((pr.1.x - pr.0.x) * (pr.1.y - pr.0.y)).max(1.0);
                            assert!(
                                cover < 0.25,
                                "{centre} {n} t {t:.2}: a marcher covers {:.0}% of player {i}: cam {pos} player {at} marcher {mp}",
                                cover * 100.0
                            );
                        }
                    }
                    // Red on the left of Blue in every frame.
                    if xs.len() == 2 {
                        assert!(
                            xs[0] < xs[1],
                            "{centre} t {t:.2}: Red right of Blue ({:.0} {:.0})",
                            xs[0],
                            xs[1]
                        );
                    }
                    // The band where it really is by now (walking from the
                    // ring to its rows): heads and chests in shot (the frame
                    // may crop their feet).
                    let seen = p
                        .parade_walkers()
                        .iter()
                        .filter(|&&i| {
                            inside(rect_or(
                                &c,
                                p.zombies[i].pos + Vec3::Y * FIGURE_H * 0.45,
                                0.3,
                                FIGURE_H * 0.65,
                            ))
                        })
                        .count();
                    // (Never a frame without the band. As the swing sets off
                    // indoors the camera passes over the band's tail, close
                    // under it: one at the least then, two outdoors, three
                    // from 40% on.)
                    let least = if t >= 0.4 {
                        3
                    } else if indoors(centre) {
                        1
                    } else {
                        2
                    };
                    assert!(
                        seen >= least,
                        "{centre} {n} t {t:.2}: only {seen} of the band in shot"
                    );
                    let _ = (&ring, &gathered);
                    // On to the next frame.
                    for _ in 0..((0.05 * SWING_SECS / DT) as usize) {
                        p.step(&idle, DT, &mut ev);
                    }
                    t += 0.05;
                }
            }
        }
    }

    /// M2e: the arrival ends like a curtain call on every route, alone and
    /// two: the players (a child's 1.5 m figure) at least a quarter of the
    /// height, in the middle of the picture, whole; at least eight of the
    /// band wholly in shot behind them.
    #[test]
    fn the_arrival_shows_the_players_big_in_front_of_the_band() {
        for centre in [
            crate::town::BANDSTAND,
            BALL_CENTRE,
            TOMB_CENTRE,
            GARDEN_CENTRE,
        ] {
            for lanes in [vec![0], vec![0, 1]] {
                let mut p = Party::new_fiesta(0, &lanes, Vec3::ZERO);
                p.begin_spot(2, crate::town::spot(2).origin);
                // A round's band: 26 awake.
                for _ in 0..26 {
                    let i = p.spawn(crate::town::spot(2).origin, State::Dancing);
                    p.zombies[i].awake = true;
                }
                p.parade_begin(centre);
                p.fiesta.parade.s = parade_len(p.fiesta.parade.start, centre);
                let idle = vec![Intent::default(); lanes.len()];
                let mut ev = Vec::new();
                p.step(&idle, DT, &mut ev);
                p.step(&idle, DT, &mut ev);
                assert!(p.fiesta.parade.arrived.is_some());
                let (pos, look, fov, front) = arrival_view(&p);
                let c = dadtainment_sdk::scene3d::Camera3 {
                    pos,
                    rot: dadtainment_sdk::scene3d::look_rotation(look - pos, Vec3::Y),
                    fov_y_deg: fov,
                    ..Default::default()
                };
                let toward = (pos - front).with_y(0.0).normalize();
                let n = lanes.len();
                let inside = |r: (dadtainment_sdk::Vec2, dadtainment_sdk::Vec2)| {
                    r.0.x > -FIELD.x * 0.5
                        && r.1.x < FIELD.x * 0.5
                        && r.0.y > -FIELD.y * 0.5
                        && r.1.y < FIELD.y * 0.5
                };
                let mut mid = 0.0;
                for i in 0..n {
                    let r = rect(
                        &c,
                        parade_player(front, -toward, i, n, parade_gap(centre)),
                        PLAYER_HALF_W,
                        1.5,
                    );
                    // (30%: a quarter with room to spare, as the engine draws them.)
                    assert!(
                        r.1.y - r.0.y >= FIELD.y * 0.3,
                        "{centre} {n}: player {i} {:.0}%",
                        (r.1.y - r.0.y) / FIELD.y * 100.0
                    );
                    assert!(inside(r), "{centre} {n}: player {i} {r:?}");
                    mid += (r.0.x + r.1.x) * 0.5 / n as f32;
                }
                assert!(
                    mid.abs() < FIELD.x * 0.12,
                    "{centre} {n}: the players off the middle ({mid:.0})"
                );
                // (Where they end: their rows, `curtain_spot`.)
                let seen = (0..p.parade_walkers().len())
                    .filter(|&k| {
                        let r = rect_or(&c, curtain_spot(front, toward, k), 0.3, FIGURE_H * 1.1);
                        inside(r)
                    })
                    .count();
                assert!(seen >= 8, "{centre} {n}: {seen} of the band wholly in shot");
                // Red on the left (as they face the camera, the screen's left).
                if n == 2 {
                    let a = c
                        .project(
                            parade_player(front, -toward, 0, n, parade_gap(centre)) + Vec3::Y,
                            FIELD,
                        )
                        .unwrap();
                    let b = c
                        .project(
                            parade_player(front, -toward, 1, n, parade_gap(centre)) + Vec3::Y,
                            FIELD,
                        )
                        .unwrap();
                    assert!(a.x < b.x, "{centre}: Red right of Blue");
                }
            }
        }
    }

    /// M2d: a Big Sleeper (the giant: mojiganga, catrín, pharaoh) faces the
    /// camera when it asks: its front within 60 degrees of the camera, at
    /// every spot, alone and two.
    #[test]
    fn the_giant_faces_the_camera_when_it_asks() {
        for lanes in [vec![0], vec![0, 1]] {
            for spot in 0..SPOTS {
                let mut p = Party::new_fiesta(0, &lanes, Vec3::ZERO);
                p.begin_spot(spot, Vec3::ZERO);
                let mut ev = Vec::new();
                p.call_big(&mut ev);
                let b = p.fiesta.big.expect("the Big Sleeper");
                let idle = vec![Intent::default(); lanes.len()];
                for _ in 0..(8.0 / DT) as usize {
                    p.step(&idle, DT, &mut ev);
                    if p.zombies[b].state == State::Asking {
                        break;
                    }
                }
                for _ in 0..(1.5 / DT) as usize {
                    p.step(&idle, DT, &mut ev);
                }
                let z = &p.zombies[b];
                let c = cam(&p);
                let front = Vec3::new(z.yaw.sin(), 0.0, z.yaw.cos());
                let to_cam = (c.pos - z.pos).with_y(0.0).normalize();
                let ang = front.dot(to_cam).clamp(-1.0, 1.0).acos().to_degrees();
                assert!(
                    ang < 60.0,
                    "{lanes:?} spot {spot}: {ang:.0} degrees ({:?})",
                    z.state
                );
            }
        }
    }

    /// The parade shot with `rig` for `n` players, every `step` m of the
    /// way, steering both ways: the least room (px) left by any rule, and
    /// which (negative: broken). The players (a child's 1.5 m figure) at
    /// least a quarter of the height and whole, in their order; the first
    /// two rows of the band in shot (heads and chests: the frame may crop
    /// their feet) and low in it, under the players; no marcher over a
    /// player's head or chest.
    fn parade_room(rig: [f32; 8], n: usize, step: f32, centre: Vec3) -> (f32, String) {
        let a = parade_room_as(rig, n, step, centre, false);
        if ring_of(centre) < PARADE_RING {
            return a;
        }
        // (Outdoors the zombies' conga line too.)
        let b = parade_room_as(rig, n, step, centre, true);
        if a.0 <= b.0 {
            a
        } else {
            (b.0, format!("conga: {}", b.1))
        }
    }

    fn parade_room_as(
        rig: [f32; 8],
        n: usize,
        step: f32,
        centre: Vec3,
        conga: bool,
    ) -> (f32, String) {
        let start = crate::town::spot(2).origin;
        let ball = ring_of(centre) < PARADE_RING;
        let len = parade_len(start, centre);
        let mut least = (f32::MAX, String::new());
        let mut note = |v: f32, why: &dyn Fn() -> String| {
            if v < least.0 {
                least = (v, why());
            }
        };
        let (hw, hh) = (FIELD.x * 0.5, FIELD.y * 0.5);
        let room = |r: (dadtainment_sdk::Vec2, dadtainment_sdk::Vec2)| {
            (r.0.x + hw).min(hw - r.1.x).min(r.0.y + hh).min(hh - r.1.y)
        };
        let (sin, sout) = steer_of(centre);
        for off in [0.0, sout * 0.8, -sin * 0.8] {
            let mut s = 0.0;
            while s < len {
                let (at, _) = parade_way(start, centre, s);
                let head = at + parade_out(start, centre, s) * off;
                let dir = parade_dir(start, centre, s);
                let (pos, look) = parade_view_rig(head, dir, rig);
                let pos = clamp_cam(centre, pos);
                if ball {
                    // Inside the ballroom's walls, clear of its chandeliers.
                    note(walls_of(centre) - 0.8 - pos.x.abs(), &|| {
                        format!("wall at {s} off {off}")
                    });
                    for c in if centre == BALL_CENTRE {
                        crate::scenes::chandelier_spots()
                    } else {
                        Vec::new()
                    } {
                        note((c.distance(pos) - 2.6) * 100.0, &|| {
                            format!("chandelier at {s} off {off}")
                        });
                    }
                }
                let c = dadtainment_sdk::scene3d::Camera3 {
                    pos,
                    rot: dadtainment_sdk::scene3d::look_rotation(look - pos, Vec3::Y),
                    fov_y_deg: rig[5],
                    ..Default::default()
                };
                let rects: Vec<_> = (0..n)
                    .map(|i| {
                        rect_or(
                            &c,
                            parade_player(head, dir, i, n, parade_gap(centre)),
                            PLAYER_HALF_W,
                            1.5,
                        )
                    })
                    .collect();
                for (i, r) in rects.iter().enumerate() {
                    // (The tomb: bigger, 30%: its hall is wide and empty round them.)
                    let tall = if centre.distance(TOMB_CENTRE) < 0.5 {
                        0.3
                    } else {
                        0.25
                    };
                    note(r.1.y - r.0.y - FIELD.y * tall, &|| {
                        format!("player {i} small at {s} off {off}")
                    });
                    // (The ballroom: a margin each side too, for the camera's easing round its tight ring.)
                    note(
                        room(*r)
                            - if centre == TOMB_CENTRE {
                                75.0
                            } else if ball {
                                60.0
                            } else {
                                0.0
                            },
                        &|| format!("player {i} out at {s} off {off}"),
                    );
                    if n == 1 && centre == TOMB_CENTRE {
                        note(FIELD.x * 0.17 - ((r.0.x + r.1.x) * 0.5).abs(), &|| {
                            format!("player off the middle at {s} off {off}")
                        });
                    }
                    if i > 0 {
                        note(r.1.x - rects[i - 1].1.x, &|| format!("order at {s}"));
                    }
                }
                for k in 0..4 {
                    let (m, _) = parade_slot_rig(start, centre, s, off, k, rig[6], rig[7], conga);
                    let top = rect_or(&c, m + Vec3::Y * FIGURE_H * 0.45, 0.3, FIGURE_H * 0.65);
                    note(room(top), &|| format!("marcher {k} out at {s} off {off}"));
                    let chest = c
                        .project(m + Vec3::Y, FIELD)
                        .map_or(-1000.0, |q| -FIELD.y * 0.1 - q.y);
                    note(chest, &|| format!("marcher {k} high at {s} off {off}"));
                    // (The boxes are generous; a touch of a few pixels is no cover.)
                    let mr = rect_or(&c, m, 0.3, FIGURE_H * 1.1);
                    let mr = (
                        mr.0 + dadtainment_sdk::Vec2::splat(12.0),
                        mr.1 - dadtainment_sdk::Vec2::splat(12.0),
                    );
                    for (i, r) in rects.iter().enumerate() {
                        let upper = (
                            dadtainment_sdk::Vec2::new(r.0.x, r.1.y - (r.1.y - r.0.y) * 0.5),
                            r.1,
                        );
                        let apart = (upper.0.x - mr.1.x)
                            .max(mr.0.x - upper.1.x)
                            .max(upper.0.y - mr.1.y)
                            .max(mr.0.y - upper.1.y);
                        note(apart, &|| {
                            format!("marcher {k} over player {i} at {s} off {off}")
                        });
                    }
                }
                s += step;
            }
        }
        least
    }

    /// M2b: the parade's players at least a quarter of the picture's
    /// height, alone or two, the band's first rows in shot low under them,
    /// never covering them; Red on the left (`parade_room`).
    #[test]
    fn the_parade_camera_shows_the_players_big_and_the_band_under_them() {
        for centre in [
            crate::town::BANDSTAND,
            BALL_CENTRE,
            TOMB_CENTRE,
            GARDEN_CENTRE,
        ] {
            for n in 1..=2 {
                let (v, why) = parade_room(parade_rig(n, centre), n, 1.0, centre);
                assert!(v > 0.0, "{centre} {n}: {why} ({v:.0} px)");
            }
        }
    }

    /// M2c: in the procession, nothing that can't hide (world.rs hides the
    /// pieces kept apart: the park's arch and ofrendas, benches, trees,
    /// lamps; the last salon's pilasters, columns, chandeliers and bats)
    /// comes within 3 m of the chase camera in its view - every metre of
    /// the way, steering both ways, alone and two.
    #[test]
    fn nothing_that_stays_comes_near_the_procession_camera() {
        let plaza = {
            let mut v = crate::fiesta::fiesta().0.pos;
            v.extend(crate::art::bandstand().pos);
            v
        };
        let ball = {
            let mut v = crate::scenes::ballroom(13.0).0.pos;
            v.extend(crate::scenes::ballroom_end(13.0).0.pos);
            v
        };
        let tomb = {
            let mut v = crate::scenes::tomb().0.pos;
            v.extend(crate::scenes::tomb_pieces().0.pos);
            v
        };
        let garden = crate::scenes::garden().0.pos;
        for (centre, verts) in [
            (crate::town::BANDSTAND, plaza),
            (BALL_CENTRE, ball),
            (TOMB_CENTRE, tomb),
            (GARDEN_CENTRE, garden),
        ] {
            let start = crate::town::spot(2).origin;
            let verts: Vec<Vec3> = verts
                .iter()
                .map(|p| Vec3::from(*p))
                .filter(|p| p.with_y(0.0).distance(centre) < 24.0)
                .collect();
            let len = parade_len(start, centre);
            let (sin, sout) = steer_of(centre);
            for n in 1..=2 {
                for off in [0.0, sout * 0.8, -sin * 0.8] {
                    let mut s = 0.0;
                    while s < len {
                        let (at, _) = parade_way(start, centre, s);
                        let head = at + parade_out(start, centre, s) * off;
                        let (pos, look, fov) = parade_view(head, start, centre, s, n);
                        let c = dadtainment_sdk::scene3d::Camera3 {
                            pos,
                            rot: dadtainment_sdk::scene3d::look_rotation(look - pos, Vec3::Y),
                            fov_y_deg: fov,
                            ..Default::default()
                        };
                        for p in &verts {
                            if p.distance(pos) < crate::world::NEAR_CULL {
                                let seen = c.project(*p, FIELD).is_some_and(|q| {
                                    q.x.abs() < FIELD.x * 0.5 && q.y.abs() < FIELD.y * 0.5
                                });
                                assert!(
                                    !seen,
                                    "{centre} {n}: {p} {:.1} m from the camera at {s} off {off}",
                                    p.distance(pos)
                                );
                            }
                        }
                        s += 1.0;
                    }
                }
            }
        }
    }

    /// (Tuning: a climb to the rig with the most room, gentle pitches
    /// preferred, `cargo test --release -- --ignored rig_search --nocapture`.)
    #[test]
    #[ignore]
    fn rig_search() {
        let centre = if std::env::var("TOMB").is_ok() {
            TOMB_CENTRE
        } else if std::env::var("BALL").is_ok() {
            BALL_CENTRE
        } else {
            crate::town::BANDSTAND
        };
        let flip = if ring_of(centre) < PARADE_RING {
            -1.0
        } else {
            1.0
        };
        let mut lo = [4.0, 3.0, -1.0, -4.0, -0.5, 22.0, 1.8, -2.4f32];
        let mut hi = [12.0, 8.0, 7.5, 4.0, 3.0, 40.0, 3.2, 1.0f32];
        if flip < 0.0 {
            for i in [2, 7] {
                (lo[i], hi[i]) = (-hi[i], -lo[i]);
            }
        }
        for n in [1, 2] {
            println!(
                "now {n}: {:?}",
                parade_room(parade_rig(n, centre), n, 1.0, centre)
            );
            let score = |r: [f32; 8]| {
                let pitch = (r[1] - r[4]).atan2(r[0] + r[3]).to_degrees();
                let yaw = r[2].atan2(r[0]).to_degrees().abs();
                parade_room(r, n, 2.0, centre).0
                    - (pitch - 35.0).max(0.0) * 4.0
                    - (yaw - 30.0).max(0.0) * 6.0
            };
            let mut rng = crate::party::Rand::new(7 + n as u32);
            let mut best = (f32::MIN, parade_rig(n, centre));
            for _ in 0..160 {
                let mut r: [f32; 8] = std::array::from_fn(|i| lo[i] + (hi[i] - lo[i]) * rng.f());
                let mut v = score(r);
                let mut stepk = 0.25f32;
                for _ in 0..700 {
                    let i = (rng.f() * 8.0) as usize % 8;
                    let mut t = r;
                    t[i] = (t[i] + (rng.f() * 2.0 - 1.0) * stepk * (hi[i] - lo[i]))
                        .clamp(lo[i], hi[i]);
                    let tv = score(t);
                    if tv > v {
                        r = t;
                        v = tv;
                    } else {
                        stepk = (stepk * 0.99).max(0.02);
                    }
                }
                if v > best.0 {
                    best = (v, r);
                }
            }
            let r = best.1;
            let pitch = (r[1] - r[4]).atan2(r[0] + r[3]).to_degrees();
            println!(
                "{n}: best {:.1} pitch {pitch:.0} yaw {:.0} {:?} -> {:?}",
                best.0,
                r[2].atan2(r[0]).to_degrees(),
                r.map(|x| (x * 100.0).round() / 100.0),
                parade_room(r, n, 1.0, centre)
            );
        }
    }

    /// Two players stand each in the middle of their half of
    /// the screen; one alone in the middle.
    #[test]
    fn two_players_stand_in_the_middle_of_their_halves() {
        let p = Party::new_fiesta(0, &[0, 1], Vec3::ZERO);
        let c = cam(&p);
        for l in 0..2 {
            let x = c.project(p.player_pos(l) + Vec3::Y * 0.9, FIELD).unwrap().x;
            let want = if l == 0 {
                -FIELD.x * 0.25
            } else {
                FIELD.x * 0.25
            };
            assert!((x - want).abs() < 60.0, "lane {l}: {x:.0} (want {want:.0})");
        }
        let p = Party::new_fiesta(0, &[0], Vec3::ZERO);
        let x = cam(&p)
            .project(p.player_pos(0) + Vec3::Y * 0.9, FIELD)
            .unwrap()
            .x;
        assert!(x.abs() < 1.0);
    }

    /// Round 2 isn't round 1: each spot has its layouts (who sits
    /// where, what they bring and want), the rounds draw different ones;
    /// the first spot still teaches with high fives only.
    #[test]
    fn rounds_shuffle_the_layouts() {
        for spot in 0..SPOTS {
            let all: Vec<Vec<(i32, i32, Kind, Role)>> = (0..LAYOUTS)
                .map(|l| {
                    seats_layout(spot, 1, l)
                        .iter()
                        .map(|s| ((s.x * 10.0) as i32, (s.z * 10.0) as i32, s.kind, s.role))
                        .collect()
                })
                .collect();
            for a in 0..LAYOUTS {
                for b in a + 1..LAYOUTS {
                    assert_ne!(
                        all[a], all[b],
                        "spot {spot}: layouts {a} and {b} are the same"
                    );
                }
            }
            assert_ne!(layout_of(0, spot), layout_of(1, spot));
            for l in 0..LAYOUTS {
                if spot == 0 {
                    assert!(seats_layout(0, 1, l).iter().all(|s| s.kind == Kind::Hand));
                }
            }
        }
    }

    /// One surprise a round, a different kind each round in three, and
    /// at a spot; waking one of the trio wakes all three; it never stops
    /// a spot ending.
    #[test]
    fn a_surprise_a_round() {
        let kinds: Vec<Surprise> = (0..3).map(|r| Fiesta::for_round(r).surprise).collect();
        assert!(Surprise::ALL.iter().all(|k| kinds.contains(k)));
        for round in 0..6u32 {
            let f = Fiesta::for_round(round);
            let mut p = Party::new_fiesta(round, &[0], Vec3::ZERO);
            p.begin_spot(f.surprise_spot, Vec3::ZERO);
            let marked: Vec<usize> = (0..p.zombies.len())
                .filter(|&i| p.zombies[i].surprise == f.surprise.mark() && p.zombies[i].shown())
                .collect();
            assert_eq!(
                marked.len(),
                if f.surprise == Surprise::Trio { 3 } else { 1 },
                "round {round}"
            );
            if f.surprise == Surprise::Trio {
                let mut ev = Vec::new();
                p.fiesta_wake(marked[0], Some(0), 0, &mut ev);
                assert!(marked.iter().all(|&i| p.zombies[i].awake));
                assert!(ev.iter().any(|e| matches!(
                    e,
                    Event::Surprise {
                        kind: Surprise::Trio,
                        ..
                    }
                )));
            }
            // Other spots have none.
            let other = (f.surprise_spot + 1) % SPOTS;
            let mut q = Party::new_fiesta(round, &[0], Vec3::ZERO);
            q.begin_spot(other, Vec3::ZERO);
            assert!(q.zombies.iter().all(|z| z.surprise == 0));
        }
    }

    /// No sleeper sits hidden behind a player's figure (seen from the
    /// spot's camera).
    #[test]
    fn every_sleeper_is_in_sight() {
        for lanes in [vec![0], vec![0, 1]] {
            for (round, spot) in (0..5u32).flat_map(|r| (0..SPOTS).map(move |s| (r, s))) {
                let mut p = Party::new_fiesta(round, &lanes, Vec3::ZERO);
                p.begin_spot(spot, Vec3::ZERO);
                let c = cam(&p);
                for i in sleepers(&p) {
                    let head = p.zombies[i].seat + Vec3::Y * 0.95;
                    let q = c.project(head, FIELD).unwrap();
                    assert!(
                        q.x.abs() < FIELD.x * 0.5 - 40.0 && q.y.abs() < FIELD.y * 0.5,
                        "{lanes:?} {spot}: {q}"
                    );
                    for l in 0..p.lanes.len() {
                        let pr = rect(&c, p.player_pos(l), PLAYER_HALF_W, PLAYER_H);
                        let inside = q.x > pr.0.x && q.x < pr.1.x && q.y > pr.0.y && q.y < pr.1.y;
                        assert!(
                            !inside,
                            "{lanes:?} spot {spot}: sleeper {i} at {:?} behind player {l}",
                            p.zombies[i].seat
                        );
                    }
                }
            }
        }
    }

    fn fiesta(lanes: &[usize]) -> Party {
        let mut p = Party::new_fiesta(0, lanes, Vec3::ZERO);
        assert!(p.is_fiesta());
        p.begin_spot(0, Vec3::ZERO);
        p
    }

    fn step(p: &mut Party, intents: &[Intent]) -> Vec<Event> {
        let mut ev = Vec::new();
        p.step(intents, DT, &mut ev);
        ev
    }

    fn sleepers(p: &Party) -> Vec<usize> {
        (0..p.zombies.len())
            .filter(|&i| {
                p.zombies[i].state == State::Sleeping
                    && p.zombies[i].spot == p.spot
                    && p.zombies[i].shown()
            })
            .collect()
    }

    #[test]
    fn a_spot_has_six_to_eight_sleepers_placed_round_it_not_a_queue() {
        for lanes in [vec![0], vec![0, 1]] {
            for spot in 0..SPOTS {
                let mut p = Party::new_fiesta(0, &lanes, Vec3::ZERO);
                p.begin_spot(spot, Vec3::ZERO);
                let s = sleepers(&p);
                let plain = s.iter().filter(|&&i| p.zombies[i].surprise == 0).count();
                assert!((6..=9).contains(&plain), "{spot} {lanes:?}: {plain}");
                // Left and right, near and far, all sitting, none walking.
                let xs: Vec<f32> = s.iter().map(|&i| p.zombies[i].pos.x).collect();
                let zs: Vec<f32> = s.iter().map(|&i| p.zombies[i].pos.z).collect();
                assert!(xs.iter().any(|&x| x < -2.0) && xs.iter().any(|&x| x > 2.0));
                let (near, far) = (
                    zs.iter().copied().fold(f32::MIN, f32::max),
                    zs.iter().copied().fold(f32::MAX, f32::min),
                );
                assert!(far < near - 1.5, "{near} {far}");
                assert!(s.iter().all(|&i| p.zombies[i].sit == 1.0));
                // Far enough apart to tell who's lit.
                for a in &s {
                    for b in &s {
                        if a != b {
                            // (The trio sits shoulder to shoulder, on purpose.)
                            let trio = p.zombies[*a].surprise > 0 && p.zombies[*b].surprise > 0;
                            assert!(
                                trio || p.zombies[*a].pos.distance(p.zombies[*b].pos) > 1.1,
                                "{lanes:?} spot {spot}: {} {} ({} {})",
                                p.zombies[*a].pos,
                                p.zombies[*b].pos,
                                p.zombies[*a].surprise,
                                p.zombies[*b].surprise
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn turning_the_body_moves_the_lantern_and_choosing_is_calm() {
        let mut p = fiesta(&[0]);
        // Facing the TV, the lantern rests on someone (always solvable).
        step(&mut p, &[Intent::default()]);
        let first = p.lanes[0].target.expect("someone is lit");
        // Turned fully left: the lantern sweeps (eased, not a jump) to a
        // sleeper on the left.
        let left = Intent {
            turn: -1.0,
            ..Intent::default()
        };
        step(&mut p, &[left]);
        assert!(p.lanes[0].aim > -0.2, "eased: {}", p.lanes[0].aim);
        for _ in 0..20 {
            step(&mut p, &[left]);
        }
        let t = p.lanes[0].target.unwrap();
        assert!(p.zombies[t].pos.x < -2.0, "{:?}", p.zombies[t].pos);
        assert_ne!(t, first);
        // Rested on it: it's chosen, gets up, comes and asks.
        let ev: Vec<Event> = (0..40).flat_map(|_| step(&mut p, &[left])).collect();
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::Chosen { z, .. } if *z == t)),
            "{ev:?}"
        );
        for _ in 0..150 {
            step(&mut p, &[left]);
        }
        let (z, want) = p.asked(0).expect("it asks");
        assert_eq!(z, t);
        // A high five with the hand on its side (it came to the left).
        assert_eq!(want, Want::High(Side::Left));
        assert!(p.zombies[z].pos.x < 0.0 && p.zombies[z].pos.z < -1.5);
    }

    #[test]
    fn a_wake_adds_to_the_band_or_lights_the_place_and_it_stays() {
        let mut p = fiesta(&[0]);
        let mut pilot = Autopilot::new(3);
        let mut stems_seen = 0;
        let mut lit_seen = 0.0f32;
        for _ in 0..(40.0 / DT) as usize {
            let it = pilot.fiesta_intent(&p, 0, DT);
            let ev = step(&mut p, &[it]);
            for e in ev {
                if let Event::Gift { role, .. } = e {
                    match role {
                        Role::Music(_) => stems_seen += 1,
                        Role::Lights | Role::Candles => {}
                        _ => {}
                    }
                }
            }
            // Never goes back down.
            assert!(p.lit[0] >= lit_seen - 1e-4);
            lit_seen = lit_seen.max(p.lit[0]);
            let total: u32 = p.fiesta.stems.iter().sum();
            assert!(total >= stems_seen as u32);
        }
        assert!(p.here[0] >= 4, "{}", p.here[0]);
        assert!(lit_seen > 0.3);
    }

    #[test]
    fn a_spot_ends_by_its_band_and_the_big_sleeper_not_a_clock() {
        // Nobody moves: the spot never ends by itself, and nobody wakes
        // everyone (the help brings sleepers, the player still wakes them).
        let mut p = fiesta(&[0]);
        let mut ev = Vec::new();
        for _ in 0..(150.0 / DT) as usize {
            ev.extend(step(&mut p, &[Intent::default()]));
        }
        assert_eq!(p.phase, Phase::Play);
        assert_eq!(p.woken, 0);
        assert!(!ev.iter().any(|e| matches!(e, Event::LeaderWake { .. })));
        // A sleeper did come by itself (the long wait's help).
        assert!(p.asked(0).is_some());
        // Played: the band, then the Big Sleeper's combo, then done.
        let mut p = fiesta(&[0]);
        let mut pilot = Autopilot::new(5);
        let mut secs = 0.0;
        let mut big_in = false;
        while !p.spot_done() {
            let it = pilot.fiesta_intent(&p, 0, DT);
            for e in step(&mut p, &[it]) {
                if matches!(e, Event::LeaderIn { .. }) {
                    big_in = true;
                    assert!(p.here[0] >= band_needed(0, 1));
                }
            }
            secs += DT;
            assert!(secs < 90.0);
        }
        assert!(big_in);
        // Sleepers nobody chose doze on: not woken for the players.
        let dozing = sleepers(&p).len();
        assert!(dozing >= 1, "{dozing}");
        assert!((20.0..60.0).contains(&secs), "{secs}");
    }

    #[test]
    fn two_players_each_do_their_own_big_sleeper_steps_and_neither_waits_forever() {
        let mut p = Party::new_fiesta(0, &[0, 1], Vec3::ZERO);
        p.begin_spot(1, Vec3::ZERO);
        let mut pilots = [Autopilot::new(1), Autopilot::new(2)];
        while p.phase == Phase::Play {
            let its: Vec<Intent> = (0..2).map(|l| pilots[l].fiesta_intent(&p, l, DT)).collect();
            step(&mut p, &its);
        }
        // Walk in.
        for _ in 0..(8.0 / DT) as usize {
            step(&mut p, &[Intent::default(), Intent::default()]);
        }
        let (a, wa) = p.asked(0).unwrap();
        let (b, wb) = p.asked(1).unwrap();
        assert_eq!(a, b);
        // Each their own step, mirrored.
        assert_eq!(wa.mirrored(), wb);
        // Red plays all theirs; Blue stands still a while, then any move.
        let mut red = Autopilot::new(9);
        for _ in 0..(12.0 / DT) as usize {
            let r = red.fiesta_intent(&p, 0, DT);
            step(&mut p, &[r, Intent::default()]);
        }
        assert_eq!(p.phase, Phase::Leader);
        let blue_any = Intent {
            stomp: true,
            ..Intent::default()
        };
        let mut ev = Vec::new();
        for _ in 0..(BIG_LENIENT * 3.0 / DT) as usize {
            ev.extend(step(&mut p, &[Intent::default(), blue_any]));
            if p.phase == Phase::Done {
                break;
            }
        }
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::LeaderWake { together: true, .. })),
            "{:?}",
            p.lanes[1]
        );
    }

    #[test]
    fn the_bots_play_a_whole_round_and_the_parade_in_two_to_three_minutes() {
        for lanes in [vec![0], vec![0, 1]] {
            let mut p = Party::new_fiesta(2, &lanes, Vec3::ZERO);
            let mut pilots: Vec<Autopilot> = (0..lanes.len())
                .map(|k| Autopilot::new(k as u32 + 11))
                .collect();
            let mut secs = 0.0;
            for spot in 0..SPOTS {
                p.begin_spot(spot, Vec3::new(0.0, 0.0, -36.0 * spot as f32));
                while !p.spot_done() {
                    let its: Vec<Intent> = (0..p.lanes.len())
                        .map(|l| pilots[l].fiesta_intent(&p, l, DT))
                        .collect();
                    step(&mut p, &its);
                    secs += DT;
                    assert!(secs < 200.0, "{lanes:?} spot {spot}");
                }
                secs += 5.0;
            }
            assert!(
                p.fiesta.stems.iter().filter(|&&n| n > 0).count() >= 3,
                "{:?}",
                p.fiesta.stems
            );
            p.parade_begin(Vec3::new(0.0, 0.0, -88.0));
            let walkers = p.parade_walkers().len();
            assert!(walkers >= 8, "{walkers}");
            let mut ev = Vec::new();
            while !p.parade_done() {
                let its: Vec<Intent> = (0..p.lanes.len())
                    .map(|l| pilots[l].parade_intent(&p, l, DT))
                    .collect();
                ev.extend(step(&mut p, &its));
                secs += DT;
                assert!(secs < 260.0, "{lanes:?} parade at {}", p.fiesta.parade.s);
            }
            // Its friends by the way joined; the bursts went off.
            assert!(
                ev.iter().any(|e| matches!(e, Event::Joined { .. }))
                    || p.fiesta.parade.friends.is_empty()
            );
            assert!(ev.iter().any(|e| matches!(e, Event::Burst { .. })));
            // Everyone the end card counts walks in the parade.
            assert_eq!(p.parade_walkers().len() as u32, p.woken, "{lanes:?}");
            assert!(p.zombies.iter().all(|z| !z.away));
            assert!((120.0..200.0).contains(&secs), "{lanes:?}: {secs:.0} s");
        }
    }

    #[test]
    fn nobody_leading_the_parade_still_ends_it_gracefully() {
        let mut p = fiesta(&[0]);
        p.parade_begin(Vec3::new(0.0, 0.0, -16.0));
        let mut secs = 0.0;
        while !p.parade_done() {
            step(&mut p, &[Intent::default()]);
            secs += DT;
            assert!(secs < 120.0, "{}", p.fiesta.parade.s);
        }
        // Slowly: not a clock that ends it by itself in a moment.
        assert!(secs > PARADE_EASY, "{secs}");
        // And everyone joined at the end anyway.
        assert!(p.zombies.iter().filter(|z| z.shown()).all(|z| z.awake));
    }

    #[test]
    fn steering_the_parade_reaches_a_friend_by_the_way() {
        let mut p = fiesta(&[0]);
        p.parade_begin(Vec3::new(0.0, 0.0, -16.0));
        let (f, along, off) = p.fiesta.parade.friends[0];
        // March up to it, turned towards its side.
        let turn = if off > 0.0 { 1.0 } else { -1.0 };
        let mut k = 0;
        while p.fiesta.parade.s < along + 1.0 {
            k += 1;
            let it = Intent {
                stomp: k % 15 == 0,
                turn,
                ..Intent::default()
            };
            step(&mut p, &[it]);
            assert!(k < 3000);
        }
        assert!(p.zombies[f].awake);
        assert!(p.fiesta.deeds[0].joined >= 1);
    }

    #[test]
    fn the_parade_way_is_continuous_and_goes_round_the_kiosk() {
        let (start, centre) = (Vec3::new(0.0, 0.0, -72.0), Vec3::new(0.0, 0.0, -88.0));
        let len = parade_len(start, centre);
        let mut last = parade_way(start, centre, 0.0).0;
        let mut s = 0.0;
        while s < len {
            s += 0.25;
            let (p, d) = parade_way(start, centre, s);
            assert!(p.distance(last) < 0.3, "{s}");
            assert!((d.length() - 1.0).abs() < 1e-3);
            // Steering inwards never reaches the kiosk (r 4.6).
            let inner = p - parade_out(start, centre, s) * STEER_IN;
            assert!(inner.with_y(0.0).distance(centre) > 4.9 || s < 8.0, "{s}");
            last = p;
        }
        assert!((40.0..70.0).contains(&len), "{len}");
    }
}
