//! Sprout Quest (package `number-garden`, once Number Garden): one or two
//! children learn side by side, and the family pet goes on adventures.
//!
//! Everyone raises the game's one pet together (pet.rs): every question anyone
//! finishes is one of its moves, cheering up shy creatures on the garden
//! trail until they're friends (adventure.rs), and a sunbeam that grows it.
//! A warm voice reads the youngest players' questions (talk.rs).
//!
//! Each player stands on the lawn in front of their own garden bed. A
//! question appears on the board over them, with a
//! picture that helps (dots, a ten-frame, a number line, blocks, fraction
//! bars...), and its four answers float round them on glassy pads, two a
//! side: high (about head height) and low (about hip height), placed by
//! their own arms' reach (pads.rs). A hand **reached out onto a pad and
//! held** there fills it with light and chooses it; the youngest hear
//! each answer read as their hand rests on it. Right, it bursts into
//! petals that fly to their bed; not it, the right one glows, the board
//! shows how ("Let's count together!"), and on they go: never a miss.
//! Every skill mastered blooms in their garden for good.
//!
//! It adapts to each child (learner.rs): a ladder of 33 skills from
//! counting to 5 (with shapes, words and first letters for the youngest)
//! up to grade 6, mastery per skill, spaced review, and a placement that
//! moves a child up quickly while it's all right first time. Two children
//! each get their own questions at their own level, side by side; nothing
//! is ever compared.
//!
//! No profiles: it works for whoever is standing there. Setup is the
//! SDK's shared Play Card (docs/SETUP.md in DadTainment) with one
//! per-player step, each child's own level ("1, 2, 3" / "3 + 2" / "2 × 5":
//! three as owner rule O3 asks), chosen with their own body; holding it is
//! their ready. Their learner starts at that level and is kept for their
//! seat's colour while the game is open; the pet is kept in the card's
//! session memory. Nothing is saved to the phone.
//!
//! The card (the meadow behind it) -> the core's count-in, with "Let's
//! grow your garden!" -> the round (about two and a half minutes) -> the
//! Garden (look what grew) -> the core's end band (KEEP PLAYING: the same
//! levels again; GO BACK, or 45 s, home).
//!
//! Start options (DAD_GAME_ARGS): `quality=0..3`, `round=<secs>`,
//! `stats=1`, `accuracy=0..1` (the bots' first tries), `skill=<key>` with
//! `level=0..1` (every question from one skill, for screenshots),
//! `garden=<n>` (a new learner's garden starts with n skills grown),
//! `pet=<sunbeams>` (the session's pet starts grown), `region=<0..3>`
//! (the trail's creatures from that region first: its world, e.g. 1 the
//! Lily Pond).

mod adventure;
mod art;
mod board;
mod learner;
mod pads;
mod pet;
mod props;
mod quality;
mod shaders;
mod skills;
mod sounds;
mod talk;
mod world;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::Vec3;
use dadtainment_sdk::ui::{
    Announcer, Bob, CardEvent, Opt, PLAYER_COLORS, PlayCard, Step, cream, gold, player_name, z,
};
use dadtainment_sdk::{Color, Ctx, Game, Music, Node, Shape, Tf, Vec2, Voice, export_game, mix};

use adventure::{CREATURES, Encounter};
use board::{Board, Kit};
use learner::{Learner, Outcome, Reward};
use pads::{PADS, PadEvent, PadReader};
use pet::{Growth, Pet};
use quality::Governor;
use skills::{LADDER, Question, Rand};
use talk::{PRAISE, PRAISE_SHOWN};
use world::{Pod, Region, SEATS, World};

/// A round: about two and a half minutes of questions.
const ROUND_SECS: f32 = 150.0;
/// The pads float in, then answers count.
const ARRIVE: f32 = 0.5;
/// The chosen pad's pop.
const WHOOSH: f32 = 0.35;
/// A right answer's cheer before the next question.
const CHEER: f32 = 1.3;
/// A pick that wasn't it: the right one is shown for at least this long
/// (longer while the board counts it out), then on to the next.
const SHOW_SECS: f32 = 2.6;
const SHOW_MAX: f32 = 5.5;
/// A hand resting on a pad this long has its answer read aloud (the
/// youngest), once a question (a speech budget: not every brush of a
/// hand, only a real rest).
const READ_AFTER: f32 = 0.5;
/// Praise is spoken for one right answer in this many (a chime for the
/// others; the board always shows it).
const PRAISE_EVERY: usize = 3;
/// The answers' words and pictures are sized for a pad this big (m);
/// place_labels scales them to each pad.
const LABEL_FOR: f32 = 0.34;
/// The garden ("Look what grew!") alone this long, then the core's end
/// band over it.
const GARDEN_SECS: f32 = 2.5;
/// A seat is kept this long after its player goes out of view (the core's
/// leave grace).
const SEAT_GRACE: f32 = 5.0;
/// The pet stage whose regions are all built (adventure::REGIONS: the
/// meadow, the pond, the paper woods and the sky islands: all four).
const BUILT_STAGE: u8 = 3;
/// How long the friend line shows (the creature's label waits for it).
const FRIEND_LINE: f32 = 2.6;
/// Each region's music (sounds.rs writes them), REGIONS order.
const MUSIC: [&str; 4] = [
    "mus-meadow.ogg",
    "mus-pond.ogg",
    "mus-woods.ogg",
    "mus-sky.ogg",
];
/// The music's level: gentle, under the speech.
const MUSIC_LEVEL: f32 = 0.16;
/// The longest a question's pads wait for its words to be read.
const WAIT_READ: f32 = 12.0;

/// The card's goal line (one line, clear of the title).
const GOAL: &str = "Answer and help our pet make friends!";

/// A learning level on the card: each child picks their own (three,
/// per player). Its learner starts at the level's first rung, and the
/// placement moves them up from there while it's all right first time.
struct Level {
    id: &'static str,
    label: &'static str,
    blurb: &'static str,
    /// The level's first rung (skills::LADDER key).
    from: &'static str,
}

/// Each card's big label is a sum a child recognises before they can read
/// (the board's own kind of question); the word is under it.
const LEVELS: [Level; 3] = [
    Level {
        id: "counting",
        label: "1, 2, 3",
        blurb: "Counting",
        from: "count5",
    },
    Level {
        id: "adding",
        label: "3 + 2",
        blurb: "Adding",
        from: "add10",
    },
    Level {
        id: "times",
        label: "2 × 5",
        blurb: "Times tables",
        from: "times2510",
    },
];

/// A level's index from its id on the card (the gentlest if unknown).
fn level_index(id: Option<&str>) -> usize {
    id.and_then(|id| LEVELS.iter().position(|l| l.id == id))
        .unwrap_or(0)
}

/// The Play Card: one per-player step, each child's own level (held with
/// their own hand; on the last step that hold is their ready). No "who's
/// playing": it works for whoever is standing there. The children see
/// their own figures on the lawn, so no ghosts (the hand rings stay).
fn play_card() -> PlayCard {
    PlayCard::new(GOAL)
        .title(&[
            ("SPROUT", Color::srgb(0.6, 0.95, 0.5)),
            ("QUEST", Color::srgb(1.0, 0.85, 0.35)),
        ])
        .back_label("SPROUT QUEST")
        .start_line("Let's grow your garden!", "Let's grow our gardens!")
        .ghosts(false)
        .step(level_step())
}

/// The card's one step: each child's own level, gentlest first (and the
/// default), in order.
fn level_step() -> Step {
    let mut level = Step::per_player("level", "What shall we learn?").ordered();
    for l in &LEVELS {
        level = level.option(Opt::new(l.id, l.label).blurb(l.blurb));
    }
    level.default_id(LEVELS[0].id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    NoEngine,
    /// The Play Card is up, the meadow behind it.
    Card,
    Play,
    Garden,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// Not playing (title, waiting for the round to start, done).
    Idle,
    /// The pads float in.
    Arrive,
    /// Waiting for a hand to hold a pad.
    Ask,
    /// A pad chosen: its pop (answer index, right).
    Whoosh(usize, bool),
    /// Not it: the right one glows and the board shows how, then on.
    Show,
    /// Finished: the burst, the cheer.
    Cheer,
    /// The round's over for them.
    Done,
}

/// One player.
struct Seat {
    slot: usize,
    /// The level (LEVELS index) their learner was started at.
    level: usize,
    learner: Learner,
    /// The answer pads: which a hand holds (fed once a frame, in play).
    pads: PadReader,
    /// Where the pads float in 3D (eased after the body: steady pads),
    /// and their radius.
    pad_at: Option<([Vec3; PADS], f32)>,
    /// Answers read aloud this question (each once).
    read_out: [bool; PADS],
    q: Option<Question>,
    phase: Phase,
    t0: f32,
    tries: u32,
    shown: bool,
    /// How long the right answer is shown, after a pick that wasn't it.
    show_for: f32,
    gone: [bool; PADS],
    pods: [Pod; PADS],
    board: Option<Board>,
    labels: Vec<Node>,
    rng: Rand,
    /// Autoplay: when the bot reaches, and for which pad; the point its
    /// hand reaches for.
    bot_at: f32,
    bot_pick: Option<usize>,
    bot_node: Option<Node>,
    /// The desktop's keys: the pad Left / Right have moved to.
    key_pad: Option<usize>,
    /// This round: seeds, new plants, new things for the buddy.
    round_seeds: u32,
    rewards: Vec<Reward>,
    praise: usize,
    first: bool,
    /// Questions asked (each one's number, for the speech budget).
    asked: u32,
    /// The last two questions' skills (for variety).
    recent: [Option<usize>; 2],
    /// Hints read aloud this round (each once).
    hints_said: Vec<String>,
    /// Questions' words read aloud to this child this round.
    heard: Vec<String>,
    /// The last question read aloud (its number), and how many in a row
    /// weren't.
    read_n: u32,
    unread: u32,
    /// Its question must be read first: since when (the pads wait).
    waiting_read: Option<f32>,
    /// A pad left out this question (the three-pad start).
    absent: Option<usize>,
    /// A twin question to ask again: (skill, when `asked` reaches this).
    twin: Option<(usize, u32)>,
}

impl Seat {
    /// A seat for whoever stands at `slot`, learning at `level` with
    /// `learner` (kept for that seat's colour, or new at the level).
    fn new(slot: usize, seed: u32, level: usize, learner: Learner) -> Seat {
        Seat {
            slot,
            level,
            learner,
            pads: PadReader::default(),
            pad_at: None,
            read_out: [false; PADS],
            q: None,
            phase: Phase::Idle,
            t0: 0.0,
            tries: 0,
            shown: false,
            show_for: SHOW_SECS,
            gone: [false; PADS],
            pods: [Pod::default(); PADS],
            board: None,
            labels: Vec::new(),
            rng: Rand::new(seed),
            bot_at: 0.0,
            bot_pick: None,
            bot_node: None,
            key_pad: None,
            round_seeds: 0,
            rewards: Vec::new(),
            praise: 0,
            first: true,
            asked: 0,
            recent: [None; 2],
            hints_said: Vec::new(),
            heard: Vec::new(),
            read_n: 0,
            unread: 0,
            waiting_read: None,
            absent: None,
            twin: None,
        }
    }
}

/// The player's colour on screen: their seat's.
fn seat_colour(slot: usize) -> Color {
    PLAYER_COLORS[slot % 4]
}

/// What a seat is called: its colour ("Red"), never a number.
fn seat_name(slot: usize) -> String {
    player_name(slot).to_string()
}

/// How many curl shapes the turning page has.
const CURLS: usize = 6;

/// The turning page (unit square, its leading edge on the left) with its
/// edge curled up by `curl` (0 flat .. 1 well curled): the rolled strip
/// shaded light to dark like paper bending, the page's back showing in a
/// sliver beyond, the corners lifted, a soft shadow cast ahead of it.
fn page_curl(curl: f32) -> Shape {
    let mut s = Shape::new();
    let cw = 0.03 + 0.12 * curl;
    let lift = 0.035 * curl;
    let edge = -0.5 + cw;
    let paper = Color::srgb(1.0, 0.97, 0.9);
    let paper2 = Color::srgb(0.96, 0.9, 0.78);
    let shade = Color::srgb(0.78, 0.7, 0.56);
    let light = Color::srgb(1.0, 0.99, 0.95);
    // The shadow it casts ahead.
    s.glow(
        Vec2::new(-0.5 - cw * 0.7, 0.0),
        Vec2::new(0.05 + cw, 0.62),
        Color::srgba(0.15, 0.1, 0.05, 0.28 + 0.2 * curl),
        Color::srgba(0.15, 0.1, 0.05, 0.0),
    );
    // The flat page.
    s.quad(
        [
            Vec2::new(edge, -0.5),
            Vec2::new(0.5, -0.5),
            Vec2::new(0.5, 0.5),
            Vec2::new(edge, 0.5),
        ],
        [paper2, paper2, paper, paper],
    );
    // The rolled strip: strips from the fold to the edge, light then dark
    // as the paper turns over.
    let n = 8;
    for j in 0..n {
        let (u0, u1) = (j as f32 / n as f32, (j + 1) as f32 / n as f32);
        let x = |u: f32| edge - u * cw;
        let y = |u: f32| 0.5 - lift * u * u;
        let col = |u: f32| {
            let k = (u * std::f32::consts::PI).sin();
            if u < 0.5 {
                mix(paper, light, k)
            } else {
                mix(shade, light, k)
            }
        };
        s.quad(
            [
                Vec2::new(x(u1), -y(u1)),
                Vec2::new(x(u0), -y(u0)),
                Vec2::new(x(u0), y(u0)),
                Vec2::new(x(u1), y(u1)),
            ],
            [col(u1), col(u0), col(u0), col(u1)],
        );
    }
    // The back of the page, curling over in a sliver.
    let back = cw * 0.55 * curl;
    if back > 0.002 {
        let (x0, x1) = (-0.5, -0.5 + back);
        let yb = 0.5 - lift * 1.4;
        s.quad(
            [
                Vec2::new(x0, -yb),
                Vec2::new(x1, -yb + lift * 0.4),
                Vec2::new(x1, yb - lift * 0.4),
                Vec2::new(x0, yb),
            ],
            [paper2, shade, shade, paper2],
        );
    }
    s
}

/// A first-rungs sibling for variety (a different kind of question at the
/// same age): counting, shapes, words, take turns.
fn sibling(skill: usize) -> Option<usize> {
    let key = LADDER[skill].key;
    let to = match key {
        "count5" => "shapes",
        "shapes" => "count5",
        "count10" => "words",
        "words" => "count10",
        "more10" => "shapes",
        "letters" => "words",
        _ => return None,
    };
    skills::by_key(to)
}

/// The corner sprout's stage for questions finished this round: seed,
/// sprout, bud, flower.
fn growth_stage(finished: u32) -> usize {
    match finished {
        0..=2 => 0,
        3..=6 => 1,
        7..=11 => 2,
        _ => 3,
    }
}

/// The seed count beside the seed (blank at zero: never a "0").
fn seed_count(n: u32) -> String {
    if n > 0 { n.to_string() } else { String::new() }
}

/// The adventure's state for one round.
#[derive(Default)]
struct Trail {
    enc: Option<Encounter>,
    /// Creatures met this round (not met twice).
    met: Vec<usize>,
    /// The next creature comes along then.
    next_at: Option<f32>,
    /// The pet's next move (pet::MOVES).
    moves: usize,
    /// This round: new friends, old friends visited, how the pet grew.
    friends: Vec<usize>,
    visits: u32,
    growth: Vec<Growth>,
    sun: u32,
    /// The friendship meter at the creature's feet: name, stars (grey, gold).
    meter: Vec<Node>,
    meter_shown: Option<(usize, u32)>,
}

struct NumberGarden {
    state: State,
    clock: f32,
    round: u32,
    world: Option<World>,
    kit: Option<Kit>,
    quality: Governor,
    seats: Vec<Seat>,
    order: Vec<usize>,
    round_secs: f32,
    accuracy: f32,
    skill_arg: Option<(usize, f32)>,
    garden_arg: usize,
    stats: bool,
    focus: f32,
    /// The Play Card: each child's level, the ready check, the core's
    /// count-in and end band, and the back choice.
    card: PlayCard,
    /// Each seat colour's learner and its level, kept while the game is
    /// open (someone stepping away and back carries on where they were).
    kept: [Option<(usize, Learner)>; SEATS],
    /// How long each seat has been empty (seated() keeps it for SEAT_GRACE).
    away: [f32; SEATS],
    /// Each seat's figure: where it stands now, and where it's going.
    stand_at: [Option<f32>; SEATS],
    stand_target: [Option<f32>; SEATS],
    // 2D
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    announcer: Announcer,
    hud: Vec<(usize, Node, Node, String)>,
    /// Two players: each corner's sprout (node, stage shown).
    hud_sprouts: Vec<(Node, usize)>,
    vine: Option<Node>,
    /// Each region's music loop (REGIONS order), all playing, faded in and
    /// out with the region; and their volumes now.
    music: Vec<Music>,
    music_level: [f32; 4],
    /// The game's pet (from the session memory).
    pet: Pet,
    /// Its look as last sent to the world.
    pet_drawn: Option<String>,
    trail: Trail,
    /// What's waiting to be said, and its spacing (talk.rs).
    speech: talk::Budget,
    /// Praise lines spoken (their turn).
    praise_said: usize,
    /// This round: questions asked (slot, number, skill, words) and read
    /// (slot, number, words), for the stats and the tests.
    asked_log: Vec<(usize, u32, usize, String)>,
    read_log: Vec<(usize, u32, String)>,
    /// `region=<n>`: meet that region's creatures first.
    region_arg: Option<usize>,
    /// A page turning to another region: since, to, the page (2D).
    turn: Option<(f32, Region, Node)>,
    /// `parade=1`: show every creature in turn (checking their faces).
    parade: bool,
    /// The turning page at each curl (built on the first turn).
    curls: Vec<dadtainment_sdk::MeshId>,
}

impl NumberGarden {
    fn label(
        &mut self,
        ctx: &mut Ctx,
        text: &str,
        size: f32,
        color: Color,
        outline: f32,
        pos: Vec2,
        layer: f32,
    ) -> Node {
        let n = ctx.spawn_text(text, size, color, outline, None, Tf::at_v(pos, layer));
        self.screen.push(n);
        n
    }

    fn go(&mut self, ctx: &mut Ctx, next: State) {
        // (The card runs the seats, the back choice, the ready check and
        // the end band.)
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.announcer.clear(ctx);
        for n in self.trail.meter.drain(..) {
            ctx.despawn(n);
        }
        self.trail.meter_shown = None;
        for (_, a, b, _) in self.hud.drain(..) {
            ctx.despawn(a);
            ctx.despawn(b);
        }
        if let Some(v) = self.vine.take() {
            ctx.despawn(v);
        }
        self.state = next;
        self.clock = 0.0;
        if self.stats {
            ctx.log(&format!("number-garden: {next:?} at {:.1} s", ctx.time()));
        }
        match next {
            State::NoEngine => self.enter_no_engine(ctx),
            State::Card => self.enter_card(ctx),
            State::Play => self.enter_play(ctx),
            State::Garden => self.enter_garden(ctx),
        }
        if next != State::Play {
            if let Some(w) = self.world.as_mut() {
                w.guest(ctx, None, 0.0, 0.0);
                // (Home is the meadow: the card, the count-in, the garden.)
                w.set_region(ctx, Region::Meadow);
            }
            if let Some((_, _, page)) = self.turn.take() {
                ctx.despawn(page);
            }
        }
    }

    // ---- the game's pet -------------------------------------------------

    /// Keeps the pet in the game's session memory (until the app closes).
    fn save_pet(&mut self, ctx: &mut Ctx) {
        let value = self.pet.encode();
        ctx.memo_set(pet::KEY, &value);
    }

    /// The world's pet follows the pet's look.
    fn draw_pet(&mut self, ctx: &mut Ctx) {
        let key = format!(
            "{}:{}:{}:{}",
            self.pet.stage(),
            self.pet.colour,
            self.pet.ears,
            self.pet.worn().len()
        );
        if self.pet_drawn.as_ref() != Some(&key) {
            self.pet_drawn = Some(key);
            let pet = self.pet.clone();
            if let Some(w) = self.world.as_mut() {
                w.pet(ctx, &pet);
            }
        }
    }

    // ---- screens ------------------------------------------------------

    fn enter_no_engine(&mut self, ctx: &mut Ctx) {
        ctx.seats(op::SEATS_HIDDEN);
        let n = ctx.spawn_text(
            "SPROUT QUEST",
            120.0,
            gold(),
            10.0,
            None,
            Tf::at(0.0, 200.0, z::HUD),
        );
        self.screen.push(n);
        self.bobs.push(Bob {
            node: n,
            base: Vec2::new(0.0, 200.0),
            z: z::HUD,
            phase: 0.0,
        });
        self.label(
            ctx,
            "This game needs the newest DadTainment.",
            50.0,
            cream(),
            5.0,
            Vec2::new(0.0, 20.0),
            z::HUD,
        );
        self.label(
            ctx,
            "Please update the app, then come back and grow!",
            40.0,
            Color::srgb(0.85, 1.0, 0.9),
            4.0,
            Vec2::new(0.0, -50.0),
            z::HUD,
        );
    }

    /// The meadow behind the Play Card (it draws the title, the goal line
    /// and each child's level cards; the core runs the seats and the
    /// ready check). The children stand at their beds; no questions.
    fn enter_card(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(false);
        ctx.zone_centre(true);
        self.focus = 0.0;
        for s in &mut self.seats {
            Self::clear_question(ctx, s);
            s.phase = Phase::Idle;
        }
        self.relayout(ctx);
    }

    /// Each seat's learner for the round: the one kept for that colour if
    /// it was started at the level they chose now, else a new one at it.
    fn take_levels(&mut self) {
        for k in 0..self.seats.len() {
            let slot = self.seats[k].slot;
            let level = level_index(self.card.seat_answer("level", slot));
            if self.seats[k].level != level {
                self.seats[k].level = level;
                self.seats[k].learner = self.new_learner(level);
            }
        }
    }

    /// A new learner at `level` (the `garden=` start option grows some of
    /// its garden, for screenshots).
    fn new_learner(&self, level: usize) -> Learner {
        let mut l = Learner::starting_at(skills::by_key(LEVELS[level].from).unwrap_or(0));
        if self.garden_arg > 0 {
            for i in 0..self.garden_arg.min(LADDER.len()) {
                l.skills[i].boxed = learner::MASTER_BOX;
                l.skills[i].bloomed = true;
            }
            l.seeds = self.garden_arg as u32 * 9;
            l.fast = false;
        }
        l
    }

    /// The card's start (after the core's count-in, with "Let's grow your
    /// garden!"): each child's learner at their level, then the round.
    fn begin(&mut self, ctx: &mut Ctx) {
        self.round += 1;
        self.take_levels();
        for k in 0..self.seats.len() {
            self.dress(ctx, k);
        }
        self.go(ctx, State::Play);
    }

    fn enter_play(&mut self, ctx: &mut Ctx) {
        self.asked_log.clear();
        self.read_log.clear();
        ctx.sound("core:go", 0.5);
        let mut vine = Shape::new();
        vine.rounded_rect(
            Vec2::new(0.5, 0.0),
            Vec2::new(1.0, 1.0),
            0.4,
            Color::srgb(0.55, 0.9, 0.45),
            Color::srgb(0.3, 0.65, 0.3),
        );
        let m = ctx.mesh(&vine, false);
        let half = ctx.field() * 0.5;
        self.vine = Some(ctx.spawn_mesh(
            m,
            None,
            Tf::at(-half.x, half.y - 8.0, z::HUD).scaled_xy(Vec2::new(0.0, 10.0)),
        ));
        for k in 0..self.seats.len() {
            let s = &mut self.seats[k];
            s.learner.begin_session();
            s.hints_said.clear();
            s.read_n = s.asked;
            s.heard.clear();
            s.unread = 0;
            s.round_seeds = 0;
            s.rewards.clear();
            s.phase = Phase::Idle;
        }
        self.relayout(ctx);
        // (relayout asks the seats already: not twice.)
        for k in 0..self.seats.len() {
            if self.seats[k].phase == Phase::Idle {
                self.next_question(ctx, k);
            }
        }
        // The adventure: the first creature comes along the trail.
        self.trail = Trail::default();
        self.trail.next_at = Some(ctx.time() + 1.2);
        self.speech
            .push(talk::Kind::Hello, talk::LETS_GO, false, ctx.time());
    }

    // ---- the adventure ------------------------------------------------

    /// A finished question: the pet casts its next move at the creature,
    /// and grows a sunbeam.
    fn pet_move(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        let known = self.pet.moves().len();
        let kind = self.trail.moves % known;
        self.trail.moves += 1;
        if self.trail.enc.as_ref().is_some_and(|e| e.done.is_none()) {
            if let Some(w) = self.world.as_mut() {
                w.cast(ctx, kind, now);
            }
            ctx.sound("whoosh.wav", 0.3);
        } else if let Some(w) = self.world.as_mut() {
            w.cheer(now);
        }
        self.trail.sun += 1;
        for g in self.pet.shine(1) {
            self.trail.growth.push(g);
            if let Growth::Stage(_) = g {
                // (Celebrated on the end screen, said there: the round's
                // airtime is the questions'.)
                ctx.sound("garden.wav", 0.5);
            }
        }
        self.draw_pet(ctx);
    }

    /// A page of the storybook turns across the screen (under the boards):
    /// the world changes to `to` as it covers the middle.
    fn turn_page(&mut self, ctx: &mut Ctx, to: Region) {
        let field = ctx.field();
        if self.curls.is_empty() {
            self.curls = (0..CURLS)
                .map(|i| ctx.mesh(&page_curl(i as f32 / (CURLS - 1) as f32), false))
                .collect();
        }
        let node = ctx.spawn_mesh(
            self.curls[0],
            None,
            Tf::at(field.x * 1.1, 0.0, z::HUD - 6.0).scaled_xy(field * Vec2::new(1.08, 1.1)),
        );
        self.turn = Some((ctx.time(), to, node));
        // (A storybook page turning: sounds.rs.)
        ctx.sound("page.wav", 0.55);
    }

    /// The page turning: in from the right, covering the screen, the new
    /// region under it, then away to the left.
    fn page_step(&mut self, ctx: &mut Ctx) {
        let Some((t0, to, node)) = self.turn else {
            return;
        };
        const TURN: f32 = 1.1;
        let k = (ctx.time() - t0) / TURN;
        let field = ctx.field();
        if k >= 0.5 {
            if let Some(w) = self.world.as_mut() {
                w.set_region(ctx, to);
            }
        }
        if k >= 1.0 {
            ctx.despawn(node);
            self.turn = None;
            for s in &self.seats {
                if let Some(b) = &s.board {
                    b.set_visible(ctx, true);
                }
            }
            return;
        }
        // (The questions wait under the page: nothing floats over it.)
        for s in &self.seats {
            if let Some(b) = &s.board {
                b.set_visible(ctx, false);
            }
        }
        // (Eased in, a short hold over the middle, eased out; the leading
        // edge curls up as it sweeps, flattening as it lies over the page.)
        let x = if k < 0.42 {
            1.1 - ease(k / 0.42) * 1.1
        } else if k < 0.58 {
            0.0
        } else {
            -ease((k - 0.58) / 0.42) * 1.1
        };
        let curl = if k < 0.42 || k > 0.58 {
            0.55 + 0.45 * (std::f32::consts::PI * ((k - 0.5).abs() / 0.5)).sin()
        } else {
            0.2
        };
        let i = ((curl * (CURLS - 1) as f32).round() as usize).min(CURLS - 1);
        if let Some(&m) = self.curls.get(i) {
            ctx.set_mesh(node, m);
        }
        let tilt = (k - 0.5) * 0.08;
        ctx.set_transform(
            node,
            Tf {
                rot: tilt,
                ..Tf::at(x * field.x, 0.0, z::HUD - 6.0).scaled_xy(field * Vec2::new(1.08, 1.1))
            },
        );
    }

    /// Each frame of a round: creatures come along, moves land, a full
    /// meter makes a friend; the meter at its feet.
    fn trail_step(&mut self, ctx: &mut Ctx, landed: u32) {
        let now = ctx.time();
        let players = self.seats.len().max(1);
        // Someone new on the trail (not after the round's time is up).
        if self.trail.next_at.is_some_and(|t| now >= t) && self.clock < self.round_secs {
            self.trail.next_at = None;
            let (i, visit) = match self.region_arg.and_then(|r| {
                (0..CREATURES.len())
                    .find(|&i| CREATURES[i].region == r && !self.trail.met.contains(&i))
            }) {
                Some(i) => (i, false),
                // (Only regions that are built: the meadow and the pond. The
                // woods and the sky wait for their worlds.)
                None => adventure::next_creature(
                    self.pet.friends,
                    self.pet.stage().min(BUILT_STAGE),
                    self.pet.visits,
                    &self.trail.met,
                ),
            };
            self.trail.met.push(i);
            // Another region: the storybook's page turns to it.
            let to = Region::of(CREATURES[i].region);
            if self.world.as_ref().is_some_and(|w| w.region() != to) && self.turn.is_none() {
                self.turn_page(ctx, to);
            }
            self.trail.enc = Some(Encounter::new(i, visit, players));
            self.speech.push(
                talk::Kind::Hello,
                &adventure::hello_line(&CREATURES[i], visit),
                false,
                now,
            );
            // (A happy chirp as it arrives: its hello, without words.)
            ctx.sound("chirp.wav", 0.45);
        }
        for _ in 0..landed {
            let Some(e) = self.trail.enc.as_mut() else {
                break;
            };
            ctx.sound("tick.wav", 0.35);
            if e.spark(now) {
                let (i, visit) = (e.creature, e.visit);
                if let Some(w) = self.world.as_mut() {
                    w.friend(now);
                    w.cheer(now);
                }
                if self.stats {
                    ctx.log(&format!(
                        "number-garden: friend {} at {now:.1}",
                        CREATURES[i].name
                    ));
                }
                // (The friend fanfare: a music-box arpeggio, sounds.rs.)
                ctx.sound("fanfare.wav", 0.5);
                // (Queued in the budget: it never cuts off a question being read.)
                self.speech.push(
                    talk::Kind::Friend,
                    &adventure::friend_line(&CREATURES[i], visit),
                    true,
                    now,
                );
                // (Along the very bottom, under the children's feet; with two,
                // a little higher and smaller, clear of their names.)
                let (y, size) = if self.seats.len() > 1 {
                    (-ctx.field().y * 0.5 + 170.0, 56.0)
                } else {
                    (-ctx.field().y * 0.5 + 58.0, 46.0)
                };
                self.announcer.say(
                    ctx,
                    &adventure::friend_line(&CREATURES[i], visit),
                    gold(),
                    size,
                    y,
                    FRIEND_LINE,
                );
                if visit {
                    self.pet.visits += 1;
                    self.trail.visits += 1;
                } else {
                    self.pet.friends |= 1 << i;
                    self.trail.friends.push(i);
                }
                self.pet.rev += 1;
                self.trail.next_at = Some(now + world::DANCE + 0.9);
            }
        }
        // The creature in 3D, gone once it has skipped off; not while a
        // page is turning (it arrives in its own region, after the turn).
        let (who, cheer) = match &self.trail.enc {
            Some(e)
                if e.done.is_none_or(|t0| now - t0 < world::DANCE + 0.9) && self.turn.is_none() =>
            {
                (Some(e.creature), e.cheer())
            }
            _ => (None, 0.0),
        };
        // (`parade=1`: every creature in turn, shy to friend, for checking
        // their faces from the play camera.)
        let (who, cheer) = if self.parade {
            (
                Some((self.clock / 3.0) as usize % CREATURES.len()),
                ((self.clock % 3.0) / 2.0).min(1.0),
            )
        } else {
            (who, cheer)
        };
        if let Some(w) = self.world.as_mut() {
            w.guest(ctx, who, cheer, now);
        }
        self.meter(ctx, who);
    }

    /// The friendship meter: the creature's name and a row of stars over
    /// it, filling gold (never emptying).
    fn meter(&mut self, ctx: &mut Ctx, who: Option<usize>) {
        let filled = self
            .trail
            .enc
            .as_ref()
            .map_or(0, |e| e.sparks.min(e.needed));
        let want = who.map(|i| (i, filled));
        if self.trail.meter_shown != want {
            for n in self.trail.meter.drain(..) {
                ctx.despawn(n);
            }
            self.trail.meter_shown = want;
            if let (Some(i), Some(e)) = (who, self.trail.enc.as_ref()) {
                let root = ctx.spawn_empty(None, Tf::at(-5000.0, 0.0, z::HUD));
                let name = if e.done.is_some() {
                    format!("{}: friends!", CREATURES[i].name)
                } else {
                    CREATURES[i].name.to_string()
                };
                ctx.spawn_text(
                    &name,
                    38.0,
                    Color::WHITE,
                    5.0,
                    Some(root),
                    Tf::at(0.0, 42.0, 0.2),
                );
                let n = e.needed;
                let mut s = Shape::new();
                for k in 0..n {
                    let x = (k as f32 - (n as f32 - 1.0) * 0.5) * 46.0;
                    let col = if k < filled {
                        Color::srgb(1.0, 0.82, 0.25)
                    } else {
                        Color::srgba(1.0, 1.0, 1.0, 0.35)
                    };
                    dadtainment_sdk::star(&mut s, Vec2::new(x, 0.0), 21.0, col);
                }
                let m = ctx.mesh(&s, false);
                ctx.spawn_mesh(m, Some(root), Tf::at(0.0, 0.0, 0.1));
                self.trail.meter.push(root);
            }
        }
        // At the creature's feet, on the open lawn (over its head is where
        // the answer bubbles float); away while a page turns, and while the
        // friend line shows.
        let line_up = self
            .trail
            .enc
            .as_ref()
            .and_then(|e| e.done)
            .is_some_and(|t0| ctx.time() - t0 < FRIEND_LINE);
        if let (Some(&root), Some(w)) = (self.trail.meter.first(), self.world.as_ref()) {
            // (Two players: at its feet too; their names are in the outer
            // corners, the hints up under the books.)
            let spot = w.guest_spot();
            let at = w
                .cam
                .project(spot, ctx.field())
                .filter(|_| self.turn.is_none() && !line_up);
            let lift = -75.0;
            ctx.set_transform(
                root,
                at.map_or(Tf::at(-5000.0, 0.0, z::HUD), |p| {
                    Tf::at_v(p + Vec2::new(0.0, lift), z::HUD)
                }),
            );
        }
    }

    fn enter_garden(&mut self, ctx: &mut Ctx) {
        // (The seats open again with the card's end band.)
        ctx.sound("garden.wav", 0.55);
        ctx.sound("core:cheer", 0.3);
        for s in &mut self.seats {
            Self::clear_question(ctx, s);
            s.phase = Phase::Idle;
        }
        // (Low over the beds, clear of the family's news at the top.)
        self.announcer.say(
            ctx,
            "Look what grew!",
            Color::srgb(0.75, 1.0, 0.6),
            110.0,
            -40.0,
            3.0,
        );
        ctx.say_next(talk::LOOK, Voice::Guide);
        // (The pet's growing is told here, not over the round's questions.)
        if let Some(stage) = self.trail.growth.iter().rev().find_map(|g| {
            if let Growth::Stage(s) = g {
                Some(*s)
            } else {
                None
            }
        }) {
            ctx.say_next(&talk::grew(self.pet.name(), stage), Voice::Bright);
        }
        // Each seat colour keeps its learner while the game is open.
        for s in &self.seats {
            if s.slot < SEATS {
                self.kept[s.slot] = Some((s.level, s.learner.clone()));
            }
        }
        // Everyone's news, together (the pet and its friends).
        self.pet.adventures += 1;
        self.pet.rev += 1;
        self.save_pet(ctx);
        let half = ctx.field() * 0.5;
        let pet_name = self.pet.name();
        let mut news = vec![format!("{} sunbeams for {pet_name}!", self.trail.sun)];
        match self.trail.friends.as_slice() {
            [] => {}
            [one] => news.push(format!("New friend: {}!", CREATURES[*one].name)),
            many => news.push(format!(
                "{} new friends: {}!",
                many.len(),
                many.iter()
                    .map(|&i| CREATURES[i].name)
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
        if self.trail.visits > 0 {
            news.push(format!(
                "Played with {} old friend{} again!",
                self.trail.visits,
                if self.trail.visits > 1 { "s" } else { "" }
            ));
        }
        for g in &self.trail.growth {
            match g {
                Growth::Stage(s) => news.push(format!(
                    "{pet_name} grew into a {}!",
                    pet::STAGES[*s as usize].0
                )),
                Growth::Wear(a) => news.push(format!("{pet_name} got {}!", a.name())),
            }
        }
        news.truncate(4);
        for (j, l) in news.iter().enumerate() {
            // (At the top, over the children's own news: the bottom is the
            // core's "what next?".)
            self.label(
                ctx,
                l,
                if j == 0 { 44.0 } else { 36.0 },
                if j == 0 { gold() } else { cream() },
                4.0,
                Vec2::new(0.0, half.y - 60.0 - j as f32 * 44.0),
                z::OVERLAY,
            );
        }
        // Each child's own news, in their half (never compared).
        let n = self.order.len();
        for (i, &k) in self.order.clone().iter().enumerate() {
            let s = &self.seats[k];
            let x = if n > 1 {
                (i as f32 - 0.5) * half.x
            } else {
                0.0
            };
            let name = seat_name(s.slot);
            let colour = mix(seat_colour(s.slot), Color::WHITE, 0.3);
            // (Never a "0": nothing finished is just a thank-you.)
            // (Two players: no numbers side by side; each child's own news
            // is what grew. Solo keeps the count.)
            let first = if n > 1 {
                "Great learning!".to_string()
            } else if s.round_seeds > 0 {
                format!("{} questions finished!", s.round_seeds)
            } else {
                "Thanks for playing!".to_string()
            };
            let mut lines = vec![first];
            for r in &s.rewards {
                match *r {
                    Reward::Bloom(i) => lines.push(format!("New flower: {}!", LADDER[i].name)),
                    Reward::Placed(i) => lines.push(format!("{} is growing!", LADDER[i].name)),
                    // (Things to wear and growing are the pet's now.)
                    Reward::Accessory(_) | Reward::Grew(_) => {}
                }
            }
            lines.truncate(4);
            // (Over their bed, clear of the tall plants.)
            self.label(
                ctx,
                &name,
                64.0,
                colour,
                6.0,
                Vec2::new(x, 330.0),
                z::OVERLAY,
            );
            for (j, l) in lines.iter().enumerate() {
                self.label(
                    ctx,
                    l,
                    if j == 0 { 40.0 } else { 34.0 },
                    cream(),
                    4.0,
                    Vec2::new(x, 268.0 - j as f32 * 46.0),
                    z::OVERLAY,
                );
            }
        }
        // (Playing again or going home is the core's end band: garden().)
    }

    // ---- seats and layout ---------------------------------------------

    /// Who plays: everyone seated (at most two), left to right.
    /// A seat counts until it has been empty this long (the core's leave
    /// grace, the card's too): a moment out of view keeps the child's
    /// figure, bed and learner where they are.
    fn seated(&mut self, ctx: &Ctx) -> Vec<usize> {
        let present: Vec<usize> = ctx
            .players()
            .map(|b| b.slot)
            .filter(|&s| s < SEATS)
            .collect();
        for slot in 0..SEATS {
            self.away[slot] = if present.contains(&slot) {
                0.0
            } else {
                self.away[slot] + ctx.dt()
            };
        }
        (0..SEATS)
            .filter(|&s| {
                present.contains(&s)
                    || (self.away[s] < SEAT_GRACE && self.seats.iter().any(|x| x.slot == s))
            })
            .collect()
    }

    /// The seats changed: new seats for newcomers, leavers' go; everyone
    /// stands centred in their half (alone: in the middle).
    fn reseat(&mut self, ctx: &mut Ctx, now: &[usize]) {
        let mut changed = false;
        for k in (0..self.seats.len()).rev() {
            if !now.contains(&self.seats[k].slot) {
                let mut s = self.seats.remove(k);
                Self::clear_question(ctx, &mut s);
                // (Kept for their colour: back within the visit, they carry on.)
                if s.slot < SEATS {
                    self.kept[s.slot] = Some((s.level, s.learner.clone()));
                }
                changed = true;
            }
        }
        for &slot in now {
            if !self.seats.iter().any(|s| s.slot == slot) {
                // Whoever stands here: the learner kept for this colour, or
                // a new one at the level on the card (the gentlest until
                // they choose).
                let level = level_index(self.card.seat_answer("level", slot));
                let (level, learner) = match self.kept[slot].clone() {
                    Some(k) => k,
                    None => (level, self.new_learner(level)),
                };
                let s = Seat::new(slot, self.round * 31 + slot as u32 * 7 + 1, level, learner);
                self.seats.push(s);
                changed = true;
            }
        }
        if changed {
            self.seats.sort_by_key(|s| s.slot);
            self.relayout(ctx);
        }
    }

    fn relayout(&mut self, ctx: &mut Ctx) {
        self.order = (0..self.seats.len()).collect();
        let n = self.seats.len();
        // Where each figure stands: over the core's spots (a lone child in
        // the middle, two in their halves). A newcomer appears in place; a
        // figure already standing glides to its new place (glide_stands),
        // never jumps.
        let mut target = [None; SEATS];
        for (i, s) in self.seats.iter().enumerate() {
            if s.slot < SEATS {
                target[s.slot] = Some(world::stand_x(i, n));
            }
        }
        for slot in 0..SEATS {
            if target[slot].is_none() || self.stand_at[slot].is_none() {
                self.stand_at[slot] = target[slot];
            }
        }
        self.stand_target = target;
        self.place_stands(ctx);
        // Boards move with the layout.
        for k in 0..self.seats.len() {
            let s = &mut self.seats[k];
            if let Some(b) = s.board.take() {
                b.despawn(ctx);
            }
            Self::clear_question(ctx, s);
            if self.state == State::Play && s.phase != Phase::Done {
                s.phase = Phase::Idle;
            }
        }
        if self.state == State::Play {
            for k in 0..self.seats.len() {
                if self.seats[k].phase == Phase::Idle {
                    self.next_question(ctx, k);
                }
            }
        }
        self.refresh_hud(ctx);
        for k in 0..self.seats.len() {
            self.dress(ctx, k);
        }
    }

    /// The figures and their beds where they stand now.
    fn place_stands(&mut self, ctx: &mut Ctx) {
        let stands: Vec<(usize, f32)> = (0..SEATS)
            .filter_map(|s| self.stand_at[s].map(|x| (s, x)))
            .collect();
        if let Some(w) = self.world.as_mut() {
            w.stand(ctx, &stands);
        }
    }

    /// A figure that has somewhere new to stand glides there (eased, about
    /// half a second), never jumps.
    fn glide_stands(&mut self, ctx: &mut Ctx) {
        let k = (ctx.dt() * 7.0).min(1.0);
        let mut moved = false;
        for slot in 0..SEATS {
            if let (Some(at), Some(to)) = (self.stand_at[slot], self.stand_target[slot]) {
                if at != to {
                    let next = at + (to - at) * k;
                    self.stand_at[slot] = Some(if (to - next).abs() < 0.01 { to } else { next });
                    moved = true;
                }
            }
        }
        if moved {
            self.place_stands(ctx);
        }
    }

    /// The x (2D) of seat `k`'s half.
    fn half_x(&self, ctx: &Ctx, k: usize) -> f32 {
        let n = self.seats.len();
        if n <= 1 {
            0.0
        } else {
            (k as f32 - 0.5) * ctx.field().x * 0.5
        }
    }

    /// A seat's garden bed, from their learner.
    fn dress(&mut self, ctx: &mut Ctx, k: usize) {
        let s = &self.seats[k];
        let (slot, learner) = (s.slot, s.learner.clone());
        let colour = seat_colour(s.slot);
        if let Some(w) = self.world.as_mut() {
            w.garden(ctx, slot, &learner, ctx.time(), false);
            // (The pads' rims in the child's own colour.)
            w.set_pad_colour(slot, colour);
        }
    }

    /// Each seat's name and seeds at the top of their half.
    fn refresh_hud(&mut self, ctx: &mut Ctx) {
        for (_, a, b, _) in self.hud.drain(..) {
            ctx.despawn(a);
            ctx.despawn(b);
        }
        self.hud_sprouts.clear();
        if self.state != State::Play {
            return;
        }
        let half = ctx.field() * 0.5;
        let kit_seed = self.kit.as_ref().map(|k| k.seed);
        for k in 0..self.seats.len() {
            // (Spawned with their words: a text set in its node's first
            // frame doesn't take.)
            let s = &self.seats[k];
            let (who_name, seeds_now) = (seat_name(s.slot), s.learner.seeds);
            let colour = mix(seat_colour(s.slot), Color::WHITE, 0.35);
            // The bottom corner of their half (the board has the top).
            // (Two: each in the outer corner of their half, so the middle of
            // the bottom stays free for the creature and its meter.)
            let x = self.half_x(ctx, k)
                + if self.seats.len() > 1 {
                    if k == 0 {
                        -half.x * 0.5 + 170.0
                    } else {
                        half.x * 0.5 - 200.0
                    }
                } else {
                    -half.x + 200.0
                };
            let name = ctx.spawn_text(
                &who_name,
                44.0,
                colour,
                5.0,
                None,
                Tf::at(x, -half.y + 115.0, z::HUD),
            );
            // (The seed alone until the first one: never a "0".)
            // (Two players: the seed alone, never two numbers side by side.)
            let count = if self.seats.len() > 1 {
                String::new()
            } else {
                seed_count(seeds_now)
            };
            let seeds = ctx.spawn_text(
                &count,
                40.0,
                cream(),
                4.0,
                None,
                Tf::at(x + 20.0, -half.y + 62.0, z::HUD),
            );
            if self.seats.len() > 1 {
                // (Two players: a sprout that grows as they go, bigger, no
                // number.)
                let stage = growth_stage(s.round_seeds);
                if let Some(m) = self.kit.as_ref().map(|kit| kit.growth[stage]) {
                    // (To the right of the name, clear of it.)
                    let n = ctx.spawn_mesh(m, Some(seeds), Tf::at(80.0, 40.0, 0.1).scaled(74.0));
                    self.hud_sprouts.push((n, stage));
                }
            } else if let Some(m) = kit_seed {
                ctx.spawn_mesh(m, Some(seeds), Tf::at(-95.0, 0.0, 0.1).scaled(44.0));
            }
            self.hud
                .push((k, name, seeds, format!("{who_name}|{seeds_now}")));
        }
    }

    fn update_hud(&mut self, ctx: &mut Ctx) {
        // Two players' corner sprouts grow with what they finish.
        for (i, (node, shown)) in self.hud_sprouts.clone().into_iter().enumerate() {
            let Some(s) = self.seats.get(i) else { continue };
            let stage = growth_stage(s.round_seeds);
            if stage != shown {
                if let Some(m) = self.kit.as_ref().map(|kit| kit.growth[stage]) {
                    ctx.set_mesh(node, m);
                    self.hud_sprouts[i].1 = stage;
                    ctx.sound("sprout.wav", 0.3);
                }
            }
        }
        for i in 0..self.hud.len() {
            let (k, name, seeds, shown) = self.hud[i].clone();
            let Some(s) = self.seats.get(k) else { continue };
            let text = format!("{}|{}", seat_name(s.slot), s.learner.seeds);
            if text != shown {
                ctx.set_text(name, &seat_name(s.slot));
                ctx.set_text_color(name, mix(seat_colour(s.slot), Color::WHITE, 0.35));
                ctx.set_text(
                    seeds,
                    &if self.seats.len() > 1 {
                        String::new()
                    } else {
                        seed_count(s.learner.seeds)
                    },
                );
                self.hud[i].3 = text;
            }
        }
    }

    // ---- questions ----------------------------------------------------

    fn clear_question(ctx: &mut Ctx, s: &mut Seat) {
        for n in s.labels.drain(..) {
            ctx.despawn(n);
        }
        if let Some(b) = s.board.take() {
            b.despawn(ctx);
        }
        if let Some(n) = s.bot_node.take() {
            ctx.despawn(n);
        }
        s.pods = [Pod::default(); PADS];
        s.q = None;
        s.pads.disarm();
    }

    fn next_question(&mut self, ctx: &mut Ctx, k: usize) {
        let now = ctx.time();
        let n = self.seats.len();
        let x2d = self.half_x(ctx, k);
        let field = ctx.field();
        let skill_arg = self.skill_arg;
        // The other child's question type now (two children on the same
        // rung get different kinds of question).
        let other = self
            .seats
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != k)
            .find_map(|(_, o)| o.q.as_ref().map(|q| q.skill));
        let s = &mut self.seats[k];
        for node in s.labels.drain(..) {
            ctx.despawn(node);
        }
        let twin = s.twin.filter(|t| s.asked + 1 >= t.1);
        let (skill, level) = match skill_arg {
            Some((i, d)) => (i, d),
            // A twin of one they learned by being shown, two questions on
            // (retrieval: the same kind again, fresh numbers).
            None if twin.is_some() => {
                s.twin = None;
                let sk = twin.map_or(0, |t| t.0);
                (sk, s.learner.skills[sk].level)
            }
            None => {
                // (Variety: after the same skill twice running, or the same
                // as the other child's, ask the learner again a few times.)
                let clash = |s: &Seat, i: usize| {
                    s.recent.iter().filter(|&&r| r == Some(i)).count() >= 2 || other == Some(i)
                };
                let mut pick = s.learner.next(&mut s.rng);
                for _ in 0..4 {
                    if !clash(s, pick.0) {
                        break;
                    }
                    pick = s.learner.next(&mut s.rng);
                }
                // Still the same (a beginner has one rung to learn): a
                // sibling from the first rungs, gently.
                if clash(s, pick.0) {
                    if let Some(alt) = sibling(pick.0) {
                        pick = (alt, 0.2);
                    }
                }
                pick
            }
        };
        s.recent = [s.recent[1], Some(skill)];
        let q = skills::generate(skill, level, &mut s.rng);
        // The youngest's first rungs start with three pads (the low two and
        // one high), the fourth once the rung is mastered.
        s.absent = (skill <= 1 && !s.learner.skills[skill].mastered())
            .then(|| if q.correct == 1 { 0 } else { 1 });
        // The board over them.
        let kit = self.kit.as_ref().expect("kit");
        if s.board.is_none() {
            // (Two boards sit a little lower: clear of the pause chip.)
            let (size, y) = if n > 1 {
                (Vec2::new(field.x * 0.5 - 260.0, 300.0), 315.0)
            } else {
                (Vec2::new(820.0, 330.0), 335.0)
            };
            // (Two: a little right of each half's middle, so the books' narrow
            // left pages stay on the screen.)
            let nudge = if n > 1 { 75.0 } else { 0.0 };
            s.board = Some(Board::spawn(ctx, kit, Vec2::new(x2d + nudge, y), size));
        }
        if let Some(b) = s.board.as_mut() {
            b.ask(ctx, kit, &q);
            b.set_visible(ctx, true);
        }
        // The answers' words (or dots, or shapes), sized for a pad of
        // LABEL_FOR metres (place_labels scales them to the pads).
        for a in &q.answers {
            let len = a.label.chars().count();
            let size = match len {
                0..=2 => 110.0,
                3 => 92.0,
                4 => 78.0,
                _ => 64.0,
            };
            let node = if let Some(d) = a.dots {
                let root = ctx.spawn_empty(None, Tf::at(-5000.0, 0.0, z::HUD));
                let (marks, _) =
                    board::sketch(&skills::Support::Dots { n: d }, Vec2::new(150.0, 120.0));
                for m in marks {
                    ctx.spawn_mesh(
                        kit.mesh(m.piece),
                        Some(root),
                        Tf::at_v(m.pos, 0.1).scaled_xy(m.size * 0.8),
                    );
                }
                root
            } else if let Some(sh) = a.shape {
                // A shape to choose, drawn (its name is what's asked).
                let root = ctx.spawn_empty(None, Tf::at(-5000.0, 0.0, z::HUD));
                ctx.spawn_mesh(
                    kit.shapes[sh as usize % kit.shapes.len()],
                    Some(root),
                    Tf::at(0.0, 0.0, 0.1).scaled(130.0),
                );
                root
            } else {
                ctx.spawn_text(
                    &a.label,
                    size,
                    Color::WHITE,
                    9.0,
                    None,
                    Tf::at(-5000.0, 0.0, z::HUD),
                )
            };
            s.labels.push(node);
        }
        // Read aloud for the youngest: always when the words are new to this
        // child, or when neither of their last two questions was read (the
        // budget makes room; the pads wait for it, below).
        if s.asked > 0 && s.read_n != s.asked {
            s.unread += 1;
        }
        let words = talk::question(&q);
        let needed = talk::reads_aloud(q.skill)
            && (!s.heard.contains(&words) || s.unread >= 2 || talk::must_hear(q.skill));
        if talk::reads_aloud(q.skill) {
            self.speech
                .push_question(s.slot, s.asked + 1, &words, needed, now);
        }
        let skill_now = q.skill;
        s.q = Some(q);
        s.asked += 1;
        self.asked_log
            .push((s.slot, s.asked, skill_now, words.clone()));
        if self.stats {
            ctx.log(&format!(
                "number-garden: asks seat {} #{} at {now:.1}: {words}{}",
                s.slot,
                s.asked,
                if needed { " (must be read)" } else { "" }
            ));
        }
        s.phase = Phase::Arrive;
        s.t0 = now;
        s.tries = 0;
        s.shown = false;
        s.gone = [false; PADS];
        if let Some(a) = s.absent {
            s.gone[a] = true;
        }
        s.read_out = [false; PADS];
        s.key_pad = None;
        s.pads.arm(now + ARRIVE);
        s.bot_at = now + ARRIVE + 0.6 + s.rng.unit() * 0.8;
        s.bot_pick = None;
        // A question that must be read: its pads wait for the words (a
        // pre-reader never has to guess), at most WAIT_READ.
        s.waiting_read = (needed && ctx.has_speech()).then_some(now);
        if s.waiting_read.is_some() {
            s.pads.arm(now + WAIT_READ);
            s.bot_at = now + WAIT_READ + 0.6;
        }
    }

    /// Where a seat's pads float this frame: round their avatar's body
    /// (its shoulders and torso as drawn), from their own build, eased so
    /// they stay steady.
    fn place_pads(ctx: &Ctx, s: &mut Seat, x: f32) {
        let l = ctx.avatar_joint(s.slot, op::JOINT_LEFT_SHOULDER);
        let r = ctx.avatar_joint(s.slot, op::JOINT_RIGHT_SHOULDER);
        let hips = ctx.avatar_joint(s.slot, op::JOINT_HIPS);
        let body = match (l, r) {
            (Some(l), Some(r)) => {
                let c = (l + r) * 0.5;
                (c, hips.map_or(0.5, |h| h.distance(c)).clamp(0.3, 0.65))
            }
            _ => world::body_at(x),
        };
        let want: [Vec3; PADS] = std::array::from_fn(|i| world::pad_home(body, &s.pads.build, i));
        let radius = world::pad_radius(body.1);
        s.pad_at = Some(match s.pad_at {
            Some((at, r0)) => {
                let k = 1.0 - (-ctx.dt() / 0.25).exp();
                (
                    std::array::from_fn(|i| at[i].lerp(want[i], k)),
                    r0 + (radius - r0) * k,
                )
            }
            None => (want, radius),
        });
    }

    /// One seat's question, this frame.
    fn step_seat(&mut self, ctx: &mut Ctx, k: usize, x: f32) {
        let now = ctx.time();
        let dt = ctx.dt();
        let auto = ctx.autoplay();
        let accuracy = self.accuracy;
        let over = self.clock >= self.round_secs;
        let slot = self.seats[k].slot;
        // The pads (fed once a frame), the desktop's keys for the first
        // seat, or the bot.
        let mut chose: Option<usize> = None;
        {
            let s = &mut self.seats[k];
            Self::place_pads(ctx, s, x);
            let asking = s.phase == Phase::Ask;
            let event = ctx.player(slot).and_then(|b| s.pads.update(&b, now, dt));
            if self.stats && event.is_some() {
                ctx.log(&format!(
                    "number-garden: seat {slot} {event:?} hands {:?} build {:?}",
                    s.pads.hands, s.pads.build
                ));
            }
            match event {
                Some(PadEvent::Picked(i)) if asking => chose = Some(i),
                // A hand arrives on a pad: a soft tick (the hover).
                Some(PadEvent::Touched(_)) if asking => ctx.sound("tick.wav", 0.18),
                _ => {}
            }
            let n = s.q.as_ref().map_or(0, |q| q.answers.len());
            if k == 0 && asking && n > 0 {
                // Left / Right move round the pads (reading order), Enter
                // chooses the one lit.
                if ctx.key_left() || ctx.key_right() {
                    let step = if ctx.key_left() { n - 1 } else { 1 };
                    s.key_pad = Some(
                        s.key_pad
                            .map_or(if ctx.key_left() { n - 1 } else { 0 }, |p| (p + step) % n),
                    );
                } else if ctx.key_enter() {
                    chose = s.key_pad;
                }
            }
            // Autoplay: the bot reaches a hand out onto its pad and holds
            // it there, as a child would (straight to it if no simulated
            // body answers, as in tests).
            if auto && asking && now >= s.bot_at {
                if let Some((n, correct)) = s.q.as_ref().map(|q| (q.answers.len(), q.correct)) {
                    if s.bot_pick.is_none() {
                        let right = s.rng.unit() < accuracy;
                        let others: Vec<usize> =
                            (0..n).filter(|&i| i != correct && !s.gone[i]).collect();
                        s.bot_pick = Some(if right || others.is_empty() {
                            correct
                        } else {
                            others[s.rng.next() as usize % others.len()]
                        });
                    }
                    let pick = s.bot_pick.unwrap_or(correct);
                    if let Some(at) = s.pads.world(s.pads.build.spot(pick)) {
                        let node = *s.bot_node.get_or_insert_with(|| {
                            ctx.spawn_empty(None, Tf::at(-5000.0, 0.0, 0.0))
                        });
                        ctx.set_transform(node, Tf::at_v(at, 0.0));
                        ctx.bot_reach(node, pads::side(pick) > 0.0, now + 0.1);
                    }
                    if now >= s.bot_at + 4.0 && chose.is_none() {
                        if self.stats {
                            ctx.log(&format!("number-garden: seat {slot} bot chose pad {pick} directly (hands {:?})", s.pads.hands));
                        }
                        chose = Some(pick);
                    }
                }
            }
        }
        let s = &mut self.seats[k];
        let Some(q) = s.q.clone() else { return };
        let n = q.answers.len();
        let since = now - s.t0;
        // The youngest hear an answer as a hand rests on its pad (each
        // once a question, queued after anything being said).
        if s.phase == Phase::Ask {
            if let Some((p, f)) = s.pads.progress() {
                if f * pads::HOLD >= READ_AFTER && p < n && !s.read_out[p] && s.absent != Some(p) {
                    s.read_out[p] = true;
                    if let Some(line) = talk::answer(&q, p) {
                        self.speech
                            .push(talk::Kind::Answer(s.slot, s.asked), &line, false, now);
                    }
                }
            }
        }
        match s.phase {
            Phase::Arrive => {
                if since >= ARRIVE {
                    s.phase = Phase::Ask;
                }
            }
            Phase::Ask => {
                if let Some(i) = chose.filter(|&i| i < n && !s.gone[i]) {
                    let right = i == q.correct;
                    s.phase = Phase::Whoosh(i, right);
                    s.t0 = now;
                    s.pads.disarm();
                    ctx.sound("whoosh.wav", 0.45);
                }
            }
            Phase::Whoosh(i, right) => {
                if since >= WHOOSH {
                    s.t0 = now;
                    if right {
                        let how = if s.tries == 0 {
                            Outcome::FirstTry
                        } else {
                            Outcome::Shown
                        };
                        self.finish(ctx, k, i, how);
                    } else {
                        // Not it: set aside gently; the right one glows and
                        // the board shows how (counting it out for the
                        // youngest, who hear the hint), then on to the next.
                        s.tries += 1;
                        s.gone[i] = true;
                        ctx.sound("soft.wav", 0.4);
                        if s.tries == 1 && n > 2 {
                            // A gentle retry: that pad goes pale, the board
                            // helps (its words and picture), and they choose
                            // again from the rest.
                            s.phase = Phase::Ask;
                            s.pads.arm(now + 0.4);
                            s.bot_pick = None;
                            s.bot_at = now + 1.2 + s.rng.unit() * 0.6;
                            let kit = self.kit.as_ref().expect("kit");
                            if let Some(b) = s.board.as_mut() {
                                b.hint(ctx, kit, &q, now + 0.3);
                            }
                            if talk::reads_aloud(q.skill) {
                                // (Each hint's words once per child per round:
                                // after that the board shows them.)
                                if !s.hints_said.contains(&q.hint) {
                                    s.hints_said.push(q.hint.clone());
                                    self.speech.push(
                                        talk::Kind::Hint(s.slot, s.asked),
                                        &q.hint,
                                        false,
                                        now,
                                    );
                                }
                            }
                        } else {
                            s.shown = true;
                            s.phase = Phase::Show;
                            let kit = self.kit.as_ref().expect("kit");
                            let mut count = 0.0;
                            if let Some(b) = s.board.as_mut() {
                                b.hint(ctx, kit, &q, now + 0.3);
                                count = b.count_secs();
                            }
                            s.show_for = (count + 1.1).clamp(SHOW_SECS, SHOW_MAX);
                            // (The hint is said once a question: the retry said it.)
                            if talk::reads_aloud(q.skill) && s.tries == 1 {
                                // (Each hint's words once per child per round:
                                // after that the board shows them.)
                                if !s.hints_said.contains(&q.hint) {
                                    s.hints_said.push(q.hint.clone());
                                    self.speech.push(
                                        talk::Kind::Hint(s.slot, s.asked),
                                        &q.hint,
                                        false,
                                        now,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            Phase::Show => {
                if since >= s.show_for {
                    s.t0 = now;
                    self.finish(ctx, k, q.correct, Outcome::Shown);
                }
            }
            Phase::Cheer => {
                if since >= CHEER {
                    if over {
                        s.phase = Phase::Done;
                        // (Their board stays, with a kind line; their pads
                        // fold away while the other child finishes.)
                        let board = s.board.take();
                        Self::clear_question(ctx, s);
                        s.board = board;
                        let others = self
                            .seats
                            .iter()
                            .enumerate()
                            .filter(|(j, o)| *j != k && o.phase != Phase::Done)
                            .count();
                        if others > 0 {
                            let other = self
                                .seats
                                .iter()
                                .enumerate()
                                .find(|(j, o)| *j != k && o.phase != Phase::Done)
                                .map(|(_, o)| seat_name(o.slot))
                                .unwrap_or_default();
                            let line = format!("Well done! Let's cheer for {other}!");
                            if let Some(b) = self.seats[k].board.as_mut() {
                                b.rest(ctx, &line);
                            }
                        } else if let Some(b) = self.seats[k].board.take() {
                            b.despawn(ctx);
                        }
                    } else {
                        self.next_question(ctx, k);
                        return;
                    }
                }
            }
            Phase::Idle | Phase::Done => {}
        }
        // The board's count-along.
        let s = &mut self.seats[k];
        if let Some(b) = s.board.as_mut() {
            if b.update(ctx, now) {
                ctx.sound("tick.wav", 0.3);
            }
        }
        // The pads: float in; a hand on one lights it (the hover) and the
        // hold fills it with light; the chosen one pops; one set aside
        // goes pale; the right one glows when shown.
        let (homes, radius) = s.pad_at.unwrap_or_else(|| ([Vec3::ZERO; PADS], 0.25));
        let held = s.pads.progress().filter(|_| s.phase == Phase::Ask);
        for i in 0..PADS {
            let mut p = Pod::default();
            // (Done for the round: the pads are folded away.)
            if i < n && s.phase != Phase::Done {
                let arrive = ((now - s.t0) / ARRIVE).clamp(0.0, 1.0);
                let k_in = if s.phase == Phase::Arrive {
                    ease(arrive)
                } else {
                    1.0
                };
                p.shown = true;
                p.size = radius;
                p.pos = homes[i] + Vec3::new(0.0, 0.0, -1.5) * (1.0 - k_in);
                p.scale = k_in;
                p.fade = 1.0;
                if let Some(f) = held.filter(|h| h.0 == i).map(|h| h.1) {
                    p.lit = 0.45 + 0.55 * f;
                    p.fill = f;
                    p.scale *= 1.0 + 0.1 * ease(f * 4.0);
                } else if s.phase == Phase::Ask && s.key_pad == Some(i) {
                    p.lit = 0.5;
                }
                if s.absent == Some(i) {
                    p.shown = false;
                } else if s.gone[i] {
                    p.pale = 1.0;
                    p.fade = 0.3;
                    p.pos.y -= 0.06;
                    p.scale *= 0.8;
                }
                if s.shown && i == q.correct {
                    p.pulse = 1.0;
                    p.lit = p.lit.max(0.5);
                }
                match s.phase {
                    Phase::Whoosh(j, right) if j == i => {
                        let w = ((now - s.t0) / WHOOSH).clamp(0.0, 1.0);
                        p.lit = 1.0;
                        p.fill = if right { 1.0 } else { 1.0 - w };
                        p.scale =
                            1.0 + if right { 0.3 } else { 0.12 } * (w * std::f32::consts::PI).sin();
                    }
                    Phase::Cheer if i == q.correct => {
                        p.shown = false;
                    }
                    Phase::Cheer => {
                        p.fade = (1.0 - (now - s.t0) / 0.4).max(0.0) * p.fade;
                    }
                    _ => {}
                }
            }
            s.pods[i] = p;
        }
    }

    /// A question finished on answer `i` (right away, or once shown): the
    /// burst and the words for it, the learner's record, the garden, and
    /// the pet's move.
    fn finish(&mut self, ctx: &mut Ctx, k: usize, i: usize, how: Outcome) {
        let now = ctx.time();
        let s = &mut self.seats[k];
        let slot = s.slot;
        let Some(q) = s.q.clone() else { return };
        s.phase = Phase::Cheer;
        s.t0 = now;
        ctx.sound("chime.wav", 0.55);
        let at = s.pods[i].pos;
        let line = match how {
            Outcome::Shown => PRAISE_SHOWN[s.praise % PRAISE_SHOWN.len()],
            _ => PRAISE[s.praise % PRAISE.len()],
        };
        s.praise += 1;
        if let Some(b) = &s.board {
            b.say(ctx, line);
        }
        // (Said for the youngest; once shown, the hint was their line.)
        if talk::reads_aloud(q.skill) && how != Outcome::Shown && (s.praise - 1) % PRAISE_EVERY == 0
        {
            // (The spoken words take turns across both children, so the same
            // praise isn't said twice running.)
            let said = PRAISE[self.praise_said % PRAISE.len()];
            self.praise_said += 1;
            self.speech.push(talk::Kind::Cheer, said, false, now);
        }
        if how == Outcome::Shown && s.twin.is_none() {
            s.twin = Some((q.skill, s.asked + 2));
        }
        let rewards = s.learner.record(q.skill, how);
        s.round_seeds += 1;
        let blooms = rewards
            .iter()
            .any(|r| matches!(r, Reward::Bloom(_) | Reward::Placed(_)));
        s.rewards.extend(rewards);
        let learner = s.learner.clone();
        if let Some(w) = self.world.as_mut() {
            w.burst(slot, at, now);
            w.garden(ctx, slot, &learner, now + 0.9, true);
        }
        if blooms {
            ctx.sound("sprout.wav", 0.5);
        }
        // Every finished question is one of the pet's moves.
        self.pet_move(ctx);
    }

    /// The answers' words (dots, shapes) over their pads, sized to them.
    fn place_labels(&mut self, ctx: &mut Ctx) {
        let field = ctx.field();
        let Some(cam) = self.world.as_ref().map(|w| w.cam) else {
            return;
        };
        let turning = self.turn.is_some();
        for s in &mut self.seats {
            let Some(q) = &s.q else { continue };
            let n = q.answers.len();
            for i in 0..s.labels.len().min(n) {
                let p = s.pods[i];
                let at = cam
                    .project(p.pos, field)
                    .filter(|_| p.shown && p.fade > 0.25 && !turning);
                let hide = Tf::at(-5000.0, 0.0, z::HUD);
                match at {
                    Some(at) => {
                        let sc = (p.scale * p.size / LABEL_FOR).max(0.01);
                        ctx.set_transform(s.labels[i], Tf::at_v(at, z::HUD).scaled(sc));
                    }
                    None => ctx.set_transform(s.labels[i], hide),
                }
            }
        }
    }

    // ---- per state ----------------------------------------------------

    fn play(&mut self, ctx: &mut Ctx) {
        let n = self.seats.len();
        for k in 0..n {
            if self.seats[k].phase == Phase::Idle {
                self.next_question(ctx, k);
            }
            let x = world::stand_x(k, n);
            self.step_seat(ctx, k, x);
            if self.seats[k].first && self.seats[k].phase == Phase::Ask {
                self.seats[k].first = false;
                if let Some(b) = &self.seats[k].board {
                    b.say(ctx, talk::FIRST);
                }
                if k == 0 {
                    self.speech
                        .push(talk::Kind::Hello, talk::FIRST, false, ctx.time());
                }
            }
        }
        self.place_labels(ctx);
        self.update_hud(ctx);
        if let Some(v) = self.vine {
            let half = ctx.field() * 0.5;
            let k = (self.clock / self.round_secs).min(1.0);
            ctx.set_transform(
                v,
                Tf::at(-half.x, half.y - 8.0, z::HUD).scaled_xy(Vec2::new(half.x * 2.0 * k, 10.0)),
            );
        }
        // (Someone who wandered off mid-question doesn't keep the others
        // waiting long.)
        let done = !self.seats.is_empty()
            && (self.seats.iter().all(|s| s.phase == Phase::Done)
                || self.clock >= self.round_secs + 25.0)
            && self.clock >= self.round_secs;
        if done || (self.seats.is_empty() && self.clock > 5.0) {
            self.go(ctx, State::Garden);
        }
    }

    fn garden(&mut self, ctx: &mut Ctx) {
        self.focus = (self.clock / 2.0).min(1.0);
        if self.clock - ctx.dt() < GARDEN_SECS && self.clock >= GARDEN_SECS {
            // The core's end band, once the garden has had its moment:
            // KEEP PLAYING (the same levels again) or GO BACK (home).
            self.card.round_over(ctx);
        }
    }
}

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    1.0 - (1.0 - k).powi(3)
}

impl Game for NumberGarden {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let pinned = ctx.arg("quality").and_then(|q| q.parse().ok());
        let skill_arg = ctx.arg("skill").and_then(skills::by_key).map(|i| {
            (
                i,
                ctx.arg("level").and_then(|v| v.parse().ok()).unwrap_or(0.5),
            )
        });
        let mut game = NumberGarden {
            state: State::Card,
            clock: 0.0,
            round: 0,
            world: None,
            kit: None,
            quality: Governor::new(ctx.phone(), pinned),
            seats: Vec::new(),
            order: Vec::new(),
            round_secs: ctx
                .arg("round")
                .and_then(|v| v.parse().ok())
                .unwrap_or(ROUND_SECS),
            accuracy: ctx
                .arg("accuracy")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.75),
            skill_arg,
            garden_arg: ctx.arg("garden").and_then(|v| v.parse().ok()).unwrap_or(0),
            stats: ctx.arg("stats") == Some("1"),
            focus: 0.0,
            card: play_card(),
            kept: [None, None],
            away: [SEAT_GRACE; SEATS],
            stand_at: [None; SEATS],
            stand_target: [None; SEATS],
            screen: Vec::new(),
            bobs: Vec::new(),
            announcer: Announcer::default(),
            hud: Vec::new(),
            hud_sprouts: Vec::new(),
            vine: None,
            music: Vec::new(),
            music_level: [0.0; 4],
            // The game's pet, as this session left it (else a new one).
            pet: ctx.memo(pet::KEY).and_then(Pet::decode).unwrap_or_default(),
            pet_drawn: None,
            trail: Trail::default(),
            speech: talk::Budget::default(),
            praise_said: 0,
            asked_log: Vec::new(),
            read_log: Vec::new(),
            region_arg: ctx
                .arg("region")
                .and_then(|v| v.parse().ok())
                .filter(|&r: &usize| r < adventure::REGIONS.len()),
            turn: None,
            parade: ctx.arg("parade") == Some("1"),
            curls: Vec::new(),
        };
        // (Screenshots: `pet=<sunbeams>` grows the session's pet.)
        if let Some(sun) = ctx.arg("pet").and_then(|v| v.parse::<u32>().ok()) {
            game.pet.sun = sun;
            game.pet.friends = (1u32 << (sun / 25).min(12)) - 1;
            game.pet.colour = (sun as usize / 7) % pet::COLOURS.len();
            game.pet.ears = (sun as usize / 3) % pet::EARS.len();
        }
        if !ctx.has_3d() {
            game.go(ctx, State::NoEngine);
            return game;
        }
        // (Generated in code, sounds.rs: one gentle loop per region.)
        game.music = MUSIC
            .iter()
            .enumerate()
            .map(|(r, f)| ctx.music(f, if r == 0 { MUSIC_LEVEL } else { 0.0 }, true))
            .collect();
        game.music_level[0] = MUSIC_LEVEL;
        ctx.music("meadow.wav", 0.3, true);
        game.kit = Some(Kit::new(ctx));
        let w = World::new(ctx, game.quality.tier());
        w.avatars(ctx);
        game.world = Some(w);
        // The card opens on each seat colour's level kept for this session
        // (else COUNTING, the gentlest).
        game.card.open(ctx);
        game.go(ctx, State::Card);
        game
    }

    fn update(&mut self, ctx: &mut Ctx) {
        self.clock += ctx.dt();
        for b in &self.bobs {
            b.update(ctx);
        }
        if self.state == State::NoEngine {
            return;
        }
        self.announcer.update(ctx);
        let now = self.seated(ctx);
        if now.len() != self.seats.len() || now.iter().zip(&self.seats).any(|(a, s)| *a != s.slot) {
            self.reseat(ctx, &now);
        }
        self.glide_stands(ctx);
        // The Play Card: each child's level, the start (after the core's
        // count-in), KEEP PLAYING (the garden put away while the core counts
        // in again), and back to the card.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => self.begin(ctx),
            Some(CardEvent::Replaying) | Some(CardEvent::ToCard) => self.go(ctx, State::Card),
            _ => {}
        }
        match self.state {
            State::Card | State::NoEngine => {}
            State::Play => self.play(ctx),
            State::Garden => self.garden(ctx),
        }
        self.draw_pet(ctx);
        // The 3D world.
        let mut pods = [[Pod::default(); PADS]; SEATS];
        for s in &self.seats {
            if s.slot < SEATS {
                pods[s.slot] = s.pods;
            }
        }
        let t = ctx.time();
        // (No pet close-up: the pet screen is gone.)
        let focus = self.focus;
        let landed = self
            .world
            .as_mut()
            .map_or(0, |w| w.update(ctx, t, &pods, focus, 0.0));
        // The speech budget: one line at a time, spaced; with two children a
        // longer gap, for some quiet between the reads.
        self.speech.gap = if self.seats.len() > 1 {
            talk::GAP_TWO
        } else {
            talk::GAP
        };
        {
            let seats = &self.seats;
            let live = |slot: usize| {
                seats
                    .iter()
                    .find(|s| s.slot == slot && s.q.is_some())
                    .map(|s| s.asked)
            };
            if let Some((kind, text, bright)) = self.speech.next(t, live) {
                let v = if bright { Voice::Bright } else { Voice::Guide };
                if kind.read() {
                    ctx.say_read(&text, v)
                } else {
                    ctx.say_next(&text, v)
                }
                // A question read: that child has heard it; its pads open as
                // the words finish.
                if let talk::Kind::Question(slot, n) = kind {
                    if let Some(s) = self
                        .seats
                        .iter_mut()
                        .find(|s| s.slot == slot && s.asked == n)
                    {
                        s.read_n = n;
                        s.unread = 0;
                        s.heard.push(text.clone());
                        if s.waiting_read.take().is_some() {
                            s.pads.arm(t + 0.9);
                            s.bot_at = t + 1.3 + s.rng.unit() * 0.8;
                        }
                    }
                    self.read_log.push((slot, n, text.clone()));
                }
                if self.stats {
                    ctx.log(&format!("number-garden: says {kind:?} at {t:.1}: {text}"));
                }
            }
        }
        self.page_step(ctx);
        // The region's music fades in, the others out.
        if let Some(w) = self.world.as_ref() {
            let on = w.region().index();
            let k = (ctx.dt() / 1.2).min(1.0);
            for r in 0..self.music.len().min(4) {
                let want = if r == on { MUSIC_LEVEL } else { 0.0 };
                let v = self.music_level[r] + (want - self.music_level[r]) * k * 3.0;
                let v = if (v - want).abs() < 0.004 { want } else { v };
                if v != self.music_level[r] {
                    self.music_level[r] = v;
                    ctx.music_control(self.music[r], op::MUSIC_VOLUME, v);
                }
            }
        }
        // Each player's storybook stands behind their board.
        let field = ctx.field();
        for slot in 0..SEATS {
            let board = self
                .seats
                .iter()
                .find(|s| s.slot == slot)
                .and_then(|s| s.board.as_ref())
                .map(|b| (b.centre, b.size));
            let board = board.filter(|_| matches!(self.state, State::Play));
            if let Some(w) = self.world.as_mut() {
                w.book(ctx, slot, board, field);
            }
        }
        if self.state == State::Play {
            self.trail_step(ctx, landed);
        }
        if self
            .quality
            .frame(ctx.dt(), ctx.frame_load(), ctx.thermal_level())
        {
            let tier = *self.quality.tier();
            if let Some(w) = self.world.as_mut() {
                w.apply_tier(ctx, &tier);
            }
            if self.stats {
                ctx.log(&format!("number-garden: quality -> {}", tier.name));
            }
        }
    }
}

export_game!(NumberGarden);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_are_named_and_coloured_by_their_seat() {
        // No profiles: whoever stands there is their seat's colour, never
        // a number.
        assert_eq!(seat_name(0), "Red");
        assert_eq!(seat_name(1), "Blue");
        assert_eq!(seat_colour(1), PLAYER_COLORS[1]);
    }

    #[test]
    fn the_play_card_asks_each_child_their_own_level_and_nothing_about_profiles() {
        use dadtainment_sdk::playcard::{Phase as CardPhase, StepKind};
        use dadtainment_sdk::protocol::READY_MARKED;
        let card = play_card();
        let rail = card.rail();
        // One step: each child's own level, three of them, gentlest
        // first and the default, in order (no wrapping round).
        assert_eq!(rail.steps.len(), 1);
        let step = &rail.steps[0];
        assert_eq!(
            (step.kind, step.key.as_str()),
            (StepKind::PerPlayer, "level")
        );
        assert!(!step.who, "no who's-playing step");
        let labels: Vec<&str> = step.options.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(labels, ["1, 2, 3", "3 + 2", "2 × 5"]);
        assert!(step.options.iter().all(|o| !o.blurb.is_empty()));
        assert_eq!(
            (card.seat_answer("level", 0), card.seat_answer("level", 1)),
            (Some("counting"), Some("counting"))
        );
        // It's the last step, so holding your card is your ready.
        let mut live = dadtainment_sdk::playcard::Rail::new(vec![level_step()]);
        live.seated = [true, false, false, false];
        live.begin(false);
        live.settle();
        assert_eq!(live.phase(), CardPhase::Step(0));
        assert!(live.is_last(0));
        assert_eq!(live.ready_mode(), READY_MARKED);
        // No grown-ups' settings.
        assert!(card.setting_value("lights").is_none());
        // Each level's first rung is on the ladder, climbing.
        let rungs: Vec<usize> = LEVELS
            .iter()
            .map(|l| skills::by_key(l.from).unwrap())
            .collect();
        assert!(rungs.windows(2).all(|w| w[0] < w[1]) && rungs[0] == 0);
        assert_eq!(level_index(Some("times")), 2);
        assert_eq!(level_index(Some("gone")), 0);
        assert_eq!(level_index(None), 0);
        // The goal line fits on one line, clear of the title.
        assert!(GOAL.chars().count() <= 40);
    }

    #[test]
    fn the_game_uses_no_profiles_and_says_nothing_on_the_card() {
        // Not the profiles API (identity, family, saves), not a profile
        // picker: the game works for whoever is standing there.
        let src = [
            include_str!("lib.rs"),
            include_str!("learner.rs"),
            include_str!("pet.rs"),
        ]
        .concat();
        for api in [
            "ctx.family",
            "ctx.identity",
            "confirm_identity",
            "new_profile",
            "save_set",
            "save_load",
            "saves_for",
            "has_profiles",
            "FamilyProfile",
            "Step::who",
        ] {
            assert!(
                !src.contains(&format!("{api}("))
                    && !src.contains(&format!("{api} "))
                    && !src.contains(&format!("{api},")),
                "{api}"
            );
        }
        // No welcome or pet-screen speech on the card.
        let lines: Vec<String> = talk::all_lines().into_iter().map(|l| l.1).collect();
        assert!(!lines.iter().any(|l| l == "Welcome to Sprout Quest!"
            || l == "Let's make our pet just right!"
            || l.starts_with("Hi! I'm ")));
    }

    #[test]
    fn a_child_s_learner_starts_at_the_level_they_chose_and_is_kept_for_their_colour() {
        let mut ctx = Ctx::new();
        begin(&mut ctx, 0.0, 0, child(None, 0.0, 0.0));
        let mut game = NumberGarden::new(&mut ctx);
        frame(
            &mut game,
            &mut ctx,
            1.0 / 30.0,
            0,
            child(None, 0.0, 1.0 / 30.0),
        );
        assert_eq!(game.seats.len(), 1);
        // A new learner at COUNTING (the card's default): the whole ladder
        // from the start.
        assert_eq!(
            (game.seats[0].level, game.seats[0].learner.frontier()),
            (0, Some(0))
        );
        // TIMES starts at the times tables.
        let mut l = game.new_learner(2);
        assert_eq!(l.frontier(), skills::by_key("times2510"));
        // At the start, the learner follows the level on the child's card
        // (here still COUNTING): a learner from another level is replaced.
        game.seats[0].level = 2;
        game.seats[0].learner = l.clone();
        game.take_levels();
        assert_eq!(
            (game.seats[0].level, game.seats[0].learner.frontier()),
            (0, Some(0))
        );
        // Kept for their colour: stepping away and back carries on.
        l.seeds = 7;
        game.seats[0].level = 2;
        game.seats[0].learner = l;
        // A moment out of view keeps the seat (the leave grace)...
        let mut t = 2.0;
        while t < 4.0 {
            t += 1.0 / 30.0;
            frame(&mut game, &mut ctx, t, 0, None);
        }
        assert_eq!(game.seats.len(), 1, "kept through a short tracking loss");
        // ...a longer one frees it, and coming back carries on.
        while t < 8.0 {
            t += 1.0 / 30.0;
            frame(&mut game, &mut ctx, t, 0, None);
        }
        assert!(game.seats.is_empty());
        frame(&mut game, &mut ctx, t + 0.1, 0, child(None, 0.0, t + 0.1));
        assert_eq!((game.seats[0].level, game.seats[0].learner.seeds), (2, 7));
    }

    #[test]
    fn a_lone_figure_glides_aside_when_a_second_child_joins_never_jumps() {
        let mut ctx = Ctx::new();
        let mut t = 0.0;
        begin(&mut ctx, t, 0, child(None, 0.0, 0.0));
        let mut game = NumberGarden::new(&mut ctx);
        t += 1.0 / 30.0;
        frame(&mut game, &mut ctx, t, 0, child(None, 0.0, t));
        // Alone: in the middle.
        assert_eq!(game.stand_at[0], Some(0.0));
        // Blue joins: Red glides to their half, Blue appears in theirs.
        let two = |ctx: &mut Ctx, t: f32| {
            let mut input = dadtainment_sdk::protocol::Input {
                time: t,
                dt: 1.0 / 30.0,
                flags: dadtainment_sdk::protocol::FLAG_3D,
                field: [1920.0, 1080.0],
                args: "round=600".into(),
                ..Default::default()
            };
            input.players[0] = child(None, 0.0, t);
            input.players[1] = child(None, 0.0, t);
            let mut w = dadtainment_sdk::protocol::Writer::default();
            input.encode(&mut w);
            assert!(ctx.begin_frame(&w.buf));
        };
        let mut last = 0.0f32;
        for _ in 0..40 {
            t += 1.0 / 30.0;
            two(&mut ctx, t);
            game.update(&mut ctx);
            let now = game.stand_at[0].unwrap();
            assert!((now - last).abs() < 0.6, "a jump: {last} -> {now}");
            last = now;
        }
        assert_eq!(
            (game.stand_at[0], game.stand_at[1]),
            (Some(world::stand_x(0, 2)), Some(world::stand_x(1, 2)))
        );
    }

    /// One frame of the whole game at `t`, with one child (or nobody) in
    /// the first seat.
    fn frame(
        game: &mut NumberGarden,
        ctx: &mut Ctx,
        t: f32,
        flags: u32,
        body: Option<[[f32; 3]; dadtainment_sdk::protocol::LANDMARKS]>,
    ) {
        begin(ctx, t, flags, body);
        game.update(ctx);
    }

    fn begin(
        ctx: &mut Ctx,
        t: f32,
        flags: u32,
        body: Option<[[f32; 3]; dadtainment_sdk::protocol::LANDMARKS]>,
    ) {
        begin_args(ctx, t, flags, body, "skill=add5 level=0.3 round=600");
    }

    fn begin_args(
        ctx: &mut Ctx,
        t: f32,
        flags: u32,
        body: Option<[[f32; 3]; dadtainment_sdk::protocol::LANDMARKS]>,
        args: &str,
    ) {
        let mut input = dadtainment_sdk::protocol::Input {
            time: t,
            dt: 1.0 / 30.0,
            flags: dadtainment_sdk::protocol::FLAG_3D | flags,
            field: [1920.0, 1080.0],
            args: args.into(),
            ..Default::default()
        };
        input.players[0] = body;
        let mut w = dadtainment_sdk::protocol::Writer::default();
        input.encode(&mut w);
        assert!(ctx.begin_frame(&w.buf));
    }

    type Joints = [[f32; 3]; dadtainment_sdk::protocol::LANDMARKS];

    /// A small child (4 years old) standing in the first seat: resting,
    /// or reaching a hand out onto pad `pad` from `start`.
    fn child(pad: Option<usize>, start: f32, t: f32) -> Option<Joints> {
        use pads::tests::{SMALL, hang, joints, reach};
        let w = &SMALL;
        let k = ((t - start) / 0.5).clamp(0.0, 1.0);
        let arm = |i: usize| {
            let (a, b) = (hang(w), reach(w, i, 0.9));
            pads::tests::Arm {
                to: a.to.lerp(b.to, k),
                forward: b.forward * k,
            }
        };
        let (l, r) = match pad {
            Some(i) if pads::side(i) < 0.0 => (arm(i), hang(w)),
            Some(i) => (hang(w), arm(i)),
            None => (hang(w), hang(w)),
        };
        Some(joints(w, 0.0, l, r, (t * 1000.0) as u64 + 7))
    }

    /// The game from the title to its first question, a child standing.
    fn to_play(ctx: &mut Ctx, t: &mut f32) -> NumberGarden {
        begin(ctx, *t, 0, child(None, 0.0, 0.0));
        let mut game = NumberGarden::new(ctx);
        while game.state != State::Play {
            *t += 1.0 / 30.0;
            let ready = if *t > 1.0 {
                dadtainment_sdk::protocol::FLAG_ALL_READY
            } else {
                0
            };
            frame(&mut game, ctx, *t, ready, child(None, 0.0, *t));
            assert!(*t < 15.0, "stuck in {:?}", game.state);
        }
        game
    }

    fn until_asked(game: &mut NumberGarden, ctx: &mut Ctx, t: &mut f32) {
        while game.seats[0].phase != Phase::Ask {
            *t += 1.0 / 30.0;
            frame(game, ctx, *t, 0, child(None, 0.0, *t));
            assert!(*t < 120.0, "never asked: {:?}", game.seats[0].phase);
        }
    }

    /// A small child reaches out onto the right pad and holds it, through
    /// the whole flow: it chooses, counts, and the game moves on. (The
    /// lesson of the old swipe bug: test the real gesture end to end.)
    #[test]
    fn a_childs_reach_and_hold_chooses_the_answer_and_the_game_moves_on() {
        let mut ctx = Ctx::new();
        let mut t = 0.0;
        let mut game = to_play(&mut ctx, &mut t);
        for question in 0..4 {
            until_asked(&mut game, &mut ctx, &mut t);
            let q = game.seats[0].q.clone().expect("a question");
            assert_eq!(q.answers.len(), PADS);
            let answered = game.seats[0].learner.answered;
            let (start, until) = (t + 0.3, t + 4.0);
            let mut chose = None;
            let mut filled = 0.0f32;
            while t < until {
                t += 1.0 / 30.0;
                frame(&mut game, &mut ctx, t, 0, child(Some(q.correct), start, t));
                filled = filled.max(game.seats[0].pods[q.correct].fill);
                if let Phase::Whoosh(i, _) = game.seats[0].phase {
                    chose = Some(i);
                }
                if game.seats[0].learner.answered > answered {
                    break;
                }
            }
            assert_eq!(
                chose,
                Some(q.correct),
                "question {question}: the reach to pad {} never chose (phase {:?})",
                q.correct,
                game.seats[0].phase
            );
            // The pad filled as the hand held it.
            assert!(filled > 0.9, "question {question}: fill {filled}");
            assert_eq!(
                game.seats[0].learner.answered,
                answered + 1,
                "question {question}: not counted"
            );
        }
    }

    /// Standing about, hands at the sides, chooses nothing, however long.
    #[test]
    fn resting_hands_answer_nothing_in_the_game() {
        let mut ctx = Ctx::new();
        let mut t = 0.0;
        let mut game = to_play(&mut ctx, &mut t);
        until_asked(&mut game, &mut ctx, &mut t);
        let end = t + 12.0;
        while t < end {
            t += 1.0 / 30.0;
            frame(&mut game, &mut ctx, t, 0, child(None, 0.0, t));
            assert_eq!(game.seats[0].phase, Phase::Ask, "at {t}");
        }
    }

    /// A pick that wasn't it: the right one is shown, the question still
    /// finishes (as "shown") and the next one comes, with no try again.
    /// Two children (bots) playing a whole round at the youngest rungs,
    /// with speech: every question whose words are new to a child is read
    /// to them, every shape, word and letter question always (a pre-reader
    /// can't guess those from a picture), and nobody goes three questions
    /// in a row without hearing one.
    #[test]
    fn two_children_both_hear_their_questions() {
        use dadtainment_sdk::protocol as p;
        let mut ctx = Ctx::new();
        let begin2 = |ctx: &mut Ctx, t: f32| {
            let flags = p::FLAG_3D
                | p::FLAG_AUTOPLAY
                | p::FLAG_SPEECH
                | if t > 1.0 { p::FLAG_ALL_READY } else { 0 };
            let mut input = p::Input {
                time: t,
                dt: 1.0 / 30.0,
                flags,
                field: [1920.0, 1080.0],
                args: "accuracy=0.6 round=150 region=2".into(),
                ..Default::default()
            };
            input.players[0] = child(None, 0.0, 0.0);
            input.players[1] = child(None, 0.0, 0.0);
            let mut w = p::Writer::default();
            input.encode(&mut w);
            assert!(ctx.begin_frame(&w.buf));
        };
        let mut t = 0.0f32;
        begin2(&mut ctx, t);
        let mut game = NumberGarden::new(&mut ctx);
        while game.state != State::Garden {
            t += 1.0 / 30.0;
            begin2(&mut ctx, t);
            game.update(&mut ctx);
            assert!(t < 260.0, "stuck in {:?}", game.state);
        }
        let asked = game.asked_log.clone();
        let read = game.read_log.clone();
        for slot in 0..2 {
            let mine: Vec<_> = asked
                .iter()
                .filter(|a| a.0 == slot && talk::reads_aloud(a.2))
                .collect();
            assert!(mine.len() >= 8, "seat {slot} asked only {}", mine.len());
            let was_read = |n: u32| read.iter().any(|r| r.0 == slot && r.1 == n);
            let mut heard: Vec<&str> = Vec::new();
            let mut unread_run = 0;
            for a in &mine {
                let key = LADDER[a.2].key;
                if !heard.contains(&a.3.as_str()) {
                    assert!(
                        was_read(a.1),
                        "seat {slot}: new words not read: {} ({key}) #{}
asked {:?}
read {:?}",
                        a.3,
                        a.1,
                        &asked,
                        &read
                    );
                }
                if matches!(key, "shapes" | "words" | "letters") {
                    assert!(
                        was_read(a.1),
                        "seat {slot}: {key} question not read: {}",
                        a.3
                    );
                }
                if was_read(a.1) {
                    heard.push(a.3.as_str());
                    unread_run = 0;
                } else {
                    unread_run += 1;
                    assert!(
                        unread_run <= 2,
                        "seat {slot}: three in a row unread at {}",
                        a.3
                    );
                }
            }
            // Both children are read to, often (not one starving the other).
            let n_read = read.iter().filter(|r| r.0 == slot).count();
            assert!(
                n_read * 2 >= mine.len(),
                "seat {slot}: {n_read} of {} read",
                mine.len()
            );
        }
    }

    /// One child to the round with these start options.
    fn to_play_args(ctx: &mut Ctx, t: &mut f32, args: &str) -> NumberGarden {
        begin_args(ctx, *t, 0, child(None, 0.0, 0.0), args);
        let mut game = NumberGarden::new(ctx);
        while game.state != State::Play || game.seats[0].phase != Phase::Ask {
            *t += 1.0 / 30.0;
            let ready = if *t > 1.0 {
                dadtainment_sdk::protocol::FLAG_ALL_READY
            } else {
                0
            };
            begin_args(ctx, *t, ready, child(None, 0.0, *t), args);
            game.update(ctx);
            assert!(*t < 30.0, "stuck in {:?}", game.state);
        }
        game
    }

    /// The first rungs start with three pads: one high pad is left out (not
    /// drawn, not chosen, its answer never the right one).
    #[test]
    fn the_first_rungs_start_with_three_pads() {
        let mut ctx = Ctx::new();
        let mut t = 0.0;
        let game = to_play_args(&mut ctx, &mut t, "skill=count5 level=0.2 round=600");
        let s = &game.seats[0];
        let q = s.q.as_ref().unwrap();
        let gone = s.absent.expect("a pad left out");
        assert!(gone < 2, "a high pad");
        assert_ne!(gone, q.correct);
        assert!(!s.pods[gone].shown);
        assert_eq!((0..PADS).filter(|&i| s.pods[i].shown).count(), 3);
        // A later rung has all four.
        let mut ctx = Ctx::new();
        let mut t = 0.0;
        let game = to_play_args(&mut ctx, &mut t, "skill=add5 level=0.3 round=600");
        assert_eq!(game.seats[0].absent, None);
        assert_eq!(
            (0..PADS).filter(|&i| game.seats[0].pods[i].shown).count(),
            4
        );
    }

    /// A question learned by being shown comes back as a twin (the same
    /// skill, a fresh question) two questions later.
    #[test]
    fn a_question_shown_comes_back_as_a_twin_two_later() {
        let mut ctx = Ctx::new();
        let mut t = 0.0;
        let mut game = to_play_args(&mut ctx, &mut t, "round=600");
        let skill = game.seats[0].q.as_ref().unwrap().skill;
        let asked = game.seats[0].asked;
        let correct = game.seats[0].q.as_ref().unwrap().correct;
        game.finish(&mut ctx, 0, correct, Outcome::Shown);
        assert_eq!(game.seats[0].twin, Some((skill, asked + 2)));
        // The next question is whatever comes; the one after is the twin.
        game.next_question(&mut ctx, 0);
        assert_eq!(game.seats[0].asked, asked + 1);
        game.next_question(&mut ctx, 0);
        assert_eq!(game.seats[0].asked, asked + 2);
        assert_eq!(game.seats[0].q.as_ref().unwrap().skill, skill);
        assert_eq!(game.seats[0].twin, None);
    }

    #[test]
    fn a_pick_that_was_not_it_goes_pale_and_they_choose_again() {
        let mut ctx = Ctx::new();
        let mut t = 0.0;
        let mut game = to_play(&mut ctx, &mut t);
        until_asked(&mut game, &mut ctx, &mut t);
        let q = game.seats[0].q.clone().unwrap();
        let other = (q.correct + 1) % PADS;
        let answered = game.seats[0].learner.answered;
        let before = game.seats[0].learner.skills[q.skill];
        let start = t + 0.3;
        let mut retried = false;
        let mut second: Option<f32> = None;
        while game.seats[0].learner.answered == answered {
            t += 1.0 / 30.0;
            // Reach the wrong pad, hold, rest; then (asked again) the right one.
            let s = &game.seats[0];
            if second.is_none() && s.gone[other] && s.phase == Phase::Ask {
                retried = true;
                // The pick went pale; the right one isn't given away.
                assert_eq!(s.pods[q.correct].pulse, 0.0);
                assert!(s.pods[other].pale > 0.0);
                second = Some(t + 0.8);
            }
            let pad = match second {
                None => (t < start + 1.6).then_some(other),
                Some(t2) => (t >= t2 && t < t2 + 1.6).then_some(q.correct),
            };
            frame(
                &mut game,
                &mut ctx,
                t,
                0,
                child(pad, if let Some(t2) = second { t2 } else { start }, t),
            );
            assert_ne!(
                game.seats[0].phase,
                Phase::Show,
                "the first pick that wasn't it is a retry"
            );
            assert!(
                t < start + 12.0,
                "never moved on: {:?}",
                game.seats[0].phase
            );
        }
        assert!(retried);
        // Counted as seen (a seed, a pet move), not as right first time.
        let after = game.seats[0].learner.skills[q.skill];
        assert_eq!((after.seen, after.right), (before.seen + 1, before.right));
        until_asked(&mut game, &mut ctx, &mut t);
        assert_ne!(game.seats[0].q.as_ref().unwrap(), &q, "the next question");
    }

    #[test]
    fn every_word_on_screen_is_kind() {
        let all: Vec<&str> = PRAISE
            .iter()
            .chain(&PRAISE_SHOWN)
            .chain(&[talk::FIRST])
            .copied()
            .collect();
        for (i, _) in LADDER.iter().enumerate() {
            let mut rng = Rand::new(i as u32 + 1);
            let q = skills::generate(i, 0.5, &mut rng);
            for word in ["wrong", "miss", "no!", "bad", "fail", "incorrect", "x "] {
                assert!(
                    !q.hint.to_lowercase().contains(word),
                    "{}: {}",
                    LADDER[i].key,
                    q.hint
                );
            }
        }
        for line in all {
            for word in ["wrong", "miss", "fail", "lose", "first", "best", "beat"] {
                assert!(!line.to_lowercase().contains(word), "{line}");
            }
        }
    }
}
