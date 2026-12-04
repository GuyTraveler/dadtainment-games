//! Steel Showdown: heavy combat machines in a televised steel pit. One
//! player battles the computer's machines; two battle each other, split
//! screen, or team up against the computer's machines. (Package id
//! `bot-arena`, in the Pit Lights style; docs/STEEL-SHOWDOWN.md.)
//!
//! The machines are low, heavy and non-humanoid, each built round its
//! weapon: a drum spinner, a flipper, a hammer, a rammer and a grabber.
//! The driver's whole body drives theirs: turn the body to steer, march in
//! place to drive, and fire the weapon with its own two-armed gesture
//! (arms out wide to SPIN the drum up, a scoop to FLIP, both hands up then
//! down to SLAM, march in to RAM, a hug to GRAB), and squat to BRACE
//! behind the front plate. A driver card at the bottom of each half shows
//! the move that would help right now, from what the driver is doing.
//!
//! Positive only: nobody is ever knocked out (at the power floor a machine
//! vents, then rejoins), the calls are cheers for the players' good moves,
//! the voice is rare, every bout ends on the bell with a shared cheer (who
//! took it a small muted line), and the finish celebrates each driver's
//! own highlights, never a tally.
//!
//! The shared Play Card (docs/SETUP.md in DadTainment; [`play_card`]):
//! with two players, Versus or Team up; then each player picks their own
//! machine with their own body, and that hold is their ready. The paint
//! is automatic. After the core's one count-in: three bouts (bout one
//! starts at once; later bouts get a countdown after the repairs) -> the
//! celebration -> the core's end band (KEEP PLAYING / GO BACK). Solo is
//! full screen; two players get a half each (`CAMERA3D_VIEW`), Red on the
//! left.
//!
//! Start options (DAD_GAME_ARGS on the desktop): `quality=0..3` (pin a
//! tier), `stats=1` (log triangles and the tier), `bout=<secs>`,
//! `tool=0..4` (the machine the card opens on) and `paint=0..4` (Red's
//! paint), `mode=versus|team` (pins the two players' mode), `shot=card`
//! (a close-up for the pick cards, no card), `slow=<k>` and `stamp=1`
//! (desktop captures: the game slowed, each frame stamped with its
//! number).

mod ai;
mod arena;
mod bots;
mod card;
mod coop;
mod geo;
mod gesture;
mod glyphs;
mod mode;
mod pit;
mod quality;
mod set;
mod shaders;
mod talk;
mod text;
mod world;

use std::sync::atomic::{AtomicU32, Ordering};

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Camera3, Quat, Vec3, look_rotation};
use dadtainment_sdk::ui::{CardEvent, Opt, PlayCard, Step, muted, player_name, z};
use dadtainment_sdk::{Color, Ctx, Game, MeshId, Music, Node, Shape, Tf, Vec2, Voice, export_game};

use ai::{Brain, Coach, FOES};
use arena::{Act, Event, Match, Move, Phase, Robot, Tool, Winner};
use card::{Card, Hint};
use gesture::Reader;
use mode::Mode;
use quality::Governor;
use talk::{Line, Talk, Weight as TalkWeight};
use text::{Align, Label, Weight};
use world::{Extra, WORLD, World};

// ---------------------------------------------------------------- time

/// `slow=`: desktop captures run the whole game slowed (1 normally).
static SLOW: AtomicU32 = AtomicU32::new(0x3f80_0000);
/// The bouts' own time scale: 0 for a hit-stop, 0.3 for the slow-motion
/// launch, 1 otherwise.
static TSCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);

fn load(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

/// The game's frame time (hit-stops and slow motion included).
pub(crate) fn dt(ctx: &Ctx) -> f32 {
    ctx.dt() * load(&SLOW) * load(&TSCALE)
}

/// The frame time without the bouts' time scale (the 2D, the camera's
/// own easing, the timers of the hit-stop itself).
pub(crate) fn real_dt(ctx: &Ctx) -> f32 {
    ctx.dt() * load(&SLOW)
}

// ---------------------------------------------------------------- lettering

/// Every line of text, in Barlow Condensed, looked up by its group node.
#[derive(Default)]
struct Labels(Vec<Label>);

impl Labels {
    fn spawn(
        &mut self,
        ctx: &mut Ctx,
        text: &str,
        size: f32,
        color: Color,
        weight: Weight,
        parent: Option<Node>,
        tf: Tf,
    ) -> Node {
        let l = Label::spawn(ctx, text, size, weight, color, Align::Centre, parent, tf);
        let n = l.node;
        self.0.push(l);
        n
    }
    fn set(&mut self, ctx: &mut Ctx, node: Node, text: &str) {
        if let Some(l) = self.0.iter_mut().find(|l| l.node == node) {
            l.set(ctx, text.trim());
        }
    }
    /// Removes a node: a label with its glyphs, or any other node.
    fn kill(&mut self, ctx: &mut Ctx, node: Node) {
        if let Some(i) = self.0.iter().position(|l| l.node == node) {
            self.0.swap_remove(i).despawn(ctx);
        } else {
            ctx.despawn(node);
        }
    }
}

fn cream() -> Color {
    Color::srgb(0.95, 0.93, 0.88)
}
fn amber() -> Color {
    Color::srgb(1.0, 0.8, 0.5)
}
fn plate_color() -> Color {
    Color::srgba(0.035, 0.037, 0.045, 0.78)
}
fn team(slot: Option<usize>) -> Color {
    let c = world::team_srgb(slot);
    Color::srgb(c[0], c[1], c[2])
}
fn team_light(slot: Option<usize>) -> Color {
    dadtainment_sdk::mix(team(slot), Color::WHITE, 0.4)
}

const MAX_PLAYERS: usize = 2;
/// The celebration's moment before the core's end band.
const RESULTS_INPUT_DELAY: f32 = 2.5;
/// The card's per-player step: each player's own machine.
const MACHINE: &str = "machine";
/// The slow-motion launch: how long (real seconds), how slow, how rare.
const SLOWMO_SECS: f32 = 1.3;
const SLOWMO_RATE: f32 = 0.3;
const SLOWMO_EVERY: f32 = 15.0;
/// No new slow motion this close to the bell.
const SLOWMO_LAST: f32 = 1.5;
/// The bell's ease out to the wide two-shot before the headline.
const BELL_WIDE_SECS: f32 = 0.6;
/// A clean hit freezes the bout for about two frames.
const HIT_STOP: f32 = 0.07;
/// "TAG TEAM!" in the cue band at most this often (real seconds); the
/// harder hit, sparks and crowd come every time.
const TAG_CALL_GAP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    NoEngine,
    Title,
    Bouts,
    Results,
}

/// One queued line of words in a half: a cheer or a banner (with an
/// optional small muted line under it).
struct CueLine {
    text: String,
    color: Color,
    size: f32,
    life: f32,
    sub: Option<String>,
}

/// A half's cue line: one at a time, in a fixed band above the machines,
/// so words never pile on each other.
#[derive(Default)]
struct Cues {
    queue: Vec<CueLine>,
    showing: Option<(Node, Option<Node>, f32, f32)>,
}

/// A power bar: its fill node and how wide it is.
struct Bar {
    fill: Node,
    x0: f32,
    y: f32,
    width: f32,
    shown: f32,
}

/// What a player's driver card knows about what they're doing.
#[derive(Default)]
struct Helper {
    since_weapon: f32,
    still: f32,
    away: f32,
    /// "Squat to brace" shown this bout (once; against Big Iron's slam, up
    /// to three times).
    braced_hints: u8,
    hold: f32,
    hint: Option<Hint>,
}

struct Showdown {
    state: State,
    clock: f32,
    real_clock: f32,
    world: Option<World>,
    quality: Governor,
    readers: [Reader; MAX_PLAYERS],
    /// Each seat's picks (tool from the card, paint automatic).
    picks: [(Tool, usize); MAX_PLAYERS],
    slots: Vec<usize>,
    m: Match,
    /// The setup: the shared Play Card.
    card: PlayCard,
    /// The core's end band has been asked for this finish.
    ended: bool,
    /// Two players' choice (the card's group step): Versus or Team up.
    /// Solo always teams up.
    mode: Mode,
    /// `mode=` pins it (desktop captures).
    mode_pin: Option<Mode>,
    coach: Coach,
    /// The computer's driver (its one machine, co-op).
    brain: Brain,
    bots: [Brain; MAX_PLAYERS],
    events: Vec<Event>,
    cheer: [Option<f32>; arena::MAX_ROBOTS],
    /// Big Iron's "it's open" calls this bout (only the first two).
    open_calls: u32,
    /// The tag team's spoken cheer has been used this match.
    tag_said: bool,
    /// Real time since the last "TAG TEAM!" call (shown at most every
    /// TAG_CALL_GAP, so it stays a moment, not a ticker).
    tag_call_t: f32,
    /// Big Iron was winding up last frame (its telegraph sound).
    boss_winding: bool,
    puff_t: f32,
    repair_t: f32,
    cams: [Camera3; 2],
    cam_init: bool,
    /// The heading each chase camera follows: held while its machine is in
    /// the air, on its back or venting.
    cam_yaw: [f32; 2],
    split: bool,
    bout_len: f32,
    stats: bool,
    stats_clock: f32,
    card_shot: bool,
    /// `shot=slam` (desktop captures): the first machine loops its weapon
    /// on the title, seen from the side (`view=side`) or the chase camera
    /// (`view=chase`).
    slam_view: Option<u8>,
    // The bouts' time: hit-stop, slow motion, the punch-in.
    freeze: f32,
    slowmo: f32,
    slow_cool: f32,
    punch: Option<(usize, f32)>,
    /// The bell's headline, waiting for the wide shot (seconds, each
    /// half's own line under it).
    bell_line: Option<(f32, &'static str, [String; 2])>,
    /// Each machine's play at the last bell (this bout's praise is what
    /// it did since).
    bell_stats: [arena::Stats; arena::MAX_ROBOTS],
    // Sound: motor and whine grains, spaced cheers.
    motor_t: [f32; arena::MAX_ROBOTS],
    whine_t: [f32; arena::MAX_ROBOTS],
    gaps: [f32; 6],
    music: Option<Music>,
    final_music: bool,
    talk: Talk,
    /// The one spoken cheer of a bout has been used.
    cheered: bool,
    // 2D
    ui: Labels,
    screen: Vec<Node>,
    bars: Vec<Bar>,
    hud_clock: Option<(Node, u32)>,
    hud_bout: Option<Node>,
    countdown: Vec<(Node, u32)>,
    cues: [Cues; 2],
    cards: Vec<(usize, Card, Label, Helper)>,
    cover: Vec<Node>,
    stamp: Option<([Node; 3], Vec<MeshId>)>,
    played: f32,
}

fn robot_name(r: &Robot) -> &'static str {
    match r.slot {
        Some(s) => player_name(s),
        None if !r.name.is_empty() => r.name,
        None => FOES[0].name,
    }
}

/// The bell's headline: a shared one, always. Co-op: the team powered the
/// computer's machine down ("Together!", solo "Powered down!", and for
/// the boss "Big Iron is down!"); otherwise (versus, or the bell came
/// first) "What a bout!".
fn bell_headline(w: Winner, coop: bool, players: usize, boss: bool) -> &'static str {
    match w {
        Winner::Cleared if coop && boss => "Big Iron is down!",
        Winner::Cleared if coop && players >= 2 => "Together!",
        Winner::Cleared if coop => "Powered down!",
        _ => "What a bout!",
    }
}

/// A driver's praise for one bout, from what they did in it (positive,
/// never a count of what went wrong, never against the other driver).
fn bout_praise(name: &str, d: arena::Stats) -> String {
    let n = |k: u32, one: &str, many: &str| {
        if k == 1 {
            one.to_string()
        } else {
            format!("{k} {many}")
        }
    };
    if d.tags > 0 {
        format!("{name}: {}!", n(d.tags, "a tag-team hit", "tag-team hits"))
    } else if d.launches > 0 {
        format!("{name}: {}!", n(d.launches, "a huge flip", "huge flips"))
    } else if d.rejoins > 0 {
        format!("{name}: back in the fight!")
    } else if d.blocks >= 2 {
        format!("{name}: {} great blocks!", d.blocks)
    } else if d.hits > 0 {
        format!("{name}: {}!", n(d.hits, "a big hit", "big hits"))
    } else if d.blocks == 1 {
        format!("{name}: a great block!")
    } else {
        format!("{name}: great driving!")
    }
}

/// Co-op with two: the team's tag teams this bout, one shared line.
fn team_praise(tags: u32) -> String {
    if tags == 1 {
        "A tag-team hit together!".to_string()
    } else {
        format!("{tags} tag-team hits together!")
    }
}

fn bout_title(n: usize) -> &'static str {
    match n {
        0 => "Bout one!",
        1 => "Bout two!",
        _ => "Final bout!",
    }
}

fn tool_file(t: Tool) -> &'static str {
    match t {
        Tool::Hammer => "hammer",
        Tool::Drum => "drum",
        Tool::Flipper => "flipper",
        Tool::Wedge => "rammer",
        Tool::Claw => "grabber",
    }
}

/// A machine from its card's id.
fn tool_from_id(id: &str) -> Option<Tool> {
    Tool::PICKS.iter().copied().find(|&t| tool_file(t) == id)
}

/// The Play Card (docs/SETUP.md in DadTainment): with two players
/// seated, how they play (Versus or Team up, side by side); then each
/// player's own machine (five, picked with their own body in their own
/// half), that hold being their ready. The paint is automatic.
fn play_card(tool: Tool) -> PlayCard {
    let [how, machine] = card_steps(tool);
    PlayCard::new("Drive a machine with your whole body!")
        .title(&[("STEEL", cream()), ("SHOWDOWN", amber())])
        .start_line("Into the pit, driver!", "Into the pit, drivers!")
        // (Two players already stand beside their machines on the title:
        // the card draws only the hand rings, not a second figure.)
        .ghosts(false)
        .step(how)
        .step(machine)
}

/// The card's two steps, in order (the machine opens on `tool`).
fn card_steps(tool: Tool) -> [Step; 2] {
    let mut how = Step::group(mode::KEY, mode::QUESTION);
    for (m, label, line) in mode::OPTIONS {
        how = how.option(Opt::new(m.id(), label).blurb(line));
    }
    let mut machine = Step::per_player(MACHINE, "Which machine?");
    for t in Tool::PICKS {
        machine = machine.option(
            Opt::new(tool_file(t), &t.name().to_uppercase())
                .image(&format!("cards/{}.jpg", tool_file(t))),
        );
    }
    [
        how.default_id(mode::DEFAULT.id()).when_seated(mode::asked),
        machine.default_id(tool_file(tool)),
    ]
}

fn weapon_hint(t: Tool) -> Hint {
    match t {
        Tool::Drum => Hint::Wide,
        Tool::Flipper => Hint::Scoop,
        Tool::Hammer => Hint::Slam,
        Tool::Wedge => Hint::March,
        Tool::Claw => Hint::Hug,
    }
}

fn wrap(a: f32) -> f32 {
    arena::wrap(a)
}

/// The chase camera for machine `me`: low over
/// its shoulder, a little to its right, aimed between it and the other
/// machine. `heading` is the held heading (not the machine's own while it
/// tumbles). Launches raise and pull the camera back (more when your own
/// machine is thrown or tipped). It always keeps **your own machine** in
/// the lower part of the view: if the usual framing would lose it (a narrow
/// split half, the other machine thrown across), it leans toward your
/// machine, pulls back and rises until it sits well inside. The camera
/// stays inside the walls. `punch` (0..1) swings out to the side of the
/// throw for the slow-motion launch, framing the flying machine.
/// A machine's bounding box corners in the world (metres), as drawn: its
/// yaw, its tumble about the pivot, its height in the air.
fn box_corners(r: &Robot) -> [Vec3; 8] {
    let base = world::v2(r.pos, r.lift * WORLD);
    let yaw = Quat::from_rotation_y(std::f32::consts::PI - r.yaw);
    let tilt = Quat::from_rotation_x(r.roll);
    let pivot = Vec3::new(0.0, 0.15, 0.0);
    let mut out = [Vec3::ZERO; 8];
    for (k, o) in out.iter_mut().enumerate() {
        let local = Vec3::new(
            if k & 1 == 0 { -0.45 } else { 0.45 },
            if k & 2 == 0 { 0.0 } else { 0.45 },
            if k & 4 == 0 { -0.6 } else { 0.6 },
        );
        *o = base + yaw * (pivot + tilt * (local - pivot)) * r.size;
    }
    out
}

/// A machine's box on screen (min, max), clipped to the view; `None`
/// when any corner is behind the camera.
fn screen_box(cam: &Camera3, r: &Robot, field: Vec2) -> Option<(Vec2, Vec2)> {
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for c in box_corners(r) {
        let p = cam.project(c, field)?;
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let h = field * 0.5;
    Some((lo.clamp(-h, h), hi.clamp(-h, h)))
}

/// How much of a machine's box on screen is inside the view (0..1): under
/// about 0.7, only a corner or an edge of it shows.
fn on_screen(cam: &Camera3, r: &Robot, field: Vec2) -> f32 {
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for c in box_corners(r) {
        let Some(p) = cam.project(c, field) else {
            return 0.0;
        };
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let full = (hi - lo).max(Vec2::splat(1.0));
    let h = field * 0.5;
    let seen = (hi.min(h) - lo.max(-h)).max(Vec2::ZERO);
    seen.x * seen.y / (full.x * full.y)
}

/// Whether a machine's whole box sits within `k` of the view (0..1 of its
/// width and height about the middle): the split camera keeps it within 0.92 of a
/// split half, never cramped against the edge.
fn within(cam: &Camera3, r: &Robot, field: Vec2, k: f32) -> bool {
    let h = field * 0.5 * k;
    box_corners(r).into_iter().all(|c| {
        cam.project(c, field)
            .is_some_and(|p| p.x.abs() <= h.x && p.y.abs() <= h.y)
    })
}

/// How much of machine `me`'s box on screen the other machine's box
/// covers (0..1), when the other machine is nearer the camera.
fn cover(cam: &Camera3, me: &Robot, foe: &Robot, field: Vec2) -> f32 {
    let Some((a0, a1)) = screen_box(cam, me, field) else {
        return 0.0;
    };
    let mine = (a1 - a0).max(Vec2::ZERO);
    let area = mine.x * mine.y;
    if area < 1.0 {
        return 0.0;
    }
    let mid = |r: &Robot| world::v2(r.pos, 0.2 + r.lift * WORLD);
    if cam.pos.distance(mid(foe)) > cam.pos.distance(mid(me)) {
        return 0.0;
    }
    let Some((b0, b1)) = screen_box(cam, foe, field) else {
        // Nearer and partly behind the lens: it fills the view if any of
        // it is on screen.
        let h = field * 0.5;
        let seen = box_corners(foe)
            .into_iter()
            .filter_map(|c| cam.project(c, field))
            .any(|p| p.x.abs() < h.x && p.y.abs() < h.y);
        return if seen { 1.0 } else { 0.0 };
    };
    let o = (a1.min(b1) - a0.max(b0)).max(Vec2::ZERO);
    o.x * o.y / area
}

/// How much the camera must look over the other machine (0..1): it is in
/// the air or tipped, within about 2 m of yours (in split, your flipper
/// can throw it up between your machine and the camera).
fn over_factor(me: &Robot, foe: &Robot) -> f32 {
    let gap = (foe.pos - me.pos).length() * WORLD;
    let near = (1.0 - (gap - 2.0) / 0.8).clamp(0.0, 1.0);
    let foe_tipped = if foe.upside.is_some() {
        1.0
    } else {
        wrap(foe.roll).sin().abs()
    };
    let up = (foe.lift * WORLD / 0.2).max(foe_tipped).min(1.0);
    near * up
}

/// Eases the drawn camera toward the wanted one (`rate` per second).
fn ease_cam(c: &mut Camera3, want: &Camera3, rdt: f32, rate: f32, init: bool) {
    let k = if init { 1.0 } else { 1.0 - (-rdt * rate).exp() };
    c.pos = c.pos.lerp(want.pos, k);
    c.rot = if init {
        want.rot
    } else {
        c.rot.slerp(want.rot, k.max(0.1))
    };
    c.fov_y_deg = want.fov_y_deg;
    c.near = 0.1;
    c.far = 200.0;
    c.layers = 1;
}

/// The bell's wide two-shot of both machines (a slow finish
/// orbit): high behind your side, drifting slowly round, pulled back until
/// both sit well inside the view. `t` is the time since the bell.
fn wide_cam(me: &Robot, foe: &Robot, heading: f32, split: bool, t: f32) -> Camera3 {
    let field = if split {
        Vec2::new(960.0, 1080.0)
    } else {
        Vec2::new(1920.0, 1080.0)
    };
    let fov = if split { 58.0 } else { 50.0 };
    let lim = (pit::PIT_HALF - 0.35) / WORLD;
    let mid = (me.pos + foe.pos) * 0.5;
    let a = heading + 0.35 + 0.05 * t;
    let gap = (foe.pos - me.pos).length();
    // From your side first; when the machines are far apart (opposite
    // corners), along the line between them (a split half is tall) or
    // across it (the full screen is wide), slowly drifting.
    let line = (foe.pos - me.pos).normalize_or(Vec2::Y);
    let drift = Vec2::from_angle(0.04 * t);
    let along = drift.rotate(line);
    let across = drift.rotate(Vec2::new(-line.y, line.x));
    let dirs = [
        Vec2::new(a.sin(), -a.cos()),
        if split { along } else { across },
        if split { across } else { along },
    ];
    let mut cam = Camera3::default();
    for dir in dirs {
        for step in 0..6 {
            let k = step as f32 / 5.0;
            let back = 4.0 + 0.5 * gap + 3.0 * k;
            let at = (mid - dir * back).clamp(Vec2::splat(-lim), Vec2::splat(lim));
            let pos = world::v2(at, (2.0 + 0.4 * gap * WORLD + 1.5 * k).min(6.0));
            let look = world::v2(mid, 0.2);
            cam = Camera3 {
                pos,
                rot: look_rotation(look - pos, Vec3::Y),
                fov_y_deg: fov,
                near: 0.1,
                far: 200.0,
                layers: 1,
            };
            let inside = |r: &Robot| {
                cam.project(world::v2(r.pos, 0.2 + r.lift * WORLD), field)
                    .is_some_and(|p| p.x.abs() < field.x * 0.36 && p.y.abs() < field.y * 0.36)
            };
            if inside(me) && inside(foe) {
                return cam;
            }
        }
    }
    // Far apart in opposite corners: straight down from high over the
    // middle, the line between them up the screen.
    let pos = world::v2(mid, 7.0);
    let look = world::v2(mid + line * 0.02, 0.0);
    Camera3 {
        pos,
        rot: look_rotation(look - pos, Vec3::Y),
        fov_y_deg: fov + 6.0,
        near: 0.1,
        far: 200.0,
        layers: 1,
    }
}

/// How fast the chase camera eases (per second): quicker while it must
/// look over the other machine, so the drawn camera keeps up.
fn chase_rate(over: f32) -> f32 {
    3.5 + 6.0 * over
}

/// The chase rate for the camera as drawn: in split, quicker while your
/// machine sits outside the middle 92% of the half (otherwise the drawn
/// camera lags the framing and leaves it cramped against the edge).
fn follow_rate(drawn: &Camera3, me: &Robot, over: f32, split: bool) -> f32 {
    let cramped = split && !within(drawn, me, Vec2::new(960.0, 1080.0), 0.92);
    chase_rate(over) + if cramped { 4.0 } else { 0.0 }
}

#[cfg(test)]
fn chase_cam(me: &Robot, foe: &Robot, heading: f32, split: bool, punch: f32) -> Camera3 {
    chase_cam_with(me, foe, None, heading, split, punch)
}

/// The chase camera, minding a teammate too (co-op): it swings to the side
/// away from them, and a framing they would hide is scored like one the
/// other machine hides.
fn chase_cam_with(
    me: &Robot,
    foe: &Robot,
    mate: Option<&Robot>,
    heading: f32,
    split: bool,
    punch: f32,
) -> Camera3 {
    let field = if split {
        Vec2::new(960.0, 1080.0)
    } else {
        Vec2::new(1920.0, 1080.0)
    };
    let fov = if split { 56.0 } else { 50.0 };
    let fwd = Vec2::new(heading.sin(), -heading.cos());
    let to_foe = (foe.pos - me.pos).normalize_or(fwd);
    let tipped = if me.upside.is_some() {
        0.8
    } else {
        (wrap(me.roll).sin().abs() * 0.8).min(0.8)
    };
    let mine = (me.lift.min(2.0) / 2.0).max(tipped);
    let foe_tipped = if foe.upside.is_some() {
        0.6
    } else {
        (wrap(foe.roll).sin().abs() * 0.6).min(0.6)
    };
    let air = (me.lift.max(foe.lift).min(2.0) / 2.0).max(foe_tipped);
    let high = me.lift.max(foe.lift) * WORLD;
    let over = over_factor(me, foe);
    // Inside the walls (arena units).
    let lim = (pit::PIT_HALF - 0.35) / WORLD;
    let own = world::v2(me.pos, 0.15 + me.lift * WORLD);
    let mut cam = Camera3::default();
    // The best framing tried so far (framed first, then least covered).
    let mut best: Option<(f32, Camera3)> = None;
    // While the other machine is up over yours, try both sides: first the
    // one away from it (the usual right-hand side when it's dead behind or
    // ahead), so the camera doesn't hop between equal choices.
    let right = Vec2::new(-fwd.y, fwd.x);
    let mate_right =
        mate.is_some_and(|m| right.dot(m.pos - me.pos) > 0.3 && m.pos.distance(me.pos) < 6.0);
    let pref = if right.dot(foe.pos - me.pos) > 0.3 || (over <= 0.0 && mate_right) {
        -1.0
    } else {
        1.0
    };
    let both = [pref, -pref];
    let sides: &[f32] = if over > 0.0 || mate.is_some() {
        &both
    } else {
        &both[..1]
    };
    // (Up to 8 steps: the last two pull further back, for a machine that
    // would otherwise sit cramped against its half's edge.)
    'search: for step in 0..8 {
        let k = step as f32 / 5.0;
        for &sgn in sides {
            let view = (fwd * 0.65 + to_foe * 0.35 * (1.0 - k)).normalize_or(fwd);
            let side = Vec2::new(-view.y, view.x) * sgn;
            let back = 3.2 + 1.0 * air + 2.0 * mine + 1.4 * k;
            let swing =
                (1.45 + 0.8 * mine + (1.3 + 1.2 * k) * over) * (1.0 - 0.5 * k * (1.0 - over));
            let behind =
                (me.pos - view * back + side * swing).clamp(Vec2::splat(-lim), Vec2::splat(lim));
            // Over the thrown machine: from about 2.2 m, rising if it must,
            // looking down at yours.
            let base_h = 1.25 + 0.6 * air + 1.1 * mine + 0.6 * k;
            let h = base_h + (2.2 + 1.2 * k - base_h).max(0.0) * over;
            let pos = world::v2(behind, h);
            let look = world::v2(
                me.pos.lerp(foe.pos, 0.55 * (1.0 - k) * (1.0 - 0.8 * over)),
                0.2 + 0.45 * high * (1.0 - 0.5 * k) * (1.0 - 0.6 * over),
            );
            cam = Camera3 {
                pos,
                rot: look_rotation(look - pos, Vec3::Y),
                fov_y_deg: fov,
                near: 0.1,
                far: 200.0,
                layers: 1,
            };
            // Framed: its middle in the lower part of the view and the
            // machine whole in view (not only a corner at the edge).
            let whole = on_screen(&cam, me, field);
            // (Wanted within 86%, so the eased camera stays within 92%.)
            let roomy = !split || within(&cam, me, field, 0.86);
            let framed = whole > 0.75
                && roomy
                && cam.project(own, field).is_some_and(|p| {
                    p.x.abs() < field.x * 0.36 && p.y < field.y * 0.18 && p.y > -field.y * 0.44
                });
            let hidden =
                cover(&cam, me, foe, field).max(mate.map_or(0.0, |m| cover(&cam, me, m, field)));
            if framed && hidden < if over > 0.0 { 0.15 } else { 0.3 } {
                best = None;
                break 'search;
            }
            let score = if framed { 0.0 } else { 1.0 - 0.5 * whole }
                + hidden
                + if sgn == pref { 0.0 } else { 0.2 }
                + if roomy { 0.0 } else { 0.4 };
            if best.as_ref().is_none_or(|(s, _)| score < *s) {
                best = Some((score, cam));
            }
        }
    }
    if let Some((_, c)) = best {
        cam = c;
    }
    if punch > 0.0 {
        // Out to the side of the throw, at the height of the flight, aimed
        // at the flying machine (your own at the edge of the frame). The
        // thrown machine can end up right in
        // front of your own: so the side away from the camera's is tried
        // too, then less of the punch-in, and the first that keeps your
        // machine on screen and uncovered wins.
        let d = (foe.pos - me.pos).normalize_or(fwd);
        let mut perp = Vec2::new(-d.y, d.x);
        let cam_side = Vec2::new(cam.pos.x, cam.pos.z) / WORLD - me.pos;
        if perp.dot(cam_side) < 0.0 {
            perp = -perp;
        }
        let mid = me.pos.lerp(foe.pos, 0.6);
        let at = world::v2(foe.pos, 0.2 + 0.85 * foe.lift * WORLD);
        let base = cam;
        let punched = |side: Vec2, k: f32| {
            let close = world::v2(
                (mid + side * 2.6 - d * 0.4).clamp(Vec2::splat(-lim), Vec2::splat(lim)),
                0.8 + 0.4 * foe.lift * WORLD,
            );
            let mut c = base;
            c.pos = base.pos.lerp(close, k);
            let look = (base.pos + base.rot * Vec3::NEG_Z * 3.0).lerp(at, k);
            c.rot = look_rotation(look - c.pos, Vec3::Y);
            c.fov_y_deg = fov - 6.0 * k;
            c
        };
        // Your machine whole in view (not only a corner at the edge), and
        // not behind the thrown one.
        let clear = |c: &Camera3| {
            screen_box(c, me, field).is_some_and(|(lo, hi)| {
                let m = (lo + hi) * 0.5;
                m.x.abs() < field.x * 0.36
                    && m.y.abs() < field.y * 0.38
                    && (hi - lo).x > 4.0
                    && (hi - lo).y > 4.0
            }) && on_screen(c, me, field) > 0.85
                && cover(c, me, foe, field) < 0.4
        };
        cam = [perp, -perp]
            .iter()
            .flat_map(|&side| [(side, 1.0), (side, 0.6), (side, 0.3)])
            .map(|(side, s)| punched(side, punch * s))
            .find(clear)
            .unwrap_or(base);
    }
    cam
}

impl Showdown {
    fn label(
        &mut self,
        ctx: &mut Ctx,
        text: &str,
        size: f32,
        color: Color,
        weight: Weight,
        pos: Vec2,
    ) -> Node {
        let n = self
            .ui
            .spawn(ctx, text, size, color, weight, None, Tf::at_v(pos, z::HUD));
        self.screen.push(n);
        n
    }

    // ---- cues -----------------------------------------------------------

    /// The half a robot's words go in (solo: the one screen).
    fn half_of(&self, robot: usize) -> usize {
        if self.split { robot } else { 0 }
    }

    fn cue_x(&self, ctx: &Ctx, half: usize) -> f32 {
        if self.split {
            (half as f32 - 0.5) * ctx.field().x * 0.5
        } else {
            0.0
        }
    }

    /// Queues a line in a half; cheers that can't show soon are dropped.
    fn cue(
        &mut self,
        half: usize,
        text: &str,
        color: Color,
        size: f32,
        life: f32,
        sub: Option<String>,
    ) {
        let q = &mut self.cues[half].queue;
        if q.len() >= 2 {
            q.retain(|c| c.sub.is_some());
        }
        q.push(CueLine {
            text: text.to_string(),
            color,
            size,
            life,
            sub,
        });
    }

    fn update_cues(&mut self, ctx: &mut Ctx) {
        let dt = real_dt(ctx);
        let top = ctx.field().y * 0.5;
        for h in 0..2 {
            let x = self.cue_x(ctx, h);
            if let Some((node, sub, age, life)) = self.cues[h].showing.as_mut() {
                *age += dt;
                let (n, s, a, l) = (*node, *sub, *age, *life);
                if a > l {
                    self.ui.kill(ctx, n);
                    if let Some(s) = s {
                        self.ui.kill(ctx, s);
                    }
                    self.cues[h].showing = None;
                } else {
                    let k = if a < 0.12 {
                        0.7 + 0.4 * a / 0.12
                    } else if a < 0.24 {
                        1.1 - 0.1 * (a - 0.12) / 0.12
                    } else if a > l - 0.2 {
                        ((l - a) / 0.2).max(0.05)
                    } else {
                        1.0
                    };
                    ctx.set_transform(n, Tf::at(x, top - 210.0, z::OVERLAY).scaled(k));
                    // The small line under it goes as the headline starts
                    // to shrink away, never left on its own.
                    if let Some(s) = s {
                        ctx.set_visible(s, a <= l - 0.2);
                    }
                }
            }
            if self.cues[h].showing.is_none() && !self.cues[h].queue.is_empty() {
                let c = self.cues[h].queue.remove(0);
                let n = self.ui.spawn(
                    ctx,
                    &c.text,
                    c.size,
                    c.color,
                    Weight::Bold,
                    None,
                    Tf::at(x, top - 210.0, z::OVERLAY).scaled(0.7),
                );
                let s = c.sub.as_ref().map(|t| {
                    self.ui.spawn(
                        ctx,
                        t,
                        30.0,
                        muted(),
                        Weight::Medium,
                        None,
                        Tf::at(x, top - 210.0 - c.size * 0.8, z::OVERLAY),
                    )
                });
                self.cues[h].showing = Some((n, s, 0.0, c.life));
            }
        }
    }

    /// A line that must show now (Big Iron open, its second wind): it
    /// replaces whatever the half shows or has waiting.
    fn cue_now(
        &mut self,
        ctx: &mut Ctx,
        half: usize,
        text: &str,
        color: Color,
        size: f32,
        life: f32,
        sub: Option<String>,
    ) {
        self.cues[half].queue.clear();
        if let Some((n, s, _, _)) = self.cues[half].showing.take() {
            self.ui.kill(ctx, n);
            if let Some(s) = s {
                self.ui.kill(ctx, s);
            }
        }
        self.cue(half, text, color, size, life, sub);
    }

    fn clear_cues(&mut self, ctx: &mut Ctx) {
        for h in 0..2 {
            self.cues[h].queue.clear();
            if let Some((n, s, _, _)) = self.cues[h].showing.take() {
                self.ui.kill(ctx, n);
                if let Some(s) = s {
                    self.ui.kill(ctx, s);
                }
            }
        }
    }

    // ---- speech ----------------------------------------------------------

    fn say(&mut self, ctx: &mut Ctx, text: &str, bright: bool, w: TalkWeight) {
        let l = self
            .talk
            .offer(self.real_clock, Some(Line::new(text, bright, w)));
        if let Some(l) = l {
            ctx.say(
                &l.text,
                if l.bright {
                    Voice::Bright
                } else {
                    Voice::Guide
                },
            );
        }
    }

    fn talk_tick(&mut self, ctx: &mut Ctx) {
        if let Some(l) = self.talk.offer(self.real_clock, None) {
            ctx.say(
                &l.text,
                if l.bright {
                    Voice::Bright
                } else {
                    Voice::Guide
                },
            );
        }
    }

    // ---- screens -----------------------------------------------------------

    fn clear_screen(&mut self, ctx: &mut Ctx) {
        let nodes: Vec<Node> = self.screen.drain(..).collect();
        for n in nodes {
            self.ui.kill(ctx, n);
        }
        self.clear_cues(ctx);
        for b in self.bars.drain(..) {
            ctx.despawn(b.fill);
        }
        if let Some((n, _)) = self.hud_clock.take() {
            self.ui.kill(ctx, n);
        }
        if let Some(n) = self.hud_bout.take() {
            self.ui.kill(ctx, n);
        }
        let cd: Vec<(Node, u32)> = self.countdown.drain(..).collect();
        for (n, _) in cd {
            self.ui.kill(ctx, n);
        }
        for (_, c, t, _) in self.cards.drain(..) {
            c.despawn(ctx, t);
        }
        self.split = false;
    }

    /// (The back choice and the seats follow the Play Card.)
    fn go(&mut self, ctx: &mut Ctx, next: State) {
        self.clear_screen(ctx);
        self.state = next;
        self.clock = 0.0;
        TSCALE.store(1.0f32.to_bits(), Ordering::Relaxed);
        // The drivers' faces lit from the front where they stand beside
        // their machines (the title and the finish); not in the bouts.
        let fill = matches!(next, State::Title | State::Results) && !self.card_shot;
        if let Some(w) = self.world.as_mut() {
            w.face_fill(ctx, fill);
        }
        match next {
            State::NoEngine => self.enter_no_engine(ctx),
            State::Title => self.enter_title(ctx),
            State::Bouts => self.enter_bouts(ctx),
            State::Results => self.enter_results(ctx),
        }
    }

    // ---- who plays -------------------------------------------------------

    fn seated(ctx: &Ctx) -> Vec<usize> {
        let mut s: Vec<usize> = ctx
            .players()
            .map(|b| b.slot)
            .filter(|&s| s < MAX_PLAYERS)
            .collect();
        s.sort_unstable();
        s
    }

    /// The players' machines for these seats (nobody seated: Red's, for the
    /// title). Two players never wear the same paint: the second one's
    /// changes.
    fn players_lineup(&self) -> Vec<Robot> {
        let mine = |s: usize| {
            let (t, p) = self.picks[s];
            Robot::new(Some(s), t, p)
        };
        match self.slots.as_slice() {
            [a, b, ..] => {
                let first = mine(*a);
                let mut second = mine(*b);
                if second.paint == first.paint {
                    second.paint = (first.paint + 2) % bots::PAINTS.len();
                }
                vec![first, second]
            }
            [a] => vec![mine(*a)],
            [] => vec![mine(0)],
        }
    }

    /// The mode these seats play: the choice with two players, Team up
    /// solo.
    fn playing(&self) -> Mode {
        mode::effective(self.mode, self.slots.len())
    }

    /// A new match for these seats in the mode they play.
    fn new_match(&self) -> Match {
        let players = self.players_lineup();
        let mut m = if self.playing() == Mode::Team || players.len() < 2 {
            Match::coop(players, self.coach.skill)
        } else {
            Match::new(players)
        };
        m.bout.length = self.bout_len;
        m
    }

    fn coop(&self) -> bool {
        self.m.plan.is_some()
    }

    /// The computer's machine in the bout (co-op), if any.
    fn ai_index(&self) -> Option<usize> {
        self.m.bout.robots.iter().position(|r| r.slot.is_none())
    }

    /// A fresh driver for the computer's machine in this bout.
    fn reset_brain(&mut self) {
        self.brain = coop::brain(self.m.bout_no, self.coach.skill, 7 + self.m.bout_no as u64);
    }

    fn reseat(&mut self, ctx: &mut Ctx) {
        let now = Self::seated(ctx);
        if now == self.slots {
            return;
        }
        let joined: Vec<usize> = now
            .iter()
            .copied()
            .filter(|s| !self.slots.contains(s))
            .collect();
        self.slots = now;
        for s in joined {
            self.readers[s] = Reader::default();
        }
        match self.state {
            State::Title => {
                let c = self.clock;
                self.go(ctx, State::Title);
                self.clock = c;
            }
            State::Bouts => {
                let players = self.players_lineup();
                let versus_alone = !self.coop() && players.len() < 2;
                if versus_alone {
                    // Versus with one driver left: they team up against
                    // the computer from a fresh bout one.
                    self.m = self.new_match();
                    self.cheer = [None; arena::MAX_ROBOTS];
                    self.bell_stats = Default::default();
                    self.reset_brain();
                    self.apply_looks(ctx);
                    self.calibrate(ctx);
                    self.rebuild_hud(ctx);
                    self.enter_countdown(ctx);
                } else if matches!(self.m.phase, Phase::Countdown | Phase::Fight) {
                    // (Co-op: a newcomer joins the team.)
                    self.m.restart_bout(players);
                    self.cheer = [None; arena::MAX_ROBOTS];
                    self.apply_looks(ctx);
                    self.calibrate(ctx);
                    self.reset_brain();
                    self.rebuild_hud(ctx);
                    self.enter_countdown(ctx);
                    self.cue(0, "Let's start that bout again!", cream(), 56.0, 2.2, None);
                } else {
                    self.m.restart_bout(players);
                    self.apply_looks(ctx);
                }
            }
            _ => {}
        }
        self.place_avatars(ctx);
    }

    fn calibrate(&mut self, ctx: &mut Ctx) {
        for &s in &self.slots {
            if let Some(b) = ctx.player(s) {
                self.readers[s].calibrate(&b);
            }
        }
    }

    fn apply_looks(&mut self, ctx: &mut Ctx) {
        let robots = self.m.bout.robots.clone();
        // The title shows only the players' machines (solo: Red's).
        let title = self.state == State::Title;
        let two = self.slots.len() >= 2;
        if let Some(w) = self.world.as_mut() {
            for (i, r) in robots.iter().enumerate().take(w.capacity()) {
                let shown = !title || (r.slot.is_some() && (i == 0 || two));
                w.look(ctx, i, r.paint, r.slot, r.tool, shown);
            }
            for i in robots.len()..w.capacity() {
                w.hide(ctx, i);
            }
        }
    }

    /// The drivers: beside their machines on the title and the finish, or
    /// on their platforms behind the glass during a bout (dark figures with
    /// a team-colour edge).
    fn place_avatars(&mut self, ctx: &mut Ctx) {
        let front = !matches!(self.state, State::Bouts);
        let a = if front {
            Avatar3d {
                style: op::AV3_PLAIN,
                view: op::AV3_FRONT,
                alpha: 1.0,
                rim: 0.25,
                outline: 0.006,
                flags: op::AV3F_CONTACT | op::AV3F_REALISTIC,
                ..Avatar3d::default()
            }
        } else {
            Avatar3d {
                style: op::AV3_PLAIN,
                view: op::AV3_BEHIND,
                alpha: 1.0,
                rim: 0.15,
                outline: 0.0,
                flags: op::AV3F_CONTACT | op::AV3F_REALISTIC,
                ..Avatar3d::default()
            }
        };
        ctx.avatar3d(None, &a);
    }

    // ---- the title ---------------------------------------------------------

    fn enter_no_engine(&mut self, ctx: &mut Ctx) {
        ctx.seats(op::SEATS_HIDDEN);
        self.label(
            ctx,
            "STEEL SHOWDOWN",
            120.0,
            amber(),
            Weight::Bold,
            Vec2::new(0.0, 200.0),
        );
        self.label(
            ctx,
            "This game needs the newest DadTainment.",
            50.0,
            cream(),
            Weight::Medium,
            Vec2::new(0.0, 20.0),
        );
        self.label(
            ctx,
            "Please update the app, then come back and drive!",
            40.0,
            cream(),
            Weight::Medium,
            Vec2::new(0.0, -50.0),
        );
    }

    /// Behind the Play Card (and the core's count-in): the players'
    /// machines on show, as picked on the card. The card draws the title,
    /// the choices, the ready check and the seats.
    fn enter_title(&mut self, ctx: &mut Ctx) {
        ctx.seat_limit(MAX_PLAYERS);
        ctx.pause_gesture(true);
        if let Some(w) = self.world.as_mut() {
            w.set_look(ctx, pit::PIT_LIGHTS);
        }
        self.slots = Self::seated(ctx);
        self.read_card();
        self.m = self.new_match();
        self.cheer = [None; arena::MAX_ROBOTS];
        self.cam_init = false;
        if let Some(w) = self.world.as_mut() {
            w.reset();
        }
        self.apply_looks(ctx);
        self.place_avatars(ctx);
    }

    /// The card's answers: the two players' mode (unless `mode=` pins it)
    /// and each seat's machine (its answer, or the card's default).
    fn read_card(&mut self) {
        if let Some(m) = self
            .mode_pin
            .or_else(|| self.card.answer(mode::KEY).and_then(Mode::from_id))
        {
            self.mode = m;
        }
        for s in 0..MAX_PLAYERS {
            if let Some(t) = self.card.seat_answer(MACHINE, s).and_then(tool_from_id) {
                self.picks[s].0 = t;
            }
        }
    }

    /// A machine picked on the card: shown at once on the turntable.
    fn preview(&mut self, ctx: &mut Ctx) {
        if self.state != State::Title {
            return;
        }
        let robots = self.players_lineup();
        for (i, r) in robots.iter().enumerate() {
            if let Some(b) = self.m.bout.robots.get_mut(i) {
                b.tool = r.tool;
                b.paint = r.paint;
            }
        }
        self.apply_looks(ctx);
    }

    fn title(&mut self, ctx: &mut Ctx) {
        let dt = dt(ctx);
        // The machines on show turn slowly, as on a turntable.
        let two = self.slots.len() >= 2;
        let spin = self.clock * 0.35;
        for (i, r) in self.m.bout.robots.iter_mut().enumerate() {
            // (The pick cards' pictures: three-quarters front, still.)
            r.yaw = if self.card_shot {
                2.42
            } else {
                std::f32::consts::PI + 0.6 + spin
            };
            r.pos = match (two, i) {
                (true, 0) => Vec2::new(-1.6, 0.0),
                (true, 1) => Vec2::new(1.6, 0.0),
                (false, 0) => Vec2::ZERO,
                // (The computer's machine waits off stage.)
                _ => Vec2::new(30.0, 0.0),
            };
        }
        let mut ev = Vec::new();
        self.m.bout.idle(dt, &mut ev);
        if self.slam_view.is_some() {
            // The capture loop (3 s): wind up 1.2 s, the weapon's move, rest.
            let r = &mut self.m.bout.robots[0];
            r.yaw = 0.0;
            r.pos = Vec2::ZERO;
            let t = self.clock % 3.0;
            let w = r.tool.weapon();
            r.raise = if t < 1.2 { t / 1.2 } else { 0.0 };
            r.act = (t >= 1.2 && t < 1.2 + w.anim).then(|| Act::Weapon {
                kind: r.tool.weapon_move(),
                t: t - 1.2,
                power: 1.0,
            });
        }
    }

    // ---- the bouts -----------------------------------------------------------

    /// After the card's start (the core's count-in has run, with the start
    /// line): bout one begins at once, with no countdown of its own.
    fn enter_bouts(&mut self, ctx: &mut Ctx) {
        self.bell_line = None;
        self.bell_stats = Default::default();
        if let Some(w) = self.world.as_mut() {
            w.set_look(ctx, pit::PIT_LIGHTS);
        }
        self.m = self.new_match();
        self.reset_brain();
        self.cheer = [None; arena::MAX_ROBOTS];
        self.tag_said = false;
        self.open_calls = 0;
        self.cam_init = false;
        self.slow_cool = 0.0;
        for s in 0..MAX_PLAYERS {
            self.bots[s] = Brain::new(0.75, 11 + s as u64);
        }
        if let Some(w) = self.world.as_mut() {
            w.reset();
        }
        self.apply_looks(ctx);
        self.place_avatars(ctx);
        self.rebuild_hud(ctx);
        self.first_bout(ctx);
    }

    /// Bout one straight into the fight: the bell and GO! (with, co-op,
    /// who the team meets under it). Later bouts keep their countdown
    /// after the repairs.
    fn first_bout(&mut self, ctx: &mut Ctx) {
        self.clear_cues(ctx);
        self.talk.new_bout();
        self.open_calls = 0;
        self.cheered = false;
        self.calibrate(ctx);
        self.m.phase = Phase::Fight;
        self.m.t = 0.0;
        self.on_phase(ctx, Phase::Fight);
        if self.coop() {
            let sub = format!("MEET {}", coop::intro(self.m.bout_no).to_uppercase());
            self.clear_cues(ctx);
            for h in 0..(if self.split { 2 } else { 1 }) {
                self.cue(h, "GO!", amber(), 120.0, 1.6, Some(sub.clone()));
            }
        }
    }

    fn split_wanted(&self, ctx: &Ctx) -> bool {
        self.state == State::Bouts && self.m.bout.players().len() >= 2 && ctx.split3d_available()
    }

    /// The HUD for a bout: one cluster at the top centre (clear of the
    /// core's chip in the corner), each player's driver card, the divider
    /// if split.
    fn rebuild_hud(&mut self, ctx: &mut Ctx) {
        let nodes: Vec<Node> = self.screen.drain(..).collect();
        for n in nodes {
            self.ui.kill(ctx, n);
        }
        for b in self.bars.drain(..) {
            ctx.despawn(b.fill);
        }
        if let Some((n, _)) = self.hud_clock.take() {
            self.ui.kill(ctx, n);
        }
        if let Some(n) = self.hud_bout.take() {
            self.ui.kill(ctx, n);
        }
        for (_, c, t, _) in self.cards.drain(..) {
            c.despawn(ctx, t);
        }
        let was = self.split;
        self.split = self.split_wanted(ctx);
        if self.split && !was {
            self.cam_init = false;
        }
        let half = ctx.field() * 0.5;
        let robots = self.m.bout.robots.clone();
        let top = half.y - 58.0;
        let w = 400.0;
        for (i, r) in robots.iter().enumerate() {
            // Red on the left, the other driver (or the computer, solo) on
            // the right; co-op with two, the computer's machine centred
            // under the clock.
            let centre = i >= 2;
            let right = i == 1;
            let w = if centre { 440.0 } else { w };
            let top = if centre { top - 86.0 } else { top };
            let x0 = if centre {
                -w * 0.5
            } else if right {
                86.0
            } else {
                -86.0 - w
            };
            let tc = team(r.slot);
            let mut frame = Shape::new();
            frame.rounded_rect(
                Vec2::new(x0 + w * 0.5, top),
                Vec2::new(w, 74.0),
                4.0,
                plate_color(),
                plate_color(),
            );
            let tick = if right { x0 + w - 5.0 } else { x0 + 5.0 };
            frame.rounded_rect(Vec2::new(tick, top), Vec2::new(4.0, 64.0), 1.0, tc, tc);
            let track = Color::srgba(1.0, 1.0, 1.0, 0.1);
            frame.rounded_rect(
                Vec2::new(x0 + w * 0.5, top - 20.0),
                Vec2::new(w - 40.0, 8.0),
                2.0,
                track,
                track,
            );
            let mesh = ctx.mesh(&frame, false);
            let f = ctx.spawn_mesh(mesh, None, Tf::at(0.0, 0.0, z::HUD - 2.0));
            self.screen.push(f);
            let mut ticks = Shape::new();
            for k in 1..10 {
                let x = x0 + 20.0 + (w - 40.0) * k as f32 / 10.0;
                ticks.rounded_rect(
                    Vec2::new(x, top - 20.0),
                    Vec2::new(1.5, 8.0),
                    0.0,
                    Color::srgba(0.0, 0.0, 0.0, 0.4),
                    Color::srgba(0.0, 0.0, 0.0, 0.4),
                );
            }
            let tm = ctx.mesh(&ticks, false);
            let tn = ctx.spawn_mesh(tm, None, Tf::at(0.0, 0.0, z::HUD + 0.5));
            self.screen.push(tn);
            let mut fill = Shape::new();
            let off = if right { -0.5 } else { 0.5 };
            let fc = dadtainment_sdk::mix(tc, Color::WHITE, 0.12);
            fill.rounded_rect(Vec2::new(off, 0.0), Vec2::new(1.0, 8.0), 0.0, fc, fc);
            let fm = ctx.mesh(&fill, false);
            let width = w - 40.0;
            let bx0 = if right { x0 + w - 20.0 } else { x0 + 20.0 };
            let node = ctx.spawn_mesh(
                fm,
                None,
                Tf::at(bx0, top - 20.0, z::HUD).scaled_xy(Vec2::new(width, 1.0)),
            );
            let label = format!("{}   {}", robot_name(r), r.tool.name()).to_uppercase();
            let lw = text::measure(&label, 30.0, Weight::Medium);
            let cx = if centre {
                0.0
            } else if right {
                x0 + w - 22.0 - lw * 0.5
            } else {
                x0 + 22.0 + lw * 0.5
            };
            let name = self.ui.spawn(
                ctx,
                &label,
                30.0,
                team_light(r.slot),
                Weight::Medium,
                None,
                Tf::at(cx, top + 12.0, z::HUD),
            );
            self.screen.push(name);
            self.bars.push(Bar {
                fill: node,
                x0: bx0,
                y: top - 20.0,
                width,
                shown: r.power / arena::FULL,
            });
        }
        let mut cp = Shape::new();
        cp.rounded_rect(
            Vec2::new(0.0, top),
            Vec2::new(150.0, 74.0),
            4.0,
            plate_color(),
            plate_color(),
        );
        let cm = ctx.mesh(&cp, false);
        let cn = ctx.spawn_mesh(cm, None, Tf::at(0.0, 0.0, z::HUD - 2.0));
        self.screen.push(cn);
        let b = self.ui.spawn(
            ctx,
            bout_title(self.m.bout_no).trim_end_matches('!'),
            22.0,
            Color::srgba(0.8, 0.78, 0.74, 0.75),
            Weight::Medium,
            None,
            Tf::at(0.0, top - 22.0, z::HUD),
        );
        self.hud_bout = Some(b);
        let k = self.ui.spawn(
            ctx,
            " ",
            46.0,
            cream(),
            Weight::Bold,
            None,
            Tf::at(0.0, top + 10.0, z::HUD),
        );
        self.hud_clock = Some((k, u32::MAX));
        // Driver cards: one per player, at the bottom left of their half.
        for (i, r) in robots.iter().enumerate() {
            let Some(s) = r.slot else { continue };
            let hx = if self.split { (i as f32) * half.x } else { 0.0 };
            let centre = Vec2::new(
                -half.x + hx + card::SIZE.x * 0.5 + 30.0,
                -half.y + card::SIZE.y * 0.5 + 40.0,
            );
            let (c, t) = Card::spawn(
                ctx,
                centre,
                team(Some(s)),
                &format!("{}  \u{b7}  DRIVER", player_name(s).to_uppercase()),
            );
            self.cards.push((i, c, t, Helper::default()));
        }
        // The divider in split.
        if self.split {
            let field = ctx.field();
            let mut s = Shape::new();
            // (Co-op: it stops under the computer's centred power bar.)
            let gap = if robots.len() > 2 { 186.0 } else { 0.0 };
            let (h, cy) = (field.y + 40.0 - gap, -gap * 0.5);
            s.rounded_rect(
                Vec2::new(0.0, cy),
                Vec2::new(12.0, h),
                0.0,
                Color::srgb(0.06, 0.06, 0.065),
                Color::srgb(0.06, 0.06, 0.065),
            );
            s.rounded_rect(
                Vec2::new(-3.5, cy),
                Vec2::new(1.5, h),
                0.0,
                Color::srgba(0.75, 0.7, 0.6, 0.55),
                Color::srgba(0.75, 0.7, 0.6, 0.55),
            );
            let mesh = ctx.mesh(&s, false);
            let d = ctx.spawn_mesh(mesh, None, Tf::at(0.0, 0.0, z::HUD - 3.0));
            self.screen.push(d);
            if self.quality.split() {
                let t = *self.quality.tier();
                if let Some(w) = self.world.as_mut() {
                    w.apply_tier(ctx, &t);
                }
            }
        }
    }

    /// The countdown: the bout's title in the cue band (with, solo, who's
    /// in the other corner under it), and the digit below in each half,
    /// never on the seam.
    fn enter_countdown(&mut self, ctx: &mut Ctx) {
        let cd: Vec<(Node, u32)> = self.countdown.drain(..).collect();
        for (n, _) in cd {
            self.ui.kill(ctx, n);
        }
        self.clear_cues(ctx);
        let t = bout_title(self.m.bout_no);
        // Co-op: who the team meets this bout, under the title.
        let coop = self.coop();
        let sub = coop.then(|| format!("MEET {}", coop::intro(self.m.bout_no).to_uppercase()));
        for h in 0..(if self.split { 2 } else { 1 }) {
            self.cue(
                h,
                t,
                amber(),
                96.0,
                arena::COUNTDOWN_SECS - 0.4,
                sub.clone(),
            );
            let x = self.cue_x(ctx, h);
            let n = self.ui.spawn(
                ctx,
                " ",
                170.0,
                cream(),
                Weight::Bold,
                None,
                Tf::at(x, 0.0, z::OVERLAY),
            );
            self.countdown.push((n, 9));
        }
        self.talk.new_bout();
        self.open_calls = 0;
        // The boss's bout is announced by name.
        let spoken = if coop && self.m.bout.endless {
            "Here comes Big Iron!"
        } else {
            t
        };
        self.say(ctx, spoken, true, TalkWeight::Must);
        if let Some(n) = self.hud_bout {
            self.ui.set(ctx, n, t.trim_end_matches('!'));
        }
        self.cheered = false;
        self.calibrate(ctx);
    }

    fn intents(&mut self, ctx: &mut Ctx) -> Vec<arena::Intent> {
        let dt = dt(ctx);
        let auto = ctx.autoplay();
        let robots = self.m.bout.robots.clone();
        let mut out = vec![arena::Intent::default(); robots.len()];
        for i in 0..robots.len() {
            let (me, foe) = (&robots[i], &robots[self.m.bout.foe_of(i)]);
            out[i] = match me.slot {
                Some(s) => {
                    let body = ctx.player(s);
                    let read = self.readers[s].update(body.as_ref(), dt);
                    if auto {
                        self.bots[s].intent(me, foe, dt)
                    } else {
                        read
                    }
                }
                None => self.brain.intent(me, foe, dt),
            };
        }
        out
    }

    /// The bouts' time: a hit-stop's freeze, the slow-motion launch.
    fn time_scale(&mut self, ctx: &Ctx) {
        let rdt = real_dt(ctx);
        self.slow_cool -= rdt;
        let scale = if self.freeze > 0.0 {
            self.freeze -= rdt;
            0.0
        } else if self.slowmo > 0.0 {
            self.slowmo -= rdt;
            let into = SLOWMO_SECS - self.slowmo;
            // Ease into it and out of it.
            let e = (into / 0.15).min(self.slowmo / 0.25).clamp(0.0, 1.0);
            1.0 + (SLOWMO_RATE - 1.0) * e
        } else {
            1.0
        };
        TSCALE.store(scale.to_bits(), Ordering::Relaxed);
        if let Some((_, t)) = self.punch.as_mut() {
            *t += rdt;
            if *t > SLOWMO_SECS + 0.8 {
                self.punch = None;
            }
        }
    }

    fn bouts(&mut self, ctx: &mut Ctx) {
        self.time_scale(ctx);
        if let Some((t, _, _)) = self.bell_line.as_mut() {
            *t -= real_dt(ctx);
            if *t <= 0.0 {
                let (_, headline, detail) =
                    self.bell_line
                        .take()
                        .unwrap_or((0.0, "What a bout!", Default::default()));
                self.say(ctx, headline, true, TalkWeight::Must);
                let halves = if self.split { 2 } else { 1 };
                for h in 0..halves {
                    self.cue(
                        h,
                        headline,
                        amber(),
                        92.0,
                        arena::BOUT_END_SECS - 0.2 - BELL_WIDE_SECS,
                        Some(detail[h].clone()),
                    );
                }
            }
        }
        let dt = dt(ctx);
        let intents = self.intents(ctx);
        let mut ev = std::mem::take(&mut self.events);
        let entered = self.m.step(&intents, dt, &mut ev);
        for e in &ev {
            self.on_event(ctx, e);
        }
        ev.clear();
        self.events = ev;
        for c in self.cheer.iter_mut().flatten() {
            *c += dt;
        }
        if let Some(p) = entered {
            self.on_phase(ctx, p);
            if self.state != State::Bouts {
                return;
            }
        }
        // Big Iron's telegraph has a sound too: a hydraulic rev and whine as
        // its hammer starts to rise (so a child looks up in time).
        if let Some(ai) = self.ai_index() {
            let r = &self.m.bout.robots[ai];
            let winding = r.is_boss()
                && r.raise > 0.2
                && r.act.is_none()
                && r.active()
                && self.m.phase == Phase::Fight;
            if winding && !self.boss_winding {
                ctx.sound("rev.wav", 0.6);
                ctx.sound("whine_lo.wav", 0.4);
            }
            self.boss_winding = winding;
        }
        // Venting machines puff steam; the repairs weld.
        self.puff_t -= dt;
        let robots = self.m.bout.robots.clone();
        if let Some(w) = self.world.as_mut() {
            if self.puff_t <= 0.0 {
                self.puff_t = 0.3;
                // (A powered-down machine steams for a few seconds; the
                // boss, open after its slam, vents from its sides.)
                for r in robots
                    .iter()
                    .filter(|r| r.overheat.is_some() || r.beaten.is_some_and(|t| t < 4.0))
                {
                    w.puff(r);
                }
                for r in robots.iter().filter(|r| r.open.is_some()) {
                    w.vent_sides(r);
                }
            }
            if self.m.phase == Phase::Repair {
                self.repair_t += dt;
                if (self.repair_t * 5.0).floor() != ((self.repair_t - dt) * 5.0).floor()
                    && self.repair_t < arena::REPAIR_SECS - 1.0
                {
                    for r in &robots {
                        w.repair_burst(r, 2);
                    }
                }
            }
        }
        // The countdown's digits.
        if self.m.phase == Phase::Countdown {
            let left = (arena::COUNTDOWN_SECS - self.m.t).ceil().max(0.0) as u32;
            for k in 0..self.countdown.len() {
                let (node, shown) = self.countdown[k];
                if left != shown {
                    self.countdown[k].1 = left;
                    self.ui
                        .set(ctx, node, ["", "1", "2", "3"][left.min(3) as usize]);
                    if k == 0 && (1..=3).contains(&left) {
                        ctx.sound("core:beep", 0.5);
                    }
                }
            }
        }
        ctx.pause_gesture(!self.slots.iter().any(|&s| self.readers[s].winding_up()));
        self.machine_sounds(ctx);
        self.hud(ctx);
        self.coach_cards(ctx, &intents);
        if self
            .quality
            .frame(real_dt(ctx), ctx.frame_load(), ctx.thermal_level())
            || (self.split && self.quality.split())
        {
            let t = *self.quality.tier();
            if let Some(w) = self.world.as_mut() {
                w.apply_tier(ctx, &t);
            }
            if self.stats {
                ctx.log(&format!("bot-arena: quality -> {}", t.name));
            }
        }
    }

    /// The machines' motors (grains by speed) and the drum's whine (by its
    /// spin), so you hear them drive.
    fn machine_sounds(&mut self, ctx: &mut Ctx) {
        let rdt = real_dt(ctx);
        let robots = self.m.bout.robots.clone();
        for (i, r) in robots.iter().enumerate() {
            self.motor_t[i] -= rdt;
            if r.speed > 0.3 && self.motor_t[i] <= 0.0 {
                self.motor_t[i] = 0.45;
                let fast = r.speed > 1.6;
                let vol =
                    (0.1 + 0.08 * r.speed).min(0.3) * if r.slot.is_some() { 1.0 } else { 0.7 };
                ctx.sound(if fast { "motor_hi.wav" } else { "motor_lo.wav" }, vol);
            }
            self.whine_t[i] -= rdt;
            let spin = self.world.as_ref().map_or(0.0, |w| w.spin(i));
            if r.tool == Tool::Drum && spin > 0.3 && self.whine_t[i] <= 0.0 {
                self.whine_t[i] = 0.45;
                ctx.sound(
                    if spin > 0.7 {
                        "whine_hi.wav"
                    } else {
                        "whine_lo.wav"
                    },
                    0.06 + 0.18 * spin,
                );
            }
        }
    }

    /// The driver cards: the move that would help, from what each player
    /// is doing (never a timer); cleared as soon as they do it.
    fn coach_cards(&mut self, ctx: &mut Ctx, intents: &[arena::Intent]) {
        let rdt = real_dt(ctx);
        let robots = self.m.bout.robots.clone();
        let fight = self.m.phase == Phase::Fight;
        // Bout one's own move, shown as it starts (it has no countdown now),
        // until the driver has tried it.
        let first = self.m.bout_no == 0
            && (self.m.phase == Phase::Countdown || (fight && self.m.t < arena::COUNTDOWN_SECS));
        for k in 0..self.cards.len() {
            let i = self.cards[k].0;
            if i >= robots.len() {
                continue;
            }
            let (me, foe) = (&robots[i], &robots[self.m.bout.foe_of(i)]);
            let h = &mut self.cards[k].3;
            let teach = first && (!fight || h.since_weapon + 0.1 >= self.m.t);
            let dist = me.pos.distance(foe.pos);
            let bearing = me.bearing(foe.pos);
            h.since_weapon += rdt;
            h.still = if me.speed > 0.3
                || dist < arena::contact(me, foe) + 0.6
                || me.upside.is_some()
                || me.overheat.is_some()
                || !foe.active()
            {
                0.0
            } else {
                h.still + rdt
            };
            h.away = if bearing.abs() > 1.1 && me.upside.is_none() && foe.active() {
                h.away + rdt
            } else {
                0.0
            };
            h.hold -= rdt;
            // A weapon coming (Big Iron: its hammer rising, the telegraph,
            // aimed at you).
            let swinging = matches!(foe.act, Some(Act::Weapon { t, .. }) if t < 0.25)
                && dist < arena::reach(foe, me) + 0.4;
            let winding = foe.is_boss()
                && foe.raise > 0.3
                && foe.act.is_none()
                && dist < arena::reach(foe, me) + 1.0;
            let incoming = swinging || winding;
            let most = if foe.is_boss() { 3 } else { 1 };
            // Done what it asked? (After a short minimum show.)
            if let Some(hint) = h.hint {
                let done = match hint {
                    Hint::March => me.speed > 0.3 || intents[i].drive > 0.3,
                    Hint::Turn(_) => h.away == 0.0,
                    Hint::Brace => me.shield > 0.5 || h.hold < 0.0,
                    _ => h.since_weapon < 0.3,
                };
                if done && h.hold < 1.0 {
                    h.hint = None;
                }
            }
            let mut want = h.hint;
            if fight && want.is_none() {
                if incoming && h.braced_hints < most && me.shield < 0.3 {
                    h.braced_hints += 1;
                    want = Some(Hint::Brace);
                } else if h.since_weapon > 8.0 && me.tool != Tool::Wedge {
                    want = Some(weapon_hint(me.tool));
                } else if h.away > 3.0 {
                    want = Some(Hint::Turn(if bearing > 0.0 { 1 } else { -1 }));
                } else if h.still > 3.0 {
                    want = Some(Hint::March);
                }
                if want.is_some() {
                    h.hold = 1.6;
                }
            }
            if teach {
                want = Some(weapon_hint(me.tool));
            }
            if !(fight || teach) {
                want = None;
            }
            h.hint = want;
            let (_, c, t, _) = &mut self.cards[k];
            c.show(ctx, want, t);
            c.update(ctx, rdt);
        }
    }

    fn on_phase(&mut self, ctx: &mut Ctx, p: Phase) {
        let players = self.m.bout.players();
        let solo = players.len() < 2;
        let halves = if self.split { 2 } else { 1 };
        match p {
            Phase::Fight => {
                let cd: Vec<(Node, u32)> = self.countdown.drain(..).collect();
                for (n, _) in cd {
                    self.ui.kill(ctx, n);
                }
                ctx.sound("bell.wav", 0.55);
                self.clear_cues(ctx);
                for h in 0..halves {
                    self.cue(h, "GO!", amber(), 120.0, 0.8, None);
                }
                if self.m.bout_no == 0 {
                    if solo {
                        let how = self.m.bout.robots[0].tool.how();
                        self.say(ctx, how, false, TalkWeight::Key);
                    } else {
                        self.say(ctx, "Try your machine's own move!", false, TalkWeight::Key);
                    }
                }
                for (_, _, _, h) in &mut self.cards {
                    h.since_weapon = 0.0;
                    h.braced_hints = 0;
                }
            }
            Phase::BoutEnd => {
                let w = self.m.last().unwrap_or(Winner::Even);
                let robots = self.m.bout.robots.clone();
                ctx.sound("bell.wav", 0.5);
                ctx.sound("cheer.wav", 0.45);
                // Celebration first: a shared cheer; who took the bout is
                // only a small muted line under it.
                // No punch-in or slow motion carries into the bell.
                self.slowmo = 0.0;
                self.punch = None;
                self.freeze = 0.0;
                TSCALE.store(1.0f32.to_bits(), Ordering::Relaxed);
                // Under it, each half praises its own driver for this bout
                // (never who took it: nothing compares the drivers).
                let since = |i: usize| {
                    let mut d = robots.get(i).map_or_else(Default::default, |r| r.stats);
                    let b = self.bell_stats[i];
                    d.hits -= b.hits.min(d.hits);
                    d.launches -= b.launches.min(d.launches);
                    d.blocks -= b.blocks.min(d.blocks);
                    d.rejoins -= b.rejoins.min(d.rejoins);
                    d.tags -= b.tags.min(d.tags);
                    d
                };
                // Co-op with two: tag teams are the team's, one shared line
                // in both halves (never two counts side by side).
                let team_tags: u32 = if self.coop() && players.len() >= 2 {
                    players.iter().map(|&i| since(i).tags).sum()
                } else {
                    0
                };
                let detail = [0, 1].map(|i| {
                    let Some(r) = robots.get(i) else {
                        return String::new();
                    };
                    if team_tags > 0 {
                        return team_praise(team_tags);
                    }
                    let mut d = since(i);
                    d.tags = 0;
                    bout_praise(robot_name(r), d)
                });
                for (i, r) in robots.iter().enumerate().take(arena::MAX_ROBOTS) {
                    self.bell_stats[i] = r.stats;
                }
                self.clear_cues(ctx);
                // The headline pops once the camera has eased out wide:
                // shared, always ("Together!" when the team powered the
                // computer's machine down).
                let coop = self.coop();
                let boss = self.m.bout.endless;
                let headline = bell_headline(w, coop, players.len(), boss);
                self.bell_line = Some((BELL_WIDE_SECS, headline, detail));
                // The players' machines celebrate (never the computer's).
                for (k, &i) in players.iter().enumerate() {
                    self.cheer[i] = Some(0.15 * k as f32);
                }
                if coop {
                    // The computer eases after a bout the team didn't clear,
                    // and rises a little after one it did.
                    self.coach.after_bout(Some(w == Winner::Cleared));
                    if let Some(pl) = self.m.plan.as_mut() {
                        pl.skill = self.coach.skill;
                    }
                }
                if let Some(wd) = self.world.as_mut() {
                    wd.cheer = 1.0;
                }
            }
            Phase::Repair => {
                self.repair_t = 0.0;
                self.cheer = [None; arena::MAX_ROBOTS];
                ctx.sound("repair.wav", 0.5);
                for h in 0..halves {
                    self.cue(
                        h,
                        "Repair time!",
                        Color::srgb(0.75, 0.9, 1.0),
                        84.0,
                        arena::REPAIR_SECS - 0.3,
                        None,
                    );
                }
            }
            Phase::Countdown => {
                if self.coop() {
                    // The match built this bout's machine (coop::lineup);
                    // its driver and look follow.
                    self.reset_brain();
                    self.apply_looks(ctx);
                    if self.stats {
                        let name = self.ai_index().map_or("", |i| self.m.bout.robots[i].name);
                        ctx.log(&format!(
                            "bot-arena: co-op bout {} against {} at skill {:.2}",
                            self.m.bout_no + 1,
                            name,
                            self.coach.skill
                        ));
                    }
                }
                // The final bout in its own light (Foundry), the others in
                // Pit Lights.
                let look = if self.m.bout_no == arena::BOUTS - 1 {
                    pit::FOUNDRY
                } else {
                    pit::PIT_LIGHTS
                };
                if let Some(w) = self.world.as_mut() {
                    w.set_look(ctx, look);
                }
                // The final bout: its own music and a roar from the crowd.
                if self.m.bout_no == arena::BOUTS - 1 && !self.final_music {
                    self.final_music = true;
                    if let Some(m) = self.music.take() {
                        ctx.music_control(m, op::MUSIC_STOP, 0.0);
                    }
                    self.music = Some(ctx.music("music_final.ogg", 0.3, true));
                    ctx.sound("cheer.wav", 0.5);
                }
                self.cam_init = false;
                self.rebuild_hud(ctx);
                self.enter_countdown(ctx);
            }
            Phase::Done => self.go(ctx, State::Results),
        }
    }

    fn sound(&mut self, ctx: &mut Ctx, which: usize, gap: f32, asset: &str, vol: f32) {
        if self.gaps[which] <= 0.0 {
            self.gaps[which] = gap;
            ctx.sound(asset, vol);
        }
    }

    /// A cheer for a player's good move, in their half; spoken only for a
    /// standout moment (once a bout, and only when the voice has been
    /// quiet a while).
    fn call(&mut self, ctx: &mut Ctx, robot: usize, line: &str, standout: bool) {
        let r = &self.m.bout.robots[robot];
        let Some(s) = r.slot else { return };
        let half = self.half_of(robot);
        self.cue(half, line, team_light(Some(s)), 76.0, 1.2, None);
        if standout && !self.cheered {
            self.cheered = true;
            self.say(ctx, line, true, TalkWeight::Moment);
        }
    }

    fn on_event(&mut self, ctx: &mut Ctx, e: &Event) {
        let robots = self.m.bout.robots.clone();
        let tier = *self.quality.tier();
        if let Some(w) = self.world.as_mut() {
            w.event(ctx, e, &robots, &tier);
        }
        match *e {
            Event::Swing { by, kind } => {
                let (asset, vol) = match kind {
                    Move::Chop => ("whoosh.wav", 0.4),
                    Move::Spin => ("spin.wav", 0.5),
                    Move::Flip => ("flip.wav", 0.55),
                    Move::Ram => ("rev.wav", 0.5),
                    Move::Grab => ("claw.wav", 0.45),
                };
                ctx.sound(asset, vol);
                for (i, _, _, h) in &mut self.cards {
                    if *i == by {
                        h.since_weapon = 0.0;
                    }
                }
            }
            Event::Hit {
                by,
                on,
                kind,
                blocked,
                combo,
                ..
            } => {
                if blocked {
                    ctx.sound("block.wav", 0.5);
                    self.call(ctx, on, "Nice block!", false);
                    return;
                }
                if combo {
                    // A tag team: both players struck the same machine, one
                    // straight after the other. Shared: in both halves.
                    ctx.sound("slam.wav", 0.6);
                    ctx.sound("cheer.wav", 0.45);
                    self.freeze = HIT_STOP * 1.6;
                    if self.tag_call_t >= TAG_CALL_GAP {
                        self.tag_call_t = 0.0;
                        let halves = if self.split { 2 } else { 1 };
                        for h in 0..halves {
                            self.cue(h, "TAG TEAM!", amber(), 88.0, 1.3, None);
                        }
                    }
                    if !self.tag_said {
                        self.tag_said = true;
                        self.say(ctx, "Tag team!", true, TalkWeight::Moment);
                    }
                    return;
                }
                let asset = match kind {
                    Move::Chop => "slam.wav",
                    Move::Spin => "clang.wav",
                    Move::Flip => "clank.wav",
                    Move::Ram => "slam.wav",
                    Move::Grab => "clank.wav",
                };
                ctx.sound(asset, 0.6);
                self.sound(ctx, 0, 0.25, "clatter.wav", 0.4);
                self.sound(ctx, 5, 1.5, "cheer.wav", 0.3);
                // A hit-stop on every clean hit.
                self.freeze = HIT_STOP;
                // The big launch: slow motion and a punch-in for the player
                // who threw it (rare, so it stays special).
                let launch = kind == Move::Flip || (kind == Move::Spin && robots[on].lift > 0.3);
                let player_attack = robots[by].slot.is_some();
                let before_bell = self.m.bout.clock < self.m.bout.length - SLOWMO_LAST;
                if launch
                    && before_bell
                    && self.slow_cool <= 0.0
                    && (player_attack || robots[on].slot.is_some())
                {
                    self.slowmo = SLOWMO_SECS;
                    self.slow_cool = SLOWMO_EVERY;
                    self.punch = player_attack.then_some((by, 0.0));
                }
                let line = match kind {
                    Move::Chop => "Big slam!",
                    Move::Spin => "Sparks fly!",
                    Move::Flip => "Huge flip!",
                    Move::Ram => "Big push!",
                    Move::Grab => "Great grab!",
                };
                self.call(ctx, by, line, kind == Move::Flip);
            }
            Event::Landed { speed, .. } => {
                self.sound(ctx, 4, 0.2, "land.wav", (0.25 + speed * 0.04).min(0.6))
            }
            Event::Overturned { robot } => {
                self.sound(ctx, 1, 0.5, "cheer.wav", 0.4);
                // (The cheer goes to the player who threw it.)
                let by = self.m.bout.robots[robot]
                    .hit_by
                    .unwrap_or_else(|| self.m.bout.foe_of(robot));
                if by != robot && self.m.bout.robots.get(by).is_some_and(|r| r.slot.is_some()) {
                    self.call(ctx, by, "Over it goes!", true);
                }
            }
            Event::Beaten { robot, by } => {
                // The computer's machine powers down: the bout's high
                // point, in slow motion beside the player who did it.
                ctx.sound("powerdown.wav", 0.6);
                ctx.sound("cheer.wav", 0.55);
                ctx.sound("core:cheer", 0.35);
                if robots[by].slot.is_some() {
                    self.slowmo = SLOWMO_SECS;
                    self.slow_cool = SLOWMO_EVERY;
                    self.punch = Some((by, 0.0));
                }
                let _ = robot;
            }
            Event::SecondWind { .. } => {
                // Big Iron powers back up: the finale's second act.
                ctx.sound("steam.wav", 0.6);
                ctx.sound("rev.wav", 0.6);
                ctx.sound("cheer.wav", 0.4);
                let halves = if self.split { 2 } else { 1 };
                let sub = if self.m.bout.players().len() >= 2 {
                    "KEEP GOING, TOGETHER!"
                } else {
                    "KEEP GOING!"
                };
                for h in 0..halves {
                    self.cue_now(
                        ctx,
                        h,
                        "BIG IRON POWERS UP!",
                        amber(),
                        80.0,
                        1.8,
                        Some(sub.into()),
                    );
                }
            }
            Event::Open { robot } => {
                ctx.sound("steam.wav", 0.45);
                // Big Iron open after its slam: the first two times a bout,
                // a call to go for it, in each player's half.
                if self.open_calls < 2 && self.m.bout.robots[robot].is_boss() {
                    self.open_calls += 1;
                    let halves = if self.split { 2 } else { 1 };
                    for h in 0..halves {
                        self.cue_now(ctx, h, "IT'S OPEN! HIT IT!", amber(), 72.0, 1.4, None);
                    }
                }
            }
            Event::Righted { robot } => {
                self.sound(ctx, 3, 0.4, "right.wav", 0.5);
                if self.m.bout.robots[robot].slot.is_some() {
                    self.call(ctx, robot, "Back on its wheels!", false);
                }
            }
            Event::Overheat { .. } => ctx.sound("steam.wav", 0.5),
            Event::Rejoin { robot } => {
                ctx.sound("rev.wav", 0.4);
                if self.m.bout.robots[robot].slot.is_some() {
                    self.call(ctx, robot, "Back in it!", false);
                }
            }
            _ => {}
        }
    }

    fn hud(&mut self, ctx: &mut Ctx) {
        let rdt = real_dt(ctx);
        for g in &mut self.gaps {
            *g -= rdt;
        }
        let robots = self.m.bout.robots.clone();
        for (i, b) in self.bars.iter_mut().enumerate() {
            let p = robots[i].power / arena::FULL;
            b.shown += (p - b.shown) * (1.0 - (-rdt / 0.15).exp());
            let w = (b.width * b.shown).max(0.5);
            ctx.set_transform(
                b.fill,
                Tf::at(b.x0, b.y, z::HUD).scaled_xy(Vec2::new(w, 1.0)),
            );
        }
        // (Big Iron's bout has no bell, so no clock.)
        let left = if self.m.phase == Phase::Fight && !self.m.bout.endless {
            (self.m.bout.length - self.m.bout.clock).max(0.0).ceil() as u32
        } else {
            0
        };
        if let Some((n, shown)) = self.hud_clock.as_mut() {
            if *shown != left {
                let t = if left > 0 {
                    format!("{}:{:02}", left / 60, left % 60)
                } else {
                    " ".to_string()
                };
                self.ui.set(ctx, *n, &t);
                *shown = left;
            }
        }
    }

    // ---- drawing --------------------------------------------------------------

    fn draw(&mut self, ctx: &mut Ctx) {
        let front = matches!(self.state, State::Title | State::Results);
        let robots = self.m.bout.robots.clone();
        let two = robots.iter().filter(|r| r.slot.is_some()).count() >= 2 || self.slots.len() >= 2;
        let coop = self.coop();
        let Some(w) = self.world.as_mut() else { return };
        for (i, r) in robots.iter().enumerate().take(w.capacity()) {
            let x = Extra {
                cheer: self.cheer[i],
                repair: (self.m.phase == Phase::Repair && self.state == State::Bouts)
                    .then_some(self.repair_t),
            };
            w.draw_robot(ctx, i, r, &x);
        }
        for (i, r) in robots.iter().enumerate() {
            let Some(s) = r.slot else { continue };
            if self.card_shot {
                ctx.avatar3d_place(s, Vec3::new(0.0, -40.0, 0.0), Quat::IDENTITY, 1.0, 0.0);
            } else if front {
                // The driver, a step back and to the side of their machine.
                // Solo on the title: back on the left, clear of the camera.
                let side = if !two {
                    -1.0
                } else if r.pos.x < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                if self.state == State::Title && !two {
                    ctx.avatar3d_place(s, Vec3::new(0.0, -40.0, 0.0), Quat::IDENTITY, 1.0, 0.0);
                } else if !two {
                    // The solo finish: well back on the left, so the floor
                    // shows between their feet and the machine's top (far back
                    // by the wall, clear of the headline).
                    // (Near enough to read, not in the far corner.)
                    let at = world::v2(r.pos, 0.0) + Vec3::new(-2.2, 0.0, -2.6);
                    ctx.avatar3d_place(s, at, Quat::IDENTITY, 1.0, 0.0);
                } else {
                    let at = world::v2(r.pos, 0.0) + Vec3::new(side * 1.25, 0.0, -1.4);
                    ctx.avatar3d_place(s, at, Quat::IDENTITY, 0.8, 0.0);
                }
            } else {
                // Their platforms behind the glass: at each end in versus,
                // side by side at the players' end in co-op.
                let b = if coop {
                    Vec3::new(if i == 0 { -2.4 } else { 2.4 }, 0.0, 6.5)
                } else {
                    world::BOOTHS[i.min(1)]
                };
                let face = Quat::from_rotation_y(b.x.atan2(b.z));
                ctx.avatar3d_place(s, b + Vec3::Y * world::BOOTH_H, face, 0.9, 0.0);
            }
        }
    }

    fn cameras(&mut self, ctx: &mut Ctx) {
        let rdt = real_dt(ctx);
        match self.state {
            State::Title | State::Results => {
                let two = self.slots.len() >= 2;
                let (pos, look, fov) = if let Some(v) = self.slam_view {
                    // The machine faces away (-z): from its right side, or
                    // from behind and above as the chase camera sits.
                    if v == 0 {
                        (Vec3::new(2.4, 0.5, -0.3), Vec3::new(0.0, 0.3, -0.3), 42.0)
                    } else {
                        (Vec3::new(0.9, 1.25, 2.2), Vec3::new(0.0, 0.2, -1.0), 50.0)
                    }
                } else if self.card_shot {
                    (Vec3::new(1.5, 0.95, 1.7), Vec3::new(0.0, 0.2, 0.0), 42.0)
                } else if self.state == State::Results {
                    // The machines big in the foreground.
                    (
                        Vec3::new((self.clock * 0.2).sin() * 0.3, 0.75, 2.3),
                        Vec3::new(0.0, 0.28, 0.0),
                        50.0,
                    )
                } else if two {
                    (Vec3::new(0.0, 1.15, 3.4), Vec3::new(0.0, 0.25, 0.0), 50.0)
                } else {
                    // Three-quarters, big, on its turntable.
                    (Vec3::new(1.15, 0.8, 1.75), Vec3::new(0.1, 0.02, 0.0), 46.0)
                };
                let rot = look_rotation(look - pos, Vec3::Y);
                let k = if self.cam_init {
                    1.0 - (-rdt * 2.5).exp()
                } else {
                    1.0
                };
                self.cam_init = true;
                let c = &mut self.cams[0];
                c.pos = c.pos.lerp(pos, k);
                c.rot = c.rot.slerp(rot, k);
                c.fov_y_deg = fov;
                c.near = 0.1;
                c.far = 200.0;
                c.layers = 1;
                ctx.camera3d(&self.cams[0]);
            }
            State::Bouts => {
                let init = !self.cam_init;
                self.cam_init = true;
                let robots = self.m.bout.robots.clone();
                let n = if self.split { 2 } else { 1 };
                for i in 0..n.min(robots.len()) {
                    let me = &robots[i];
                    let foe = &robots[self.m.bout.foe_of(i)];
                    // (Co-op: the teammate, so the camera keeps clear of them.)
                    let mate = robots
                        .get(1 - i.min(1))
                        .filter(|m| m.slot.is_some() && m.team == me.team && !std::ptr::eq(*m, me));
                    // The heading follows the machine only while it's on
                    // its wheels; held while it flies, lies or vents.
                    let steady = me.lift < 0.05 && me.upside.is_none() && wrap(me.roll).abs() < 0.3;
                    if init {
                        self.cam_yaw[i] = me.yaw;
                    } else if steady {
                        let d = wrap(me.yaw - self.cam_yaw[i]);
                        self.cam_yaw[i] = wrap(self.cam_yaw[i] + d * (1.0 - (-rdt * 3.0).exp()));
                    }
                    let punch = match self.punch {
                        Some((who, t)) if who == i => {
                            let a = (t / 0.25).min(1.0);
                            let b = ((SLOWMO_SECS + 0.6 - t) / 0.5).clamp(0.0, 1.0);
                            a.min(b)
                        }
                        _ => 0.0,
                    };
                    // The bell: no punch-in; ease (about 0.6 s) to a wide
                    // two-shot of both machines.
                    let bell = self.m.phase == Phase::BoutEnd;
                    let punch = if bell { 0.0 } else { punch };
                    let mut want = if bell {
                        wide_cam(me, foe, self.cam_yaw[i], self.split, self.m.t)
                    } else {
                        chase_cam_with(me, foe, mate, self.cam_yaw[i], self.split, punch)
                    };
                    let over = over_factor(me, foe);
                    // The countdown: a crane down from high over the corner
                    // (the final bout from the other side).
                    if self.m.phase == Phase::Countdown {
                        let k = (self.m.t / arena::COUNTDOWN_SECS).clamp(0.0, 1.0);
                        let e = k * k * (3.0 - 2.0 * k);
                        let side = if self.m.bout_no == arena::BOUTS - 1 {
                            -1.0
                        } else {
                            1.0
                        };
                        // (From high over the machine's own end.)
                        let high = Vec3::new(
                            side * 4.5 * (1.0 - 0.3 * i as f32),
                            5.0,
                            if me.pos.y > 0.0 { 5.5 } else { -5.5 },
                        );
                        let pos = high.lerp(want.pos, e);
                        let look = Vec3::new(0.0, 0.3, 0.0)
                            .lerp(want.pos + want.rot * Vec3::NEG_Z * 3.0, e);
                        want.pos = pos;
                        want.rot = look_rotation(look - pos, Vec3::Y);
                    }
                    let rate = if bell {
                        5.0
                    } else if punch > 0.0 {
                        6.0
                    } else {
                        follow_rate(&self.cams[i], me, over, self.split)
                    };
                    ease_cam(&mut self.cams[i], &want, rdt, rate, init);
                    // stats=1: the split camera's misses, as drawn.
                    if self.stats && self.split && self.m.phase == Phase::Fight {
                        let half = Vec2::new(960.0, 1080.0);
                        let c = cover(&self.cams[i], me, foe, half);
                        let b = screen_box(&self.cams[i], me, half);
                        let well = b.is_some_and(|(lo, hi)| {
                            ((lo + hi) * 0.5).abs().max_element() < 0.38 * 1080.0
                                && ((lo + hi) * 0.5).x.abs() < 0.38 * 960.0
                        });
                        let tick = (self.clock * 4.0).floor() != ((self.clock - rdt) * 4.0).floor();
                        if c > 0.5 || !well || tick {
                            ctx.log(&format!("cam {i} at {:.2}: cover {c:.2} box {b:?} punch {punch:.2} over {over:.2} me lift {:.2} roll {:.2} foe lift {:.2} roll {:.2} gap {:.2}", self.m.bout.clock, me.lift, me.roll, foe.lift, foe.roll, me.pos.distance(foe.pos)));
                        }
                    }
                }
                if self.split {
                    ctx.camera3d_split(&self.cams[0], &self.cams[1]);
                } else {
                    ctx.camera3d(&self.cams[0]);
                }
            }
            State::NoEngine => {}
        }
    }

    fn frame3d(&mut self, ctx: &mut Ctx) {
        let robots = self.m.bout.robots.clone();
        let excite = match (self.state, self.m.phase) {
            (State::Results, _) => 1.0,
            (State::Bouts, Phase::Fight) => {
                0.45 + 0.35 * (self.m.bout.clock / self.m.bout.length).min(1.0)
            }
            (State::Bouts, Phase::BoutEnd) => 0.9,
            _ => 0.3,
        };
        let hz = self.m.bout.hazards.clone();
        let cam = self.cams[0].rot;
        let tier = *self.quality.tier();
        let clock = self.clock;
        let party = self.state == State::Results;
        let Some(w) = self.world.as_mut() else { return };
        // The finish looks along the shafts, where they read as soft blobs
        // (even faded to a fifth): none at the finish.
        w.set_haze(ctx, if party { 0.0 } else { 1.0 });
        w.update(ctx, cam, &hz, ([0.0; 2], [Vec3::ZERO; 2], party), excite);
        if party && (clock * 2.0).floor() != ((clock - dt(ctx)) * 2.0).floor() && clock < 24.0 {
            w.confetti(Vec3::ZERO, 30);
        }
        if self.stats {
            self.stats_clock += real_dt(ctx);
            if self.stats_clock > 2.0 {
                self.stats_clock = 0.0;
                ctx.log(&format!(
                    "bot-arena: {} view{}, tier {}, ~{}k triangles a view, frame load {:.2}, bout {} {:?} {:.0}s, power {}",
                    if self.split { 2 } else { 1 },
                    if self.split { "s (split)" } else { "" },
                    tier.name,
                    w.tris / 1000,
                    ctx.frame_load(),
                    self.m.bout_no + 1,
                    self.m.phase,
                    self.m.bout.clock,
                    robots.iter().map(|r| format!("{:.0}", r.power)).collect::<Vec<_>>().join("/")
                ));
            }
        }
    }

    // ---- the finish ---------------------------------------------------------------

    /// What a driver did best: a title from their own play (never a rank).
    fn driver_title(r: &Robot) -> &'static str {
        let s = r.stats;
        let best = [
            (s.tags * 4, "Tag Team Hero"),
            (s.launches * 3, "Launch Master"),
            (s.hits * 2, "Big Hitter"),
            (s.blocks * 3, "Iron Wall"),
            (s.rejoins * 3, "Never Gave Up"),
        ];
        best.iter()
            .max_by_key(|b| b.0)
            .filter(|b| b.0 > 0)
            .map_or("Steady Driver", |b| b.1)
    }

    /// Their highlight, small: one line in words that goes with their title
    /// (no counts, so two drivers' lines never sit side by side as scores).
    fn highlights(r: &Robot) -> String {
        match Self::driver_title(r) {
            "Tag Team Hero" => "Teamed up for the big hits",
            "Launch Master" => "Sent machines flying",
            "Big Hitter" => "Hit hard all match",
            "Iron Wall" => "Blocked like a champion",
            "Never Gave Up" => "Back in the fight every time",
            _ => "Drove all three bouts",
        }
        .to_string()
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        self.ended = false;
        ctx.pause_gesture(true);
        ctx.sound("core:cheer", 0.45);
        ctx.sound("cheer.wav", 0.5);
        let r = self.m.bout.robots.clone();
        let players: Vec<usize> = self.m.bout.players();
        let n = players.len() as f32;
        let coop = self.coop();
        // One driver: in the singular.
        let solo = players.len() == 1;
        let say = match (solo, coop) {
            (true, _) => "Champion driver!",
            (false, true) => "Champion team!",
            (false, false) => "Champion drivers!",
        };
        self.say(ctx, say, true, TalkWeight::Must);
        self.cam_init = false;
        self.place_avatars(ctx);
        let half = ctx.field() * 0.5;
        let headline = match (solo, coop) {
            (true, _) => "CHAMPION DRIVER!",
            (false, true) => "CHAMPION TEAM!",
            (false, false) => "CHAMPION DRIVERS!",
        };
        self.label(
            ctx,
            headline,
            110.0,
            amber(),
            Weight::Bold,
            Vec2::new(0.0, half.y - 150.0),
        );
        // Each driver's own highlight (no tally of bouts), under their own
        // machine (solo: Red's on the left, not centred under the other).
        for (k, &i) in players.iter().enumerate() {
            let x = if solo {
                -half.x * 0.47
            } else {
                (k as f32 - (n - 1.0) * 0.5) * 760.0
            };
            let s = r[i].slot.unwrap_or(0);
            self.label(
                ctx,
                &format!(
                    "{}  \u{b7}  {}",
                    player_name(s).to_uppercase(),
                    Self::driver_title(&r[i]).to_uppercase()
                ),
                46.0,
                team_light(Some(s)),
                Weight::Bold,
                Vec2::new(x, -half.y + 236.0),
            );
            self.label(
                ctx,
                &Self::highlights(&r[i]).to_uppercase(),
                28.0,
                muted(),
                Weight::Medium,
                Vec2::new(x, -half.y + 190.0),
            );
        }
        // Side by side, big in the foreground, facing the TV, repaired: the
        // players' machines (solo, beside the computer's last one, powered
        // down; with two, the powered-down Big Iron behind them, the team's
        // trophy, or any other off stage).
        for (k, rb) in self.m.bout.robots.iter_mut().enumerate() {
            let (x, y) = match k {
                0 => (-1.05, 0.3),
                1 if rb.is_boss() => (1.9, -1.9),
                1 => (1.05, 0.3),
                _ if rb.is_boss() => (0.0, -3.4),
                _ => (30.0, 0.3),
            };
            rb.pos = Vec2::new(x, y);
            rb.yaw = std::f32::consts::PI
                + if k == 0 {
                    -0.35
                } else if k == 1 {
                    0.35
                } else {
                    0.0
                };
            if rb.beatable {
                // (It stays powered down: no repair, no cheer.)
                rb.act = None;
                rb.vel = Vec2::ZERO;
                continue;
            }
            rb.out = None;
            rb.overheat = None;
            rb.upside = None;
            rb.roll = 0.0;
            rb.act = None;
            rb.lift = 0.0;
            rb.lift_v = 0.0;
            rb.vel = Vec2::ZERO;
            rb.shield = 0.0;
            rb.power = arena::FULL;
        }
        self.cheer = [None; arena::MAX_ROBOTS];
        for (k, &i) in players.iter().enumerate() {
            self.cheer[i] = Some(0.3 * k as f32);
        }
    }

    fn results(&mut self, ctx: &mut Ctx) {
        let dt = dt(ctx);
        for c in self.cheer.iter_mut().flatten() {
            *c += dt;
        }
        let mut ev = Vec::new();
        self.m.bout.idle(dt, &mut ev);
        // (No steam at the finish: its puffs read as soft blobs behind the
        // title as hazy discs.)
        // The core's end band (KEEP PLAYING: the same machines again; GO
        // BACK: home), once the cheer has had its moment.
        if !self.ended && self.clock >= RESULTS_INPUT_DELAY {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }
}

impl Game for Showdown {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let pinned = ctx.arg("quality").and_then(|q| q.parse().ok());
        let tool = ctx
            .arg("tool")
            .and_then(|v| v.parse::<usize>().ok())
            .map(|i| Tool::PICKS[i.min(Tool::PICKS.len() - 1)])
            .unwrap_or(Tool::Drum);
        let paint = ctx
            .arg("paint")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        if let Some(k) = ctx.arg("slow").and_then(|v| v.parse::<f32>().ok()) {
            SLOW.store(k.clamp(0.02, 1.0).to_bits(), Ordering::Relaxed);
        }
        let mut game = Showdown {
            state: State::Title,
            clock: 0.0,
            real_clock: 0.0,
            world: None,
            quality: Governor::new(ctx.phone(), pinned),
            readers: Default::default(),
            picks: [(tool, paint % bots::PAINTS.len()), (Tool::Flipper, 1)],
            slots: Vec::new(),
            m: Match::coop(vec![Robot::new(Some(0), Tool::Drum, 0)], ai::START_SKILL),
            card: play_card(tool),
            ended: false,
            mode: ctx
                .arg("mode")
                .and_then(Mode::from_id)
                .unwrap_or(mode::DEFAULT),
            mode_pin: ctx.arg("mode").and_then(Mode::from_id),
            coach: Coach::default(),
            brain: Brain::new(ai::START_SKILL, 1),
            bots: [Brain::new(0.75, 11), Brain::new(0.75, 12)],
            events: Vec::new(),
            cheer: [None; arena::MAX_ROBOTS],
            open_calls: 0,
            tag_said: false,
            tag_call_t: 99.0,
            boss_winding: false,
            puff_t: 0.0,
            repair_t: 0.0,
            cams: [Camera3::default(); 2],
            cam_init: false,
            cam_yaw: [0.0; 2],
            split: false,
            bout_len: ctx
                .arg("bout")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(arena::BOUT_SECS)
                .max(5.0),
            stats: ctx.arg("stats") == Some("1"),
            stats_clock: 0.0,
            card_shot: matches!(ctx.arg("shot"), Some("card") | Some("slam")),
            slam_view: (ctx.arg("shot") == Some("slam"))
                .then(|| (ctx.arg("view") == Some("chase")) as u8),
            freeze: 0.0,
            slowmo: 0.0,
            slow_cool: 0.0,
            punch: None,
            bell_line: None,
            bell_stats: Default::default(),
            motor_t: [0.0; arena::MAX_ROBOTS],
            whine_t: [0.0; arena::MAX_ROBOTS],
            gaps: [0.0; 6],
            music: None,
            final_music: false,
            talk: Talk::default(),
            cheered: false,
            ui: Labels::default(),
            screen: Vec::new(),
            bars: Vec::new(),
            hud_clock: None,
            hud_bout: None,
            countdown: Vec::new(),
            cues: Default::default(),
            cards: Vec::new(),
            cover: Vec::new(),
            stamp: None,
            played: 0.0,
        };
        let half = ctx.field() * 0.5;
        if ctx.arg("stamp") == Some("1") {
            let greys: Vec<MeshId> = (0..16)
                .map(|k| {
                    let mut g = Shape::new();
                    let c = Color::srgb(k as f32 / 15.0, k as f32 / 15.0, k as f32 / 15.0);
                    g.rounded_rect(Vec2::ZERO, Vec2::new(10.0, 10.0), 0.0, c, c);
                    ctx.mesh(&g, true)
                })
                .collect();
            let nodes = [0, 1, 2].map(|i| {
                ctx.spawn_mesh(
                    greys[0],
                    None,
                    Tf::at(
                        half.x - 60.0 + i as f32 * 16.0,
                        -half.y + 10.0,
                        z::OVERLAY + 5.0,
                    ),
                )
            });
            game.stamp = Some((nodes, greys));
        }
        if !ctx.has_3d() {
            game.go(ctx, State::NoEngine);
            return game;
        }
        // A steel cover with the name while the pit's shaders warm up (no
        // black first frames).
        let mut cs = Shape::new();
        let steel = Color::srgb(0.07, 0.075, 0.085);
        cs.rounded_rect(
            Vec2::ZERO,
            ctx.field() + Vec2::splat(40.0),
            0.0,
            steel,
            steel,
        );
        let cm = ctx.mesh(&cs, true);
        game.cover
            .push(ctx.spawn_mesh(cm, None, Tf::at(0.0, 0.0, z::OVERLAY + 8.0)));
        let l = game.ui.spawn(
            ctx,
            "STEEL SHOWDOWN",
            120.0,
            amber(),
            Weight::Bold,
            None,
            Tf::at(0.0, 30.0, z::OVERLAY + 9.0),
        );
        game.cover.push(l);
        game.music = Some(ctx.music("music.ogg", 0.28, true));
        game.world = Some(World::new(ctx, game.quality.tier()));
        if game.stats {
            if let Some(w) = game.world.as_ref() {
                ctx.log(&format!(
                    "bot-arena: built at tier {}, ~{}k triangles a view",
                    game.quality.tier().name,
                    w.tris / 1000
                ));
            }
        }
        // The card opens on the answers kept for this session (else the
        // defaults); the machines on show behind it.
        if !game.card_shot {
            game.card.open(ctx);
        }
        game.go(ctx, State::Title);
        game
    }

    fn update(&mut self, ctx: &mut Ctx) {
        let rdt = real_dt(ctx);
        self.real_clock += rdt;
        self.tag_call_t += rdt;
        self.played += rdt;
        if let Some((nodes, greys)) = &self.stamp {
            let f = (self.played * 30.0) as u32;
            for (i, n) in nodes.iter().enumerate() {
                ctx.set_mesh(*n, greys[((f >> (4 * (2 - i))) & 15) as usize]);
            }
        }
        if !self.cover.is_empty() && self.real_clock > 1.4 {
            let c: Vec<Node> = self.cover.drain(..).collect();
            for n in c {
                self.ui.kill(ctx, n);
            }
        }
        if self.state != State::Bouts {
            TSCALE.store(1.0f32.to_bits(), Ordering::Relaxed);
        }
        self.clock += dt(ctx);
        self.update_cues(ctx);
        self.talk_tick(ctx);
        if self.state == State::NoEngine {
            return;
        }
        // The Play Card: the mode and the machines (shown live on the
        // turntable), the start after the core's count-in, KEEP PLAYING,
        // and back to the card.
        let event = if self.card_shot {
            None
        } else {
            self.card.update(ctx)
        };
        match event {
            Some(CardEvent::Start) => {
                self.read_card();
                self.go(ctx, State::Bouts);
            }
            Some(CardEvent::Changed(_)) => {
                self.read_card();
                self.preview(ctx);
            }
            // KEEP PLAYING: the finish goes while the core counts in (the
            // machines on show again); ToCard: back on the card.
            Some(CardEvent::Replaying) | Some(CardEvent::ToCard) => self.go(ctx, State::Title),
            _ => {}
        }
        if ctx.players_changed() || Self::seated(ctx) != self.slots {
            self.reseat(ctx);
        }
        match self.state {
            State::Title => self.title(ctx),
            State::Bouts => self.bouts(ctx),
            State::Results => self.results(ctx),
            State::NoEngine => {}
        }
        if self.state == State::Bouts && self.split != self.split_wanted(ctx) {
            self.rebuild_hud(ctx);
        }
        self.draw(ctx);
        self.cameras(ctx);
        self.frame3d(ctx);
    }
}

export_game!(Showdown);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::damage_mult;
    use crate::arena::{BOUT_END_SECS, BOUT_SECS, BOUTS, COUNTDOWN_SECS, REPAIR_SECS};

    #[test]
    fn the_card_asks_the_mode_with_two_then_each_players_own_machine() {
        use dadtainment_sdk::playcard::{Rail, StepKind};
        let card = play_card(Tool::Drum);
        let steps = &card.rail().steps;
        assert_eq!(steps.len(), 2);
        // The mode: two side by side (a group step), Team up first visit.
        assert_eq!(
            (steps[0].kind, steps[0].key.as_str(), steps[0].options.len()),
            (StepKind::Group, mode::KEY, 2)
        );
        let ids: Vec<&str> = steps[0].options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["versus", "team"]);
        assert_eq!(card.answer(mode::KEY), Some("team"));
        // The machine: each player's own, all five, each with its picture.
        assert_eq!(
            (steps[1].kind, steps[1].key.as_str(), steps[1].options.len()),
            (StepKind::PerPlayer, MACHINE, Tool::PICKS.len())
        );
        for (o, t) in steps[1].options.iter().zip(Tool::PICKS) {
            assert_eq!(tool_from_id(&o.id), Some(t));
            let img = o.image.as_deref().unwrap();
            assert!(
                std::path::Path::new(&format!("{}/assets/{img}", env!("CARGO_MANIFEST_DIR")))
                    .exists(),
                "{img}"
            );
            assert!(!o.label.chars().any(|c| c.is_ascii_digit()));
        }
        for s in 0..MAX_PLAYERS {
            assert_eq!(card.seat_answer(MACHINE, s), Some("drum"));
        }
        assert_eq!(
            play_card(Tool::Claw).seat_answer(MACHINE, 1),
            Some("grabber")
        );
        // The mode is asked only with two seated; the machine always.
        let mut rail = Rail::new(card_steps(Tool::Drum).into());
        for (n, live) in [(1usize, vec![1usize]), (2, vec![0, 1])] {
            rail.held = Some(n);
            assert_eq!(rail.live_steps(), live, "{n} seated");
        }
    }

    fn bot_match(two: bool, seed: u64) -> Match {
        let mut coach = Coach::default();
        let mut ai_r = Robot::new(None, FOES[0].tool, FOES[0].paint);
        ai_r.dmg_mult = damage_mult(coach.skill);
        let second = if two {
            Robot::new(Some(1), Tool::PICKS[(seed as usize + 2) % 5], 1)
        } else {
            ai_r
        };
        let mut m = Match::new([
            Robot::new(Some(0), Tool::PICKS[seed as usize % 5], 0),
            second,
        ]);
        let mut bots = [Brain::new(0.75, seed), Brain::new(0.75, seed + 1)];
        let mut ai = Brain::foe(&FOES[0], coach.skill, seed + 2);
        let mut ev = Vec::new();
        let dt = 1.0 / 30.0;
        while m.phase != Phase::Done && m.total < 400.0 {
            let r = m.bout.robots.clone();
            let b = if two {
                bots[1].intent(&r[1], &r[0], dt)
            } else {
                ai.intent(&r[1], &r[0], dt)
            };
            let it = [bots[0].intent(&r[0], &r[1], dt), b];
            if let Some(p) = m.step(it, dt, &mut ev) {
                if p == Phase::BoutEnd && !two {
                    coach.after_bout(Coach::child_won(m.last().unwrap(), 0));
                }
                if p == Phase::Countdown && !two {
                    let f = FOES[m.bout_no % FOES.len()];
                    m.bout.robots[1].tool = f.tool;
                    m.bout.robots[1].dmg_mult = damage_mult(coach.skill);
                    ai = Brain::foe(&f, coach.skill, seed + 3 + m.bout_no as u64);
                }
            }
            // Nobody is ever out, and power never drops below the floor.
            assert!(
                m.bout
                    .robots
                    .iter()
                    .all(|r| r.out.is_none() && r.power >= arena::FLOOR - 1e-3)
            );
            ev.clear();
        }
        m
    }

    #[test]
    fn autoplay_bots_finish_solo_and_two_player_matches() {
        let most = BOUTS as f32 * (COUNTDOWN_SECS + BOUT_SECS + BOUT_END_SECS)
            + (BOUTS - 1) as f32 * REPAIR_SECS
            + 1.0;
        for two in [false, true] {
            for seed in 0..8 {
                let m = bot_match(two, seed * 5);
                assert_eq!(m.phase, Phase::Done, "two {two} seed {seed}");
                assert_eq!(m.results.len(), BOUTS);
                assert!(m.total <= most, "{}", m.total);
            }
        }
    }

    #[test]
    fn the_timing_fits_two_to_three_minutes() {
        let most = BOUTS as f32 * (COUNTDOWN_SECS + BOUT_SECS + BOUT_END_SECS)
            + (BOUTS - 1) as f32 * REPAIR_SECS;
        assert!((150.0..=185.0).contains(&most), "{most}");
        let bout = COUNTDOWN_SECS + BOUT_SECS + BOUT_END_SECS;
        assert!((45.0..=60.0).contains(&bout), "{bout}");
    }

    /// The camera keeps the player's own machine in view through a launch
    /// that throws it up and over.
    #[test]
    fn the_camera_keeps_your_machine_through_a_launch() {
        let mut me = Robot::new(Some(0), Tool::Drum, 0);
        let mut foe = Robot::new(None, Tool::Flipper, 1);
        me.pos = Vec2::new(0.3, 1.2);
        foe.pos = Vec2::new(0.0, -0.6);
        me.yaw = 0.2;
        let heading = me.yaw;
        let field = Vec2::new(1920.0, 1080.0);
        for k in 0..30 {
            // Up to 1.6 units high, tumbling, its own yaw spun about.
            let t = k as f32 / 29.0;
            me.lift = 1.6 * (t * std::f32::consts::PI).sin();
            me.roll = -std::f32::consts::PI * t;
            me.yaw = 0.2 + 2.0 * t;
            let cam = chase_cam(&me, &foe, heading, false, 0.0);
            let p = world::v2(me.pos, me.lift * WORLD + 0.15);
            let s = cam.project(p, field).expect("in front of the camera");
            assert!(
                s.x.abs() < field.x * 0.45 && s.y.abs() < field.y * 0.45,
                "t {t}: {s:?}"
            );
            let f = world::v2(foe.pos, 0.15);
            let sf = cam.project(f, field).expect("the other machine in front");
            assert!(
                sf.x.abs() < field.x * 0.5 && sf.y.abs() < field.y * 0.5,
                "t {t}: other at {sf:?}"
            );
        }
    }

    /// In split, each half keeps its own machine in view through whole
    /// autoplay bouts (random throws, flips, rams, the other machine on its
    /// wheels or not). It checks the camera
    /// as drawn (eased, as `cameras` eases it), your machine's bounding box
    /// on screen, and that the other machine never covers more than half of
    /// that box for more than 6 frames running (thrown up between your
    /// machine and the camera).
    #[test]
    fn the_split_camera_keeps_your_own_machine_through_random_bouts() {
        let half = Vec2::new(960.0, 1080.0);
        let (mut all_frames, mut all_covered, mut tested_over, mut tested_punch, mut all_cramped) =
            (0, 0, 0, 0, 0u32);
        for seed in 0..12u64 {
            let tools = [
                Tool::PICKS[seed as usize % 5],
                Tool::PICKS[(seed as usize + 2) % 5],
            ];
            let mut m = Match::new([
                Robot::new(Some(0), tools[0], 0),
                Robot::new(Some(1), tools[1], 2),
            ]);
            let mut bots = [
                Brain::new(0.75, seed * 3 + 1),
                Brain::new(0.75, seed * 3 + 2),
            ];
            let mut heading = [m.bout.robots[0].yaw, m.bout.robots[1].yaw];
            let mut cams = [Camera3::default(), Camera3::default()];
            let mut init = true;
            let mut ev = Vec::new();
            let dt = 1.0 / 30.0;
            let (mut frames, mut lost, mut run, mut worst, mut edge, mut erun, mut eworst) =
                (0, 0, [0; 2], 0, 0u32, [0u32; 2], 0u32);
            // Out of the middle 92% of the half (cramped against its edge).
            let (mut cramped, mut want_cramped) = (0u32, 0u32);
            let (mut covered, mut crun, mut cworst) = (0, [0; 2], 0);
            // The punch-in after a launch, as the game runs it (every
            // launch here, not only the rare slow-motion ones).
            let mut punch: [Option<f32>; 2] = [None, None];
            while m.total < 60.0 {
                let r = m.bout.robots.clone();
                let it = [
                    bots[0].intent(&r[0], &r[1], dt),
                    bots[1].intent(&r[1], &r[0], dt),
                ];
                m.step(it, dt, &mut ev);
                for e in &ev {
                    if let Event::Hit {
                        by,
                        on,
                        kind,
                        blocked: false,
                        ..
                    } = *e
                    {
                        if kind == Move::Flip
                            || (kind == Move::Spin && m.bout.robots[on].lift > 0.3)
                        {
                            punch[by] = Some(0.0);
                            tested_punch += 1;
                        }
                    }
                }
                ev.clear();
                for p in punch.iter_mut() {
                    *p = p.map(|t| t + dt).filter(|t| *t < SLOWMO_SECS + 0.6);
                }
                if m.phase != Phase::Fight {
                    init = true;
                    continue;
                }
                let r = m.bout.robots.clone();
                for i in 0..2 {
                    let me = &r[i];
                    let foe = &r[1 - i];
                    // The heading eases after the machine as `cameras` does.
                    if init {
                        heading[i] = me.yaw;
                    } else if me.lift < 0.05 && me.upside.is_none() && wrap(me.roll).abs() < 0.3 {
                        heading[i] = wrap(
                            heading[i] + wrap(me.yaw - heading[i]) * (1.0 - (-dt * 3.0f32).exp()),
                        );
                    }
                    let k = punch[i].map_or(0.0, |t| {
                        (t / 0.25)
                            .min(1.0)
                            .min(((SLOWMO_SECS + 0.6 - t) / 0.5).clamp(0.0, 1.0))
                    });
                    let want = chase_cam(me, foe, heading[i], true, k);
                    let over = over_factor(me, foe);
                    if over > 0.5 {
                        tested_over += 1;
                    }
                    let rate = if k > 0.0 {
                        6.0
                    } else {
                        follow_rate(&cams[i], me, over, true)
                    };
                    ease_cam(&mut cams[i], &want, dt, rate, init);
                    let cam = &cams[i];
                    // Your machine's box on screen, mostly inside your half.
                    let ok = screen_box(cam, me, half).is_some_and(|(lo, hi)| {
                        let c = (lo + hi) * 0.5;
                        c.x.abs() < half.x * 0.48
                            && c.y.abs() < half.y * 0.48
                            && (hi - lo).x > 4.0
                            && (hi - lo).y > 4.0
                    });
                    // Well inside (not only a corner at the edge).
                    let well = on_screen(cam, me, half) > 0.6;
                    cramped += (k == 0.0 && !within(cam, me, half, 0.92)) as u32;
                    want_cramped += (k == 0.0 && !within(&want, me, half, 0.92)) as u32;
                    edge += !well as u32;
                    erun[i] = if well { 0 } else { erun[i] + 1 };
                    eworst = eworst.max(erun[i]);
                    frames += 1;
                    if ok {
                        run[i] = 0;
                    } else {
                        lost += 1;
                        run[i] += 1;
                        worst = worst.max(run[i]);
                    }
                    if cover(cam, me, foe, half) > 0.5 {
                        covered += 1;
                        crun[i] += 1;
                        cworst = cworst.max(crun[i]);
                    } else {
                        crun[i] = 0;
                    }
                }
                init = false;
            }
            println!(
                "seed {seed}: lost {lost}/{frames}, only partly in view {edge} (longest {eworst}), cramped {cramped} (wanted {want_cramped}), worst run {worst}, covered run {cworst}"
            );
            all_cramped += cramped;
            assert!(
                lost * 100 <= frames,
                "seed {seed}: own machine out of its half in {lost} of {frames} frames"
            );
            assert!(worst <= 6, "seed {seed}: lost for {worst} frames running");
            // Only a corner or edge in view (under 60% of its box): rare and
            // brief (without the whole-machine framing, up to 24% of a
            // bout and 15 s running).
            assert!(
                edge as usize * 25 <= frames as usize,
                "seed {seed}: only partly in view in {edge} of {frames} frames"
            );
            assert!(
                eworst <= 45,
                "seed {seed}: only partly in view for {eworst} frames running"
            );
            assert!(
                cworst <= 6,
                "seed {seed}: hidden behind the other machine for {cworst} frames running ({covered} in all)"
            );
            all_frames += frames;
            all_covered += covered;
        }
        println!(
            "split camera: {all_covered} covered of {all_frames} half-frames; {tested_over} with the other machine up close; {tested_punch} punch-ins; {all_cramped} cramped (out of the middle 92%, outside a punch-in)"
        );
        assert!(tested_over > 0, "the bouts never threw a machine up close");
        assert!(tested_punch > 0, "the bouts never launched");
        // Cramped against the half's edge (outside the middle 92%) in
        // at most 5% of frames (11.6% without the roomy framing).
        assert!(
            all_cramped as usize * 20 <= all_frames as usize,
            "cramped in {all_cramped} of {all_frames} half-frames"
        );
    }

    /// The thrown-over case itself: the other machine flipped up and over
    /// right in front of yours, between it and the camera.
    #[test]
    fn the_camera_looks_over_a_machine_thrown_at_it() {
        let half = Vec2::new(960.0, 1080.0);
        let mut me = Robot::new(Some(0), Tool::Flipper, 0);
        let mut foe = Robot::new(Some(1), Tool::Wedge, 2);
        me.pos = Vec2::ZERO;
        me.yaw = 0.0;
        let fwd = Vec2::new(me.yaw.sin(), -me.yaw.cos());
        // Without, and with the punch-in (your own throw).
        for punch in [0.0, 1.0] {
            let mut cam = Camera3::default();
            let mut init = true;
            let mut run = 0;
            for k in 0..60 {
                let t = k as f32 / 59.0;
                // Thrown from in front, up over the flipper and down behind it.
                foe.pos = fwd * (1.6 - 3.6 * t);
                foe.lift = 2.2 * (t * std::f32::consts::PI).sin();
                foe.roll = std::f32::consts::PI * t * 1.5;
                let want = chase_cam(&me, &foe, me.yaw, true, punch);
                ease_cam(
                    &mut cam,
                    &want,
                    1.0 / 30.0,
                    if punch > 0.0 {
                        6.0
                    } else {
                        chase_rate(over_factor(&me, &foe))
                    },
                    init,
                );
                init = false;
                let c = cover(&cam, &me, &foe, half);
                run = if c > 0.5 { run + 1 } else { 0 };
                assert!(
                    run <= 6,
                    "punch {punch} t {t}: covered {c:.2} for {run} frames"
                );
                assert!(
                    screen_box(&cam, &me, half).is_some(),
                    "punch {punch} t {t}: own machine behind the camera"
                );
            }
        }
    }

    /// The bell's wide shot holds both machines, wherever they are.
    #[test]
    fn the_bell_shows_both_machines_wide() {
        let half = Vec2::new(960.0, 1080.0);
        let mut a = Robot::new(Some(0), Tool::Drum, 0);
        let mut b = Robot::new(Some(1), Tool::Hammer, 2);
        for (pa, pb, yaw) in [
            (Vec2::new(0.0, 1.0), Vec2::new(0.0, -1.0), 0.0),
            (Vec2::new(-4.5, -4.5), Vec2::new(4.5, 4.0), 2.0),
            (Vec2::new(6.5, 0.0), Vec2::new(6.5, 1.5), -1.2),
        ] {
            a.pos = pa;
            b.pos = pb;
            for split in [true, false] {
                let field = if split {
                    half
                } else {
                    Vec2::new(1920.0, 1080.0)
                };
                let cam = wide_cam(&a, &b, yaw, split, 0.0);
                for r in [&a, &b] {
                    let p = cam.project(world::v2(r.pos, 0.2), field).expect("in front");
                    assert!(
                        p.x.abs() < field.x * 0.5 && p.y.abs() < field.y * 0.5,
                        "{pa:?} {pb:?} split {split}: {p:?}"
                    );
                }
            }
        }
    }

    /// The final bout has its own look; the rest are Pit Lights.
    #[test]
    fn the_final_bout_has_its_own_look() {
        assert_ne!(pit::FOUNDRY, pit::PIT_LIGHTS);
        assert!(pit::FOUNDRY.rain && !pit::PIT_LIGHTS.rain);
        assert!(
            pit::FOUNDRY.spot[2] < pit::FOUNDRY.spot[0] * 0.5,
            "sodium-warm"
        );
    }

    #[test]
    fn the_finish_never_counts_bouts_and_titles_come_from_play() {
        let mut r = Robot::new(Some(0), Tool::Flipper, 0);
        r.stats.launches = 4;
        r.stats.hits = 5;
        assert_eq!(Showdown::driver_title(&r), "Launch Master");
        let h = Showdown::highlights(&r);
        assert!(
            h == "Sent machines flying" && !h.chars().any(|c| c.is_ascii_digit()),
            "{h}"
        );
        // The bell's line praises each driver for their own bout.
        let mut d = arena::Stats::default();
        assert_eq!(bout_praise("Red", d), "Red: great driving!");
        d.hits = 3;
        assert_eq!(bout_praise("Red", d), "Red: 3 big hits!");
        d.launches = 1;
        assert_eq!(bout_praise("Blue", d), "Blue: a huge flip!");
        for w in ["took", "won", "beat", "lost"] {
            assert!(!bout_praise("Red", d).to_lowercase().contains(w));
        }
        let none = Robot::new(Some(1), Tool::Drum, 0);
        assert_eq!(Showdown::driver_title(&none), "Steady Driver");
        assert!(!Showdown::highlights(&none).contains('0'));
    }

    #[test]
    fn every_spoken_line_is_listed_and_kind() {
        let lines =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/say-lines.txt")).unwrap();
        let listed: Vec<&str> = lines
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| l.split_once('|').map_or(l, |(_, t)| t))
            .collect();
        for l in &listed {
            let low = l.to_lowercase();
            for bad in [
                "lose", "lost", "miss", "defeat", "fail", "destroy", "kill", "loser", "beat ",
            ] {
                assert!(!low.contains(bad), "{l}");
            }
            assert!(!l.starts_with("Bout to"), "{l}");
        }
        let mut said: Vec<String> = Tool::PICKS.iter().map(|t| t.how().to_string()).collect();
        said.extend((0..3).map(|n| bout_title(n).to_string()));
        for s in [
            "What a bout!",
            "Champion drivers!",
            "Champion driver!",
            "Champion team!",
            "Huge flip!",
            "Over it goes!",
            "Try your machine's own move!",
            "Tag team!",
            "Here comes Big Iron!",
        ] {
            said.push(s.to_string());
        }
        for w in [Winner::Cleared, Winner::Even, Winner::Robot(0)] {
            for coop in [false, true] {
                for players in [1, 2] {
                    for boss in [false, true] {
                        said.push(bell_headline(w, coop, players, boss).to_string());
                    }
                }
            }
        }
        for s in said {
            assert!(listed.contains(&s.as_str()), "{s} is in say-lines.txt");
        }
    }

    /// Every bell's headline is shared: versus is always "What a bout!"
    /// (nobody's win is announced); co-op celebrates the team.
    #[test]
    fn the_bell_is_shared_and_co_op_celebrates_together() {
        for w in [Winner::Robot(0), Winner::Robot(1), Winner::Even] {
            assert_eq!(bell_headline(w, false, 2, false), "What a bout!");
        }
        assert_eq!(bell_headline(Winner::Cleared, true, 2, false), "Together!");
        assert_eq!(
            bell_headline(Winner::Cleared, true, 1, false),
            "Powered down!"
        );
        assert_eq!(
            bell_headline(Winner::Cleared, true, 2, true),
            "Big Iron is down!"
        );
        // The bell before the team powered it down: still a cheer.
        assert_eq!(bell_headline(Winner::Even, true, 2, false), "What a bout!");
        let mut d = arena::Stats::default();
        d.tags = 2;
        d.hits = 5;
        assert_eq!(bout_praise("Blue", d), "Blue: 2 tag-team hits!");
        let mut r = Robot::new(Some(1), Tool::Drum, 0);
        r.stats.tags = 3;
        r.stats.hits = 4;
        assert_eq!(Showdown::driver_title(&r), "Tag Team Hero");
    }

    /// Co-op with two players (split): each half keeps its own machine in
    /// view through whole random bouts against the computer's machine and
    /// Big Iron (three machines in the pit, the boss half as big again).
    #[test]
    fn the_split_camera_keeps_your_own_machine_in_co_op() {
        let half = Vec2::new(960.0, 1080.0);
        let (mut all, mut all_lost, mut all_covered) = (0u32, 0u32, 0u32);
        for seed in 0..6u64 {
            let players = vec![
                Robot::new(Some(0), Tool::PICKS[seed as usize % 5], 0),
                Robot::new(Some(1), Tool::PICKS[(seed as usize + 3) % 5], 2),
            ];
            let mut m = Match::coop(players, 0.4);
            // Half the seeds go straight to Big Iron's bout.
            if seed % 2 == 1 {
                m.bout_no = arena::BOUTS - 1;
                let p: Vec<Robot> = m
                    .bout
                    .robots
                    .iter()
                    .filter(|r| r.slot.is_some())
                    .cloned()
                    .collect();
                m.restart_bout(p);
            }
            let mut bots = [
                Brain::new(0.75, seed * 3 + 1),
                Brain::new(0.75, seed * 3 + 2),
            ];
            let mut ai = coop::brain(m.bout_no, 0.4, seed);
            let mut heading = [0.0f32; 2];
            let mut cams = [Camera3::default(), Camera3::default()];
            let mut init = true;
            let mut ev = Vec::new();
            let dt = 1.0 / 30.0;
            let (mut run, mut worst, mut crun, mut cworst) = ([0u32; 2], 0u32, [0u32; 2], 0u32);
            while m.total < 50.0 && m.phase != Phase::Done {
                let r = m.bout.robots.clone();
                let mut it = vec![arena::Intent::default(); r.len()];
                for i in 0..2 {
                    it[i] = bots[i].intent(&r[i], &r[m.bout.foe_of(i)], dt);
                }
                it[2] = ai.intent(&r[2], &r[m.bout.foe_of(2)], dt);
                if m.step(&it, dt, &mut ev) == Some(Phase::Countdown) {
                    ai = coop::brain(m.bout_no, 0.4, seed + 9);
                }
                ev.clear();
                if m.phase != Phase::Fight {
                    init = true;
                    continue;
                }
                let r = m.bout.robots.clone();
                for i in 0..2 {
                    let me = &r[i];
                    let foe = &r[m.bout.foe_of(i)];
                    if init {
                        heading[i] = me.yaw;
                    } else if me.lift < 0.05 && me.upside.is_none() && wrap(me.roll).abs() < 0.3 {
                        heading[i] = wrap(
                            heading[i] + wrap(me.yaw - heading[i]) * (1.0 - (-dt * 3.0f32).exp()),
                        );
                    }
                    let want = chase_cam_with(me, foe, Some(&r[1 - i]), heading[i], true, 0.0);
                    let over = over_factor(me, foe);
                    let rate = follow_rate(&cams[i], me, over, true);
                    ease_cam(&mut cams[i], &want, dt, rate, init);
                    let ok = screen_box(&cams[i], me, half).is_some_and(|(lo, hi)| {
                        let c = (lo + hi) * 0.5;
                        c.x.abs() < half.x * 0.48 && c.y.abs() < half.y * 0.48
                    });
                    all += 1;
                    if ok {
                        run[i] = 0;
                    } else {
                        all_lost += 1;
                        run[i] += 1;
                        worst = worst.max(run[i]);
                    }
                    // Hidden behind the machine it's after, or its teammate.
                    let mate = &r[1 - i];
                    let c = cover(&cams[i], me, foe, half).max(cover(&cams[i], me, mate, half));
                    if c > 0.5 {
                        all_covered += 1;
                        crun[i] += 1;
                        cworst = cworst.max(crun[i]);
                    } else {
                        crun[i] = 0;
                    }
                }
                init = false;
            }
            println!("co-op seed {seed}: lost run {worst}, covered run {cworst}");
            assert!(
                worst <= 6,
                "seed {seed}: own machine lost for {worst} frames running"
            );
            assert!(
                cworst <= 12,
                "seed {seed}: hidden for {cworst} frames running"
            );
        }
        println!("co-op split camera: lost {all_lost}, covered {all_covered} of {all} half-frames");
        assert!(all_lost * 100 <= all, "lost in {all_lost} of {all}");
        assert!(all_covered * 50 <= all, "covered in {all_covered} of {all}");
    }
}
