//! Skybound: spread your arms and fly together through a night sky of
//! floating islands (docs/SKYBOUND.md).
//!
//! Everyone flies as their own winged figure (the engine's FLYER avatar,
//! posed from their body), seen from behind:
//! - arms out to glide, tip them (or lean) to turn, flap to climb, arms
//!   down to dive (pilot.rs);
//! - one 2 1/2 minute flight along a route (course.rs): climb out of a
//!   cloud bank into the moonlit archipelago, follow the Wisp River,
//!   thread the Ring Arches, dive through the Great Island's glowing
//!   grotto, run under the aurora and glide home to the nest island;
//! - together (flock.rs): tuck in behind someone and their slipstream
//!   carries you; when the whole flock is close it flies faster, wisps
//!   count double and the ribbons braid; a ring everyone flies through is
//!   a flock ring. The count is shared ("wisps together").
//! - at the nest: everyone's flyer lands on the island under the aurora,
//!   then the celebration (no end-of-game photo, 2026-11-12).
//!
//! Positive only: nothing is missed or lost, nobody crashes (soft walls
//! and a gentle pull keep everyone with the flock), personal counts are
//! never compared. Players are told apart by colour.
//!
//! Setup is the SDK's shared Play Card (docs/SETUP.md in DadTainment)
//! with nothing to choose: its title, its goal line and the core's ready
//! check (raise a hand), then the core's count-in with Skybound's start
//! line. Behind it the flyers stand on the launch rock over the four moves.
//!
//! Screens: Title (the launch rock, behind the card) -> Flight -> Landing
//! -> End (the celebration; then the core's end band: KEEP PLAYING flies
//! again, GO BACK goes home). The core's back choice from a flight (or its
//! end) goes back to the card.
//!
//! Start options (DAD_GAME_ARGS): skip=1 (straight into the flight, with
//! the card taking over once it ends: screenshots),
//! at=<metres> (start the flight that far along: screenshots of a part),
//! freeze=<secs> (the flight stops moving then:
//! screenshots), clouds=0 (no cloud pass: comparisons and timing),
//! apart=<m> (the bots fly that far apart, until apart_until=<secs>: the
//! split screen's test).
//!
//! Two flyers drifting apart split the screen (`SplitView`): past 14 m
//! apart a divider slides in from the right-hand flyer's side and each
//! half eases to a camera behind its own flyer (each with its own clouds);
//! back within 8 m it slides away again, the cameras easing back into the
//! shared one. At least 2 s between changes (no flicker). Solo is always
//! the whole screen.

mod course;
mod flock;
mod islands;
mod pilot;
mod quality;
mod sky;
mod ui;
mod world;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Card, Quat, Scene3d, Vec3, look_rotation};
use dadtainment_sdk::ui::{
    Announcer, CardEvent, PlayCard, cream, gold, muted, player_light, player_name, z,
};
use dadtainment_sdk::{Color, Ctx, Game, Music, Node, Shape, Tf, Vec2, export_game};

use course::{Course, IslandKind, LENGTH, Part};
use flock::{Event, Flock, MAX_PLAYERS};
use pilot::{Bot, Controls, Frame, Pilot};
use quality::Governor;
use sky::Sky;
use ui::{legend_strip, moon_teal, panel};
use world::World;

/// The music's and the wind's volumes.
const MUSIC_VOLUME: f32 = 0.45;
const WIND_VOLUME: f32 = 0.3;
/// Catching wisps: a soft shimmer (a loop) swells with the catch rate and
/// fades after; this loud at most.
const SHIMMER_VOLUME: f32 = 0.4;
/// Each catch adds this much shimmer (0..1); it fades over this long (s).
const SHIMMER_STEP: f32 = 0.3;
const SHIMMER_FADE: f32 = 0.9;
/// A run of catches (each within this long, s, of the last) of at least
/// this many ends with one gentle note.
const RUN_GAP: f32 = 1.2;
const RUN_NOTE: u32 = 4;

/// The card's goal line (one line, clear of the title).
const GOAL: &str = "Spread your arms and fly to the nest";

/// The Play Card: no steps (nothing to choose), so it is the title, the
/// goal line and the ready check; the core's count-in shows the start
/// line. The flyers on the launch rock are the players' own figures, so
/// no ghosts.
fn play_card() -> PlayCard {
    PlayCard::new(GOAL)
        .title(&[("SKYBOUND", Color::srgb(0.8, 0.97, 1.0))])
        .start_line(
            "Spread your wings and fly!",
            "Spread your wings and fly together!",
        )
        .ghosts(false)
}

/// The flyers' figures: the engine's sculpted avatar with wings along the
/// arms, translucent from behind with a solid rim in their colour.
fn flyer_avatar(flags: u8) -> Avatar3d {
    Avatar3d {
        style: op::AV3_FLYER,
        view: op::AV3_BEHIND,
        alpha: 0.7,
        rim: 1.3,
        outline: 0.012,
        variant: 255,
        flags: flags | op::AV3F_STARLIGHT,
    }
}

/// The flyers' 3D figures on the nest, facing the camera.
fn landing_avatars(ctx: &mut Ctx) {
    ctx.player_card(
        None,
        &Card {
            mode: op::CARD_OFF,
            ..Card::default()
        },
    );
    ctx.avatar3d(
        None,
        &Avatar3d {
            view: op::AV3_FRONT,
            alpha: 1.0,
            ..flyer_avatar(op::AV3F_SHADOW | op::AV3F_CONTACT)
        },
    );
}

/// A little figure doing one of the four moves (0 glide, 1 turn, 2 climb,
/// 3 dive), about 100 px tall, centred.
fn move_figure(which: usize) -> Shape {
    let c = cream();
    let accent = Color::srgba(0.75, 0.9, 1.0, 0.8);
    let mut s = Shape::new();
    let shoulder = Vec2::new(0.0, 16.0);
    let hips = Vec2::new(0.0, -14.0);
    s.circle(Vec2::new(0.0, 33.0), 11.0, c);
    s.capsule(shoulder + Vec2::Y * 4.0, hips, 8.0, c);
    s.capsule(hips, Vec2::new(-10.0, -46.0), 7.0, c);
    s.capsule(hips, Vec2::new(10.0, -46.0), 7.0, c);
    let hands: [Vec2; 2] = match which {
        0 => [Vec2::new(-48.0, 16.0), Vec2::new(48.0, 16.0)],
        1 => [Vec2::new(-42.0, 36.0), Vec2::new(42.0, -4.0)],
        2 => [Vec2::new(-34.0, 50.0), Vec2::new(34.0, 50.0)],
        _ => [Vec2::new(-22.0, -24.0), Vec2::new(22.0, -24.0)],
    };
    for h in hands {
        s.capsule(shoulder, h, 6.0, c);
    }
    match which {
        // Wing feathers along the arms.
        0 => {
            for side in [-1.0f32, 1.0] {
                for k in 0..3 {
                    let x = side * (18.0 + k as f32 * 11.0);
                    s.line(
                        Vec2::new(x, 12.0),
                        Vec2::new(x + side * 4.0, 0.0),
                        3.0,
                        accent,
                    );
                }
            }
        }
        // A curved arrow: the way it turns.
        1 => {
            for k in 0..6 {
                let (a0, a1) = (k as f32 * 0.22 + 0.4, (k + 1) as f32 * 0.22 + 0.4);
                s.line(
                    Vec2::new(a0.cos(), a0.sin()) * 52.0 + Vec2::new(0.0, 4.0),
                    Vec2::new(a1.cos(), a1.sin()) * 52.0 + Vec2::new(0.0, 4.0),
                    3.0,
                    accent,
                );
            }
        }
        // Flap marks beside the hands.
        2 => {
            for side in [-1.0f32, 1.0] {
                for k in 0..2 {
                    let y = 40.0 - k as f32 * 14.0;
                    s.line(
                        Vec2::new(side * 44.0, y),
                        Vec2::new(side * 54.0, y - 6.0),
                        3.0,
                        accent,
                    );
                }
            }
        }
        // An arrow down beside the figure.
        _ => {
            s.line(Vec2::new(40.0, 30.0), Vec2::new(40.0, -24.0), 4.0, accent);
            s.poly(
                &[
                    Vec2::new(30.0, -20.0),
                    Vec2::new(50.0, -20.0),
                    Vec2::new(40.0, -36.0),
                ],
                accent,
            );
        }
    }
    s
}

/// Where the title's flyers stand: on a little rock above the cloud bank.
fn launch(course: &Course) -> (Vec3, Vec3) {
    let p = course.at(0.0);
    (p.pos + Vec3::Y * 95.0 + p.fwd * 8.0, p.fwd)
}

/// The seated players, by slot.
fn seated(ctx: &Ctx) -> Vec<usize> {
    let mut v: Vec<usize> = ctx
        .players()
        .map(|b| b.slot)
        .filter(|&s| s < MAX_PLAYERS)
        .collect();
    v.sort_unstable();
    v
}

/// Places the seated flyers standing in a row (title, ready, photo); a
/// lone flyer stands in the middle.
fn stand_in_row(ctx: &mut Ctx, centre: Vec3, facing: Vec3, gap: f32) {
    let slots = seated(ctx);
    let right = facing.cross(Vec3::Y).normalize();
    let n = slots.len().max(1) as f32;
    for (k, &slot) in slots.iter().enumerate() {
        let x = (k as f32 - (n - 1.0) * 0.5) * gap;
        ctx.avatar3d_place(
            slot,
            centre + right * x,
            look_rotation(facing, Vec3::Y),
            1.0,
            gap * 0.4,
        );
    }
}

// ---- the flight -----------------------------------------------------------

/// The flight's words on screen: the shared count, each flyer's own (with
/// company), and a caption for each part of the route.
struct Hud {
    /// The chip behind the count (hidden with it until the first wisp).
    chip: Node,
    shared: Node,
    mine: [Node; MAX_PLAYERS],
    caption: Node,
    caption_age: f32,
    shown: (u32, [u32; MAX_PLAYERS]),
    nodes: Vec<Node>,
}

/// "No count shown" for a flyer's own count.
const HIDDEN: u32 = u32::MAX - 1;

impl Hud {
    fn spawn(ctx: &mut Ctx) -> Hud {
        let mut nodes = Vec::new();
        let chip = ctx.mesh(&panel(Vec2::new(430.0, 84.0), moon_teal()), false);
        let chip = ctx.spawn_mesh(chip, None, Tf::at(-700.0, 470.0, z::HUD));
        ctx.set_visible(chip, false);
        nodes.push(chip);
        // (Blank until the first wisp: never a "0 wisps".)
        let shared = ctx.spawn_text(
            "",
            44.0,
            Color::WHITE,
            4.0,
            None,
            Tf::at(-700.0, 470.0, z::HUD + 0.5),
        );
        let mine = std::array::from_fn(|k| {
            ctx.spawn_text(
                "",
                40.0,
                player_light(k),
                4.0,
                None,
                Tf::at(-850.0 + k as f32 * 100.0, 395.0, z::HUD),
            )
        });
        let caption = ctx.spawn_text("", 56.0, cream(), 6.0, None, Tf::at(0.0, 330.0, z::HUD));
        nodes.extend(mine);
        nodes.push(shared);
        nodes.push(caption);
        Hud {
            chip,
            shared,
            mine,
            caption,
            caption_age: 99.0,
            shown: (u32::MAX, [u32::MAX; MAX_PLAYERS]),
            nodes,
        }
    }

    fn caption(&mut self, ctx: &mut Ctx, text: &str) {
        ctx.set_text(self.caption, text);
        self.caption_age = 0.0;
    }

    fn update(&mut self, ctx: &mut Ctx, flock: &Flock) {
        let n = flock.count();
        if flock.shared != self.shown.0 {
            self.shown.0 = flock.shared;
            let word = if flock.shared == 1 { "wisp" } else { "wisps" };
            let text = match (flock.shared, n > 1) {
                (0, _) => String::new(),
                (k, true) => format!("{k} {word} together"),
                (k, false) => format!("{k} {word}"),
            };
            ctx.set_text(self.shared, &text);
            ctx.set_visible(self.chip, flock.shared > 0);
        }
        for slot in 0..MAX_PLAYERS {
            let f = flock.flyers[slot];
            let w = if f.on && n > 1 && f.wisps > 0 {
                f.wisps
            } else {
                HIDDEN
            };
            if w != self.shown.1[slot] {
                self.shown.1[slot] = w;
                ctx.set_text(
                    self.mine[slot],
                    &if w == HIDDEN {
                        String::new()
                    } else {
                        w.to_string()
                    },
                );
            }
        }
        self.caption_age += ctx.dt();
        let a = if self.caption_age < 3.0 {
            1.0
        } else {
            (1.0 - (self.caption_age - 3.0) / 0.6).max(0.0)
        };
        ctx.set_text_color(self.caption, cream().with_alpha(a));
    }

    fn despawn(self, ctx: &mut Ctx) {
        for n in self.nodes {
            ctx.despawn(n);
        }
    }
}

struct Flight {
    flock: Flock,
    pilots: [Pilot; MAX_PLAYERS],
    bots: [Bot; MAX_PLAYERS],
    cam_pos: Vec3,
    cam_look: Vec3,
    roll: f32,
    fov: f32,
    split: SplitView,
    part: Part,
    hud: Hud,
    clock: f32,
    /// When a slipstream was last named (not every time).
    wake_said: f32,
    wind: Music,
    /// The catch shimmer: its loop, its level (0..1), the run of catches
    /// so far and when the last was caught.
    shimmer: Music,
    sparkle: f32,
    run: u32,
    run_at: f32,
}

/// Split screen for two flyers far apart (`SplitView`): it splits when
/// they're more than SPLIT_AT apart (m; the shared camera then stands
/// ~19 m back and they're small at its edges), merges when they're within
/// MERGE_AT again, and either way only after SPLIT_HOLD s since the last
/// change (hysteresis: it never flickers). The divider slides over
/// SPLIT_SECS, eased.
const SPLIT_AT: f32 = 14.0;
const MERGE_AT: f32 = 8.0;
const SPLIT_HOLD: f32 = 2.0;
const SPLIT_SECS: f32 = 0.9;

/// Two flyers, one camera or two: whether a split is wanted, how long
/// since that last changed, how far the divider has come (0 one camera,
/// 1 two halves), who is on the left and right (slots, fixed while
/// split), each flyer's own camera (pos, look, roll), and the divider.
struct SplitView {
    want: bool,
    held: f32,
    k: f32,
    order: [usize; 2],
    pos: [Vec3; 2],
    look: [Vec3; 2],
    roll: [f32; 2],
    divider: Node,
}

impl SplitView {
    /// The eased share of the screen the right camera has (0..0.5).
    fn share(&self) -> f32 {
        let k = self.k.clamp(0.0, 1.0);
        0.5 * k * k * (3.0 - 2.0 * k)
    }

    /// The hysteresis: two flyers `gap` m apart; returns whether to split.
    fn decide(&mut self, two: bool, gap: f32, dt: f32) -> bool {
        self.held += dt;
        let want = two
            && if self.want {
                gap > MERGE_AT
            } else {
                gap > SPLIT_AT
            };
        if !two {
            self.want = false;
        } else if want != self.want && self.held >= SPLIT_HOLD {
            self.want = want;
            self.held = 0.0;
        }
        self.want
    }
}

/// A flyer's own camera: close behind it, like a lone flyer's.
fn own_chase(course: &Course, flock: &Flock, slot: usize) -> (Vec3, Vec3) {
    let f = flock.flyers[slot];
    let s = flock.s + f.ahead;
    let p = course.at(s);
    let focus = course.place(s, f.x, f.y);
    let fwd = (p.fwd + Vec3::Y * p.slope * 0.5).normalize();
    (
        focus - fwd * 6.5 + Vec3::Y * 2.6,
        focus + fwd * 25.0 - Vec3::Y * 3.0,
    )
}

/// Where the flight's camera wants to be: behind the flock (further back
/// the more it spreads), a lone flyer close.
fn chase(course: &Course, flock: &Flock) -> (Vec3, Vec3) {
    let (cx, cy, ca) = flock.centre();
    let s = flock.s + ca;
    let p = course.at(s);
    let focus = course.place(s, cx, cy);
    let spread = flock
        .active()
        .map(|(_, f)| ((f.x - cx).powi(2) + (f.y - cy).powi(2)).sqrt())
        .fold(0.0, f32::max);
    let (dist, up) = if flock.count() > 1 {
        (9.0 + spread * 0.7, 3.4 + spread * 0.12)
    } else {
        (5.6, 2.3)
    };
    let fwd = (p.fwd + Vec3::Y * p.slope * 0.5).normalize();
    (
        focus - fwd * dist + Vec3::Y * up,
        focus + fwd * 25.0 - Vec3::Y * 3.0,
    )
}

/// Where a bot heads: the next wisp or ring ahead of it, else its place
/// in the line.
fn bot_target(course: &Course, flock: &Flock, slot: usize, apart: f32) -> (f32, f32) {
    let f = flock.flyers[slot];
    let s = flock.s + f.ahead;
    if Part::at(flock.s) == Part::Climb {
        // Flap out of the cloud bank.
        return ((slot as f32 - 0.5) * 8.0, f.y + 8.0);
    }
    let ring = course
        .rings
        .iter()
        .find(|r| r.s > s + 4.0 && r.s < s + 70.0)
        .map(|r| (r.s, r.x, r.y));
    let wisp = course
        .wisps
        .iter()
        .enumerate()
        .find(|(i, w)| w.s > s + 4.0 && w.s < s + 40.0 && !flock.wisp_taken(*i))
        .map(|(_, w)| (w.s, w.x, w.y));
    // Red a little left of the line, Blue a little right (`apart`: that
    // far apart instead, the split screen's test).
    let spread = (slot as f32 - 0.5) * apart;
    match (ring, wisp) {
        (Some(r), Some(w)) if w.0 < r.0 - 15.0 => (w.1 + spread, w.2),
        (Some(r), _) => (r.1 + spread * 0.4, r.2),
        (None, Some(w)) => (w.1 + spread, w.2),
        _ => (spread, 0.0),
    }
}

// ---- the game -------------------------------------------------------------

enum Screen {
    /// An engine without the 3D tier: a polite message only.
    Update,
    Title {
        nodes: Vec<Node>,
        since: f32,
    },
    Flight(Box<Flight>),
    /// Landing on the nest under the aurora (no photo, 2026-11-12).
    Landing {
        since: f32,
        nodes: Vec<Node>,
    },
    End {
        nodes: Vec<Node>,
        since: f32,
    },
}

/// What the last flight did (the photo's caption and the end screen).
#[derive(Clone, Default)]
struct Last {
    shared: u32,
    flock_rings: u32,
    together_secs: f32,
    slots: Vec<usize>,
}

struct Skybound {
    screen: Screen,
    world: Option<World>,
    sky: Option<Sky>,
    announcer: Announcer,
    last: Last,
    flights: u32,
    start_at: f32,
    freeze: Option<f32>,
    /// The bots' spread (m) until a time (s): `apart`, `apart_until`.
    apart: (f32, f32),
    /// The quality tier, stepped down if the frames come too slowly.
    quality: Governor,
    /// A tier change's render-target sizes, waiting for a screen change.
    sizes_pending: bool,
    /// The Play Card: the title, the ready check, the core's count-in and
    /// end band, and the back choice.
    card: PlayCard,
    /// A `skip=1` flight, started without the card: the card takes over
    /// once it ends.
    skipped: bool,
}

impl Skybound {
    /// The launch rock behind the Play Card (it draws the title and the
    /// goal line, and runs the seats and the ready check): the flyers
    /// standing over the four moves, where the card's band would be (the
    /// card has no choices, so its band is empty).
    fn title(&mut self, ctx: &mut Ctx) -> Screen {
        if let Some(w) = self.world.as_mut() {
            w.reset(ctx);
        }
        ctx.player_card(
            None,
            &Card {
                mode: op::CARD_OFF,
                ..Card::default()
            },
        );
        let nodes = self.how_to(ctx, 225.0);
        self.stage_title(ctx);
        Screen::Title { nodes, since: 0.0 }
    }

    /// The four moves: each a little figure doing it, its word and a line
    /// (pictures on plain glass, not buttons).
    fn how_to(&mut self, ctx: &mut Ctx, y: f32) -> Vec<Node> {
        // One flat, faint strip behind all four: a picture legend, with
        // no chip frames that could look like buttons to hold.
        let size = Vec2::new(1640.0, 130.0);
        let strip = ctx.mesh(&legend_strip(size), false);
        let strip = ctx.spawn_mesh(strip, None, Tf::at(0.0, y, z::HUD));
        // (The core's marks over heads keep off the moves.)
        ctx.keep_clear(strip, size);
        let mut nodes = vec![strip];
        for (k, (word, line)) in [
            ("GLIDE", "arms out wide"),
            ("TURN", "tip your arms"),
            ("CLIMB", "flap!"),
            ("DIVE", "arms down"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = (k as f32 - 1.5) * 410.0;
            let figure = ctx.mesh(&move_figure(k), false);
            nodes.push(ctx.spawn_mesh(figure, None, Tf::at(x - 120.0, y, z::HUD + 0.3)));
            nodes.push(ctx.spawn_text(
                word,
                46.0,
                gold(),
                4.0,
                None,
                Tf::at(x + 50.0, y + 20.0, z::HUD + 0.5),
            ));
            nodes.push(ctx.spawn_text(
                line,
                30.0,
                cream(),
                3.0,
                None,
                Tf::at(x + 50.0, y - 26.0, z::HUD + 0.5),
            ));
        }
        nodes
    }

    /// The flyers on the launch rock, looking out over the clouds.
    fn stage_title(&mut self, ctx: &mut Ctx) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let (top, fwd) = launch(&world.course);
        ctx.avatar3d(None, &flyer_avatar(op::AV3F_SHADOW | op::AV3F_CONTACT));
        stand_in_row(ctx, top + Vec3::Y * 0.5, fwd, 1.5);
        // Low behind them: the flyers in the lower third, the sky above.
        let cam = sky::camera(
            top + Vec3::Y * 1.9 - fwd * 5.5,
            (fwd * 30.0 + Vec3::Y * 1.0).normalize(),
            0.0,
            52.0,
        );
        ctx.camera3d(&cam);
        world.stream(ctx, cam.pos, 1.0);
        world.prebuild(ctx);
        let aspect = ctx.field().x / ctx.field().y.max(1.0);
        if let Some(s) = &mut self.sky {
            s.set_split(ctx, false);
            s.update(ctx, &cam, aspect);
        }
    }

    fn start_flight(&mut self, ctx: &mut Ctx) -> Screen {
        // (The card's start does this too; a `skip=1` flight has no card.)
        ctx.seats(op::SEATS_ROUND);
        ctx.player_card(
            None,
            &Card {
                mode: op::CARD_OFF,
                ..Card::default()
            },
        );
        ctx.avatar3d(None, &flyer_avatar(0));
        let world = self.world.as_mut().unwrap();
        world.reset(ctx);
        let mut flock = Flock::new(&world.course);
        let slots = seated(ctx);
        flock.seat(if slots.is_empty() { &[0] } else { &slots });
        flock.s = self.start_at;
        let (cam_pos, cam_look) = chase(&world.course, &flock);
        let wind = ctx.music("wind.wav", WIND_VOLUME, true);
        let shimmer = ctx.music("shimmer.wav", 0.0, true);
        let mut hud = Hud::spawn(ctx);
        // The split screen's divider: a slim dark bar with a moonlit line,
        // over the 3D and under the HUD, hidden while there's one camera.
        let field = ctx.field();
        let mut bar = Shape::new();
        bar.rounded_rect(
            Vec2::ZERO,
            Vec2::new(14.0, field.y + 40.0),
            0.0,
            Color::srgb(0.02, 0.03, 0.06),
            Color::srgb(0.02, 0.03, 0.06),
        );
        bar.rounded_rect(
            Vec2::ZERO,
            Vec2::new(3.0, field.y + 40.0),
            0.0,
            Color::srgb(0.6, 0.95, 1.0),
            Color::srgb(0.4, 0.75, 0.95),
        );
        let bar = ctx.mesh(&bar, false);
        let divider = ctx.spawn_mesh(bar, None, Tf::at(field.x * 0.5 + 40.0, 0.0, z::HUD - 1.0));
        ctx.set_visible(divider, false);
        hud.nodes.push(divider);
        let split = SplitView {
            want: false,
            held: SPLIT_HOLD,
            k: 0.0,
            order: [0, 1],
            pos: [cam_pos; 2],
            look: [cam_look; 2],
            roll: [0.0; 2],
            divider,
        };
        let part = Part::at(flock.s);
        hud.caption(ctx, part.title());
        ctx.sound("swell.wav", 0.5);
        ctx.log(&format!(
            "skybound: flight {} with {} flyers",
            self.flights + 1,
            flock.count()
        ));
        Screen::Flight(Box::new(Flight {
            flock,
            pilots: [Pilot::default(); MAX_PLAYERS],
            bots: std::array::from_fn(Bot::new),
            cam_pos,
            cam_look,
            roll: 0.0,
            fov: 56.0,
            split,
            part,
            hud,
            clock: 0.0,
            wake_said: -99.0,
            wind,
            shimmer,
            sparkle: 0.0,
            run: 0,
            run_at: -99.0,
        }))
    }

    /// One frame of flying. Returns true when the flock reached the nest.
    fn fly(&mut self, ctx: &mut Ctx, f: &mut Flight) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        let dt = ctx.dt().min(0.1);
        let frozen = self.freeze.is_some_and(|t| f.clock >= t);
        let dt_sim = if frozen { 0.0 } else { dt };
        f.clock += dt_sim;
        // Who's flying: seats taken or freed mid-flight.
        for slot in 0..MAX_PLAYERS {
            let here = ctx.player(slot).is_some();
            if here && !f.flock.flyers[slot].on {
                f.flock.join(slot);
            } else if !here && f.flock.flyers[slot].on && f.flock.count() > 1 {
                f.flock.leave(slot);
            }
        }
        // Their wings: from their bodies, or the bots in autoplay.
        let mut controls: [Option<Controls>; MAX_PLAYERS] = [None; MAX_PLAYERS];
        for (slot, c) in controls.iter_mut().enumerate() {
            let fl = f.flock.flyers[slot];
            if !fl.on {
                continue;
            }
            *c = Some(if ctx.autoplay() {
                let apart = if f.clock < self.apart.1 {
                    self.apart.0
                } else {
                    3.0
                };
                let (tx, ty) = bot_target(&world.course, &f.flock, slot, apart);
                f.bots[slot].fly(fl.x, fl.y, tx, ty, dt.max(1e-3))
            } else {
                f.pilots[slot].read(
                    ctx.player(slot).as_ref().and_then(Frame::from_body),
                    dt.max(1e-3),
                )
            });
        }
        if dt_sim > 0.0 {
            f.flock.step(&world.course, &controls, dt_sim);
        }
        // What happened: sounds, lights, words.
        let n = f.flock.count();
        let mut caught = Vec::new();
        for e in f.flock.events.clone() {
            match e {
                Event::Wisp { index, slot, .. } => {
                    // No sound each: the shimmer swells with the catching
                    // (below), the twinkle shows each one.
                    world.take_wisp(ctx, index);
                    caught.push((index, slot));
                    f.sparkle = (f.sparkle + SHIMMER_STEP).min(1.0);
                    f.run = if f.clock - f.run_at < RUN_GAP {
                        f.run + 1
                    } else {
                        1
                    };
                    f.run_at = f.clock;
                }
                Event::Call => {
                    ctx.sound("call.wav", 0.4);
                }
                Event::Ring { index, slot } => {
                    world.light_ring(ctx, index, Some(slot));
                    ctx.sound("ring.wav", 0.45);
                }
                Event::FlockRing { index } => {
                    world.light_ring(ctx, index, None);
                    ctx.sound("flock_ring.wav", 0.6);
                    self.announcer
                        .say(ctx, "Flock ring! +5", gold(), 70.0, 160.0, 1.6);
                }
                Event::Together(true) if n > 1 => {
                    ctx.sound("together.wav", 0.5);
                    self.announcer
                        .say(ctx, "Together!", moon_teal(), 76.0, 200.0, 1.4);
                }
                Event::Wake { slot } if f.clock - f.wake_said > 15.0 => {
                    f.wake_said = f.clock;
                    ctx.sound("whoosh.wav", 0.3);
                    if n == 1 {
                        f.hud.caption(ctx, "In the bird's slipstream!");
                    } else {
                        f.hud
                            .caption(ctx, &format!("{} rides the slipstream!", player_name(slot)));
                    }
                }
                _ => {}
            }
        }
        let part = Part::at(f.flock.s);
        if part != f.part {
            f.part = part;
            f.hud.caption(ctx, part.title());
            if part == Part::WispRiver {
                ctx.sound("swell.wav", 0.6);
            }
        }
        // The flyers' figures: prone, banking, climbing.
        let mut places: [Option<(Vec3, Vec3)>; MAX_PLAYERS] = [None; MAX_PLAYERS];
        for (slot, fl) in f.flock.active() {
            let s = f.flock.s + fl.ahead;
            let p = world.course.at(s);
            let body = world.course.place(s, fl.x, fl.y);
            let climb = (fl.vy / fl.speed.max(1.0) + p.slope).atan() * 0.8;
            let heading = look_rotation(p.fwd, Vec3::Y);
            let roll = Quat::from_rotation_z(-fl.bank * 0.9);
            let rot = heading
                * Quat::from_rotation_x(climb)
                * roll
                * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            // The figure's feet trail behind it.
            let feet = body - rot * Vec3::Y * 0.9;
            ctx.avatar3d_place(slot, feet, rot, 1.0, 0.0);
            places[slot] = Some((body - p.fwd * 0.4, heading * roll * Vec3::X));
        }
        // The camera: behind the flock, rolling a little with its bank,
        // widening with speed.
        let (want_pos, want_look) = chase(&world.course, &f.flock);
        let k = 1.0 - (-dt / 0.14).exp();
        f.cam_pos += (want_pos - f.cam_pos) * k;
        f.cam_look += (want_look - f.cam_look) * k;
        let bank = f.flock.active().map(|(_, fl)| fl.bank).sum::<f32>() / n.max(1) as f32;
        f.roll += (bank * 0.4 - f.roll) * (1.0 - (-dt / 0.3).exp());
        let speed = f.flock.active().map(|(_, fl)| fl.speed).fold(0.0, f32::max);
        let fov = 56.0 + ((speed - 24.0) * 0.9).clamp(-4.0, 18.0);
        f.fov += (fov - f.fov) * (1.0 - (-dt / 0.4).exp());
        // Two flyers far apart: the screen splits, the divider sliding in
        // from the right-hand flyer's side, each camera easing from the
        // shared one to its own flyer's (and back as they come together).
        let pair: Vec<usize> = f.flock.active().map(|(i, _)| i).collect();
        let two = pair.len() == 2 && ctx.split3d_available();
        let gap = if two {
            let (a, b) = (f.flock.flyers[pair[0]], f.flock.flyers[pair[1]]);
            Vec3::new(a.x - b.x, a.y - b.y, a.ahead - b.ahead).length()
        } else {
            0.0
        };
        let sp = &mut f.split;
        let was = sp.k;
        let want = sp.decide(two, gap, dt);
        if !two {
            // (Someone left: one camera at once.)
            sp.k = 0.0;
        } else {
            if want && sp.k <= 0.0 {
                // A new split: the one further left is on the left.
                let (a, b) = (pair[0], pair[1]);
                sp.order = if f.flock.flyers[a].x <= f.flock.flyers[b].x {
                    [a, b]
                } else {
                    [b, a]
                };
                for side in 0..2 {
                    let (p, l) = own_chase(&world.course, &f.flock, sp.order[side]);
                    sp.pos[side] = p;
                    sp.look[side] = l;
                }
            }
            sp.k = (sp.k + if want { dt } else { -dt } / SPLIT_SECS).clamp(0.0, 1.0);
        }
        if let Some(s) = &mut self.sky {
            if sp.k > 0.0 && was <= 0.0 {
                s.set_split(ctx, true);
            } else if sp.k <= 0.0 && was > 0.0 {
                s.set_split(ctx, false);
            }
        }
        let field = ctx.field();
        let screen_aspect = field.x / field.y.max(1.0);
        let fwd = (f.cam_look - f.cam_pos).normalize();
        let shared = sky::camera(f.cam_pos, fwd, -f.roll, f.fov);
        let share = sp.share();
        let cam = if share > 0.0005 {
            // Each flyer's own camera, eased like the shared one.
            for side in 0..2 {
                let slot = sp.order[side];
                let (p, l) = own_chase(&world.course, &f.flock, slot);
                sp.pos[side] += (p - sp.pos[side]) * k;
                sp.look[side] += (l - sp.look[side]) * k;
                sp.roll[side] +=
                    (f.flock.flyers[slot].bank * 0.4 - sp.roll[side]) * (1.0 - (-dt / 0.3).exp());
            }
            let e = share * 2.0;
            let mut cams = [shared; 2];
            for (side, c) in cams.iter_mut().enumerate() {
                let pos = f.cam_pos.lerp(sp.pos[side], e);
                let look = f.cam_look.lerp(sp.look[side], e);
                let roll = f.roll + (sp.roll[side] - f.roll) * e;
                *c = sky::camera(pos, (look - pos).normalize(), -roll, f.fov);
                c.layers = sky::camera_layers(side);
            }
            let w0 = 1.0 - share;
            ctx.camera3d_view(0, &cams[0], [0.0, 0.0, w0, 1.0]);
            ctx.camera3d_view(1, &cams[1], [w0, 0.0, share, 1.0]);
            ctx.set_transform(
                sp.divider,
                Tf::at(-field.x * 0.5 + field.x * w0, 0.0, z::HUD - 1.0),
            );
            ctx.set_visible(sp.divider, true);
            if let Some(s) = &mut self.sky {
                s.update2(ctx, &cams[1], screen_aspect * share);
            }
            (cams[0], screen_aspect * w0)
        } else {
            ctx.camera3d(&shared);
            ctx.set_visible(sp.divider, false);
            (shared, screen_aspect)
        };
        let (cam, aspect) = cam;
        world.stream(ctx, cam.pos, dt);
        world.bird(ctx, &f.flock, f.clock);
        // Catches: a twinkle of sparks in the catcher's colour and a flash
        // on their flyer; the shimmer follows the catch rate, and a run of
        // catches ends with one gentle note.
        for &(index, slot) in &caught {
            let wisp = world.wisp_pos(index);
            let body = places[slot].map_or(wisp, |p| p.0);
            world.catch_fx(slot, wisp, body, f.clock);
        }
        world.fx(ctx, &places, f.clock, dt);
        if f.sparkle > 0.0 {
            f.sparkle = if f.sparkle < 0.01 {
                0.0
            } else {
                f.sparkle * (-dt / SHIMMER_FADE).exp()
            };
            ctx.music_control(
                f.shimmer,
                op::MUSIC_VOLUME,
                SHIMMER_VOLUME * f.sparkle.sqrt(),
            );
        }
        if f.run > 0 && f.clock - f.run_at > RUN_GAP {
            if f.run >= RUN_NOTE {
                ctx.sound("run.wav", 0.4);
            }
            f.run = 0;
        }
        world.magnet(ctx, &f.flock, &places);
        world.ribbons(ctx, &f.flock, &places, cam.pos, dt);
        world.streaks(ctx, cam.pos, fwd, speed, part == Part::Climb);
        if let Some(s) = &mut self.sky {
            s.update(ctx, &cam, aspect);
        }
        f.hud.update(ctx, &f.flock);
        // A line in the log every 5 s (desktop runs, autoplay checks).
        if (f.clock / 5.0).floor() != ((f.clock - dt_sim) / 5.0).floor() {
            let who: Vec<String> = f
                .flock
                .active()
                .map(|(i, fl)| {
                    format!(
                        "{} x {:.1} y {:.1} ahead {:.1} wake {:.2}",
                        player_name(i),
                        fl.x,
                        fl.y,
                        fl.ahead,
                        fl.wake
                    )
                })
                .collect();
            ctx.log(&format!(
                "skybound: {:.0} s, {:.0} m, {} wisps, together {:.2}: {}",
                f.clock,
                f.flock.s,
                f.flock.shared,
                f.flock.together,
                who.join("; ")
            ));
        }
        f.flock.finished()
    }

    /// Everyone lands on the nest under the aurora, a moment to enjoy it.
    fn landing(&mut self, ctx: &mut Ctx, f: Flight) -> Screen {
        let flock = f.flock;
        f.hud.despawn(ctx);
        ctx.music_control(f.wind, op::MUSIC_STOP, 0.0);
        ctx.music_control(f.shimmer, op::MUSIC_STOP, 0.0);
        // (The seats open again with the card's end band.)
        self.last = Last {
            shared: flock.shared,
            flock_rings: flock.flock_rings,
            together_secs: flock.together_secs,
            slots: flock.active().map(|(i, _)| i).collect(),
        };
        self.flights += 1;
        let world = self.world.as_mut().unwrap();
        world.quiet(ctx);
        let nest = world
            .course
            .islands
            .iter()
            .find(|i| i.kind == IslandKind::Nest)
            .map_or(Vec3::ZERO, |i| i.pos);
        let fwd = world.course.at(LENGTH).fwd;
        landing_avatars(ctx);
        // They face the camera, which looks along the route: the aurora
        // and the moon behind them.
        let stand = nest + Vec3::Y * 1.0;
        stand_in_row(ctx, stand, -fwd, 1.1);
        let cam = sky::camera(
            stand - fwd * 6.5 + Vec3::Y * 1.4,
            (fwd + Vec3::Y * 0.02).normalize(),
            0.0,
            48.0,
        );
        ctx.camera3d(&cam);
        world.stream(ctx, cam.pos, 1.0);
        let aspect = ctx.field().x / ctx.field().y.max(1.0);
        if let Some(s) = &mut self.sky {
            // (One camera again: the split's second cloud pass goes.)
            s.set_split(ctx, false);
            s.update(ctx, &cam, aspect);
        }
        let nodes = vec![ctx.spawn_text(
            "Home to the nest!",
            64.0,
            cream(),
            6.0,
            None,
            Tf::at(0.0, 430.0, z::HUD),
        )];
        Screen::Landing { since: 0.0, nodes }
    }

    fn end(&mut self, ctx: &mut Ctx) -> Screen {
        ctx.sound("core:fanfare", 0.5);
        ctx.sound("core:cheer", 0.4);
        let last = self.last.clone();
        let together = last.slots.len() > 1;
        let mut nodes = Vec::new();
        let card = ctx.mesh(&panel(Vec2::new(1100.0, 370.0), moon_teal()), false);
        nodes.push(ctx.spawn_mesh(card, None, Tf::at(0.0, 200.0, z::OVERLAY - 1.0)));
        // The celebration leads; the shared counts are small, muted details
        // under it (a count of zero is left out). Nobody's own count is
        // shown: nothing to compare.
        nodes.push(ctx.spawn_text(
            "What a flight!",
            104.0,
            Color::srgb(0.8, 0.97, 1.0),
            8.0,
            None,
            Tf::at(0.0, 300.0, z::OVERLAY),
        ));
        let cheer = if together {
            "You found the nest together!"
        } else {
            "You found the nest!"
        };
        nodes.push(ctx.spawn_text(
            cheer,
            54.0,
            gold(),
            5.0,
            None,
            Tf::at(0.0, 205.0, z::OVERLAY),
        ));
        let mut lines = Vec::new();
        if last.shared > 0 {
            let word = if last.shared == 1 { "wisp" } else { "wisps" };
            lines.push(format!(
                "{} {word}{}",
                last.shared,
                if together { " together" } else { "" }
            ));
        }
        if together && last.flock_rings > 0 {
            lines.push(format!(
                "{} flock {}",
                last.flock_rings,
                if last.flock_rings == 1 {
                    "ring"
                } else {
                    "rings"
                }
            ));
        }
        if together && last.together_secs >= 1.0 {
            lines.push(format!(
                "{} seconds flying together",
                last.together_secs.round() as u32
            ));
        }
        for (k, l) in lines.iter().enumerate() {
            nodes.push(ctx.spawn_text(
                l,
                32.0,
                muted(),
                3.0,
                None,
                Tf::at(0.0, 130.0 - k as f32 * 40.0, z::OVERLAY),
            ));
        }
        // After a moment, the card's end band (the core's KEEP PLAYING /
        // GO BACK) goes up over the celebration.
        Screen::End { nodes, since: 0.0 }
    }

    /// Sends the current quality tier: the 3D target's scale, the clouds'
    /// cost, the aurora, ribbons and streaks.
    /// Applies the quality tier. `sizes`: also the render targets' sizes
    /// (the 3D target, the cloud views). Those reallocate textures, which
    /// hitches, so mid-flight a step down applies only the cheap settings
    /// (cloud steps and taps, aurora, ribbons, streaks) and the sizes wait
    /// for the next screen change.
    fn apply_quality(&mut self, ctx: &mut Ctx, world: Option<&mut World>, sizes: bool) {
        let t = self.quality.tier();
        if sizes {
            ctx.scene3d(&Scene3d {
                render_scale: t.render_scale,
                sharpen: 0.4,
                clear: Color::linear_rgba(0.0015, 0.0024, 0.006, 1.0),
                ..Scene3d::default()
            });
            self.sizes_pending = false;
        } else {
            self.sizes_pending = true;
        }
        if let Some(s) = &mut self.sky {
            s.set_quality(ctx, t, sizes);
        }
        if let Some(w) = world.or(self.world.as_mut()) {
            w.set_quality(ctx, t);
        }
        ctx.log(&format!("skybound: quality {}", t.name));
    }

    fn leave(&mut self, ctx: &mut Ctx, screen: Screen) {
        self.announcer.clear(ctx);
        match screen {
            Screen::Update | Screen::Flight(_) => {}
            // (The card runs the ready check and the end band.)
            Screen::Title { nodes, .. }
            | Screen::End { nodes, .. }
            | Screen::Landing { nodes, .. } => {
                for n in nodes {
                    ctx.despawn(n);
                }
            }
        }
    }

    /// A flight left part-way (the core's back choice): its words and its
    /// sounds go.
    fn drop_flight(&mut self, ctx: &mut Ctx, f: Flight) {
        f.hud.despawn(ctx);
        ctx.music_control(f.wind, op::MUSIC_STOP, 0.0);
        ctx.music_control(f.shimmer, op::MUSIC_STOP, 0.0);
        if let Some(w) = self.world.as_mut() {
            w.quiet(ctx);
        }
    }
}

impl Game for Skybound {
    fn new(ctx: &mut Ctx) -> Self {
        let mut g = Skybound {
            screen: Screen::Update,
            world: None,
            sky: None,
            announcer: Announcer::default(),
            last: Last::default(),
            flights: 0,
            start_at: ctx
                .arg("at")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0f32)
                .clamp(0.0, LENGTH - 100.0),
            freeze: ctx.arg("freeze").and_then(|s| s.parse().ok()),
            apart: (
                ctx.arg("apart")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(3.0f32)
                    .clamp(0.0, 60.0),
                ctx.arg("apart_until")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(f32::MAX),
            ),
            quality: Governor::new(ctx.phone(), ctx.arg("quality").and_then(|q| q.parse().ok())),
            sizes_pending: false,
            card: play_card(),
            skipped: false,
        };
        if !ctx.has_3d() {
            // An older DadTainment: no 3D ops at all (they would stop
            // the frame), just a friendly note.
            ctx.spawn_text(
                "SKYBOUND",
                110.0,
                Color::srgb(0.8, 0.97, 1.0),
                8.0,
                None,
                Tf::at(0.0, 120.0, z::HUD),
            );
            ctx.spawn_text(
                "Skybound needs the newest DadTainment.",
                52.0,
                cream(),
                5.0,
                None,
                Tf::at(0.0, 0.0, z::HUD),
            );
            ctx.spawn_text(
                "Please update it, then come and fly!",
                44.0,
                cream(),
                4.0,
                None,
                Tf::at(0.0, -70.0, z::HUD),
            );
            return g;
        }
        let tier = g.quality.tier();
        ctx.scene3d(&Scene3d {
            render_scale: tier.render_scale,
            sharpen: 0.4,
            clear: Color::linear_rgba(0.0015, 0.0024, 0.006, 1.0),
            ..Scene3d::default()
        });
        let mut world = World::spawn(ctx);
        let mut sky = Sky::spawn(
            ctx,
            world.course.at(0.0).fwd,
            ctx.arg("clouds") != Some("0"),
            tier,
        );
        sky.aurora(
            ctx,
            world.course.at(LENGTH * 0.6).pos,
            world.course.at(0.0).fwd,
        );
        g.sky = Some(sky);
        g.apply_quality(ctx, Some(&mut world), true);
        let (top, _) = launch(&world.course);
        world.launch_rock(ctx, top);
        g.world = Some(world);
        ctx.music("music.wav", MUSIC_VOLUME, true);
        g.skipped = ctx.arg("skip") == Some("1");
        g.screen = if g.skipped {
            g.start_flight(ctx)
        } else {
            g.card.open(ctx);
            g.title(ctx)
        };
        g
    }

    fn update(&mut self, ctx: &mut Ctx) {
        if self.world.is_none() {
            return;
        }
        let dt = ctx.dt();
        if self
            .quality
            .frame(dt, ctx.frame_load(), ctx.thermal_level())
        {
            let flying = matches!(self.screen, Screen::Flight(_));
            self.apply_quality(ctx, None, !flying);
        }
        self.announcer.update(ctx);
        // The Play Card: the start (after the core's count-in), KEEP
        // PLAYING (the launch rock again while the core counts in), and
        // back to the card (the back choice, GO BACK's time-out).
        let event = if self.skipped {
            None
        } else {
            self.card.update(ctx)
        };
        let mut screen = std::mem::replace(&mut self.screen, Screen::Update);
        let next = match (event, &mut screen) {
            (_, Screen::Update) => None,
            (Some(CardEvent::Start), _) => Some(2),
            (Some(CardEvent::Replaying | CardEvent::ToCard), _) => Some(1),
            (_, Screen::Title { since, .. }) => {
                *since += dt;
                self.stage_title(ctx);
                None
            }
            (_, Screen::Flight(f)) => self.fly(ctx, f).then_some(3),
            (_, Screen::Landing { since, .. }) => {
                *since += dt;
                (*since > 4.0 || ctx.key_enter()).then_some(4)
            }
            (_, Screen::End { since, .. }) => {
                *since += dt;
                // A moment to celebrate, then the core's end band (KEEP
                // PLAYING / GO BACK) over the celebration (a `skip=1`
                // flight: on to the card instead).
                if *since > 2.5 && *since - dt <= 2.5 {
                    if self.skipped {
                        Some(5)
                    } else {
                        self.card.round_over(ctx);
                        None
                    }
                } else {
                    None
                }
            }
        };
        self.screen = match next {
            None => screen,
            Some(n) => {
                if self.sizes_pending {
                    self.apply_quality(ctx, None, true);
                }
                let flight = match screen {
                    Screen::Flight(f) => Some(*f),
                    other => {
                        self.leave(ctx, other);
                        None
                    }
                };
                match (n, flight) {
                    (1, f) => {
                        if let Some(f) = f {
                            self.drop_flight(ctx, f);
                        }
                        self.title(ctx)
                    }
                    (2, _) => self.start_flight(ctx),
                    (3, Some(f)) => self.landing(ctx, f),
                    (5, _) => {
                        self.skipped = false;
                        self.card.open(ctx);
                        self.title(ctx)
                    }
                    _ => self.end(ctx),
                }
            }
        };
    }
}

export_game!(Skybound);

#[cfg(test)]
mod card_tests {
    use super::*;
    use dadtainment_sdk::playcard::Phase;
    use dadtainment_sdk::protocol::READY_HANDS;

    #[test]
    fn the_play_card_has_no_steps_just_the_ready_check() {
        let mut card = play_card();
        let rail = card.rail();
        // Nothing to choose: no steps, so no carousel, no level, no
        // grown-ups' chip; a raised hand starts the flight.
        assert!(rail.steps.is_empty());
        assert!(rail.live_steps().is_empty());
        assert_eq!(rail.phase(), Phase::Ready);
        assert_eq!(rail.ready_mode(), READY_HANDS);
        assert!(rail.chips().is_empty());
        assert_eq!(card.setting_value("lights"), None);
        // A second visit (express) is the same ready check.
        let mut rail = dadtainment_sdk::playcard::Rail::new(Vec::new());
        rail.begin(true);
        assert_eq!(rail.phase(), Phase::Ready);
        assert_eq!(rail.ready_mode(), READY_HANDS);
        // Suggesting an answer to a step it doesn't have changes nothing.
        card.suggest("level", "wild");
        assert_eq!(card.answer("level"), None);
    }

    #[test]
    fn the_goal_line_is_short_enough_to_clear_the_title() {
        assert!(GOAL.chars().count() <= 40);
    }
}

#[cfg(test)]
mod split_tests {
    use super::*;

    fn view() -> SplitView {
        SplitView {
            want: false,
            held: SPLIT_HOLD,
            k: 0.0,
            order: [0, 1],
            pos: [Vec3::ZERO; 2],
            look: [Vec3::ZERO; 2],
            roll: [0.0; 2],
            divider: Node(0),
        }
    }

    fn run(v: &mut SplitView, two: bool, gap: f32, secs: f32) -> bool {
        let dt = 1.0 / 30.0;
        let mut want = v.want;
        for _ in 0..(secs * 30.0) as usize {
            want = v.decide(two, gap, dt);
        }
        want
    }

    #[test]
    fn it_splits_far_apart_and_merges_close_with_hysteresis() {
        let mut v = view();
        // Close, or between the two thresholds from merged: one camera.
        assert!(!run(&mut v, true, 5.0, 5.0));
        assert!(!run(&mut v, true, 11.0, 5.0));
        // Far apart: split.
        assert!(run(&mut v, true, 20.0, 0.1));
        // Between the thresholds from split: stays split (no flicker).
        assert!(run(&mut v, true, 11.0, 5.0));
        // Close again: merges.
        assert!(!run(&mut v, true, 6.0, 0.1));
    }

    #[test]
    fn it_waits_between_changes_and_solo_is_never_split() {
        let mut v = view();
        assert!(run(&mut v, true, 20.0, 0.1));
        // Back together at once: it holds the split a moment first.
        assert!(run(&mut v, true, 3.0, 1.0));
        assert!(!run(&mut v, true, 3.0, 1.5));
        // Apart again at once: it holds the merge a moment first.
        assert!(!run(&mut v, true, 20.0, 1.0));
        assert!(run(&mut v, true, 20.0, 1.5));
        // One flyer: never split, at once.
        assert!(!run(&mut v, false, 30.0, 0.1));
    }

    #[test]
    fn the_divider_eases_to_a_half() {
        let mut v = view();
        assert_eq!(v.share(), 0.0);
        v.k = 0.5;
        assert!((v.share() - 0.25).abs() < 1e-5);
        v.k = 1.0;
        assert!((v.share() - 0.5).abs() < 1e-5);
    }
}
