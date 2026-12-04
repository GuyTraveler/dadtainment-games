//! Peak Pursuit (id `climb`): read the rock and climb it with your body.
//!
//! A level is one pitch (docs: docs/PEAK-PURSUIT.md):
//! - **Preview**: the camera looks up the route from the ground and pans
//!   it, the easy line's holds and the harder line's glowing in turn, so
//!   the players plan before they start.
//! - **Climb**: each player's climber hangs on four holds (body.rs). The
//!   limb to move next has a ring and a glow on it and, at first, a banner
//!   naming it. The player reaches that limb (any limb: the one they move
//!   is the one that goes) toward a hold: the avatar's limb follows, the
//!   holds it can reach light up in the player's colour, and holding the
//!   reach on one for a moment grabs it (the engine's pinned limbs carry
//!   the hand there in an arc and curl it round). The other limbs hold on
//!   by themselves; one at a time leaves the rock. A stretched stance
//!   shortens the next reach; nobody ever falls.
//! - **Feet are the player's too** (legs.rs): moves go the way a climber
//!   climbs, reach, step up, stand up on it. When a foot is next, the
//!   player drives that knee up (a high step higher): the climber's foot
//!   comes off its hold as the knee rises and goes onto the next foothold
//!   when the knee is up far enough; putting the foot down again, the
//!   climber stands up on it. Measured in the player's own torso lengths,
//!   with dead zones (standing about never steps). When the legs aren't in
//!   the picture the game steps the feet itself. Nobody gets stuck: after
//!   a few seconds the hinted hold comes to the hand and a step asks less.
//!   The easy line hints the next hold; the harder line doesn't.
//! - **Bots** (autoplay, demo=1): a pretend player's body (bot.rs) climbs
//!   through the same reading, knees and all.
//! - **The top**: outdoors, both hands on the lip, a mantle (mantle.rs),
//!   standing on the summit, a celebration. In the gym, both hands on the top holds,
//!   then lowered off on the rope.
//!
//! Levels: Training (the gym, easy line only), Granite Gold. Positive only:
//! praise is rare and warm, moves are a small muted count, never a score.
//!
//! Setup is the SDK's Play Card (docs/SETUP.md in DadTainment): one
//! step, the level, a carousel of the four; it opens on the next level not
//! yet climbed this session (kept in the session memory only). The 6 s
//! route preview after the core's count-in is skipped by raising a hand.
//!
//! Start options (DAD_GAME_ARGS): level=train|granite|seacliff|karst (the
//! card's first pick, or the demo's level),
//! demo=1 (the climbers climb by themselves, no card: renders, the clip),
//! players=1|2 with demo, line=easy|hard (the demo's line), seed=<n>,
//! preview=0 (no route preview), freeze=<secs> (stop the demo then),
//! trace=1 (log the next limb and its hold, for a pose feed),
//! wide=<m> (desktop renders only: the cameras back off that far, for the
//! launcher card; never in play), look_up=<m> (with wide: the camera that
//! much lower, looking up the tower; negative: higher, looking down),
//! sky=1|2 (desktop renders only, like wide: Granite's sky deeper blue),
//! shadows=0..2 (the sun's shadow cascades; default 2, a phone
//! scenery::PHONE_CASCADES).

mod body;
mod bot;
mod dyno;
mod geo;
mod legs;
mod mantle;
mod route;
mod scenery;
mod sfx;
mod shaders;
mod track;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::ui::{CardEvent, Opt, PLAYER_COLORS, PlayCard, Step};
use dadtainment_sdk::{Color, Ctx, Game, MeshId, Node, Shape, Tf, Vec2, export_game, landmark};

use body::{Dims, balance, candidates, hang, next_move_for, placement};
use bot::{ClimbBot, Want, Who};
use dyno::DynoReader;
use geo::{Rng, lump, rope_route, torus, tube};
use legs::{LegReader, Legs};
use route::{Kind, Line, Route, Setting, grip_point, line_index};
use scenery::{Level, Place, c, lin};
use track::Learn;

/// The avatars' size (the Cartoon body is about 1.55 m; this makes a
/// grown climber).
const SCALE: f32 = 1.15;
/// The lanes' x for one and for two players.
const LANES: [[f32; 2]; 2] = [[0.0, 0.0], [-1.7, 1.7]];
/// Reaching a hand onto a hold: within this of it (m, easy/harder) for
/// this long (s).
const CAPTURE: [f32; 2] = [0.3, 0.22];
const DWELL: [f32; 2] = [0.3, 0.42];
/// A limb reaching toward a hold it can take (nearer it than its own,
/// within this, m) leaves its hold and follows the player's.
const REACH_ZONE: f32 = 0.55;
/// The player's reach is the climber's times this (a straight arm reaches
/// the next hold: the climber pulls up on the other as it goes).
const ARM_GAIN: f32 = 1.5;
/// The cue names the next limb for the first moves and after this long
/// without one (s).
const CUE_IDLE: f32 = 4.0;
/// The assist (s without a move, easy/harder line): from then over 4 s
/// the hinted hold comes to a raised hand and the capture grows.
const HAND_ASSIST: [f32; 2] = [4.0, 5.0];
/// A step's assist: from then over 6 s it asks less of the knee.
const FOOT_ASSIST: f32 = 6.0;
/// The legs out of the picture: the game steps the foot after this (s).
const FEET_AUTO: f32 = 1.0;
/// The legs in the picture but no knee lift read (a webcam at TV distance,
/// a child who only reaches): the game steps the foot after this (s), well
/// past the step's assist, so nobody is ever stuck on a foothold.
const FEET_LATE: f32 = 9.0;
/// The free hand drawn where the player's reach is: a new target only
/// past this (m), so the engine's arcs never wobble on jitter.
const HAND_QUANT: f32 = 0.03;
/// The demo climber's pace (s per move).
const DEMO_PACE: f32 = 1.15;
const PREVIEW: f32 = 6.0;
/// A level outdoors is three pitches with a rest ledge between them (the
/// third starts with the dyno); the gym is one.
const PITCHES: [usize; 3] = [6, 6, 5];
/// The pitch that starts with the dyno, and how far its first holds are
/// over the ledge (out of reach standing: the climber leaps for them).
const DYNO_PITCH: usize = 2;
const DYNO_GAP: f32 = 0.5;
/// Resting on a ledge (s, after standing up on it).
const REST: f32 = 6.0;
/// The cameras' view directions on a climber (body.rs drawn_place_in):
/// a climber's own camera (from behind and to the left, and higher
/// outdoors), and the two players' shared one on the left lane and on the
/// right (square on, and from the middle of the pair: from the right for
/// the left lane).
const OWN_VIEWS: [[f32; 3]; 2] = [[1.95, 0.0, -2.8], [2.65, -0.85, -3.4]];
const SHARED_LEFT: [[f32; 3]; 3] = [[0.0, -0.3, -3.4], [-1.6, -0.3, -3.4], [-1.6, -1.0, -3.4]];
const SHARED_RIGHT: [[f32; 3]; 3] = [[0.0, -0.3, -3.4], [1.6, -0.3, -3.4], [1.6, -1.0, -3.4]];
/// The leap: crouched until, in the air until (the hands catch), done (s).
const LEAP_CROUCH: f32 = 0.35;
const LEAP_CATCH: f32 = 0.8;
const LEAP: f32 = 1.0;
/// The least time between two praises (s; the first move's aside).
const PRAISE_GAP: f32 = 18.0;

/// A climber on a rest ledge: since when (the mantle onto it), its top,
/// whether the next pitch starts with the dyno, standing yet.
#[derive(Clone, Copy, Debug)]
struct Ledge {
    at: f32,
    ly: f32,
    dyno: bool,
    stood: bool,
}

fn pcol(slot: usize) -> Color {
    PLAYER_COLORS[slot % 4]
}

/// The levels on the card, in order (the gentlest first).
const LEVELS: [Level; 4] = [
    Level::Training,
    Level::Granite,
    Level::SeaCliff,
    Level::Karst,
];

/// The session memory's key for the levels climbed to the top this
/// session (their ids, comma separated, the latest last).
const PLAYED: &str = "climb.played";

/// A raised hand skips the rest of the route preview: it runs this many
/// times faster (the camera glides on to the climb, no cut).
const PREVIEW_HURRY: f32 = 5.0;

impl Level {
    fn id(self) -> &'static str {
        match self {
            Level::Training => "train",
            Level::Granite => "granite",
            Level::SeaCliff => "seacliff",
            Level::Karst => "karst",
        }
    }

    fn from_id(id: &str) -> Option<Level> {
        LEVELS.into_iter().find(|l| l.id() == id)
    }

    fn name(self) -> &'static str {
        match self {
            Level::Training => "TRAINING GYM",
            Level::Granite => "GRANITE GOLD",
            Level::SeaCliff => "SEA CLIFF",
            Level::Karst => "INK KARST",
        }
    }

    fn blurb(self) -> &'static str {
        match self {
            Level::Training => "Big holds, one easy line",
            Level::Granite => "Sunny rock over a valley",
            Level::SeaCliff => "A sunset over the sea",
            Level::Karst => "Misty stone towers",
        }
    }
}

/// The level the card opens on: the next one not yet climbed this session
/// after the latest climbed (`played`: ids, comma separated); nothing
/// climbed yet, the gym; all climbed, the one after the latest.
fn next_level(played: &str) -> Level {
    let done: Vec<Level> = played.split(',').filter_map(Level::from_id).collect();
    let Some(&last) = done.last() else {
        return Level::Training;
    };
    let at = LEVELS.iter().position(|&l| l == last).unwrap_or(0);
    (1..=LEVELS.len())
        .map(|k| LEVELS[(at + k) % LEVELS.len()])
        .find(|l| !done.contains(l))
        .unwrap_or(LEVELS[(at + 1) % LEVELS.len()])
}

/// The card's scene swap: the answer rests this long (s) before the view
/// dips, a seat change longer; the dip (out and back in, s).
const CARD_SETTLE: f32 = 0.4;
const CARD_SEATS_SETTLE: f32 = 1.2;
const CARD_DIP: f32 = 0.5;
/// The card's camera, the same for every level: this far back (m) from the
/// climbers, looking this far over their chests (m), so each climber
/// stands whole under the card's band and its "how" line.
const CARD_DIST: f32 = 8.5;
const CARD_LIFT: f32 = 0.8;
/// The veil's steps, faint to solid.
const VEIL_STEPS: usize = 9;

/// The climbers behind the card: the seated players (Red, Blue), or Red's
/// climber standing in while nobody is seated.
fn card_climbers(ctx: &Ctx) -> Vec<usize> {
    let seated: Vec<usize> = (0..2).filter(|&s| ctx.player(s).is_some()).collect();
    if seated.is_empty() { vec![0] } else { seated }
}

/// The veil for the card's scene swap: over the 3D view and the game's
/// HUD, under the card. Hidden until a dip.
fn veil(ctx: &mut Ctx) -> (Node, Vec<MeshId>) {
    let f = ctx.field() * 0.6;
    let meshes: Vec<MeshId> = (0..VEIL_STEPS)
        .map(|k| {
            let mut s = Shape::new();
            let col = Color::srgba(0.05, 0.06, 0.09, k as f32 / (VEIL_STEPS - 1) as f32);
            s.poly(
                &[
                    Vec2::new(-f.x, -f.y),
                    Vec2::new(f.x, -f.y),
                    Vec2::new(f.x, f.y),
                    Vec2::new(-f.x, f.y),
                ],
                col,
            );
            ctx.mesh(&s, false)
        })
        .collect();
    let node = ctx.spawn_mesh(meshes[VEIL_STEPS - 1], None, Tf::at(0.0, 0.0, 55.0));
    ctx.set_visible(node, false);
    (node, meshes)
}

/// The seats in play while climbing: up to the highest climber's seat, so
/// no climber is ever moved out of the seat their climber reads.
fn climb_seat_limit(slots: &[usize]) -> usize {
    slots.iter().map(|&s| s + 1).max().unwrap_or(0)
}

/// The climbed list with `level` climbed now (moved to the end: the latest).
fn mark_played(played: &str, level: Level) -> String {
    let mut done: Vec<&str> = played
        .split(',')
        .filter(|id| Level::from_id(id).is_some_and(|l| l != level))
        .collect();
    done.push(level.id());
    done.join(",")
}

/// A body's hands: both down (under the shoulders), one raised (over the
/// head).
fn hands_state(b: &dadtainment_sdk::Body) -> (bool, bool) {
    let j = |i: usize| b.joint(i);
    let (Some(ls), Some(rs)) = (j(landmark::LEFT_SHOULDER), j(landmark::RIGHT_SHOULDER)) else {
        return (false, false);
    };
    let sh = (ls.y + rs.y) * 0.5;
    let head = j(landmark::NOSE).map_or(sh + (ls.x - rs.x).abs() * 0.6, |n| n.y);
    let wrists = [j(landmark::LEFT_WRIST), j(landmark::RIGHT_WRIST)];
    let down = wrists.iter().all(|w| w.is_none_or(|w| w.y < sh));
    let up = wrists.iter().any(|w| w.is_some_and(|w| w.y > head));
    (down, up)
}

/// The Play Card: one step, the level (a carousel of four, in order),
/// opening on `first`. Not remembered as an answer: the card opens on the
/// next level not yet climbed instead (see [`next_level`]).
fn play_card(first: Level) -> PlayCard {
    let mut levels = Step::group("level", "Which climb?").ordered().forget();
    for l in LEVELS {
        levels = levels.option(
            Opt::new(l.id(), l.name())
                .blurb(l.blurb())
                .how("Reach up, step up!"),
        );
    }
    PlayCard::new("Read the rock and climb to the top!")
        .title(&[
            ("PEAK", Color::srgb(1.0, 0.82, 0.3)),
            ("PURSUIT", Color::srgb(0.6, 0.85, 1.0)),
        ])
        .start_line("Up we go!", "Up we go together!")
        // (The game shows each player's own climber: no ghosts.)
        .ghosts(false)
        .step(levels.default_id(first.id()))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The Play Card is up (the level behind it).
    Card,
    Preview(f32),
    Climb,
    /// Over the top: outdoors a mantle onto the summit, in the gym lowered
    /// off. (Since, s.)
    Top(f32),
    /// The celebration (since, s); the end choice after it.
    Done(f32),
}

struct Climber {
    slot: usize,
    lane: f32,
    route: Route,
    /// The pitches still to come (route, hold nodes, lit), the one being
    /// climbed (from 0), the ledge it rests on, the leap's start.
    later: Vec<(Route, Vec<Node>, Vec<u8>)>,
    pitch: usize,
    ledge: Option<Ledge>,
    leap_at: Option<f32>,
    /// Where the leap starts (standing on the ledge).
    leap_from: (f32, f32),
    dyno: DynoReader,
    /// The first pitch's foot (for the height meter), quickdraws passed.
    start_y: f32,
    clipped: usize,
    on: [Option<usize>; 4],
    /// The limb off the rock, reaching (one at a time).
    free: Option<usize>,
    /// The placement (face plane), eased toward where it hangs.
    p: (f32, f32),
    bal: f32,
    /// A reaching limb onto a hold: (limb, hold, seconds held there).
    dwell: Option<(usize, usize, f32)>,
    cursor: [Vec3; 4],
    moves: u32,
    line: Line,
    last_limb: Option<usize>,
    /// Where on the route's beta (the line's planned moves) the climber is;
    /// None once off it (the hints then come from the body model).
    beta_i: Option<usize>,
    /// The player's arm length (torso lengths), learnt.
    arm: Learn,
    /// Each hand's reach from its shoulder (TL, raw) and the cursor
    /// smoothed for drawing, and the free hand's drawn target.
    reach_v: [Vec2; 2],
    cur_s: [Vec3; 2],
    hand_pin: Option<Vec3>,
    /// The legs: the reader, each leg ready to step again (down since its
    /// last step), the step in progress (limb, foothold, stage 1..2) and
    /// how long the knee has been up far enough.
    legs: LegReader,
    leg_now: Legs,
    armed: [bool; 2],
    step: Option<(usize, usize, u8)>,
    placed: f32,
    /// The pretend player (autoplay, the demo).
    bot: Option<ClimbBot>,
    /// The hand assist now (0..1), for drawing.
    assist: f32,
    /// The player has made a step with their own knee (praised once).
    praised_step: bool,
    /// "Halfway up!" said.
    halfway: bool,
    /// (Climbing frames, those with a gripping hand on the head: trace=1.)
    head_frames: [u32; 5],
    /// The stance last logged with a hand on the head (trace=1).
    over_key: Option<([Option<usize>; 4], usize)>,
    /// Where the body is going (drawn_place), for the trace.
    p_want: (f32, f32),
    /// The body read this frame (for the body inset, show_body=1).
    last_body: Option<dadtainment_sdk::Body>,
    /// The inset: bone nodes (white), the legs' (thigh, shin each side) in
    /// the player's colour over them while that leg steps, the head.
    inset: Vec<Node>,
    /// The holds each limb can reach from this stance (kept until the
    /// stance changes).
    cand: [Vec<usize>; 4],
    cand_key: Option<[Option<usize>; 4]>,
    last_move_at: f32,
    top_at: Option<f32>,
    /// The mantle's start: the placement, hands, feet (world).
    mantle_from: Option<(Vec3, [Vec3; 2], [Vec3; 2])>,
    // Drawing.
    holds: Vec<Node>,
    hold_lit: Vec<u8>,
    rings: Vec<Node>,
    trail: Vec<Node>,
    hint: Node,
    /// The cue on the limb to move: a ring and a glow at its wrist/ankle.
    cue_ring: Node,
    cue_glow: Node,
    rope: MeshId,
    bolts: Vec<Vec3>,
    anchor: Vec3,
    focus: Vec3,
    prompt: Node,
    prompt_bg: Node,
    last_prompt: String,
    praise: Node,
    praise_at: f32,
    meter_dot: Node,
    meter_track: Node,
}

struct PeakPursuit {
    phase: Phase,
    level: Level,
    place: Option<Place>,
    dims: Dims,
    climbers: Vec<Climber>,
    demo: bool,
    demo_line: Line,
    preview: bool,
    seed: u32,
    lit_mat: [MaterialId; 2],
    /// The Play Card (not in the demo), and the round's end band asked for.
    card: PlayCard,
    ended: bool,
    /// The route preview: every player's hands seen down since it began
    /// (so the raise that started the round doesn't skip it), and skipping.
    preview_armed: bool,
    preview_hurry: bool,
    /// KEEP PLAYING was chosen: the next start replays this level (the
    /// card already shows the next one).
    replaying: bool,
    /// Behind the card: the level and climbers built (None: rebuild), how
    /// long the card's answer and the seats have rested on something else,
    /// and the dip (time into it, rebuilt yet) that swaps the scene softly.
    card_scene: Option<(Level, Vec<usize>)>,
    settle: f32,
    dip: Option<(f32, bool)>,
    /// The dip's veil over the 3D view: its node and its meshes, faint to
    /// solid, and the one showing.
    veil: Option<(Node, Vec<MeshId>)>,
    veil_step: usize,
    split: bool,
    /// Two climbers in one shared view (split only when their lines are
    /// far apart).
    shared: bool,
    built: bool,
    freeze: Option<f32>,
    /// wide=<m> (desktop renders only, for the launcher card and
    /// screenshots; never in play): every camera backs off that far along
    /// its view and opens a little, to show more of the climb.
    wide: f32,
    /// look_up=<m> (with wide=, renders only): the camera that much lower,
    /// looking up the tower.
    look_up: f32,
    confetti: Option<MaterialId>,
    labels: Vec<Node>,
    /// The labels' places on the face (the lines), and the cameras last
    /// frame (to put them there on the TV).
    label_at: Vec<Vec3>,
    cams: Vec<Camera3>,
    /// The node ids of the current level's build (despawned on a rebuild).
    level_ids: Option<(u32, u32)>,
    /// The next gust of wind outdoors (a sound every few seconds, never the
    /// music channel: the family's own music keeps it).
    wind_at: Option<f32>,
    trace: bool,
    trace_at: f32,
    slow: f32,
    /// show_body=1: a small inset of the body the game reads (the player's
    /// or the bot's), the stepping leg in the player's colour (evidence).
    show_body: bool,
    /// The demo climber's seconds per move.
    pace: f32,
}

impl PeakPursuit {
    fn wall_z(&self, x: f32, y: f32) -> f32 {
        let pl = self.place.as_ref().unwrap();
        pl.wall.z(x, y.min(pl.top - 0.01))
    }

    /// The face under a hold (a lip: the face just under it, not the top of
    /// a ledge's step).
    fn hold_z(&self, h: &route::Hold) -> f32 {
        self.wall_z(h.x, if h.kind == Kind::Lip { h.y - 0.05 } else { h.y })
    }

    fn hold_world(&self, cl: &Climber, i: usize) -> Vec3 {
        let h = &cl.route.holds[i];
        grip_point(h, self.hold_z(h))
    }

    /// The face the body hangs off (the placement's z): the outer of the
    /// face at its feet and at its chest, so under a ledge it never goes
    /// into the step over it.
    fn body_wall_z(&self, p: (f32, f32)) -> f32 {
        body::body_face(
            &self.place.as_ref().unwrap().wall,
            p,
            self.place.as_ref().unwrap().top,
        )
    }

    /// Builds a level: the place, every climber's route, holds, rope.
    fn build(&mut self, ctx: &mut Ctx, players: &[usize]) {
        // (The ids this build makes: from this marker to the one at its end.)
        let first = ctx.spawn_empty(None, Tf::IDENTITY).0;
        let d = self.dims;
        let n = players.len().clamp(1, 2);
        // (swap=1: the two lanes swapped, Red on the right: to tell a lane's
        // trouble from a player's.)
        let mut lanes = LANES[n - 1];
        if ctx.arg("swap").is_some() {
            lanes.reverse();
        }
        // Each climber's pitches, one over the other: each starts where the
        // last one's lip is (a rest ledge), the dyno pitch out of reach
        // over it. (Same settings for both lanes: the ledges line up.)
        let routes = level_routes(&d, self.level, self.seed, &lanes[..n]);
        let top = routes
            .iter()
            .map(|r| r.last().unwrap().top)
            .fold(0.0, f32::max);
        let ledges: Vec<f32> = routes[0][..routes[0].len() - 1]
            .iter()
            .map(|r| r.top)
            .collect();
        let render_scale = if n == 2 { 0.55 } else { 0.0 };
        let place = match self.level {
            Level::Training => scenery::gym(ctx, top, render_scale, &[]),
            Level::Granite => scenery::granite(ctx, top, render_scale, &ledges),
            Level::SeaCliff => scenery::sea_cliff(ctx, top, render_scale, &ledges),
            Level::Karst => scenery::karst(ctx, top, render_scale, &ledges),
        };
        let natural = place.natural;
        self.place = Some(place);
        self.split = n == 2 && ctx.split3d_available();
        // Hold shapes: two or three per kind, so no two read alike.
        let hold_meshes: [Vec<MeshId>; 5] = [
            vec![
                ctx.mesh3d(&lump(3, 0.32, false)),
                ctx.mesh3d(&lump(21, 0.28, false)),
                ctx.mesh3d(&lump(33, 0.36, false)),
                ctx.mesh3d(&lump(47, 0.42, false)),
                ctx.mesh3d(&lump(58, 0.24, false)),
            ],
            vec![
                ctx.mesh3d(&lump(8, 0.12, false)),
                ctx.mesh3d(&lump(14, 0.16, false)),
                ctx.mesh3d(&lump(27, 0.1, false)),
                ctx.mesh3d(&lump(52, 0.2, false)),
            ],
            vec![
                ctx.mesh3d(&Mesh3::sphere(1.0, 14, 8)),
                ctx.mesh3d(&lump(5, 0.1, false)),
                ctx.mesh3d(&lump(66, 0.18, false)),
            ],
            vec![
                ctx.mesh3d(&torus(0.6, 0.4, 16, 8)),
                ctx.mesh3d(&torus(0.55, 0.45, 12, 6)),
            ],
            vec![
                ctx.mesh3d(&lump(11, 0.25, false)),
                ctx.mesh3d(&lump(41, 0.3, false)),
            ],
        ];
        let ring_mesh = ctx.mesh3d(&torus(0.11, 0.012, 28, 6));
        let dot_mesh = ctx.mesh3d(&Mesh3::sphere(1.0, 8, 5));
        let ring_mats: Vec<MaterialId> = (0..n)
            .map(|k| {
                ctx.material3d(&Pbr {
                    fog: false,
                    ..Pbr::glow(pcol(players.get(k).copied().unwrap_or(k)), 5.0)
                })
            })
            .collect();
        let glow_mats: Vec<MaterialId> = (0..n)
            .map(|k| {
                ctx.material3d(&Pbr {
                    alpha: Alpha::Add,
                    fog: false,
                    ..Pbr::glow(pcol(players.get(k).copied().unwrap_or(k)), 1.6)
                })
            })
            .collect();
        let hint = ctx.material3d(&Pbr {
            alpha: Alpha::Add,
            fog: false,
            ..Pbr::glow(Color::srgb(1.0, 0.95, 0.7), 0.8)
        });
        self.lit_mat = [
            ctx.material3d(&Pbr {
                base: Color::srgb(1.0, 0.92, 0.55),
                emissive: Vec3::new(0.9, 0.75, 0.25),
                roughness: 0.5,
                ..Pbr::default()
            }),
            ctx.material3d(&Pbr {
                base: Color::srgb(0.85, 0.95, 1.0),
                emissive: Vec3::new(0.35, 0.6, 0.9),
                roughness: 0.5,
                ..Pbr::default()
            }),
        ];
        // Route tape (a short strip under each hand hold: yellow the easy
        // line, blue the harder).
        let tape = [
            ctx.material3d(&Pbr {
                base: c(0xffc83a),
                emissive: Vec3::new(0.25, 0.18, 0.02),
                roughness: 0.6,
                ..Pbr::default()
            }),
            ctx.material3d(&Pbr {
                base: c(0x3aa8ff),
                emissive: Vec3::new(0.03, 0.12, 0.25),
                roughness: 0.6,
                ..Pbr::default()
            }),
        ];
        let tape_mesh = ctx.mesh3d(&Mesh3::cuboid(Vec3::new(1.0, 1.0, 1.0)));
        let rope_mats: Vec<MaterialId> = players
            .iter()
            .map(|&s| {
                ctx.material3d(&Pbr {
                    base: pcol(s),
                    roughness: 0.6,
                    emissive: Vec3::from_slice(&lin(pcol(s))[..3]) * 0.15,
                    ..Pbr::default()
                })
            })
            .collect();
        // The climbing gear: steel, slings, webbing.
        let steel = ctx.material3d(&Pbr {
            base: c(0xc8ccd2),
            metallic: 1.0,
            roughness: 0.3,
            ..Pbr::default()
        });
        let sling = ctx.material3d(&Pbr {
            base: c(0x33363e),
            roughness: 0.7,
            ..Pbr::default()
        });
        let biner = ctx.mesh3d(&torus(0.03, 0.006, 16, 5));
        let dogbone = ctx.mesh3d(&Mesh3::cuboid(Vec3::new(0.022, 0.1, 0.012)));
        let plate = ctx.mesh3d(&Mesh3::cylinder(0.022, 0.012, 10));
        let ring = ctx.mesh3d(&torus(0.045, 0.009, 18, 5));
        let chain = ctx.mesh3d(&Mesh3::cuboid(Vec3::new(0.012, 0.16, 0.012)));
        let belt = ctx.mesh3d(&torus(0.165, 0.022, 28, 6));
        let leg_loop = ctx.mesh3d(&torus(0.085, 0.018, 20, 6));
        let bag = ctx.mesh3d(&Mesh3::cylinder(0.055, 0.1, 12));
        let webbing = ctx.material3d(&Pbr {
            base: c(0x2b2f3a),
            roughness: 0.7,
            ..Pbr::default()
        });
        let bag_mat = ctx.material3d(&Pbr {
            base: c(0xe8e2d4),
            roughness: 0.95,
            ..Pbr::default()
        });
        let f = ctx.field();
        self.climbers.clear();
        self.label_at.clear();
        for (k, pitch_routes) in routes.into_iter().enumerate() {
            let slot = players.get(k).copied().unwrap_or(k);
            let mut spawned: Vec<(Route, Vec<Node>, Vec<u8>)> = Vec::new();
            for route in pitch_routes {
                let mut holds = Vec::new();
                let mut lit = Vec::new();
                for (hi, h) in route.holds.iter().enumerate() {
                    let wz = self.wall_z(h.x, h.y);
                    let (mesh, scale, rot) = match h.kind {
                        // (Edges, rails and dishes, wider than tall and flat
                        // to the face: not eggs.)
                        Kind::Jug => (
                            0,
                            Vec3::new(h.size * 0.64, h.size * 0.26, h.size * 0.2),
                            0.3,
                        ),
                        Kind::Crimp => (
                            1,
                            Vec3::new(h.size * 0.72, h.size * 0.11, h.size * 0.13),
                            0.15,
                        ),
                        Kind::Sloper => (
                            2,
                            Vec3::new(h.size * 0.6, h.size * 0.24, h.size * 0.15),
                            0.3,
                        ),
                        Kind::Pocket => (
                            3,
                            Vec3::new(h.size * 0.45, h.size * 0.45, h.size * 0.35),
                            0.4,
                        ),
                        Kind::Foot => (
                            4,
                            Vec3::new(h.size * 0.56, h.size * 0.16, h.size * 0.18),
                            0.2,
                        ),
                        Kind::Lip => (0, Vec3::ZERO, 0.0),
                    };
                    let pl = self.place.as_ref().unwrap();
                    let mat = hold_mat(pl, h);
                    // Sunk into the face (a feature of the rock, not a pebble
                    // on it).
                    let pos = Vec3::new(h.x, h.y, wz + scale.z * if natural { 0.25 } else { 0.45 });
                    let node = if h.kind == Kind::Lip {
                        ctx.spawn3d_with(None, None, None, Tf3::IDENTITY, 0, 1)
                    } else {
                        let variants = &hold_meshes[mesh];
                        let m = variants[(hi * 7 + (h.x.abs() * 31.0) as usize) % variants.len()];
                        ctx.spawn3d_with(
                            Some(m),
                            Some(mat),
                            None,
                            Tf3 {
                                pos,
                                rot: Quat::from_rotation_z(rot * (h.x * 13.0).sin()),
                                scale,
                            },
                            op::NODEF_DEFAULT,
                            1,
                        )
                    };
                    // Tape under the line's hand holds (no chalk halos: they read
                    // as pale discs from the play camera).
                    if h.kind != Kind::Lip && h.kind != Kind::Foot && h.line != Line::Off {
                        let t = tape[line_index(h.line)];
                        ctx.spawn3d_with(
                            Some(tape_mesh),
                            Some(t),
                            None,
                            Tf3 {
                                pos: Vec3::new(h.x, h.y - h.size * 0.55, wz + 0.012),
                                rot: Quat::IDENTITY,
                                scale: Vec3::new(0.09, 0.022, 0.01),
                            },
                            op::NODEF_VISIBLE,
                            1,
                        );
                    }
                    holds.push(node);
                    lit.push(0);
                }
                spawned.push((route, holds, lit));
            }
            let (route, holds, lit) = spawned.remove(0);
            let rings = (0..8)
                .map(|_| {
                    ctx.spawn3d_with(
                        Some(ring_mesh),
                        Some(ring_mats[k]),
                        None,
                        Tf3::at(0.0, -60.0, 0.0),
                        op::NODEF_VISIBLE,
                        1,
                    )
                })
                .collect();
            let trail = (0..9)
                .map(|_| {
                    ctx.spawn3d_with(
                        Some(dot_mesh),
                        Some(ring_mats[k]),
                        None,
                        Tf3::at(0.0, -60.0, 0.0),
                        op::NODEF_VISIBLE,
                        1,
                    )
                })
                .collect();
            let hint_n = ctx.spawn3d_with(
                Some(dot_mesh),
                Some(hint),
                None,
                Tf3::at(0.0, -60.0, 0.0),
                op::NODEF_VISIBLE,
                1,
            );
            let cue_ring = ctx.spawn3d_with(
                Some(ring_mesh),
                Some(ring_mats[k]),
                None,
                Tf3::at(0.0, -60.0, 0.0),
                op::NODEF_VISIBLE,
                1,
            );
            let cue_glow = ctx.spawn3d_with(
                Some(dot_mesh),
                Some(glow_mats[k]),
                None,
                Tf3::at(0.0, -60.0, 0.0),
                op::NODEF_VISIBLE,
                1,
            );
            let rope = ctx.mesh3d(&tube(&[Vec3::ZERO, Vec3::Y], 0.013, 6));
            ctx.spawn3d_with(
                Some(rope),
                Some(rope_mats[k]),
                None,
                Tf3::IDENTITY,
                op::NODEF_DEFAULT | op::NODEF_NO_CULL,
                1,
            );
            let lane = route.x0;
            // The bolt line: up the clear corridor between the lines (in
            // the gym, beside the one line), a quickdraw on each bolt; the
            // anchor at the top (two bolts, chains, a ring).
            let bx = if self.level == Level::Training {
                lane + 0.62
            } else {
                lane
            };
            let mut bolts = Vec::new();
            let mut y = 0.95;
            while y < top - 0.9 {
                let w = self.wall_z(bx, y);
                bolts.push(Vec3::new(bx, y - 0.16, w + 0.05));
                ctx.spawn3d(
                    Some(plate),
                    Some(steel),
                    None,
                    Tf3::at(bx, y, w).rotated(Quat::from_rotation_x(core::f32::consts::FRAC_PI_2)),
                );
                ctx.spawn3d(
                    Some(biner),
                    Some(steel),
                    None,
                    Tf3::at(bx, y - 0.02, w + 0.03)
                        .rotated(Quat::from_rotation_y(core::f32::consts::FRAC_PI_2)),
                );
                ctx.spawn3d(
                    Some(dogbone),
                    Some(sling),
                    None,
                    Tf3::at(bx, y - 0.09, w + 0.035),
                );
                ctx.spawn3d(
                    Some(biner),
                    Some(steel),
                    None,
                    Tf3::at(bx, y - 0.16, w + 0.04)
                        .rotated(Quat::from_rotation_y(core::f32::consts::FRAC_PI_2)),
                );
                y += 1.1;
            }
            let ay = top - 0.3;
            let aw = self.wall_z(bx, ay);
            for dx in [-0.11f32, 0.11] {
                ctx.spawn3d(
                    Some(plate),
                    Some(steel),
                    None,
                    Tf3::at(bx + dx, ay + 0.1, self.wall_z(bx + dx, ay + 0.1))
                        .rotated(Quat::from_rotation_x(core::f32::consts::FRAC_PI_2)),
                );
                ctx.spawn3d(
                    Some(chain),
                    Some(steel),
                    None,
                    Tf3::at(bx + dx * 0.55, ay + 0.02, aw + 0.025)
                        .rotated(Quat::from_rotation_z(dx.signum() * 0.5)),
                );
            }
            ctx.spawn3d(
                Some(ring),
                Some(steel),
                None,
                Tf3::at(bx, ay - 0.06, aw + 0.035),
            );
            let anchor = Vec3::new(bx, ay - 0.06, aw + 0.035);
            // Harness and chalk bag, on the avatar.
            let b = ctx.spawn3d(
                Some(belt),
                Some(webbing),
                None,
                Tf3::IDENTITY
                    .rotated(Quat::from_rotation_x(core::f32::consts::FRAC_PI_2))
                    .scaled_xyz(Vec3::new(1.0, 0.78, 1.0)),
            );
            ctx.attach3d(b, slot, op::JOINT_HIPS, Vec3::new(0.0, 0.06, 0.0), false);
            for side in [-1.0f32, 1.0] {
                let l = ctx.spawn3d(
                    Some(leg_loop),
                    Some(webbing),
                    None,
                    Tf3::IDENTITY.rotated(Quat::from_rotation_x(core::f32::consts::FRAC_PI_2)),
                );
                ctx.attach3d(
                    l,
                    slot,
                    op::JOINT_HIPS,
                    Vec3::new(side * 0.09, -0.08, 0.0),
                    false,
                );
            }
            let cb = ctx.spawn3d(Some(bag), Some(bag_mat), None, Tf3::IDENTITY);
            ctx.attach3d(cb, slot, op::JOINT_HIPS, Vec3::new(0.0, -0.02, 0.17), false);
            // The line labels' places (for the preview).
            if k == 0 {
                let ly = route.start_body.1 + 3.0;
                if self.level == Level::Training {
                    self.label_at
                        .push(Vec3::new(lane, ly, self.wall_z(lane, ly) + 0.3));
                } else {
                    for lx in [route::EASY_X, route::HARD_X] {
                        let x = lane + lx;
                        self.label_at
                            .push(Vec3::new(x, ly, self.wall_z(x, ly) + 0.3));
                    }
                }
            }
            // HUD: per player (their half when two).
            let hx = if n == 2 {
                (k as f32 - 0.5) * f.x * 0.5
            } else {
                0.0
            };
            let mut s = Shape::new();
            s.rounded_rect(
                Vec2::ZERO,
                Vec2::new(560.0, 70.0),
                35.0,
                pcol(slot).with_alpha(0.9),
                pcol(slot).with_alpha(0.9),
            );
            let m = ctx.mesh(&s, false);
            let prompt_bg = ctx.spawn_mesh(m, None, Tf::at(hx, -455.0, 40.0));
            ctx.set_visible(prompt_bg, false);
            let prompt =
                ctx.spawn_text("", 38.0, Color::WHITE, 0.0, None, Tf::at(hx, -455.0, 41.0));
            let praise = ctx.spawn_text(
                "",
                54.0,
                Color::srgba(1.0, 0.95, 0.75, 0.0),
                4.0,
                None,
                Tf::at(hx, 330.0, 42.0),
            );
            let mut s = Shape::new();
            s.circle(Vec2::ZERO, 14.0, Color::WHITE);
            s.circle(Vec2::ZERO, 10.5, pcol(slot));
            let m = ctx.mesh(&s, false);
            let mx = meter_x(f, n, k, true);
            let meter_dot = ctx.spawn_mesh(m, None, Tf::at(mx, -300.0, 45.0));
            let mut s = Shape::new();
            s.capsule(
                Vec2::new(0.0, -300.0),
                Vec2::new(0.0, 300.0),
                8.0,
                Color::srgba(1.0, 1.0, 1.0, 0.35),
            );
            s.line(
                Vec2::new(0.0, 300.0),
                Vec2::new(0.0, 346.0),
                4.0,
                Color::WHITE,
            );
            s.poly(
                &[
                    Vec2::new(2.0, 346.0),
                    Vec2::new(30.0, 336.0),
                    Vec2::new(2.0, 326.0),
                ],
                Color::WHITE,
            );
            let m = ctx.mesh(&s, false);
            let meter_track = ctx.spawn_mesh(m, None, Tf::at(mx, 0.0, 44.0));
            let start = route.start;
            let p = route.start_body;
            let focus = Vec3::new(p.0, p.1 + 1.0 * SCALE, 0.0);
            self.climbers.push(Climber {
                slot,
                lane,
                start_y: route.start_body.1,
                route,
                later: spawned,
                pitch: 0,
                ledge: None,
                leap_at: None,
                leap_from: (0.0, 0.0),
                dyno: DynoReader::new(),
                clipped: usize::MAX,
                on: [
                    Some(start[0]),
                    Some(start[1]),
                    Some(start[2]),
                    Some(start[3]),
                ],
                free: None,
                p,
                bal: 1.0,
                dwell: None,
                cursor: [Vec3::ZERO; 4],
                moves: 0,
                line: if self.level == Level::Training {
                    Line::Easy
                } else if self.demo {
                    self.demo_line
                } else {
                    Line::Off
                },
                last_limb: None,
                beta_i: Some(0),
                arm: Learn::new(0.95, 0.7, 1.3),
                reach_v: [Vec2::new(0.0, -1.0); 2],
                cur_s: [Vec3::ZERO; 2],
                hand_pin: None,
                legs: LegReader::new(),
                leg_now: Legs::default(),
                armed: [true; 2],
                step: None,
                placed: 0.0,
                bot: bot_for(ctx, self.demo, k, self.seed, self.pace),
                assist: 0.0,
                praised_step: false,
                halfway: false,
                head_frames: [0; 5],
                over_key: None,
                p_want: (0.0, 0.0),
                last_body: None,
                inset: if self.show_body {
                    body_inset(ctx, slot, n, k)
                } else {
                    Vec::new()
                },
                cand: Default::default(),
                cand_key: None,
                last_move_at: 0.0,
                top_at: None,
                mantle_from: None,
                holds,
                hold_lit: lit,
                rings,
                trail,
                hint: hint_n,
                cue_ring,
                cue_glow,
                rope,
                bolts,
                anchor,
                focus,
                prompt,
                prompt_bg,
                last_prompt: String::new(),
                praise,
                praise_at: -100.0,
                meter_dot,
                meter_track,
            });
        }
        // The confetti for the top: every climber's colour, and gold.
        let burst = ctx.shader_material(&ShaderMat {
            vertex: true,
            alpha: Alpha::Opaque,
            double_sided: true,
            fog: false,
            params: &[[0.0, 0.0, -50.0, 0.0]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::BURST))
        });
        let bm = ctx.mesh3d(&confetti(900, players));
        ctx.spawn3d_with(
            Some(bm),
            Some(burst),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.confetti = Some(burst);
        // The avatars: the Cartoon body, realistic finish, seen from behind.
        for cl in &self.climbers {
            ctx.avatar3d(
                Some(cl.slot),
                &Avatar3d {
                    style: op::AV3_PLAIN,
                    view: op::AV3_BEHIND,
                    alpha: 1.0,
                    rim: 0.6,
                    outline: 0.008,
                    variant: 255,
                    flags: op::AV3F_SHADOW | op::AV3F_REALISTIC,
                },
            );
            if self.demo {
                ctx.avatar3d_pose(
                    Some(cl.slot),
                    dadtainment_sdk::poses::named("arms-up").as_ref(),
                );
            }
        }
        // (Outdoors: gusts of wind from now on; the gym: none.)
        self.wind_at = if natural { Some(0.0) } else { None };
        let last = ctx.spawn_empty(None, Tf::IDENTITY).0;
        self.level_ids = Some((first, last));
        self.built = true;
    }

    /// The beta the climber follows (their line's; the easy one until
    /// they've taken a line).
    fn beta_of(cl: &Climber) -> &[(usize, usize)] {
        &cl.route.beta[line_index(cl.line)]
    }

    /// The next move to show (and the demo's): the line's planned one while
    /// the climber is on it; else the body model's best (for `only` that
    /// limb, when one is reaching).
    fn next_for(&self, cl: &Climber, only: Option<usize>, prefer: Line) -> Option<(usize, usize)> {
        if let Some(i) = cl.beta_i {
            if let Some(&(limb, to)) = Self::beta_of(cl).get(i) {
                if only.map_or(true, |o| o == limb) {
                    return Some((limb, to));
                }
            }
        }
        next_move_for(
            &self.dims,
            &cl.route,
            &cl.on,
            cl.p,
            prefer,
            cl.last_limb,
            only,
        )
    }

    /// A foot's toe on hold `i` (world).
    fn foot_point(&self, cl: &Climber, i: usize) -> Vec3 {
        let h = &cl.route.holds[i];
        Vec3::new(h.x, h.y + h.size * 0.12, self.wall_z(h.x, h.y) + 0.04)
    }

    /// The pins for a climber's limbs: on their holds; the reaching hand
    /// where the player's reach is (off the rock, clear of the head); the
    /// stepping foot coming up off its hold toward the next foothold as
    /// the player's knee rises (knee out, toe off the rock).
    fn pin_limbs(&self, ctx: &mut Ctx, cl: &Climber) {
        let pl = self.place.as_ref().unwrap();
        // The dyno's leap: crouched with the feet on the ledge and the hands
        // free (swung up); in the air nothing on the rock; then the hands
        // catch the holds, and the feet find theirs.
        if let Some(t) = cl
            .leap_at
            .map(|lt| ctx.time() / self.slow - lt)
            .filter(|&t| t < LEAP)
        {
            let (fx, fy) = cl.leap_from;
            let fz = self.wall_z(fx, fy + 1.0) + self.dims.off + 0.05;
            for (k, limb) in Limb::ALL.into_iter().enumerate() {
                let pin = match (k < 2, cl.on[k]) {
                    (true, Some(i)) if t > LEAP_CROUCH + 0.25 => {
                        let h = &cl.route.holds[i];
                        Some(LimbPin {
                            target: grip_point(h, self.wall_z(h.x, h.y)),
                            normal: pl.wall.normal(h.x, h.y),
                            weight: 1.0,
                            grip: Grip::Hold,
                            blend: 0.18 * self.slow,
                        })
                    }
                    (false, _) if t < LEAP_CROUCH => Some(LimbPin {
                        target: Vec3::new(fx + if k == 2 { -0.12 } else { 0.12 }, fy + 0.01, fz),
                        normal: Vec3::Y,
                        weight: 1.0,
                        grip: Grip::Hold,
                        blend: 0.0,
                    }),
                    (false, Some(i)) if t > LEAP_CATCH => Some(LimbPin {
                        target: self.foot_point(cl, i),
                        normal: pl.wall.normal(cl.route.holds[i].x, cl.route.holds[i].y),
                        weight: 1.0,
                        grip: Grip::Hold,
                        blend: 0.25 * self.slow,
                    }),
                    _ => None,
                };
                ctx.avatar_limb(cl.slot, limb, pin.as_ref());
            }
            return;
        }
        for (k, limb) in Limb::ALL.into_iter().enumerate() {
            if cl.free == Some(k) {
                if k < 2 {
                    if let Some(target) = cl.hand_pin {
                        let n = pl.wall.normal(target.x, target.y.min(pl.top - 0.01));
                        ctx.avatar_limb(
                            cl.slot,
                            limb,
                            Some(&LimbPin {
                                target,
                                normal: n,
                                weight: 1.0,
                                grip: Grip::Open,
                                blend: 0.14 * self.slow,
                            }),
                        );
                        continue;
                    }
                } else if let (Some((sl, to, stage)), Some(from)) = (cl.step, cl.on[k]) {
                    if sl == k {
                        let (a, b) = (self.foot_point(cl, from), self.foot_point(cl, to));
                        let n = pl.wall.normal(a.x, a.y.min(pl.top - 0.01));
                        // Stage 1: off the hold, the knee up (a third of the
                        // way, well off the rock); 2: nearly there.
                        let (u, out) = if stage >= 2 {
                            (0.78, 0.1)
                        } else {
                            (0.35, 0.16)
                        };
                        let target = a.lerp(b, u) + n * out;
                        ctx.avatar_limb(
                            cl.slot,
                            limb,
                            Some(&LimbPin {
                                target,
                                normal: n,
                                weight: 1.0,
                                grip: Grip::Hold,
                                blend: 0.22 * self.slow,
                            }),
                        );
                        continue;
                    }
                }
            }
            match cl.on[k] {
                Some(i) if cl.free != Some(k) => {
                    let h = &cl.route.holds[i];
                    let wz = self.hold_z(h);
                    let target = if k >= 2 {
                        self.foot_point(cl, i)
                    } else {
                        grip_point(h, wz)
                    };
                    let n = pl.wall.normal(h.x, h.y.min(pl.top - 0.01));
                    let grip = match h.kind {
                        Kind::Crimp | Kind::Pocket => Grip::Pinch,
                        Kind::Lip if matches!(self.phase, Phase::Top(_)) => Grip::Open,
                        _ => Grip::Hold,
                    };
                    let blend = if k >= 2 { 0.3 } else { 0.42 };
                    ctx.avatar_limb(
                        cl.slot,
                        limb,
                        Some(&LimbPin {
                            target,
                            normal: n,
                            weight: 1.0,
                            grip,
                            blend: blend * self.slow,
                        }),
                    );
                }
                _ => ctx.avatar_limb(cl.slot, limb, None),
            }
        }
    }
}

fn hold_mat(pl: &Place, h: &route::Hold) -> MaterialId {
    match (h.kind, h.line) {
        (Kind::Foot, _) => pl.foot_mat,
        (Kind::Pocket, _) => pl.hold_mats[3],
        (_, Line::Easy) => pl.hold_mats[0],
        (_, Line::Hard) => pl.hold_mats[1],
        _ => pl.hold_mats[2],
    }
}

/// Each lane's pitches, one over the other: each starts where the last
/// one's lip is (a rest ledge), the dyno pitch out of reach over it. (The
/// same settings for every lane, so the ledges line up across the wall.)
fn level_routes(d: &Dims, level: Level, seed: u32, lanes: &[f32]) -> Vec<Vec<Route>> {
    let gym = level == Level::Training;
    lanes
        .iter()
        .enumerate()
        .map(|(k, &lane)| {
            let mut y0 = 0.25;
            let pitches: &[usize] = if gym { &[6] } else { &PITCHES };
            pitches
                .iter()
                .enumerate()
                .map(|(pi, &stances)| {
                    let set = if gym {
                        Setting {
                            stances,
                            easy_only: true,
                            seed: seed + k as u32,
                        }
                    } else {
                        Setting {
                            stances,
                            easy_only: false,
                            seed: seed + 17 + k as u32 + level as u32 * 101 + pi as u32 * 53,
                        }
                    };
                    let r = Route::generate(d, lane, y0, set);
                    y0 = r.top + if pi + 1 == DYNO_PITCH { DYNO_GAP } else { 0.0 };
                    r
                })
                .collect()
        })
        .collect()
}

/// A body read from the camera (the bot's) as the avatar's pose: the 15
/// keypoints in metres about the hips (only the bones' directions count).
fn body_pose(b: &dadtainment_sdk::Body) -> dadtainment_sdk::poses::Pose {
    use dadtainment_sdk::poses as P;
    let j = |i: usize| b.joint_raw(i).0;
    let hips = (j(landmark::LEFT_HIP) + j(landmark::RIGHT_HIP)) * 0.5;
    let tl = ((j(landmark::LEFT_SHOULDER) + j(landmark::RIGHT_SHOULDER)) * 0.5)
        .distance(hips)
        .max(1.0);
    let m = |i: usize| {
        let q = (j(i) - hips) / tl * 0.5;
        Vec3::new(q.x, q.y + 1.0, 0.0)
    };
    let mut p = [Vec3::ZERO; P::KEYPOINTS];
    for (k, i) in [
        (P::NOSE, landmark::NOSE),
        (P::LEFT_EAR, landmark::LEFT_EAR),
        (P::RIGHT_EAR, landmark::RIGHT_EAR),
        (P::LEFT_SHOULDER, landmark::LEFT_SHOULDER),
        (P::RIGHT_SHOULDER, landmark::RIGHT_SHOULDER),
        (P::LEFT_ELBOW, landmark::LEFT_ELBOW),
        (P::RIGHT_ELBOW, landmark::RIGHT_ELBOW),
        (P::LEFT_WRIST, landmark::LEFT_WRIST),
        (P::RIGHT_WRIST, landmark::RIGHT_WRIST),
        (P::LEFT_HIP, landmark::LEFT_HIP),
        (P::RIGHT_HIP, landmark::RIGHT_HIP),
        (P::LEFT_KNEE, landmark::LEFT_KNEE),
        (P::RIGHT_KNEE, landmark::RIGHT_KNEE),
        (P::LEFT_ANKLE, landmark::LEFT_ANKLE),
        (P::RIGHT_ANKLE, landmark::RIGHT_ANKLE),
    ] {
        p[k] = m(i);
    }
    p
}

/// The pretend player for autoplay and the demo (who=adult|child|small;
/// by default a grown-up, and a child beside them).
fn bot_for(ctx: &Ctx, demo: bool, k: usize, seed: u32, pace: f32) -> Option<ClimbBot> {
    if !(demo || ctx.autoplay()) {
        return None;
    }
    let who = match ctx.arg("who") {
        Some("adult") => Who::Adult,
        Some("child") => Who::Child,
        Some("small") => Who::SmallChild,
        _ if k == 0 => Who::Adult,
        _ => Who::Child,
    };
    Some(ClimbBot::new(
        who,
        seed.wrapping_mul(31) + k as u32 * 7 + 1,
        pace,
    ))
}

/// The body inset's bones (joint pairs) in order; the last four are the
/// legs' coloured copies (left thigh, left shin, right thigh, right shin).
const BONES: [(usize, usize); 13] = [
    (landmark::LEFT_SHOULDER, landmark::RIGHT_SHOULDER),
    (landmark::LEFT_SHOULDER, landmark::LEFT_ELBOW),
    (landmark::LEFT_ELBOW, landmark::LEFT_WRIST),
    (landmark::RIGHT_SHOULDER, landmark::RIGHT_ELBOW),
    (landmark::RIGHT_ELBOW, landmark::RIGHT_WRIST),
    (landmark::LEFT_SHOULDER, landmark::LEFT_HIP),
    (landmark::RIGHT_SHOULDER, landmark::RIGHT_HIP),
    (landmark::LEFT_HIP, landmark::RIGHT_HIP),
    (landmark::LEFT_HIP, landmark::LEFT_KNEE),
    (landmark::LEFT_KNEE, landmark::LEFT_ANKLE),
    (landmark::RIGHT_HIP, landmark::RIGHT_KNEE),
    (landmark::RIGHT_KNEE, landmark::RIGHT_ANKLE),
    (landmark::NOSE, landmark::NOSE),
];

/// The inset's centre on the HUD (its player's corner).
fn inset_at(f: Vec2, n: usize, k: usize) -> Vec2 {
    let x = if n == 2 && k == 1 {
        f.x * 0.5 - 330.0
    } else {
        -f.x * 0.5 + 150.0
    };
    Vec2::new(x, -f.y * 0.5 + 230.0)
}

/// Spawns a climber's body inset (show_body=1): a panel, the bones, the
/// legs' coloured copies, the head.
fn body_inset(ctx: &mut Ctx, slot: usize, n: usize, k: usize) -> Vec<Node> {
    let f = ctx.field();
    let at = inset_at(f, n, k);
    let mut s = Shape::new();
    s.rounded_rect(
        Vec2::ZERO,
        Vec2::new(240.0, 400.0),
        22.0,
        Color::srgba(0.08, 0.1, 0.14, 0.55),
        Color::srgba(0.08, 0.1, 0.14, 0.55),
    );
    let m = ctx.mesh(&s, false);
    let panel = ctx.spawn_mesh(m, None, Tf::at(at.x, at.y, 46.0));
    let bone = |col: Color| {
        let mut s = Shape::new();
        s.poly(
            &[
                Vec2::new(0.0, -0.5),
                Vec2::new(1.0, -0.5),
                Vec2::new(1.0, 0.5),
                Vec2::new(0.0, 0.5),
            ],
            col,
        );
        s
    };
    let white = ctx.mesh(&bone(Color::srgba(1.0, 1.0, 1.0, 0.9)), false);
    let colour = ctx.mesh(&bone(pcol(slot)), false);
    let mut out = vec![panel];
    for _ in 0..12 {
        out.push(ctx.spawn_mesh(white, None, Tf::at(at.x, at.y, 47.0)));
    }
    for _ in 0..4 {
        let nd = ctx.spawn_mesh(colour, None, Tf::at(at.x, at.y, 48.0));
        ctx.set_visible(nd, false);
        out.push(nd);
    }
    let mut s = Shape::new();
    s.circle(Vec2::ZERO, 1.0, Color::srgba(1.0, 1.0, 1.0, 0.9));
    let hm = ctx.mesh(&s, false);
    out.push(ctx.spawn_mesh(hm, None, Tf::at(at.x, at.y, 47.0)));
    out
}

/// Moves a climber's inset to the body read this frame.
fn draw_inset(ctx: &mut Ctx, cl: &Climber, n: usize, k: usize) {
    let (Some(b), false) = (cl.last_body.as_ref(), cl.inset.is_empty()) else {
        return;
    };
    let j = |i: usize| b.joint_raw(i).0;
    let hips = (j(landmark::LEFT_HIP) + j(landmark::RIGHT_HIP)) * 0.5;
    let sh = (j(landmark::LEFT_SHOULDER) + j(landmark::RIGHT_SHOULDER)) * 0.5;
    let tl = sh.distance(hips).max(1.0);
    let f = ctx.field();
    let at = inset_at(f, n, k);
    // Fit about 3.9 torso lengths (a hand up to the feet) in the panel.
    let s = 330.0 / (3.9 * tl);
    let mid = hips + Vec2::new(0.0, 0.05 * tl);
    let q = |p: Vec2| at + (p - mid) * s;
    let place = |ctx: &mut Ctx, node: Node, a: Vec2, bb: Vec2, z: f32| {
        let (pa, pb) = (q(a), q(bb));
        let d = pb - pa;
        ctx.set_transform(
            node,
            Tf {
                pos: pa,
                z,
                rot: d.y.atan2(d.x),
                scale: Vec2::new(d.length().max(0.01), 7.0),
            },
        );
    };
    for (i, &(a, bb)) in BONES.iter().take(12).enumerate() {
        place(ctx, cl.inset[1 + i], j(a), j(bb), 47.0);
    }
    for g in 0..2 {
        let up = cl.leg_now.up[g];
        for (m, &(a, bb)) in BONES[8 + g * 2..10 + g * 2].iter().enumerate() {
            let node = cl.inset[13 + g * 2 + m];
            ctx.set_visible(node, up);
            if up {
                place(ctx, node, j(a), j(bb), 48.0);
            }
        }
    }
    let head = q(j(landmark::NOSE));
    ctx.set_transform(
        cl.inset[17],
        Tf {
            pos: head + Vec2::new(0.0, 4.0),
            z: 47.0,
            rot: 0.0,
            scale: Vec2::splat(0.16 * tl * s),
        },
    );
}

/// The height meter's x: each in its half when the view is split, both at
/// the right edge side by side in one shared view (never over a climber).
fn meter_x(f: Vec2, n: usize, k: usize, shared: bool) -> f32 {
    if n == 2 && !shared {
        (k as f32 - 0.5) * f.x * 0.5 + f.x * 0.25 - 60.0
    } else {
        f.x * 0.5 - 70.0 - 60.0 * (n - 1 - k) as f32
    }
}

fn confetti(n: u32, players: &[usize]) -> Mesh3 {
    let mut m = Mesh3::new();
    let mut r = Rng(1234);
    let mut cols: Vec<Color> = players.iter().map(|&s| pcol(s)).collect();
    if cols.is_empty() {
        cols.push(pcol(0));
    }
    cols.extend([c(0xffc83a), c(0xffe08a), Color::WHITE]);
    for _ in 0..n {
        let seed = [r.f(), r.f()];
        let col = cols[(r.f() * cols.len() as f32) as usize % cols.len()];
        let b = m.pos.len() as u32;
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            m.vertex(Vec3::ZERO, Vec3::Y, Some(Vec2::new(u, v)), Some(col));
            m.uv1.push(seed);
        }
        m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    m
}

fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let u = ((t - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl Game for PeakPursuit {
    fn new(ctx: &mut Ctx) -> Self {
        let demo = ctx.arg("demo").is_some();
        // The card opens on the next level not climbed this session (the
        // `level=` start option before any).
        let played = ctx.memo(PLAYED).unwrap_or("").to_string();
        let arg_level = ctx.arg("level").and_then(Level::from_id);
        let level = match arg_level {
            Some(l) if demo || played.is_empty() => l,
            _ => next_level(&played),
        };
        let mut g = PeakPursuit {
            phase: if demo {
                Phase::Preview(0.0)
            } else {
                Phase::Card
            },
            level,
            place: None,
            dims: Dims::new(SCALE),
            climbers: Vec::new(),
            demo,
            demo_line: if ctx.arg("line") == Some("hard") {
                Line::Hard
            } else {
                Line::Easy
            },
            preview: ctx.arg("preview") != Some("0"),
            seed: ctx.arg("seed").and_then(|s| s.parse().ok()).unwrap_or(3),
            lit_mat: [MaterialId(0); 2],
            card: play_card(level),
            ended: false,
            preview_armed: false,
            preview_hurry: false,
            replaying: false,
            card_scene: None,
            settle: 0.0,
            dip: None,
            veil: None,
            veil_step: 0,
            split: false,
            shared: true,
            built: false,
            freeze: ctx.arg("freeze").and_then(|s| s.parse().ok()),
            wide: if ctx.phone() {
                0.0
            } else {
                ctx.arg("wide")
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(0.0)
                    .clamp(0.0, 20.0)
            },
            look_up: if ctx.phone() {
                0.0
            } else {
                ctx.arg("look_up")
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(0.0)
                    .clamp(-20.0, 20.0)
            },
            confetti: None,
            labels: Vec::new(),
            label_at: Vec::new(),
            cams: Vec::new(),
            level_ids: None,
            wind_at: None,
            trace: ctx.arg("trace").is_some(),
            trace_at: 0.0,
            pace: ctx
                .arg("pace")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(DEMO_PACE)
                .clamp(0.4, 4.0),
            show_body: ctx.arg("show_body").is_some(),
            slow: ctx
                .arg("slow")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(1.0)
                .clamp(0.25, 8.0),
        };
        if !ctx.has_3d() {
            ctx.spawn_text(
                "THIS CORE HAS NO 3D TIER",
                40.0,
                Color::WHITE,
                3.0,
                None,
                Tf::at(0.0, 0.0, 10.0),
            );
            return g;
        }
        ctx.pause_gesture(false);
        if demo {
            // (The demo climbs alone: no join spots, no card.)
            ctx.seats(op::SEATS_HIDDEN);
        } else {
            // The Play Card over the level it opens on (it runs the seats,
            // the ready check and the core's count-in).
            let seated = card_climbers(ctx);
            g.build(ctx, &seated);
            g.card_scene = Some((g.level, seated));
            g.veil = Some(veil(ctx));
            g.card.open(ctx);
        }
        g
    }

    fn update(&mut self, ctx: &mut Ctx) {
        if !ctx.has_3d() {
            return;
        }
        // slow=<k>: everything the game times runs k times slower (frame
        // captures that keep up; the frames play back at full speed).
        let now = ctx.time() / self.slow;
        let dt = ctx.dt().min(0.1) / self.slow;
        if self.freeze.is_some_and(|f| now > f) {
            return;
        }
        let players: Vec<usize> = if self.demo {
            let n = ctx
                .arg("players")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(1)
                .clamp(1, 2);
            (0..n).collect()
        } else {
            (0..2).filter(|&s| ctx.player(s).is_some()).collect()
        };
        // The Play Card: the level (shown live behind the card), the start
        // after the core's count-in, KEEP PLAYING (the same level again, a
        // fresh route), back to the card.
        if !self.demo {
            match self.card.update(ctx) {
                Some(CardEvent::Start) => {
                    if !std::mem::take(&mut self.replaying) {
                        if let Some(l) = self.card.answer("level").and_then(Level::from_id) {
                            self.level = l;
                        }
                    }
                    self.ended = false;
                    self.dip = None;
                    self.set_veil(ctx, 0.0);
                    self.rebuild(ctx, &players, self.preview);
                    self.card_scene = None;
                    self.start_preview();
                }
                // (The scene follows once the carousel has rested: below.)
                Some(CardEvent::Changed(_)) => self.settle = 0.0,
                // KEEP PLAYING: a fresh route on the same level after the
                // count-in (the summit's cheer stays until then).
                Some(CardEvent::Replaying) => {
                    self.seed += 1;
                    self.replaying = true;
                }
                // The scene dips at once to the card's level (the next one
                // not yet climbed, if this one was) and climbers.
                Some(CardEvent::ToCard) => {
                    self.replaying = false;
                    ctx.seat_limit(0);
                    self.card_scene = None;
                    self.settle = CARD_SETTLE;
                }
                _ => {}
            }
            if self.card.showing() {
                self.card_backdrop(ctx, dt);
            }
        }
        match self.phase {
            Phase::Card => {}
            Phase::Preview(t) => {
                if !self.built {
                    self.rebuild(ctx, &players, self.preview);
                    self.start_preview();
                }
                // A raised hand (once the hands have been down) skips the
                // rest: the pan runs on fast, no cut.
                if !self.demo && !self.preview_hurry {
                    let hands: Vec<(bool, bool)> = self
                        .climbers
                        .iter()
                        .filter_map(|cl| ctx.player(cl.slot))
                        .map(|b| hands_state(&b))
                        .collect();
                    if !self.preview_armed {
                        self.preview_armed = !hands.is_empty() && hands.iter().all(|h| h.0);
                    } else if hands.iter().any(|h| h.1) {
                        self.preview_hurry = true;
                    }
                }
                let t = t + dt
                    * if self.preview_hurry {
                        PREVIEW_HURRY
                    } else {
                        1.0
                    };
                self.phase = if t > PREVIEW || !self.preview {
                    Phase::Climb
                } else {
                    Phase::Preview(t)
                };
                if self.phase == Phase::Climb {
                    if !self.demo {
                        // (Only the climbers' seats: a newcomer joins at the
                        // next level. Never fewer seats than the highest
                        // climber's: a limit moves anyone in a seat past it
                        // into a free one, so a lone Blue climber limited to
                        // one seat became Red and their climber, still read
                        // from Blue's seat, stopped answering: "I could not
                        // climb".)
                        ctx.seat_limit(climb_seat_limit(
                            &self.climbers.iter().map(|c| c.slot).collect::<Vec<_>>(),
                        ));
                    }
                    for l in self.labels.drain(..) {
                        ctx.despawn(l);
                    }
                    for cl in &mut self.climbers {
                        cl.last_move_at = now;
                    }
                }
            }
            Phase::Climb => {
                for k in 0..self.climbers.len() {
                    self.climb(ctx, k, now, dt);
                }
                if self.climbers.iter().all(|c| c.top_at.is_some()) {
                    self.phase = Phase::Top(0.0);
                    if self.trace {
                        for cl in &self.climbers {
                            let h = cl.head_frames;
                            // (The regression check: over 5 % fails.)
                            let pct = 100.0 * h[1] as f32 / h[0].max(1) as f32;
                            ctx.log(&format!("PP headstats {} (lane {:.1}): a gripping hand on the head in {} of {} climbing frames ({:.1} %{}; {} while a hand reaches, {} while a foot steps, {} while the body moves)", cl.slot, cl.lane, h[1], h[0], pct, if pct > 5.0 { ", OVER 5 %: A REGRESSION" } else { "" }, h[2], h[3], h[4]));
                        }
                    }
                }
            }
            Phase::Top(t) => {
                let t = t + dt;
                self.phase = if t > 3.0 {
                    Phase::Done(0.0)
                } else {
                    Phase::Top(t)
                };
                if let Phase::Done(_) = self.phase {
                    if let Some(b) = self.confetti {
                        // (Over and round every climber: between them.)
                        let cx = self.climbers.iter().map(|c| c.p.0).sum::<f32>()
                            / self.climbers.len().max(1) as f32;
                        let summit = self.place.as_ref().unwrap().summit;
                        let top = self.place.as_ref().unwrap().top;
                        let at = if summit {
                            Vec3::new(cx, top + 0.7, self.wall_z(cx, top) - 0.4)
                        } else {
                            Vec3::new(cx, 1.8, self.wall_z(cx, 1.0) + 0.6)
                        };
                        ctx.set_params(b, 0, &[[ctx.time(), at.x, at.y, at.z]]);
                        ctx.sound("summit.wav", 0.6);
                    }
                    for cl in &mut self.climbers {
                        show_praise(ctx, cl, now, "Peak reached!");
                    }
                }
            }
            Phase::Done(t) => {
                let t = t + dt;
                // The cheer has had its moment: this level counts as
                // climbed this session, and the core's end band (KEEP
                // PLAYING: the same level again; GO BACK: home).
                if t > 2.5 && !self.ended && !self.demo {
                    self.ended = true;
                    let played = ctx.memo(PLAYED).unwrap_or("").to_string();
                    let played = mark_played(&played, self.level);
                    ctx.memo_set(PLAYED, &played);
                    // The card (back on it later) shows the next level not
                    // yet climbed; KEEP PLAYING still replays this one.
                    self.card.suggest("level", next_level(&played).id());
                    ctx.seat_limit(0);
                    self.card.round_over(ctx);
                }
                self.phase = Phase::Done(t);
            }
        }
        // The wind: a quiet gust every 5.5 s (7 s long: they overlap).
        if let Some(at) = self.wind_at.filter(|&at| ctx.time() >= at) {
            ctx.sound("wind.wav", 0.14);
            self.wind_at = Some(at.max(ctx.time() - 1.0) + 5.5);
        }
        if self.built {
            for k in 0..self.climbers.len() {
                self.draw(ctx, k, now);
            }
            self.camera(ctx, dt);
            if let (Phase::Preview(_), Some(cam)) = (self.phase, self.cams.first()) {
                let f = ctx.field();
                let mut qs: Vec<Vec2> = self
                    .label_at
                    .iter()
                    .filter_map(|at| cam.project(*at, f))
                    .map(|q| {
                        Vec2::new(
                            q.x.clamp(-f.x * 0.45, f.x * 0.45),
                            q.y.clamp(-f.y * 0.4, f.y * 0.36),
                        )
                    })
                    .collect();
                // (Two labels never overlap: spread about their middle.)
                if qs.len() == 2 && (qs[1].x - qs[0].x) < 300.0 {
                    let mid = (qs[0].x + qs[1].x) * 0.5;
                    qs[0].x = mid - 150.0;
                    qs[1].x = mid + 150.0;
                }
                for (n, q) in qs.iter().enumerate() {
                    if let Some(&node) = self.labels.get(n) {
                        ctx.set_transform(node, Tf::at(q.x, q.y, 45.0));
                    }
                }
            }
        }
    }
}

impl PeakPursuit {
    /// Behind the card: the level on the card's middle card and the seated
    /// climbers. Once the answer (or the seats) has rested on something new
    /// a moment, the view dips softly and the scene is rebuilt at its
    /// darkest: never a cut.
    fn card_backdrop(&mut self, ctx: &mut Ctx, dt: f32) {
        let level = self
            .card
            .answer("level")
            .and_then(Level::from_id)
            .unwrap_or(self.level);
        let want = (level, card_climbers(ctx));
        if let Some((t, rebuilt)) = self.dip {
            let t = t + dt;
            let half = CARD_DIP * 0.5;
            if !rebuilt && t >= half {
                self.level = want.0;
                self.rebuild(ctx, &want.1, false);
                self.phase = Phase::Card;
                self.card_scene = Some(want);
            }
            let a = if t < half {
                t / half
            } else {
                1.0 - (t - half) / half
            };
            self.set_veil(ctx, a);
            self.dip = if t >= CARD_DIP {
                None
            } else {
                Some((t, rebuilt || t >= half))
            };
            return;
        }
        let Some(scene) = self.card_scene.as_ref() else {
            self.settle += dt;
            if self.settle >= CARD_SETTLE {
                self.settle = 0.0;
                self.dip = Some((0.0, false));
            }
            return;
        };
        if *scene == want {
            self.settle = 0.0;
            return;
        }
        // (A seat change waits longer: a moment out of view doesn't dip.)
        let wait = if scene.0 != want.0 {
            CARD_SETTLE
        } else {
            CARD_SEATS_SETTLE
        };
        self.settle += dt;
        if self.settle >= wait {
            self.settle = 0.0;
            self.dip = Some((0.0, false));
        }
    }

    /// The veil over the 3D view at `a` (0: none, 1: solid).
    fn set_veil(&mut self, ctx: &mut Ctx, a: f32) {
        let Some((node, meshes)) = self.veil.as_ref() else {
            return;
        };
        let step = (a.clamp(0.0, 1.0) * (meshes.len() - 1) as f32).round() as usize;
        if step != self.veil_step {
            self.veil_step = step;
            if step > 0 {
                ctx.set_mesh(*node, meshes[step]);
            }
            ctx.set_visible(*node, step > 0);
        }
    }

    /// The route preview from its start (after the core's count-in).
    fn start_preview(&mut self) {
        self.phase = Phase::Preview(0.0);
        self.preview_armed = false;
        self.preview_hurry = false;
    }

    /// A fresh scene for the level; `labels`: the route preview's (not
    /// behind the card).
    fn rebuild(&mut self, ctx: &mut Ctx, players: &[usize], labels: bool) {
        for l in self.labels.drain(..) {
            ctx.despawn(l);
        }
        // (A climber of the last build who isn't in this one lets go of
        // its holds.)
        for cl in &self.climbers {
            if !players.contains(&cl.slot) {
                for limb in Limb::ALL {
                    ctx.avatar_limb(cl.slot, limb, None);
                }
            }
        }
        if self.built {
            // (Every node the last build made goes: scene3d_off alone keeps
            // them, and they would show again in the new level.)
            if let Some((a, b)) = self.level_ids.take() {
                for id in a..=b {
                    ctx.despawn(Node(id));
                }
            }
            ctx.scene3d_off();
        }
        let ps: Vec<usize> = if players.is_empty() {
            vec![0]
        } else {
            players.to_vec()
        };
        self.build(ctx, &ps);
        if labels {
            for (k, t) in ["easy line", "harder line"].iter().enumerate() {
                if self.level == Level::Training && k == 1 {
                    continue;
                }
                let mut s = Shape::new();
                // (The route tape's colours: yellow, blue.)
                let col = if k == 0 {
                    Color::srgba(1.0, 0.82, 0.25, 0.92)
                } else {
                    Color::srgba(0.55, 0.8, 1.0, 0.92)
                };
                s.rounded_rect(Vec2::ZERO, Vec2::new(250.0, 56.0), 28.0, col, col);
                let m = ctx.mesh(&s, false);
                let x = if self.level == Level::Training {
                    0.0
                } else {
                    (k as f32 - 0.5) * 520.0
                };
                let n = ctx.spawn_mesh(m, None, Tf::at(x, 400.0, 45.0));
                ctx.spawn_text(t, 32.0, c(0x2b2f3a), 0.0, Some(n), Tf::at(0.0, 0.0, 1.0));
                self.labels.push(n);
            }
            // (At the top, clear of the line labels: they stay under it.)
            let line = if self.demo {
                "Look at your route"
            } else {
                "Look at your route, then raise a hand!"
            };
            let n = ctx.spawn_text(
                line,
                46.0,
                Color::WHITE,
                4.0,
                None,
                Tf::at(0.0, 470.0, 45.0),
            );
            self.labels.push(n);
        }
    }

    /// What the bot is shown to do: the cued move, as a player would read
    /// it (a hand to the hold, from its shoulder; a knee up for a step).
    fn bot_want(&self, k: usize, next: Option<(usize, usize)>, easy: bool, idle: f32) -> Want {
        let d = &self.dims;
        let cl = &self.climbers[k];
        match next {
            Some((limb, to)) if limb < 2 => {
                let h = &cl.route.holds[to];
                let (rx, ry) = d.root(cl.p, limb);
                let s = d.arm2 / cl.arm.value * ARM_GAIN;
                Want::Hand(limb, Vec2::new((h.x - rx) / s, (h.y - ry) / s))
            }
            Some((limb, to)) => {
                Want::Foot(limb - 2, self.foot_need(cl, limb, to, easy, idle) + 0.07)
            }
            None => Want::Rest,
        }
    }

    /// The knee lift (TL) a step of `limb` to foothold `to` takes now.
    fn foot_need(&self, cl: &Climber, limb: usize, to: usize, easy: bool, idle: f32) -> f32 {
        let ty = cl.route.holds[to].y;
        let from = cl.on[limb].map_or(ty - 0.3, |i| cl.route.holds[i].y);
        legs::need(
            (ty - from).max(0.0),
            self.dims.leg2,
            easy,
            smooth(FOOT_ASSIST, FOOT_ASSIST + 6.0, idle),
        )
    }

    /// A climber on a rest ledge: the mantle onto it (drawn by draw()),
    /// standing and resting a moment (a chalk-up), then the next pitch;
    /// before the dyno pitch, the dyno: the player squats low and springs
    /// up with both arms high, and the climber leaps for the holds above.
    fn on_ledge(&mut self, ctx: &mut Ctx, k: usize, now: f32, dt: f32) {
        let lg = self.climbers[k].ledge.unwrap();
        let t = now - lg.at;
        let resting = t - mantle::STAND;
        let dyno_cue = lg.dyno && resting > REST;
        let slot = self.climbers[k].slot;
        let body = if self.climbers[k].bot.is_some() {
            let bot = self.climbers[k].bot.as_mut().unwrap();
            bot.drive(if dyno_cue { Want::Dyno } else { Want::Rest }, dt);
            Some(bot.body(slot))
        } else {
            ctx.player(slot)
        };
        let cl = &mut self.climbers[k];
        cl.last_body = body;
        cl.leg_now = cl.legs.read(body.as_ref(), dt);
        if resting >= 0.0 && !lg.stood {
            cl.ledge = Some(Ledge { stood: true, ..lg });
            ctx.sound("ledge.wav", 0.5);
            ctx.sound("chalk.wav", 0.35);
        }
        let waited = resting - REST;
        let leap = dyno_cue && cl.dyno.read(body.as_ref(), dt, waited);
        if dyno_cue && !leap {
            return;
        }
        if leap || (!lg.dyno && resting > REST) || waited > 20.0 {
            if lg.dyno {
                cl.leap_at = Some(now);
                ctx.sound("whoosh.wav", 0.5);
                show_praise(ctx, cl, now, "What a leap!");
            }
            self.advance(ctx, k, now);
        }
    }

    /// On to the next pitch, from the ledge: its start holds, its line to
    /// choose, the body from where it stands.
    fn advance(&mut self, ctx: &mut Ctx, k: usize, now: f32) {
        let demo_line = self.demo_line;
        let (demo, gym) = (self.demo, self.level == Level::Training);
        let cl = &mut self.climbers[k];
        if cl.later.is_empty() {
            return;
        }
        let ly = cl.ledge.map_or(cl.route.top, |l| l.ly);
        let x = cl
            .mantle_from
            .map_or(cl.p.0, |(_, h, _)| (h[0].x + h[1].x) * 0.5);
        let (route, holds, lit) = cl.later.remove(0);
        cl.route = route;
        cl.holds = holds;
        cl.hold_lit = lit;
        let s = cl.route.start;
        cl.on = [Some(s[0]), Some(s[1]), Some(s[2]), Some(s[3])];
        cl.free = None;
        cl.dwell = None;
        cl.step = None;
        cl.placed = 0.0;
        cl.beta_i = Some(0);
        cl.cand_key = None;
        cl.last_limb = None;
        cl.mantle_from = None;
        cl.ledge = None;
        cl.pitch += 1;
        cl.last_move_at = now;
        cl.hand_pin = None;
        cl.line = if gym {
            Line::Easy
        } else if demo {
            demo_line
        } else {
            Line::Off
        };
        // (Standing on the ledge: the feet's root on its top.)
        cl.p = (x, ly);
        cl.leap_from = (x, ly);
        if cl.bot.is_some() {
            // (The demo's avatar back to its climbing pose; autoplay's to
            // the player's.)
            let pose = if demo {
                dadtainment_sdk::poses::named("arms-up")
            } else {
                None
            };
            ctx.avatar3d_pose(Some(cl.slot), pose.as_ref());
        }
    }

    /// One climber's frame of climbing: the player's limbs, the holds.
    fn climb(&mut self, ctx: &mut Ctx, k: usize, now: f32, dt: f32) {
        if self.climbers[k].ledge.is_some() {
            self.on_ledge(ctx, k, now, dt);
            return;
        }
        let d = self.dims;
        let easy = self.level == Level::Training || self.climbers[k].line != Line::Hard;
        let li = if easy { 0 } else { 1 };
        let slot = self.climbers[k].slot;
        let route_holds = self.climbers[k].route.holds.clone();
        let hold_xy = |i: usize| Vec2::new(route_holds[i].x, route_holds[i].y);
        {
            let cl = &mut self.climbers[k];
            let (_, stretch) = hang(&d, &cl.route, &cl.on, cl.p);
            cl.bal = balance(&stretch, &cl.on);
            refresh_candidates(&d, cl);
        }
        // The move to make now (the cue): the line's planned one while on
        // it, else the body model's best. Hands and feet take turns, the
        // way the line is set: reach, step up, step up, reach...
        let prefer = if self.demo {
            self.demo_line
        } else {
            Line::Easy
        };
        let next = self.next_for(&self.climbers[k], None, prefer);
        let idle = now - self.climbers[k].last_move_at;
        // The body in front of the camera: the player's, or the bot's
        // (shown the cue, it makes the move with its body).
        let body = if self.climbers[k].bot.is_some() {
            let want = self.bot_want(k, next, easy, idle);
            let bot = self.climbers[k].bot.as_mut().unwrap();
            bot.drive(want, dt);
            Some(bot.body(slot))
        } else {
            ctx.player(slot)
        };
        // Where the player's hands reach, on the face: each from its own
        // shoulder, the player's reach scaled to the climber's (the reach
        // learnt as they move).
        if let Some(b) = &body {
            let j = |i: usize| b.joint(i);
            if let (Some(ls), Some(rs), Some(lh), Some(rh)) = (
                j(landmark::LEFT_SHOULDER),
                j(landmark::RIGHT_SHOULDER),
                j(landmark::LEFT_HIP),
                j(landmark::RIGHT_HIP),
            ) {
                let tl = ((ls + rs) * 0.5).distance((lh + rh) * 0.5).max(1.0);
                let cl = &mut self.climbers[k];
                for (limb, root, end) in [
                    (0usize, ls, landmark::LEFT_WRIST),
                    (1, rs, landmark::RIGHT_WRIST),
                ] {
                    if let Some(w) = j(end) {
                        let v = (w - root) / tl;
                        cl.arm.add(v.length(), dt);
                        cl.reach_v[limb] = v;
                        let (rx, ry) = d.root(cl.p, limb);
                        let s = d.arm2 / cl.arm.value * ARM_GAIN;
                        cl.cursor[limb] = Vec3::new(rx + v.x * s, ry + v.y * s, 0.0);
                    }
                }
            }
        }
        self.climbers[k].last_body = body;
        let legs = self.climbers[k].legs.read(body.as_ref(), dt);
        let foot_turn = next.is_some_and(|m| m.0 >= 2);
        let cl = &mut self.climbers[k];
        cl.leg_now = legs;
        for g in 0..2 {
            if !legs.up[g] {
                cl.armed[g] = true;
            }
        }
        // The assist: the hinted hold comes to a raised hand (the named
        // one), the capture grows.
        let assist = if foot_turn {
            0.0
        } else {
            smooth(HAND_ASSIST[li], HAND_ASSIST[li] + 4.0, idle)
        };
        cl.assist = assist;
        if let Some((hl, hto)) = next.filter(|m| m.0 < 2) {
            if assist > 0.0 && cl.reach_v[hl].y > -0.15 {
                let h = Vec3::new(route_holds[hto].x, route_holds[hto].y, 0.0);
                cl.cursor[hl] = cl.cursor[hl].lerp(h, 0.75 * assist);
            }
        }
        let mut stepped = false;
        let mut reached = false;
        if body.is_none() {
            // Nobody there (yet): the climber hangs on, waiting.
            cl.free = None;
            cl.dwell = None;
            cl.step = None;
        } else if foot_turn {
            cl.dwell = None;
            let (nl, nto) = next.unwrap();
            if !legs.seen {
                // The legs out of the picture (a small child at its bottom
                // edge): the game steps the foot after a moment.
                cl.free = None;
                cl.step = None;
                if idle > FEET_AUTO {
                    commit(cl, nl, nto, now);
                    stepped = true;
                }
            } else {
                // The leg that's up (ready: down since its last step), the
                // higher if both.
                let lifting = (0..2)
                    .filter(|&g| legs.up[g] && cl.armed[g])
                    .max_by(|&a, &b| legs.lift[a].total_cmp(&legs.lift[b]));
                let target = lifting.and_then(|g| {
                    let limb = 2 + g;
                    if limb == nl {
                        Some((limb, nto))
                    } else {
                        // The other foot (left and right mix easily in a
                        // mirror): it steps if it has a foothold up.
                        let cl = &self.climbers[k];
                        next_move_for(
                            &d,
                            &cl.route,
                            &cl.on,
                            cl.p,
                            prefer,
                            cl.last_limb,
                            Some(limb),
                        )
                        .filter(|m| m.0 == limb)
                    }
                });
                let need = target
                    .map(|(limb, to)| self.foot_need(&self.climbers[k], limb, to, easy, idle));
                let cl = &mut self.climbers[k];
                match (target, need) {
                    (Some((limb, to)), Some(need)) => {
                        let lift = legs.lift[limb - 2];
                        let u = (lift - legs::START) / (need - legs::START).max(0.02);
                        // Stages with a little hysteresis (no flicker).
                        let stage = match cl.step {
                            Some((l, _, 2)) if l == limb && u > 0.4 => 2,
                            _ if u >= 0.6 => 2,
                            _ => 1,
                        };
                        cl.free = Some(limb);
                        cl.step = Some((limb, to, stage));
                        cl.placed = if lift >= need { cl.placed + dt } else { 0.0 };
                        if cl.placed >= legs::PLACE {
                            commit(cl, limb, to, now);
                            cl.armed[limb - 2] = false;
                            stepped = true;
                        }
                    }
                    _ => {
                        cl.free = None;
                        cl.step = None;
                        cl.placed = 0.0;
                    }
                }
                if !stepped && idle > FEET_LATE {
                    commit(cl, nl, nto, now);
                    stepped = true;
                }
            }
        } else {
            cl.step = None;
            // The hand that's reaching: whichever the player moves toward
            // a hold it can take, nearer it than to its own hold. The
            // others hold on by themselves.
            let cl = &self.climbers[k];
            let zone = REACH_ZONE * (1.0 + 0.5 * assist);
            let mut best: Option<(usize, usize, f32, f32)> = None;
            for limb in 0..2 {
                let Some(own) = cl.on[limb] else { continue };
                let cur = cl.cursor[limb].truncate();
                let home = (cur - hold_xy(own)).length();
                for &i in &cl.cand[limb] {
                    // (Up the wall: a hand let down to the player's side
                    // isn't reaching for the holds below.)
                    if route_holds[i].y < route_holds[own].y - 0.12 {
                        continue;
                    }
                    let dd = (hold_xy(i) - cur).length();
                    if dd < zone && dd + 0.05 < home {
                        // (The limb already reaching keeps it unless
                        // another is clearly further on its way.)
                        let gain = home - dd + if cl.free == Some(limb) { 0.12 } else { 0.0 };
                        if best.map_or(true, |b| gain > b.3) {
                            best = Some((limb, i, dd, gain));
                        }
                    }
                }
            }
            let cl = &mut self.climbers[k];
            cl.free = best.map(|b| b.0);
            match best {
                Some((limb, i, dd, _)) if dd < CAPTURE[li] * (1.0 + assist) => {
                    let t = match cl.dwell {
                        Some((l, j, t)) if l == limb && j == i => t + dt,
                        _ => 0.0,
                    };
                    cl.dwell = Some((limb, i, t));
                    if t >= DWELL[li] {
                        commit(cl, limb, i, now);
                        reached = true;
                    }
                }
                _ => cl.dwell = None,
            }
        }
        // The reaching hand, drawn where the player's reach is: smoothed,
        // within the climber's reach of its shoulder, out to its own side
        // past the head, off the rock; a new target only when it has moved.
        let cl = &mut self.climbers[k];
        let ks = 1.0 - (-dt / 0.08).exp();
        for h in 0..2 {
            cl.cur_s[h] = if cl.cur_s[h] == Vec3::ZERO {
                cl.cursor[h]
            } else {
                cl.cur_s[h].lerp(cl.cursor[h], ks)
            };
        }
        match cl.free.filter(|&f| f < 2) {
            Some(h) => {
                let (rx, ry) = d.root(cl.p, h);
                let mut q = cl.cur_s[h].truncate();
                let r = Vec2::new(rx, ry);
                if (q - r).length() > d.arm2 {
                    q = r + (q - r).normalize() * d.arm2;
                }
                let side = if h == 0 { -1.0 } else { 1.0 };
                // (Past the head on its way up: out to its own side, never
                // over the face.)
                let head_y = cl.p.1 + body::HEAD_Y * d.scale;
                // (Square on, the shared view, the head sits between the hands:
                // the band reaches over the crown, and the way out is wide.)
                let out = (body::HEAD_CLEAR + 0.06) * d.scale;
                if q.y > head_y - 0.45 && q.y < head_y + 0.65 && (q.x - cl.p.0) * side < out {
                    q.x = cl.p.0 + side * out;
                }
                let pl = self.place.as_ref().unwrap();
                let t = Vec3::new(q.x, q.y, pl.wall.z(q.x, q.y.min(pl.top - 0.01)) + 0.07);
                let cl = &mut self.climbers[k];
                if cl.hand_pin.is_none_or(|p| p.distance(t) > HAND_QUANT) {
                    cl.hand_pin = Some(t);
                }
            }
            None => cl.hand_pin = None,
        }
        // The move's sound: a hand on its hold, a foot on its foothold.
        let cl = &self.climbers[k];
        if reached {
            // (One of three takes, a little louder or softer each time.)
            let v = (cl.moves as usize * 7 + cl.slot) % 3;
            ctx.sound(
                ["grip.wav", "grip2.wav", "grip3.wav"][v],
                0.34 + 0.04 * ((cl.moves * 5) % 4) as f32,
            );
        }
        if stepped {
            let v = (cl.moves as usize * 5 + cl.slot) % 3;
            ctx.sound(
                ["step.wav", "step2.wav", "step3.wav"][v],
                0.3 + 0.03 * ((cl.moves * 3) % 4) as f32,
            );
        }
        // Praise: the first move always; after that sparingly, every kind
        // at least PRAISE_GAP apart ("Halfway up!" waits its turn).
        let full_top = self.place.as_ref().unwrap().top;
        let two_shared = self.climbers.len() == 2 && self.shared;
        let cl = &mut self.climbers[k];
        let can = now - cl.praise_at > PRAISE_GAP;
        // ("Halfway up!" only near halfway: held back past 0.65 of the way,
        // it's dropped, never said late; nothing on the last stretch.)
        let prog = (cl.p.1 - cl.start_y) / (full_top - d.sh_y - cl.start_y);
        if prog > 0.65 {
            cl.halfway = true;
        }
        let can = can && prog < 0.9;
        if cl.moves == 1 && (reached || stepped) {
            show_praise(
                ctx,
                cl,
                now,
                if stepped {
                    "Great step!"
                } else {
                    "Nice reach!"
                },
            );
        } else if !can {
        } else if stepped && cl.moves > 1 && !cl.praised_step {
            // (The first step the player makes with their own knee.)
            show_praise(ctx, cl, now, "Great step up!");
        } else if (reached || stepped) && !cl.halfway && prog > 0.5 {
            cl.halfway = true;
            show_praise(ctx, cl, now, "Halfway up!");
        } else if (reached || stepped) && cl.moves % 6 == 0 {
            const LINES: [&str; 4] = [
                "Strong step!",
                "Lovely reach!",
                "Great climbing!",
                "Look how high!",
            ];
            let line = if stepped {
                LINES[(cl.moves as usize / 6) % 2 * 2]
            } else {
                LINES[1 + (cl.moves as usize / 6) % 2 * 2]
            };
            show_praise(ctx, cl, now, line);
        }
        if stepped && legs.seen {
            cl.praised_step = true;
        }
        // Where the body is, by phase (body.rs drawn_place): while a foot
        // is next it hangs on straight arms, hips in, and the foot comes up
        // (the stepping foot off the rock); when a hand is next it stands up
        // on its legs for the reach (the reaching hand still counts for the
        // hang, so the body never swings under the other). Either way no
        // gripping hand is on the head as the camera sees it. It moves
        // there eased: standing up as the player puts the foot down.
        let mut on = cl.on;
        if let Some(f) = cl.free.filter(|&f| f >= 2) {
            on[f] = None;
        }
        let (hang_p, _) = hang(&d, &cl.route, &on, cl.p);
        let mut grip = on;
        if let Some(f) = cl.free.filter(|&f| f < 2) {
            grip[f] = None;
        }
        // (Checked from the camera in use: one climber's own, from behind
        // and to the left; or the shared one, square on and from the side
        // its lane is on.)
        let views: &[[f32; 3]] = if two_shared {
            if cl.lane < 0.0 {
                &SHARED_LEFT
            } else {
                &SHARED_RIGHT
            }
        } else {
            &OWN_VIEWS
        };
        let pl = self.place.as_ref().unwrap();
        let cam = body::Cam {
            views,
            face: Some((&pl.wall, pl.top)),
        };
        let cl = &mut self.climbers[k];
        let want = body::drawn_place_in(&d, &cl.route, &grip, hang_p, !foot_turn, &cam);
        // Eased (standing up as the player puts the foot down), but never
        // through a place with a hand on the head: there it goes quicker.
        // (The dyno's leap: quick, up to the holds.)
        let leaping = cl.leap_at.is_some_and(|t| now - t < 0.8);
        let tau = if leaping {
            0.12
        } else if legs.up[0] || legs.up[1] {
            0.55
        } else {
            0.32
        };
        let kk = 1.0 - (-dt / tau).exp();
        // (The way there: straight, or across first, or up or down first,
        // whichever keeps the hands off the head; else quickly through.)
        let (p0, fast) = (cl.p, 1.0 - (-dt / 0.1).exp());
        let ways = [
            (p0.0 + (want.0 - p0.0) * kk, p0.1 + (want.1 - p0.1) * kk),
            (
                p0.0 + (want.0 - p0.0) * fast,
                p0.1 + (want.1 - p0.1) * kk * 0.3,
            ),
            (
                p0.0 + (want.0 - p0.0) * kk * 0.3,
                p0.1 + (want.1 - p0.1) * fast,
            ),
        ];
        let clear = 0.08 * d.scale;
        cl.p = ways
            .into_iter()
            .find(|&q| body::head_gap_in(&d, &cl.route, &grip, q, &cam) >= clear)
            .unwrap_or((p0.0 + (want.0 - p0.0) * fast, p0.1 + (want.1 - p0.1) * fast));
        // The dyno's leap: a crouch on the ledge, a moment in the air (an
        // arc up past the holds' height), then the catch.
        if let Some(t) = cl.leap_at.map(|lt| now - lt).filter(|&t| t < LEAP) {
            let from = cl.leap_from;
            cl.p = if t < LEAP_CROUCH {
                from
            } else {
                let u = smooth(LEAP_CROUCH, LEAP_CATCH, t);
                (
                    from.0 + (want.0 - from.0) * u,
                    from.1 + (want.1 - from.1) * u + 0.22 * (core::f32::consts::PI * u).sin(),
                )
            };
        }
        cl.p_want = want;
        // The top: both hands on the lip.
        let lip = |o: Option<usize>| o.is_some_and(|i| route_holds[i].kind == Kind::Lip);
        if cl.top_at.is_none() && lip(cl.on[0]) && lip(cl.on[1]) && cl.free.is_none() {
            if cl.later.is_empty() {
                cl.top_at = Some(now);
            } else {
                // A rest ledge: over the lip onto it (the mantle), a rest, then
                // the next pitch (or the dyno up to it).
                cl.ledge = Some(Ledge {
                    at: now,
                    ly: cl.route.top,
                    dyno: cl.pitch + 1 == DYNO_PITCH,
                    stood: false,
                });
                cl.free = None;
                cl.dwell = None;
                cl.step = None;
            }
        }
    }

    /// Draws a climber: the avatar on its holds, the lit holds, the cue on
    /// the limb to move, the rope.
    fn draw(&mut self, ctx: &mut Ctx, k: usize, now: f32) {
        let d = self.dims;
        let phase = self.phase;
        let summit = self.place.as_ref().unwrap().summit;
        let top = self.place.as_ref().unwrap().top;
        let over = match phase {
            Phase::Top(t) => Some(t),
            Phase::Done(t) => Some(3.0 + t),
            _ => None,
        };
        // The placement: on the face; over the top, the mantle (outdoors)
        // or lowered off (the gym).
        let mut pos = {
            let cl = &self.climbers[k];
            placement(&d, cl.p, self.body_wall_z(cl.p))
        };
        let mut lean = 0.12;
        let mut mantle_pins: Option<mantle::Frame> = None;
        // (On a rest ledge: the same mantle onto it, its own top, standing
        // nearer the face above; the rope still runs to the draws.)
        let over_g = over;
        let (over, top, summit, back) = match self.climbers[k].ledge {
            Some(lg) => (Some(now - lg.at), lg.ly, true, scenery::LEDGE_OUT - d.off),
            None => (over, top, summit, 0.2),
        };
        // (A ledge's shelf edge stands a little proud of the face.)
        let lip_z = self.wall_z(pos.x, top - 0.05);
        if let Some(t) = over {
            if summit {
                if self.climbers[k].mantle_from.is_none() {
                    let cl = &self.climbers[k];
                    let hand = |i: Option<usize>, dx: f32| {
                        i.map_or(Vec3::new(pos.x + dx, top, lip_z + 0.02), |i| {
                            let h = &cl.route.holds[i];
                            Vec3::new(h.x, top + 0.01, lip_z + 0.03)
                        })
                    };
                    let foot = |i: Option<usize>, dx: f32| {
                        i.map_or(Vec3::new(pos.x + dx, pos.y + 0.5, lip_z + 0.04), |i| {
                            let h = &cl.route.holds[i];
                            Vec3::new(h.x, h.y + h.size * 0.12, self.wall_z(h.x, h.y) + 0.04)
                        })
                    };
                    let from = (
                        pos,
                        [hand(cl.on[0], -0.2), hand(cl.on[1], 0.2)],
                        [foot(cl.on[2], -0.15), foot(cl.on[3], 0.15)],
                    );
                    self.climbers[k].mantle_from = Some(from);
                }
                let (from, hands, feet) = self.climbers[k].mantle_from.unwrap();
                let f = mantle::frame(&d, t, from, hands, feet, top, lip_z, back);
                pos = f.pos;
                lean = f.lean;
                mantle_pins = Some(f);
            } else {
                // Lowered off on the rope, feet walking down the wall.
                let u = smooth(0.8, 3.0, t);
                pos.y += (0.0 - pos.y) * u;
                pos.z += 0.25 * u;
            }
        }
        // The check on what the engine actually draws (trace=1): each
        // climbing frame, is a gripping hand's middle inside the head's
        // outline plus a hand, as the game's camera sees it? Counted, and
        // logged at the top (`PP headstats`).
        if phase == Phase::Climb && self.trace && self.climbers[k].ledge.is_none() {
            let cl = &self.climbers[k];
            let cam = self.cams.get(k).or(self.cams.first()).map(|c| c.pos);
            let mut over = false;
            let mut over_key = None;
            if let (Some(head), Some(cam)) = (ctx.avatar_joint(cl.slot, op::JOINT_HEAD), cam) {
                let v = (head - cam).normalize_or_zero();
                for h in 0..2 {
                    if cl.on[h].is_none() || cl.free == Some(h) {
                        continue;
                    }
                    let Some(w) =
                        ctx.avatar_joint(cl.slot, [op::JOINT_LEFT_WRIST, op::JOINT_RIGHT_WRIST][h])
                    else {
                        continue;
                    };
                    // (The hand's middle: past the wrist along the forearm.)
                    let e = ctx
                        .avatar_joint(cl.slot, [op::JOINT_LEFT_ELBOW, op::JOINT_RIGHT_ELBOW][h])
                        .unwrap_or(w);
                    let w = w + (w - e).normalize_or_zero() * 0.07;
                    let rel = w - head;
                    let gap = (rel - v * rel.dot(v)).length();
                    if gap < (body::HEAD_R + body::HAND_R) * SCALE {
                        // (Once a stance: which climber, lane, hand, how far in, the
                        // body model's own gap, where the body and the hold are.)
                        let key = (cl.on, h);
                        if cl.over_key != Some(key) {
                            let hd = cl.route.holds[cl.on[h].unwrap()];
                            let model = body::screen_gap(&self.dims, cl.p, h, &hd);
                            ctx.log(&format!("PP over {} lane {:.1} hand {h} engine {:.3} model {:.3} p ({:.2},{:.2}) hold ({:.2},{:.2}) wrist ({:.2},{:.2},{:.2}) head ({:.2},{:.2},{:.2}) cam ({:.2},{:.2},{:.2}) free {:?}", cl.slot, cl.lane, gap - (body::HEAD_R + body::HAND_R) * SCALE, model, cl.p.0, cl.p.1, hd.x, hd.y, w.x, w.y, w.z, head.x, head.y, head.z, cam.x, cam.y, cam.z, cl.free));
                        }
                        over_key = Some(key);
                        over = true;
                    }
                }
            }
            let cl = &mut self.climbers[k];
            cl.head_frames[0] += 1;
            cl.over_key = over_key;
            if over {
                let moving = (cl.p.0 - cl.p_want.0).hypot(cl.p.1 - cl.p_want.1) > 0.03;
                cl.head_frames[1] += 1;
                cl.head_frames[2] += cl.free.is_some_and(|f| f < 2) as u32;
                cl.head_frames[3] += cl.free.is_some_and(|f| f >= 2) as u32;
                cl.head_frames[4] += moving as u32;
            }
        }
        let cl = &self.climbers[k];
        ctx.avatar3d_place(cl.slot, pos, Quat::IDENTITY, SCALE, 0.0);
        // The hips in to the rock (hanging and reaching: it lengthens the
        // reach), out a touch while a knee comes up. (No sideways shift of
        // its own: where the body is comes from drawn_place.)
        let (hips, lean) = match (over, cl.step, cl.free) {
            // (A knee coming up: the hips out a touch to make room.)
            (None, Some(_), _) => (Vec3::new(0.0, 0.0, 0.02), lean - 0.02),
            (None, None, Some(f)) if f < 2 => (Vec3::new(0.0, 0.0, 0.07), lean + 0.04),
            (None, ..) => (Vec3::new(0.0, 0.0, 0.06), lean),
            _ => (Vec3::new(0.0, 0.0, 0.03), lean),
        };
        // (The leap's crouch: hips down, leaning in; then stretched out.)
        let (lean, hips, blend) = match cl.leap_at.map(|lt| now - lt) {
            Some(t) if t < LEAP_CROUCH => (lean + 0.35, Vec3::new(0.0, -0.24, 0.0), 0.15),
            Some(t) if t < LEAP => (lean - 0.05, Vec3::new(0.0, 0.0, 0.05), 0.15),
            _ => (lean, hips, 0.4),
        };
        ctx.avatar_body(
            cl.slot,
            &BodyShape {
                lean,
                hips,
                shift: 0.0,
                blend: blend * self.slow,
            },
        );
        if let Some(f) = mantle_pins {
            // The mantle's own pins: hands pressing on the lip (open), the
            // feet on the face, a knee onto the lip, then standing.
            if f.done {
                for limb in Limb::ALL {
                    ctx.avatar_limb(cl.slot, limb, None);
                }
                if cl.ledge.is_some() {
                    // On a ledge the avatar moves as the body read does
                    // (the bot's here; a player's own pose otherwise):
                    // shaking out, squatting for the dyno.
                    if let (Some(_), Some(b)) = (cl.bot.as_ref(), cl.last_body.as_ref()) {
                        ctx.avatar3d_pose(Some(cl.slot), Some(&body_pose(b)));
                    }
                } else if self.demo {
                    let pose = if matches!(phase, Phase::Done(_)) {
                        "arms-up"
                    } else {
                        "stand"
                    };
                    ctx.avatar3d_pose(Some(cl.slot), dadtainment_sdk::poses::named(pose).as_ref());
                }
            } else {
                for (n, limb) in Limb::ALL.into_iter().enumerate() {
                    let target = if n < 2 { f.hands[n] } else { f.feet[n - 2] };
                    let pin = target.map(|t| {
                        let on_top = t.y >= top - 0.005;
                        LimbPin {
                            target: t,
                            normal: if on_top { Vec3::Y } else { Vec3::Z },
                            weight: 1.0,
                            grip: if n < 2 { Grip::Open } else { Grip::Hold },
                            blend: 0.3 * self.slow,
                        }
                    });
                    ctx.avatar_limb(cl.slot, limb, pin.as_ref());
                }
            }
        } else if over.is_some_and(|t| t > 0.8) {
            for limb in Limb::ALL {
                ctx.avatar_limb(cl.slot, limb, None);
            }
            if self.demo {
                let pose = if matches!(phase, Phase::Done(_)) {
                    "arms-up"
                } else {
                    "stand"
                };
                ctx.avatar3d_pose(Some(cl.slot), dadtainment_sdk::poses::named(pose).as_ref());
            }
        } else {
            self.pin_limbs(ctx, cl);
        }
        // Lit holds: in the preview each line in turn; climbing, the
        // reaching limb's holds (rings), the cue on the limb to move and a
        // trail from it to the hint (on the easy line).
        let cl = &self.climbers[k];
        let mut lit = vec![0u8; cl.holds.len()];
        if let Phase::Preview(t) = phase {
            let which = if t < PREVIEW * 0.5 || self.level == Level::Training {
                Line::Easy
            } else {
                Line::Hard
            };
            let pulse = ((t * 3.0).sin() * 0.5 + 0.5) > 0.3;
            for (i, h) in cl.route.holds.iter().enumerate() {
                if h.line == which && h.kind.for_hands() && h.kind != Kind::Foot && pulse {
                    lit[i] = if which == Line::Easy { 1 } else { 2 };
                }
            }
        }
        let mut rings: Vec<(Vec3, f32)> = Vec::new();
        let mut trail: Option<(Vec3, Vec3)> = None;
        let mut hint: Option<Vec3> = None;
        let mut cue: Option<(usize, Vec3)> = None;
        let joint_of = |limb: usize| {
            [
                op::JOINT_LEFT_WRIST,
                op::JOINT_RIGHT_WRIST,
                op::JOINT_LEFT_ANKLE,
                op::JOINT_RIGHT_ANKLE,
            ][limb]
        };
        let easy = self.level == Level::Training || cl.line != Line::Hard;
        let mut next_limb = None;
        let mut high = false;
        if phase == Phase::Climb {
            // The limb to move: the one reaching, else the line's next
            // (a foot the game steps by itself is shown as it goes).
            let prefer = if self.demo {
                self.demo_line
            } else {
                Line::Easy
            };
            let next = self.next_for(cl, cl.free, prefer);
            next_limb = cl.free.or(next.map(|m| m.0));
            if let Some(limb) = next_limb {
                if let Some(at) = ctx.avatar_joint(cl.slot, joint_of(limb)) {
                    cue = Some((limb, at));
                    if let Some((_, to)) = next.filter(|m| m.0 == limb) {
                        let to_p = if limb >= 2 {
                            self.foot_point(cl, to)
                        } else {
                            self.hold_world(cl, to)
                        };
                        // (Feet always show their foothold: a step is the
                        // knee's work, not a puzzle.)
                        if easy || self.demo || limb >= 2 {
                            hint = Some(to_p);
                            // (A high step: a bigger foothold mark and knee
                            // glow, so a child drives the knee higher.)
                            high = limb >= 2
                                && self.foot_need(cl, limb, to, easy, 0.0)
                                    > (legs::STEP + legs::HIGH)
                                        * 0.5
                                        * if easy { legs::EASY } else { 1.0 };
                            trail = Some((at, to_p));
                        }
                    }
                }
            }
            if let Some((limb, to, stage)) = cl.step {
                // The foothold the foot is coming up to, its ring growing
                // as the knee rises.
                rings.push((self.foot_point(cl, to), 1.0 + 0.2 * stage as f32));
                if let Some(from) = ctx.avatar_joint(cl.slot, joint_of(limb)) {
                    trail = Some((from, self.foot_point(cl, to)));
                }
            } else if let Some(limb) = cl.free {
                for &i in cl.cand[limb].iter().take(cl.rings.len()) {
                    let size = match cl.dwell {
                        Some((_, j, t)) if j == i => 1.25 + 0.4 * t,
                        _ => 1.0,
                    };
                    rings.push((self.hold_world(cl, i), size));
                }
                if let (Some((_, j, _)), Some(from)) =
                    (cl.dwell, ctx.avatar_joint(cl.slot, joint_of(limb)))
                {
                    trail = Some((from, self.hold_world(cl, j)));
                }
            }
        }
        let pl = self.place.as_ref().unwrap();
        for (i, &node) in cl.holds.iter().enumerate() {
            if lit[i] != cl.hold_lit[i] && cl.route.holds[i].kind != Kind::Lip {
                let mat = match lit[i] {
                    1 => self.lit_mat[0],
                    2 => self.lit_mat[1],
                    _ => hold_mat(pl, &cl.route.holds[i]),
                };
                ctx.set_mesh3d(node, None, Some(mat));
            }
        }
        let pulse = 1.0 + 0.08 * (now * 5.0).sin();
        for (n, &node) in cl.rings.iter().enumerate() {
            match rings.get(n) {
                Some(&(p, s)) => ctx.set_transform3d(
                    node,
                    Tf3 {
                        pos: p + Vec3::new(0.0, 0.0, 0.03),
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(s * pulse),
                    },
                ),
                None => ctx.set_transform3d(node, Tf3::at(0.0, -60.0, 0.0)),
            }
        }
        // The cue on the limb itself: a ring round the wrist or ankle, and
        // a soft glow, in the player's colour.
        match cue {
            Some((limb, at)) => {
                let s = if limb < 2 { 0.95 } else { 1.15 };
                let toward_cam = Vec3::new(0.0, 0.0, 0.06);
                ctx.set_transform3d(
                    cl.cue_ring,
                    Tf3 {
                        pos: at + toward_cam,
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(s * (1.0 + 0.12 * (now * 6.0).sin())),
                    },
                );
                // (For a step the glow is on the knee: that's what goes up.)
                let knee = if limb >= 2 {
                    ctx.avatar_joint(
                        cl.slot,
                        [op::JOINT_LEFT_KNEE, op::JOINT_RIGHT_KNEE][limb - 2],
                    )
                } else {
                    None
                };
                let (g, gs) = match knee {
                    Some(kp) => (kp + toward_cam, if high { 0.17 } else { 0.12 }),
                    None => (at + toward_cam * 0.5, 0.1 * s),
                };
                ctx.set_transform3d(
                    cl.cue_glow,
                    Tf3::at_v(g).scaled(gs * (1.0 + 0.2 * (now * 6.0).sin())),
                );
            }
            None => {
                ctx.set_transform3d(cl.cue_ring, Tf3::at(0.0, -60.0, 0.0));
                ctx.set_transform3d(cl.cue_glow, Tf3::at(0.0, -60.0, 0.0));
            }
        }
        for (n, &node) in cl.trail.iter().enumerate() {
            match trail {
                Some((a, b)) => {
                    let t = (n as f32 + 1.0) / (cl.trail.len() as f32 + 1.0);
                    let ph = ((now * 1.5 - t).fract() * 3.0).min(1.0);
                    let q = a.lerp(b, t);
                    let q = Vec3::new(q.x, q.y, q.z.max(self.wall_z(q.x, q.y) + 0.05));
                    ctx.set_transform3d(node, Tf3::at_v(q).scaled(0.014 + 0.01 * (1.0 - ph)));
                }
                None => ctx.set_transform3d(node, Tf3::at(0.0, -60.0, 0.0)),
            }
        }
        match hint {
            // (Bigger with the assist: the hold comes to you.)
            Some(p) => ctx.set_transform3d(
                cl.hint,
                Tf3::at_v(p + Vec3::new(0.0, 0.0, 0.02)).scaled(
                    0.13 * if high { 1.35 } else { 1.0 }
                        * (1.0 + 0.5 * cl.assist)
                        * (1.0 + 0.15 * (now * 3.0).sin()),
                ),
            ),
            None => ctx.set_transform3d(cl.hint, Tf3::at(0.0, -60.0, 0.0)),
        }
        // The rope, led: from the harness down to the last quickdraw it's
        // clipped through (below the climber), down the draws beside the
        // route to the belayer on the ground. At the top it's clipped to
        // the anchor. It never crosses the holds (the bolt line runs up
        // the clear corridor) and hangs in a soft curve.
        if let Some(hips) = ctx.avatar_joint(cl.slot, op::JOINT_HIPS) {
            let harness = hips + Vec3::new(0.0, 0.02, -0.11);
            let w = pl.wall;
            let ptop = pl.top;
            let surface = move |x: f32, y: f32| if y > ptop { None } else { Some(w.z(x, y)) };
            let mut pts = vec![harness];
            let mut sag = Vec::new();
            if over_g.is_some() || harness.y > cl.anchor.y + 0.3 {
                pts.push(cl.anchor);
                sag.push(0.04);
            }
            let clipped: Vec<Vec3> = cl
                .bolts
                .iter()
                .copied()
                .filter(|b| b.y < harness.y - 0.15 && b.y < cl.anchor.y)
                .collect();
            for (n, b) in clipped.iter().rev().enumerate() {
                pts.push(*b);
                // Slack from the harness to the last clip; taut below.
                sag.push(if n == 0 && pts.len() == 2 { 0.1 } else { 0.0 });
            }
            let bx = cl.anchor.x;
            let belay = Vec3::new(bx + 0.55, -0.45, self.wall_z(bx + 0.55, 0.0) + 1.1);
            pts.push(belay);
            sag.push(0.05);
            let path = rope_route(&pts, &sag, &surface, &[], 0.035, 0.06);
            ctx.replace_mesh3d(cl.rope, &tube(&path, 0.013, 6));
            // A quickdraw passed on the way up: the rope clipped (a clink).
            let n = clipped.len();
            let cl = &mut self.climbers[k];
            if cl.clipped != usize::MAX && n > cl.clipped && phase == Phase::Climb {
                ctx.sound("clip.wav", 0.3);
            }
            cl.clipped = n;
        }
        // HUD: the cue's banner, praise, the height.
        let demo = self.demo;
        let shared = self.shared;
        let n = self.climbers.len();
        // (A step's lift, for its banner: a high step asks for the knee
        // up high.)
        let high_step = match next_limb {
            Some(limb) if limb >= 2 && phase == Phase::Climb => {
                let cl = &self.climbers[k];
                let prefer = if demo { self.demo_line } else { Line::Easy };
                self.next_for(cl, Some(limb), prefer)
                    .is_some_and(|(_, to)| {
                        self.foot_need(cl, limb, to, easy, 0.0)
                            > (legs::STEP + legs::HIGH) * 0.5 * if easy { legs::EASY } else { 1.0 }
                    })
            }
            _ => false,
        };
        let cl = &mut self.climbers[k];
        let idle = now - cl.last_move_at;
        let side = |l: usize| if l % 2 == 0 { "Left" } else { "Right" };
        let ledge_t = cl.ledge.map(|l| (now - l.at - mantle::STAND, l.dyno));
        let prompt = match (phase, ledge_t) {
            (Phase::Climb, Some((r, _))) if r < 0.0 => String::new(),
            (Phase::Climb, Some((r, false))) => {
                if r < REST {
                    "A rest ledge! Shake out your arms...".to_string()
                } else {
                    String::new()
                }
            }
            (Phase::Climb, Some((r, true))) => {
                if r < REST {
                    "A rest ledge! Shake out your arms...".to_string()
                } else if cl.dyno.loaded() {
                    "Now spring up, both arms high!".to_string()
                } else {
                    "The holds are high! Squat down low...".to_string()
                }
            }
            (_, Some(_)) => String::new(),
            _ => match phase {
                Phase::Climb if cl.dwell.is_some() && !demo => "Hold it there...".to_string(),
                Phase::Climb if cl.step.is_some() && !demo => match cl.step {
                    Some((_, _, 2)) => "Onto the foothold...".to_string(),
                    _ => "Knee up, step up!".to_string(),
                },
                // (Steps are named until the player has made one with their
                // knee, and again after a pause.)
                Phase::Climb
                    if next_limb.is_some_and(|l| l >= 2)
                        && (!cl.praised_step || idle > CUE_IDLE)
                        && (cl.leg_now.seen || demo) =>
                {
                    let l = next_limb.unwrap();
                    if high_step {
                        format!("{} foot: high step, knee up high!", side(l))
                    } else {
                        format!("{} foot: lift your knee, step up!", side(l))
                    }
                }
                Phase::Climb if cl.moves < 3 || idle > CUE_IDLE => match next_limb {
                    Some(l) if l < 2 => format!("{} hand: reach up!", side(l)),
                    _ => String::new(),
                },
                _ => String::new(),
            },
        };
        if prompt != cl.last_prompt {
            ctx.set_text(cl.prompt, &prompt);
            ctx.set_visible(cl.prompt_bg, !prompt.is_empty());
            cl.last_prompt = prompt;
        }
        let age = now - cl.praise_at;
        let a = if age < 0.15 {
            age / 0.15
        } else {
            (1.0 - (age - 1.2) / 0.5).clamp(0.0, 1.0)
        };
        ctx.set_text_color(cl.praise, Color::srgba(1.0, 0.95, 0.75, a.max(0.0)));
        let f = ctx.field();
        draw_inset(ctx, cl, n, k);
        let full_top = self.place.as_ref().unwrap().top;
        let prog = ((pos.y - cl.start_y) / (full_top - d.sh_y - cl.start_y)).clamp(0.0, 1.0);
        let mx = meter_x(f, n, k, shared);
        ctx.set_transform(cl.meter_dot, Tf::at(mx, -300.0 + 600.0 * prog, 45.0));
        ctx.set_transform(cl.meter_track, Tf::at(mx, 0.0, 44.0));
        // The pose feed's trace (trace=1): the limb to move and where its
        // hold is from the player's own shoulder or hip (torso lengths).
        if self.trace && phase == Phase::Climb && now - self.trace_at > 0.1 {
            if k + 1 == n {
                self.trace_at = now;
            }
            let cl = &self.climbers[k];
            if let Some(limb) = next_limb {
                if let Some((_, to)) = self.next_for(cl, Some(limb), Line::Easy) {
                    let h = &cl.route.holds[to];
                    let (rx, ry) = d.root(cl.p, limb);
                    // A hand: where the hold is from the shoulder (TL); a
                    // foot: the knee lift the step takes (TL), and the lifts.
                    let line = if limb < 2 {
                        let s = d.arm2 / cl.arm.value * ARM_GAIN;
                        format!(
                            "PP {} {} {:.3} {:.3} {} {}",
                            cl.slot,
                            limb,
                            (h.x - rx) / s,
                            (h.y + h.size * 0.2 - ry) / s,
                            cl.moves,
                            cl.free.map_or(-1, |f| f as i32)
                        )
                    } else {
                        let l = cl.leg_now;
                        format!(
                            "PP {} {} need {:.3} lift {:.3} {:.3} seen {} {} {}",
                            cl.slot,
                            limb,
                            self.foot_need(cl, limb, to, easy, now - cl.last_move_at),
                            l.lift[0],
                            l.lift[1],
                            l.seen,
                            cl.moves,
                            cl.free.map_or(-1, |f| f as i32)
                        )
                    };
                    ctx.log(&line);
                }
            }
        }
    }

    /// A camera backed off `wide` metres along its view and opened a
    /// little (the `wide=` render option; unchanged without it).
    fn widen(&self, mut cam: Camera3) -> Camera3 {
        if self.wide > 0.0 {
            let fwd = cam.rot * Vec3::NEG_Z;
            // What the camera looked at (a few metres ahead), raised: the
            // camera drops and looks up the tower at it (`look_up=<m>`).
            let look = cam.pos + fwd * 3.0 + Vec3::Y * (self.look_up * 0.6);
            cam.pos -= fwd * self.wide;
            cam.pos.y -= self.look_up;
            cam.rot = look_rotation(look - cam.pos, Vec3::Y);
            cam.fov_y_deg = (cam.fov_y_deg + 2.5 * self.wide).min(72.0);
        }
        cam
    }

    /// The cameras: each climber whole and sharp, from a little outboard
    /// of the face, the next holds in view, the drop below showing.
    fn camera(&mut self, ctx: &mut Ctx, dt: f32) {
        // Behind the card: one framing for every level, square on and well
        // back, the climbers whole under the card's band.
        if self.phase == Phase::Card && !self.climbers.is_empty() {
            let foci: Vec<Vec3> = self
                .climbers
                .iter()
                .map(|cl| {
                    placement(&self.dims, cl.p, self.body_wall_z(cl.p)) + Vec3::new(0.0, SCALE, 0.0)
                })
                .collect();
            for (cl, f) in self.climbers.iter_mut().zip(&foci) {
                cl.focus = *f;
            }
            let mid = foci.iter().copied().sum::<Vec3>() / foci.len() as f32;
            let spread = foci.iter().map(|f| (f.x - mid.x).abs()).fold(0.0, f32::max) * 2.0;
            let look = mid + Vec3::new(0.0, CARD_LIFT, 0.0);
            let dist = CARD_DIST.max((spread + 3.0) / 1.4);
            let pos = look + Vec3::new(-0.25, 0.0, 1.0).normalize() * dist;
            let cam = self.widen(Camera3 {
                pos,
                rot: look_rotation(look - pos, Vec3::Y),
                fov_y_deg: 52.0,
                near: 0.1,
                far: 2500.0,
                layers: 1,
            });
            ctx.camera3d(&cam);
            self.cams = vec![cam; self.climbers.len()];
            return;
        }
        let top = self.place.as_ref().unwrap().top;
        let summit = self.place.as_ref().unwrap().summit;
        let mut cams = Vec::new();
        for k in 0..self.climbers.len() {
            let cl = &self.climbers[k];
            let base = placement(&self.dims, cl.p, self.body_wall_z(cl.p));
            let mut want = base + Vec3::new(0.0, 1.0 * SCALE, 0.0);
            if let Some(lg) = cl.ledge {
                // (Up with the mantle onto the ledge.)
                let t = ctx.time() / self.slow - lg.at;
                want.y += (lg.ly + 1.0 * SCALE - want.y) * smooth(0.0, 2.5, t);
            }
            if let Phase::Top(_) | Phase::Done(_) = self.phase {
                let t = match self.phase {
                    Phase::Top(t) => t,
                    Phase::Done(t) => 3.0 + t,
                    _ => 0.0,
                };
                if summit {
                    want.y += (top + 1.0 - want.y) * smooth(0.0, 2.5, t);
                    want.z -= 0.5 * smooth(1.2, 2.8, t);
                } else {
                    want.y += (1.2 - want.y) * smooth(0.8, 3.0, t);
                }
            }
            let mut fpos = cl.focus.lerp(want, 1.0 - (-dt / 0.3).exp());
            let (mut pos, mut look, mut fov) = (
                fpos + Vec3::new(-1.5, 0.2, 2.6),
                fpos + Vec3::new(0.45, 0.2, -0.2),
                52.0,
            );
            // On a rest ledge the view opens up a little (the valley, the
            // way still to go).
            if let Some(lg) = cl.ledge {
                let u = smooth(
                    mantle::STAND,
                    mantle::STAND + 2.0,
                    ctx.time() / self.slow - lg.at,
                );
                // (Higher, looking down a little onto the shelf's top.)
                pos += Vec3::new(-0.4, 1.1, 0.8) * u;
                look += Vec3::new(0.0, 0.1, 0.0) * u;
            }
            // Height outdoors: a little higher and wider, the drop showing.
            if summit {
                let h = smooth(1.5, 4.0, fpos.y);
                pos += Vec3::new(-0.5, 0.6, 0.6) * h;
                look += Vec3::new(0.2, -0.25, 0.0) * h;
                fov += 3.0 * h;
            }
            // The preview: from the ground, panning up the route and back.
            if let Phase::Preview(t) = self.phase {
                let u = smooth(0.0, PREVIEW * 0.75, t);
                let back = smooth(PREVIEW * 0.8, PREVIEW, t);
                let route_top = Vec3::new(cl.lane, top - 0.5, 0.0);
                let ground = Vec3::new(cl.lane, 0.8, 0.0);
                let pan = ground.lerp(route_top, u);
                let ppos = pan + Vec3::new(-0.6, -1.4 + 0.6 * u, 5.8);
                let plook = pan + Vec3::new(0.0, 1.0 - 0.6 * u, -1.0);
                pos = ppos.lerp(pos, back);
                look = plook.lerp(look, back);
                fov = 60.0 + (fov - 60.0) * back;
                fpos = want;
            }
            self.climbers[k].focus = fpos;
            cams.push(self.widen(Camera3 {
                pos,
                rot: look_rotation(look - pos, Vec3::Y),
                fov_y_deg: fov,
                near: 0.1,
                far: 2500.0,
                layers: 1,
            }));
        }
        self.cams = cams.clone();
        // Two climbers: one shared view while they're near (the same line,
        // side by side), split only when their lines are far apart (with a
        // margin either way, so it doesn't flip back and forth).
        if cams.len() == 2 {
            let (f0, f1) = (self.climbers[0].focus, self.climbers[1].focus);
            let (sx, sy) = ((f0.x - f1.x).abs(), (f0.y - f1.y).abs());
            self.shared = if self.shared {
                sx < 4.6 && sy < 1.9
            } else {
                sx < 3.9 && sy < 1.3
            };
            // The shared view: square on to the pair (an angled view makes
            // the nearer climber big and the other small), backed off until
            // both fit (the view is about 1.7 times as wide as it is far), a
            // little above, as high as the higher one's camera.
            let mid = (f0 + f1) * 0.5;
            let need = ((sx + 2.4) / 1.7).max((sy + 2.6) / 0.95).max(3.2);
            let lift = ((cams[0].pos.y - f0.y).max(cams[1].pos.y - f1.y)).max(0.2);
            let mut shared = cams[0];
            shared.pos = mid + Vec3::new(0.0, lift, need);
            shared.rot = look_rotation(mid + Vec3::new(0.0, 0.2, -0.3) - shared.pos, Vec3::Y);
            shared.fov_y_deg = 52.0;
            let shared = self.widen(shared);
            // The route preview: one camera for both (no seam), the first
            // climber's pan moved to between the two lanes, a little further
            // back to show both routes, settling into the shared view at its
            // end (no jump into the climb).
            if let Phase::Preview(t) = self.phase {
                let mut cam = cams[0];
                cam.pos += Vec3::new((f1.x - f0.x) * 0.5, 0.0, 1.2);
                let back = smooth(PREVIEW * 0.7, PREVIEW, t);
                cam.pos = cam.pos.lerp(shared.pos, back);
                cam.rot = cam.rot.slerp(shared.rot, back);
                cam.fov_y_deg += (shared.fov_y_deg - cam.fov_y_deg) * back;
                ctx.camera3d(&cam);
                self.cams = vec![cam, cam];
                return;
            }
            if self.shared || !self.split {
                ctx.camera3d(&shared);
                self.cams = vec![shared, shared];
                return;
            }
        }
        if cams.len() == 2 && self.split {
            ctx.camera3d_split(&cams[0], &cams[1]);
        } else if let Some(c0) = cams.first() {
            ctx.camera3d(c0);
        }
    }
}

/// A limb onto a hold: the move counts, the line it chose shows, and the
/// climber's place on the line's beta moves on (or is found again).
fn commit(cl: &mut Climber, limb: usize, to: usize, now: f32) {
    cl.on[limb] = Some(to);
    cl.free = None;
    cl.dwell = None;
    cl.last_limb = Some(limb);
    cl.moves += 1;
    cl.last_move_at = now;
    let h = cl.route.holds[to];
    if cl.line == Line::Off && h.line != Line::Off {
        cl.line = h.line;
    }
    let beta = &cl.route.beta[line_index(cl.line)];
    cl.beta_i = match cl.beta_i {
        Some(i) if beta.get(i) == Some(&(limb, to)) => Some(i + 1),
        // Off the plan: back on it where this move is in it.
        _ => beta.iter().position(|&m| m == (limb, to)).map(|i| i + 1),
    };
}

/// The holds each limb can reach, again when the stance has changed.
fn refresh_candidates(d: &Dims, cl: &mut Climber) {
    if cl.cand_key == Some(cl.on) {
        return;
    }
    for limb in 0..4 {
        cl.cand[limb] = candidates(d, &cl.route, &cl.on, limb, cl.p, cl.bal);
    }
    cl.cand_key = Some(cl.on);
}

fn show_praise(ctx: &mut Ctx, cl: &mut Climber, now: f32, text: &str) {
    cl.praise_at = now;
    ctx.set_text(cl.praise, text);
}

export_game!(PeakPursuit);

#[cfg(test)]
mod tests {
    use super::*;

    /// The card: one step, the level, a carousel of the four in order (no
    /// wrapping), the last step (the middle card is the choice), not kept
    /// as an answer (the card opens on the next level not climbed).
    #[test]
    fn the_play_card_asks_for_the_level_as_a_carousel_of_four() {
        let card = play_card(Level::Granite);
        let rail = card.rail();
        assert_eq!(rail.live_steps(), vec![0]);
        let step = &rail.steps[0];
        assert_eq!(step.key, "level");
        assert_eq!(step.kind, dadtainment_sdk::playcard::StepKind::Group);
        assert_eq!(step.options.len(), 4);
        assert!(step.ordered && !step.remember);
        assert!(rail.is_last(0));
        for (o, l) in step.options.iter().zip(LEVELS) {
            assert_eq!(Level::from_id(&o.id), Some(l));
            assert!(!o.label.is_empty() && !o.blurb.is_empty());
        }
        assert_eq!(card.answer("level"), Some("granite"));
        assert_eq!(play_card(Level::Training).answer("level"), Some("train"));
        // After a climb the card moves on to the next level not climbed.
        let mut card = play_card(Level::Training);
        let played = mark_played("", Level::Training);
        card.suggest("level", next_level(&played).id());
        assert_eq!(card.answer("level"), Some("granite"));
        card.suggest("level", "nowhere");
        assert_eq!(card.answer("level"), Some("granite"));
    }

    /// The card opens on the next level not climbed this session: the gym
    /// first, then on from the latest climbed, round to the start; all
    /// climbed, the one after the latest.
    /// The climbing seat limit never moves a climber: a lone player in
    /// Blue's seat keeps it (the 11-29 "I could not climb").
    #[test]
    fn the_climbing_seat_limit_keeps_every_climber_in_their_seat() {
        assert_eq!(climb_seat_limit(&[0]), 1);
        assert_eq!(climb_seat_limit(&[1]), 2, "a lone Blue climber");
        assert_eq!(climb_seat_limit(&[0, 1]), 2);
        assert_eq!(climb_seat_limit(&[]), 0);
    }

    #[test]
    fn the_card_opens_on_the_next_level_not_climbed() {
        assert_eq!(next_level(""), Level::Training);
        assert_eq!(next_level("train"), Level::Granite);
        assert_eq!(next_level("train,granite"), Level::SeaCliff);
        assert_eq!(next_level("granite"), Level::SeaCliff);
        assert_eq!(next_level("granite,seacliff,karst"), Level::Training);
        assert_eq!(next_level("train,karst"), Level::Granite);
        assert_eq!(next_level("train,granite,seacliff,karst"), Level::Training);
        assert_eq!(next_level("train,granite,karst,seacliff"), Level::Karst);
        assert_eq!(next_level("nonsense"), Level::Training);
        assert_eq!(mark_played("", Level::Training), "train");
        assert_eq!(
            mark_played("train,granite", Level::Training),
            "granite,train"
        );
        assert_eq!(mark_played("train,bogus", Level::Karst), "train,karst");
    }
    use crate::route::{Route, Setting};

    /// The bots climb whole lines through the players' own reading (the
    /// reach mapped from the shoulder, the knee lift read by legs.rs), a
    /// small child, a child and a grown-up: every hand move reached and
    /// held, every step made by driving the named knee up as far as the
    /// step asks, the other leg never read as up, no move needing the
    /// assist.
    #[test]
    fn bots_climb_every_line_with_their_knees_child_and_adult() {
        let d = Dims::new(SCALE);
        for who in [Who::SmallChild, Who::Child, Who::Adult] {
            for (easy_only, line, seed) in [
                (true, Line::Easy, 3u32),
                (false, Line::Easy, 5),
                (false, Line::Hard, 8),
            ] {
                let route = Route::generate(
                    &d,
                    0.0,
                    0.25,
                    Setting {
                        stances: if easy_only { 6 } else { 11 },
                        easy_only,
                        seed,
                    },
                );
                let easy = line == Line::Easy;
                let li = if easy { 0 } else { 1 };
                let mut bot = ClimbBot::new(who, seed, 1.0);
                let mut legs = LegReader::new();
                let mut arm = Learn::new(0.95, 0.7, 1.3);
                let mut on = route.start.map(Some);
                let mut p = route.start_body;
                let dt = 1.0 / 30.0;
                let mut armed = [true; 2];
                let (mut steps, mut reaches, mut total, mut worst) = (0, 0, 0.0f32, 0.0f32);
                let mut max_need = 0.0f32;
                for (n, &(limb, to)) in route.beta[route::line_index(line)].iter().enumerate() {
                    let h = route.holds[to];
                    let mut t = 0.0f32;
                    let (mut dwell, mut placed) = (0.0f32, 0.0f32);
                    let mut done = false;
                    let rise = on[limb].map_or(0.3, |i| h.y - route.holds[i].y).max(0.0);
                    let need = legs::need(rise, d.leg2, easy, 0.0);
                    // (Where the game draws the body for this move: stood up
                    // on the legs for a reach, hanging for a step.)
                    let (mut grip, mut hang_on) = (on, on);
                    if limb < 2 {
                        grip[limb] = None;
                    } else {
                        hang_on[limb] = None;
                        grip[limb] = None;
                    }
                    p = body::drawn_place(
                        &d,
                        &route,
                        &grip,
                        hang(&d, &route, &hang_on, p).0,
                        limb < 2,
                    );
                    while t < 10.0 && !done {
                        let want = if limb < 2 {
                            let (rx, ry) = d.root(p, limb);
                            let s = d.arm2 / arm.value * ARM_GAIN;
                            Want::Hand(limb, Vec2::new((h.x - rx) / s, (h.y - ry) / s))
                        } else {
                            Want::Foot(limb - 2, need + 0.07)
                        };
                        bot.drive(want, dt);
                        let b = bot.body(0);
                        let l = legs.read(Some(&b), dt);
                        for g in 0..2 {
                            if !l.up[g] {
                                armed[g] = true;
                            }
                        }
                        if limb < 2 {
                            // (A step just made is still coming down: no new one.)
                            assert!(
                                !(l.up[0] && armed[0]) && !(l.up[1] && armed[1]),
                                "{who:?} {line:?} move {n}: a leg read as a new step during a reach"
                            );
                            let (ls, rs) = (
                                b.joint(landmark::LEFT_SHOULDER).unwrap(),
                                b.joint(landmark::RIGHT_SHOULDER).unwrap(),
                            );
                            let (lh, rh) = (
                                b.joint(landmark::LEFT_HIP).unwrap(),
                                b.joint(landmark::RIGHT_HIP).unwrap(),
                            );
                            let tl = ((ls + rs) * 0.5).distance((lh + rh) * 0.5);
                            let (root, w) = if limb == 0 {
                                (ls, b.joint(landmark::LEFT_WRIST).unwrap())
                            } else {
                                (rs, b.joint(landmark::RIGHT_WRIST).unwrap())
                            };
                            let v = (w - root) / tl;
                            arm.add(v.length(), dt);
                            let (rx, ry) = d.root(p, limb);
                            let s = d.arm2 / arm.value * ARM_GAIN;
                            let cur = Vec2::new(rx + v.x * s, ry + v.y * s);
                            dwell = if (cur - Vec2::new(h.x, h.y)).length() < CAPTURE[li] {
                                dwell + dt
                            } else {
                                0.0
                            };
                            done = dwell >= DWELL[li];
                        } else {
                            let g = limb - 2;
                            assert!(
                                !(l.up[1 - g] && armed[1 - g]),
                                "{who:?} {line:?} move {n}: the other leg read as a step"
                            );
                            placed = if l.up[g] && armed[g] && l.lift[g] >= need {
                                placed + dt
                            } else {
                                0.0
                            };
                            if placed >= legs::PLACE {
                                done = true;
                                armed[g] = false;
                            }
                        }
                        t += dt;
                    }
                    assert!(
                        done,
                        "{who:?} {line:?} seed {seed} move {n}: limb {limb} to {to} not made in 10 s (need {need:.2})"
                    );
                    if limb < 2 {
                        reaches += 1;
                    } else {
                        steps += 1;
                        max_need = max_need.max(need);
                    }
                    total += t;
                    worst = worst.max(t);
                    on[limb] = Some(to);
                    p = hang(&d, &route, &on, p).0;
                }
                eprintln!(
                    "{who:?} {line:?} (gym {easy_only}): {reaches} reaches and {steps} knee steps (lifts up to {max_need:.2} TL) in {total:.0} s, the slowest move {worst:.1} s"
                );
                assert!(steps >= 4, "{who:?} {line:?}: only {steps} steps");
                assert!(
                    worst < HAND_ASSIST[li],
                    "{who:?} {line:?}: a move took {worst:.1} s (into the assist)"
                );
            }
        }
    }

    /// A Granite level: three pitches in each lane, the ledges level across
    /// the lanes, each pitch starting on the last one's ledge (the dyno
    /// pitch out of reach over it), and enough moves for 2–3 minutes.
    #[test]
    fn a_level_is_three_pitches_over_two_ledges() {
        let d = Dims::new(SCALE);
        for seed in [3u32, 4, 9] {
            let lanes = level_routes(&d, Level::Granite, seed, &LANES[1]);
            assert_eq!(lanes.len(), 2);
            let moves: Vec<usize> = lanes[0].iter().map(|r| r.beta[0].len()).collect();
            for (k, pitches) in lanes.iter().enumerate() {
                assert_eq!(pitches.len(), 3);
                for pi in 0..3 {
                    assert!(
                        (pitches[pi].top - lanes[0][pi].top).abs() < 1e-4,
                        "seed {seed}: the lanes' ledges differ"
                    );
                    if pi > 0 {
                        let gap = if pi == DYNO_PITCH { DYNO_GAP } else { 0.0 };
                        assert!(
                            (pitches[pi].start_body.1 - pitches[pi - 1].top - gap).abs() < 1e-4,
                            "lane {k} pitch {pi} doesn't start on the ledge"
                        );
                    }
                }
            }
            let total: usize = moves.iter().sum();
            // (A family takes about 3 s a move, the bot about 1.4.)
            eprintln!(
                "seed {seed}: moves per pitch {moves:?} ({total} in all), ledges at {:.2} and {:.2}, the top {:.2} m",
                lanes[0][0].top, lanes[0][1].top, lanes[0][2].top
            );
            assert!(total >= 40, "seed {seed}: only {total} moves");
        }
    }

    /// On every stance of a whole Granite level, as drawn (drawn_place,
    /// the placement off body::body_face, the body leaning in as the
    /// engine draws it), the hips, shoulders and head stay out of the
    /// rock, the ledges' steps included, and every gripping hand is on the
    /// face (a lip's on the face under the shelf, not inside the step).
    #[test]
    fn the_climber_never_goes_into_the_rock_at_a_ledge() {
        let d = Dims::new(SCALE);
        let s = d.scale;
        let mut worst = (f32::INFINITY, String::new());
        let mut n = 0;
        for seed in [3u32, 4, 9, 12] {
            let lanes = level_routes(&d, Level::Granite, seed, &LANES[0][..1]);
            let pitches = &lanes[0];
            let top = pitches.last().unwrap().top;
            let ledges = [pitches[0].top, pitches[1].top];
            let wall = scenery::granite_wall(top, &ledges);
            let face = |x: f32, y: f32| wall.z(x, y.min(top - 0.01));
            for (pi, route) in pitches.iter().enumerate() {
                let mut on = route.start.map(Some);
                let mut p = route.start_body;
                for (m, &(limb, to)) in route.beta[0].iter().enumerate() {
                    for moving in [false, true] {
                        let (mut hang_on, mut grip) = (on, on);
                        if moving {
                            if limb >= 2 {
                                hang_on[limb] = None;
                            }
                            grip[limb] = None;
                        }
                        let q = body::drawn_place(
                            &d,
                            route,
                            &grip,
                            hang(&d, route, &hang_on, p).0,
                            limb < 2,
                        );
                        p = q;
                        let bz = body::body_face(&wall, q, top) + d.off;
                        for (what, y) in [
                            ("hips", d.hip_y),
                            ("shoulders", d.sh_y),
                            ("head", body::HEAD_Y * s),
                        ] {
                            let z = bz - (y - d.hip_y).max(0.0) * 0.12f32.sin();
                            let gap = z - face(q.0, q.1 + y);
                            n += 1;
                            if gap < worst.0 {
                                worst =
                                    (gap, format!("seed {seed} pitch {pi} move {m}: the {what}"));
                            }
                        }
                        for k in 0..2 {
                            if let Some(i) = grip[k].filter(|&i| route.holds[i].kind == Kind::Lip) {
                                let h = &route.holds[i];
                                let hz =
                                    face(h.x, if h.kind == Kind::Lip { h.y - 0.05 } else { h.y });
                                let below = face(h.x, h.y - 0.05);
                                assert!(
                                    hz >= below - 0.01,
                                    "seed {seed} pitch {pi} move {m}: hand {k} on {h:?} inside the step"
                                );
                            }
                        }
                    }
                    on[limb] = Some(to);
                }
            }
        }
        eprintln!(
            "{n} body points on a whole level: the nearest to the rock {:.3} m ({})",
            worst.0, worst.1
        );
        assert!(
            worst.0 >= 0.05,
            "into the rock: {:.3} m at {}",
            worst.0,
            worst.1
        );
    }
}
