//! Activity Land: keep the balloons up, together. (A second mode, Ball Pit:
//! splash a pit of balls up to catch the stars.)
//!
//! Balloons drift slowly down from a summer sky; everyone seated bops them
//! back up with a hand or their head. It is a cooperative family game: the
//! family counts its bops together, and nothing is lost when a balloon
//! reaches the grass. It bounces softly back up, and only that balloon's
//! "flight" (bops in a row before it touched down) starts again. More
//! balloons join as the round goes on, each over a player, until everyone
//! is keeping about four going. Players can bop balloons across to each
//! other.
//!
//! Ball Pit: the bottom of the screen is a pit of bright balls that arms,
//! legs and heads push and fling (every limb is a collider moving with the
//! player). Stars float over the pit, on each player's side in turn; a ball
//! splashed into a star catches it. The pit leans gently towards the
//! players, so balls never sit out of reach.
//!
//! Activity Land (package id `play-place`). The Play Card (the SDK's shared
//! setup, docs/SETUP.md in DadTainment: take a seat, the mode is the
//! middle card, shown live behind the card; raise a hand; the core's
//! count-in) -> Playing (75 s; Bounce House 30 s) -> Results (the cheer,
//! then the core's end band: KEEP PLAYING plays the same mode again, GO
//! BACK goes home). Two players (manifest max_players), each on their own
//! side of the floor (manifest zones: the core holds the round while
//! someone is at the line).
//!
//! Start options (DAD_GAME_ARGS on the desktop): `mode=pit|bubbles|bounce`
//! (the card's first-visit default), `rainbow=<n>` (Bubble Pop).

mod bounce;
mod bubbles;

use dadtainment_sdk::ui::{
    Announcer, Bob, CardEvent, Opt, PlayCard, Step, cream, gold, ink, muted, player_light, z,
};

/// How many seats played (for picking a cheer without grading).
fn who_count(played: &[bool]) -> usize {
    played.iter().filter(|p| **p).count()
}
use dadtainment_sdk::{
    Body, Color, Ctx, Game, MeshId, Node, Shape, Tf, Vec2, export_game, landmark as lm, mix, shade,
    star,
};

pub(crate) const MAX_PLAYERS: usize = 4;
const ROUND_SECS: f32 = 75.0;
/// Bounce House is tiring: a short round.
const BOUNCE_ROUND_SECS: f32 = 30.0;
/// The last seconds of a short round are counted out loud and big.
const FINAL_COUNT: u32 = 5;
/// Results: the cheer alone this long, then the core's end band over it.
const RESULTS_INPUT_DELAY: f32 = 2.5;

/// Balloons: slow, floaty physics in world units (the screen is 1080 tall).
const RADIUS: f32 = 64.0;
const GRAVITY: f32 = 150.0;
const MAX_FALL: f32 = 230.0;
const BOP_SPEED: f32 = 640.0;
const MAX_SPEED: f32 = 900.0;
/// A hand or a head this close to a balloon's centre bops it.
const REACH: f32 = RADIUS + 34.0;
/// A balloon can't be bopped again for this long (one bop per touch).
const COOLDOWN: f32 = 0.3;
const FLOOR_Y: f32 = -470.0;
/// Everyone starts with a balloon over them; another joins every
/// NEW_BALLOON_EVERY / players seconds, over the player with the fewest
/// near them, up to BALLOONS_EACH each: four each by 54 s of the 75 s
/// round, alone or together (MAX_BALLOONS in all).
const BALLOONS_EACH: usize = 4;
const MAX_BALLOONS: usize = 8;
const NEW_BALLOON_EVERY: f32 = 18.0;
/// A new balloon comes in this far (across) either side of its player.
const NEW_BALLOON_SPREAD: f32 = 70.0;
/// A balloon bouncing off the grass heads back across towards the nearest
/// player: this much of the way each second (it slows as it goes), this
/// fast at most.
const BOUNCE_TO_PLAYER: f32 = 0.6;
const BOUNCE_ACROSS: f32 = 320.0;

/// The ball pit.
const BALL_R: f32 = 30.0;
/// Balls by the phone's thermal level (0, 1, 2+): fewer when warm.
const BALLS: [usize; 3] = [150, 115, 85];
const PIT_GRAVITY: f32 = 1500.0;
const PIT_BOUNCE: f32 = 0.35;
const BALL_TOP_SPEED: f32 = 1700.0;
/// Balls further than this (across) from every player lean towards one.
const LEAN_FROM: f32 = 260.0;
const LEAN_PUSH: f32 = 180.0;
/// Only balls this many radii off the floor lean (the bottom layers).
const LEAN_LAYERS: f32 = 3.0;
/// A slow ball higher than this off the floor slides off its pile, at
/// this push (px/s²).
const PILE_TOP: f32 = 330.0;
const PILE_SLIDE: f32 = 420.0;
/// A slow ball this much higher still drops in again from the sky.
const PILE_REDROP: f32 = 120.0;
const STARS: usize = 3;
const STAR_R: f32 = 52.0;
/// A ball this fast catches a star it touches.
const STAR_SPEED: f32 = 220.0;

/// Balloon colours: saturated and friendly, none of them a player's colour.
const COLOURS: [(f32, f32, f32); 6] = [
    (1.0, 0.2, 0.36),
    (1.0, 0.76, 0.0),
    (0.0, 0.76, 0.92),
    (0.6, 0.3, 1.0),
    (1.0, 0.46, 0.0),
    (1.0, 0.28, 0.72),
];
/// Pit balls: the classic primary mix.
const BALL_COLOURS: [(f32, f32, f32); 6] = [
    (0.98, 0.12, 0.22),
    (1.0, 0.8, 0.0),
    (0.05, 0.5, 1.0),
    (0.1, 0.8, 0.3),
    (1.0, 0.48, 0.0),
    (0.66, 0.28, 0.98),
];

/// The joints that make the limbs in the pit: the bones between them.
const LIMBS: [(usize, usize, f32); 10] = [
    (lm::LEFT_SHOULDER, lm::LEFT_ELBOW, 0.17),
    (lm::LEFT_ELBOW, lm::LEFT_WRIST, 0.17),
    (lm::RIGHT_SHOULDER, lm::RIGHT_ELBOW, 0.17),
    (lm::RIGHT_ELBOW, lm::RIGHT_WRIST, 0.17),
    (lm::LEFT_HIP, lm::LEFT_KNEE, 0.2),
    (lm::LEFT_KNEE, lm::LEFT_ANKLE, 0.18),
    (lm::RIGHT_HIP, lm::RIGHT_KNEE, 0.2),
    (lm::RIGHT_KNEE, lm::RIGHT_ANKLE, 0.18),
    (lm::LEFT_SHOULDER, lm::LEFT_HIP, 0.25),
    (lm::RIGHT_SHOULDER, lm::RIGHT_HIP, 0.25),
];
/// Every joint the pit tracks (for limb speeds), by index in this list.
const JOINTS: [usize; 13] = [
    lm::NOSE,
    lm::LEFT_SHOULDER,
    lm::RIGHT_SHOULDER,
    lm::LEFT_ELBOW,
    lm::RIGHT_ELBOW,
    lm::LEFT_WRIST,
    lm::RIGHT_WRIST,
    lm::LEFT_HIP,
    lm::RIGHT_HIP,
    lm::LEFT_KNEE,
    lm::RIGHT_KNEE,
    lm::LEFT_ANKLE,
    lm::RIGHT_ANKLE,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// The Play Card (the mode, the ready check, the core's count-in), the
    /// mode live behind it.
    Title,
    Playing,
    Results,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PlayMode {
    Balloons,
    Pit,
    Bubbles,
    Bounce,
}

impl PlayMode {
    const ALL: [PlayMode; 4] = [
        PlayMode::Balloons,
        PlayMode::Pit,
        PlayMode::Bubbles,
        PlayMode::Bounce,
    ];

    /// The card's option id (kept in the session's memory; also `mode=`).
    fn id(self) -> &'static str {
        match self {
            PlayMode::Balloons => "balloons",
            PlayMode::Pit => "pit",
            PlayMode::Bubbles => "bubbles",
            PlayMode::Bounce => "bounce",
        }
    }

    fn from_id(id: &str) -> Option<PlayMode> {
        PlayMode::ALL.into_iter().find(|m| m.id() == id)
    }

    fn card(self) -> &'static str {
        match self {
            PlayMode::Balloons => "BALLOONS",
            PlayMode::Pit => "BALL PIT",
            PlayMode::Bubbles => "BUBBLES",
            PlayMode::Bounce => "BOUNCE",
        }
    }

    /// The core's count-in line for this mode: alone, and for two.
    fn start_line(self) -> (&'static str, &'static str) {
        match self {
            PlayMode::Balloons => ("Bop the balloons!", "Bop the balloons together!"),
            PlayMode::Pit => ("Get ready to splash!", "Splash together!"),
            PlayMode::Bubbles => ("Here come the bubbles!", "Pop the bubbles together!"),
            PlayMode::Bounce => ("Bounce sky high!", "Bounce sky high together!"),
        }
    }

    /// The one line under the middle card (the old title's lead line).
    fn how(self) -> &'static str {
        match self {
            PlayMode::Balloons => "Bop the balloons up with your hands or head!",
            PlayMode::Pit => "Splash the balls up to catch the stars!",
            PlayMode::Bubbles => "Pop the bubbles as they float down!",
            PlayMode::Bounce => "Jump on your trampoline!",
        }
    }

    fn image(self) -> &'static str {
        match self {
            PlayMode::Balloons => "cards/balloons.jpg",
            PlayMode::Pit => "cards/ball_pit.jpg",
            PlayMode::Bubbles => "cards/bubbles.jpg",
            PlayMode::Bounce => "cards/bounce.jpg",
        }
    }

    /// What the family counts together.
    fn unit(self, n: u32) -> &'static str {
        let one = n == 1;
        match self {
            PlayMode::Balloons => {
                if one {
                    "bop"
                } else {
                    "bops"
                }
            }
            PlayMode::Pit | PlayMode::Bounce => {
                if one {
                    "star"
                } else {
                    "stars"
                }
            }
            PlayMode::Bubbles => {
                if one {
                    "pop"
                } else {
                    "pops"
                }
            }
        }
    }

    /// The results' headlines (one is picked per round, never by how many
    /// were counted: no grading).
    fn headlines(self) -> [&'static str; 4] {
        match self {
            PlayMode::Balloons => [
                "Nice bopping!",
                "Great teamwork!",
                "Sky-high family!",
                "What a balloon party!",
            ],
            PlayMode::Pit => [
                "Nice splashing!",
                "Great teamwork!",
                "Star splashers!",
                "What a ball pit party!",
            ],
            PlayMode::Bubbles => [
                "Nice popping!",
                "Great teamwork!",
                "Bubble busters!",
                "What a bubble party!",
            ],
            PlayMode::Bounce => [
                "Nice bouncing!",
                "Great teamwork!",
                "Sky-high bouncers!",
                "What a bounce party!",
            ],
        }
    }

    /// The round's friendly title: one is picked per round and everyone who
    /// played gets the same one, each in their own colour (never one per
    /// seat, so it can't read as a ranking).
    fn titles(self) -> [&'static str; 4] {
        match self {
            PlayMode::Balloons => ["Balloon buddy", "Sky lifter", "Cloud catcher", "Bop pal"],
            PlayMode::Pit => ["Star catcher", "Pit pal", "Splash buddy", "Ball pit pal"],
            PlayMode::Bubbles => ["Bubble buddy", "Surprise finder", "Fizz friend", "Pop pal"],
            PlayMode::Bounce => ["Star lighter", "Jump buddy", "Bounce pal", "Sky jumper"],
        }
    }

    fn round_secs(self) -> f32 {
        match self {
            PlayMode::Bounce => BOUNCE_ROUND_SECS,
            _ => ROUND_SECS,
        }
    }
}

struct Balloon {
    node: Node,
    pos: Vec2,
    vel: Vec2,
    cooldown: f32,
    phase: f32,
    /// Bops in a row since it last touched the grass.
    flight: u32,
}

struct Ball {
    node: Node,
    pos: Vec2,
    vel: Vec2,
    /// Where its node was last put (a resting ball isn't moved).
    sent: Vec2,
    /// Who last sent it flying.
    by: Option<usize>,
}

struct Target {
    node: Node,
    pos: Vec2,
    phase: f32,
    /// Caught: back somewhere new after this long.
    away: f32,
}

struct Spark {
    node: Node,
    pos: Vec2,
    age: f32,
}

/// The mode cards' size on the Play Card's carousel (the key art's shape).
const MODE_CARD: Vec2 = Vec2::new(336.0, 200.0);

/// The Play Card: one step, the mode (four cards on a carousel; the middle
/// card is the choice, and the ready check starts).
fn play_card(mode: PlayMode) -> PlayCard {
    let mut modes = Step::group("mode", "What shall we play?");
    for m in PlayMode::ALL {
        // (No blurb: the name and the "how" line say it, big enough to
        // read from across the room.)
        let (solo, together) = m.start_line();
        modes = modes.option(
            Opt::new(m.id(), m.card())
                .image(m.image())
                .how(m.how())
                .start_line(solo, together),
        );
    }
    PlayCard::new("Bop, splash, pop and bounce together!")
        .title(&[("ACTIVITY", colour(0)), ("LAND", colour(1))])
        // (Each mode has its own; this is only the fallback.)
        .start_line("Here we go!", "Here we go, together!")
        .card_size(MODE_CARD)
        .step(modes.default_id(mode.id()))
}

struct BalloonBop {
    state: State,
    mode: PlayMode,
    clock: f32,
    /// The game's own music, looping all session.
    _music: dadtainment_sdk::Music,
    balloon_meshes: Vec<MeshId>,
    ball_meshes: Vec<MeshId>,
    star_mesh: MeshId,
    spark_mesh: MeshId,
    balloons: Vec<Balloon>,
    balls: Vec<Ball>,
    targets: Vec<Target>,
    /// The pit's padded wall and rim (while in Ball Pit).
    pit_decor: Vec<Node>,
    bubbles: bubbles::Bubbles,
    bounce: bounce::Bounce,
    sparks: Vec<Spark>,
    clouds: Vec<(Node, Vec2, f32)>,
    /// Each player's hands and head last frame (bop direction from motion).
    last: [[Option<Vec2>; 3]; MAX_PLAYERS],
    /// Each player's joints last frame (limb speeds in the pit).
    last_joints: [[Option<Vec2>; JOINTS.len()]; MAX_PLAYERS],
    seated: [bool; MAX_PLAYERS],
    /// This round: bops (or stars) by everyone and by each player, the
    /// longest flight.
    bops: u32,
    by_player: [u32; MAX_PLAYERS],
    played: [bool; MAX_PLAYERS],
    longest: u32,
    next_colour: usize,
    next_side: usize,
    seed: u32,
    since_new: f32,
    /// Pit sounds this second (a big splash doesn't become a din).
    pops: (f32, u32),
    screen: Vec<Node>,
    /// The Play Card (the mode, the ready check, the count-in, the end).
    card: PlayCard,
    /// The core's end band is up for these results.
    ended: bool,
    bobs: Vec<Bob>,
    announcer: Announcer,
    hud_bops: Option<(Node, u32)>,
    hud_time: Option<(Node, u32)>,
}

fn colour(i: usize) -> Color {
    let (r, g, b) = COLOURS[i % COLOURS.len()];
    Color::srgb(r, g, b)
}

/// A shiny balloon on a string, centred on its body.
fn balloon_shape(c: Color) -> Shape {
    let mut s = Shape::new();
    // The string, a gentle curve.
    let mut prev = Vec2::new(0.0, -RADIUS * 1.12);
    for k in 1..=8 {
        let y = -RADIUS * 1.12 - k as f32 * 16.0;
        let p = Vec2::new((k as f32 * 0.8).sin() * 8.0, y);
        s.line(prev, p, 2.5, Color::srgba(1.0, 1.0, 1.0, 0.75));
        prev = p;
    }
    // The knot, then the body in a bold ink outline (Popcorn's crisp
    // look), a deep rim, its colour lit from the top left, and a sharp
    // shine.
    s.poly(
        &[
            Vec2::new(-13.0, -RADIUS * 1.12 - 13.0),
            Vec2::new(13.0, -RADIUS * 1.12 - 13.0),
            Vec2::new(0.0, -RADIUS * 1.08),
        ],
        ink(),
    );
    s.poly(
        &[
            Vec2::new(-8.0, -RADIUS * 1.12 - 8.0),
            Vec2::new(8.0, -RADIUS * 1.12 - 8.0),
            Vec2::new(0.0, -RADIUS * 1.1),
        ],
        shade(c, 0.75),
    );
    s.ellipse(
        Vec2::ZERO,
        Vec2::new(RADIUS + 7.0, RADIUS * 1.15 + 7.0),
        ink(),
    );
    s.ellipse(
        Vec2::ZERO,
        Vec2::new(RADIUS + 1.0, RADIUS * 1.15 + 1.0),
        shade(c, 0.62),
    );
    s.ellipse_with(
        Vec2::new(-2.0, 3.0),
        Vec2::new(RADIUS - 3.0, RADIUS * 1.15 - 4.0),
        |p| {
            let light = Vec2::new(-0.35, 0.45) * RADIUS;
            mix(
                mix(c, Color::WHITE, 0.32),
                c,
                ((p - light).length() / (1.5 * RADIUS)).clamp(0.0, 1.0),
            )
        },
    );
    s.ellipse(
        Vec2::new(-RADIUS * 0.38, RADIUS * 0.45),
        Vec2::new(RADIUS * 0.15, RADIUS * 0.3),
        Color::srgba(1.0, 1.0, 1.0, 0.85),
    );
    s.circle(
        Vec2::new(-RADIUS * 0.16, RADIUS * 0.8),
        RADIUS * 0.08,
        Color::WHITE,
    );
    // A glint of reflected sky low on the right.
    s.ellipse(
        Vec2::new(RADIUS * 0.45, -RADIUS * 0.5),
        Vec2::new(RADIUS * 0.1, RADIUS * 0.18),
        Color::srgba(1.0, 1.0, 1.0, 0.35),
    );
    s
}

/// A glossy pit ball.
fn ball_shape(c: Color) -> Shape {
    let mut s = Shape::new();
    s.circle(Vec2::ZERO, BALL_R + 1.0, ink());
    s.circle(Vec2::ZERO, BALL_R - 3.0, shade(c, 0.62));
    s.ellipse_with(Vec2::new(-1.5, 1.5), Vec2::splat(BALL_R - 5.5), |p| {
        let light = Vec2::new(-0.35, 0.4) * BALL_R;
        mix(
            mix(c, Color::WHITE, 0.35),
            c,
            ((p - light).length() / (1.3 * BALL_R)).clamp(0.0, 1.0),
        )
    });
    s.ellipse(
        Vec2::new(-BALL_R * 0.32, BALL_R * 0.38),
        Vec2::new(BALL_R * 0.24, BALL_R * 0.15),
        Color::srgba(1.0, 1.0, 1.0, 0.9),
    );
    s
}

/// A star to catch: glowing, with a sparkle.
fn star_shape() -> Shape {
    let mut s = Shape::new();
    s.glow(
        Vec2::ZERO,
        Vec2::splat(STAR_R * 2.0),
        Color::srgba(1.0, 0.92, 0.45, 0.6),
        Color::srgba(1.0, 0.8, 0.3, 0.0),
    );
    star(&mut s, Vec2::ZERO, STAR_R + 6.0, ink());
    star(&mut s, Vec2::ZERO, STAR_R, gold());
    star(
        &mut s,
        Vec2::new(-6.0, 8.0),
        STAR_R * 0.45,
        Color::srgb(1.0, 0.97, 0.75),
    );
    s
}

/// The closest point on segment a-b to p, as (point, how far along).
fn closest(a: Vec2, b: Vec2, p: Vec2) -> (Vec2, f32) {
    let d = b - a;
    let t = if d.length_squared() > 1e-4 {
        ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + d * t, t)
}

/// Where a player stands across the floor (their head, else their hips).
pub(crate) fn body_x(b: &Body) -> Option<f32> {
    b.joint(lm::NOSE).map(|n| n.x).or_else(|| {
        b.joint(lm::LEFT_HIP)
            .zip(b.joint(lm::RIGHT_HIP))
            .map(|(l, r)| (l.x + r.x) * 0.5)
    })
}

impl BalloonBop {
    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    fn label(
        &mut self,
        ctx: &mut Ctx,
        text: &str,
        size: f32,
        color: Color,
        outline: f32,
        pos: Vec2,
        z: f32,
    ) -> Node {
        let n = ctx.spawn_text(text, size, color, outline, None, Tf::at_v(pos, z));
        self.screen.push(n);
        n
    }

    fn bob(&mut self, ctx: &mut Ctx, text: &str, size: f32, color: Color, pos: Vec2, phase: f32) {
        let node = ctx.spawn_text(text, size, color, 9.0, None, Tf::at_v(pos, z::HUD));
        self.screen.push(node);
        self.bobs.push(Bob {
            node,
            base: pos,
            z: z::HUD,
            phase,
        });
    }

    fn go(&mut self, ctx: &mut Ctx, next: State) {
        self.clear_screen(ctx);
        self.hud_bops = None;
        self.hud_time = None;
        self.state = next;
        self.clock = 0.0;
        // The trampoline's words pop up only in the round itself.
        self.bounce.words_on = next == State::Playing;
        if next != State::Playing {
            self.bounce.clear_words(ctx);
        }
        match next {
            State::Title => self.enter_title(ctx),
            State::Playing => self.enter_playing(ctx),
            State::Results => self.enter_results(ctx),
        }
    }

    /// The screen's words go (the results, as KEEP PLAYING counts in).
    fn clear_screen(&mut self, ctx: &mut Ctx) {
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.announcer.clear(ctx);
    }

    fn add_balloon(&mut self, ctx: &mut Ctx, x: f32) {
        let mesh = self.balloon_meshes[self.next_colour % self.balloon_meshes.len()];
        self.next_colour += 1;
        let pos = Vec2::new(x, ctx.field().y * 0.5 + RADIUS * 2.0);
        let node = ctx.spawn_mesh(mesh, None, Tf::at_v(pos, z::EFFECT));
        // Simulator bots chase it (autoplay tests).
        ctx.bot_target(node);
        let phase = self.rand() * std::f32::consts::TAU;
        self.balloons.push(Balloon {
            node,
            pos,
            vel: Vec2::new(0.0, -120.0),
            cooldown: 0.0,
            phase,
            flight: 0,
        });
    }

    /// Where the next balloon comes in: over the player with the fewest
    /// balloons near them (each balloon counts for its nearest player), so
    /// everyone builds up to the same few. None: everyone has their share.
    fn next_balloon_x(&mut self, ctx: &Ctx) -> Option<f32> {
        let half = ctx.field().x * 0.5;
        let xs: Vec<f32> = ctx.players().filter_map(|b| body_x(&b)).collect();
        let most = (BALLOONS_EACH * xs.len().max(1)).min(MAX_BALLOONS);
        if self.balloons.len() >= most {
            return None;
        }
        let jitter = (self.rand() - 0.5) * 2.0 * NEW_BALLOON_SPREAD;
        if xs.is_empty() {
            return Some((self.rand() - 0.5) * half);
        }
        let mut near = vec![0usize; xs.len()];
        for b in &self.balloons {
            let k = (0..xs.len())
                .min_by(|&i, &j| (xs[i] - b.pos.x).abs().total_cmp(&(xs[j] - b.pos.x).abs()))
                .unwrap_or(0);
            near[k] += 1;
        }
        let k = (0..xs.len()).min_by_key(|&i| near[i]).unwrap_or(0);
        Some((xs[k] + jitter).clamp(-half + RADIUS * 1.5, half - RADIUS * 1.5))
    }

    fn clear_balloons(&mut self, ctx: &mut Ctx) {
        for b in self.balloons.drain(..) {
            ctx.despawn(b.node);
        }
        for s in self.sparks.drain(..) {
            ctx.despawn(s.node);
        }
    }

    /// Fills the pit: balls in loose rows from the floor up, and its wall.
    fn fill_pit(&mut self, ctx: &mut Ctx) {
        if !self.balls.is_empty() {
            return;
        }
        let half = ctx.field() * 0.5;
        let w = half.x.max(960.0) + 200.0;
        // A padded wall behind the balls, striped, and a soft rim in front.
        let mut wall = Shape::new();
        let top = -150.0;
        let stripes = 16;
        for k in 0..stripes {
            let x0 = -w + 2.0 * w * k as f32 / stripes as f32;
            let x1 = -w + 2.0 * w * (k + 1) as f32 / stripes as f32;
            let c = if k % 2 == 0 {
                Color::srgb(0.22, 0.5, 0.92)
            } else {
                Color::srgb(0.95, 0.96, 1.0)
            };
            wall.quad(
                [
                    Vec2::new(x0, top),
                    Vec2::new(x1, top),
                    Vec2::new(x1, FLOOR_Y),
                    Vec2::new(x0, FLOOR_Y),
                ],
                [c, c, shade(c, 0.8), shade(c, 0.8)],
            );
        }
        wall.rounded_rect(
            Vec2::new(0.0, top),
            Vec2::new(2.0 * w, 42.0),
            21.0,
            ink(),
            ink(),
        );
        wall.rounded_rect(
            Vec2::new(0.0, top),
            Vec2::new(2.0 * w, 30.0),
            15.0,
            Color::srgb(1.0, 0.82, 0.25),
            shade(Color::srgb(1.0, 0.7, 0.2), 0.85),
        );
        let wall = ctx.mesh(&wall, false);
        self.pit_decor
            .push(ctx.spawn_mesh(wall, None, Tf::at(0.0, 0.0, z::STAGE_FRONT + 1.0)));
        let mut rim = Shape::new();
        rim.rounded_rect(
            Vec2::new(0.0, FLOOR_Y - 30.0),
            Vec2::new(2.0 * w, 60.0),
            24.0,
            Color::srgb(1.0, 0.45, 0.4),
            shade(Color::srgb(0.95, 0.3, 0.3), 0.75),
        );
        let rim = ctx.mesh(&rim, false);
        self.pit_decor
            .push(ctx.spawn_mesh(rim, None, Tf::at(0.0, 0.0, z::EFFECT + 2.0)));

        let count = BALLS[(ctx.thermal_level() as usize).min(BALLS.len() - 1)];
        let per_row = ((2.0 * (half.x - BALL_R)) / (2.0 * BALL_R))
            .floor()
            .max(1.0) as usize;
        for i in 0..count {
            let (row, col) = (i / per_row, i % per_row);
            let jitter = (self.rand() - 0.5) * 8.0;
            let x = -half.x
                + BALL_R * 2.0
                + col as f32 * 2.0 * BALL_R
                + if row % 2 == 1 { BALL_R } else { 0.0 }
                + jitter;
            let pos = Vec2::new(
                x.min(half.x - BALL_R),
                FLOOR_Y + BALL_R + row as f32 * BALL_R * 1.75,
            );
            let mesh = self.ball_meshes[(i * 7 + row) % self.ball_meshes.len()];
            let node = ctx.spawn_mesh(
                mesh,
                None,
                Tf::at_v(pos, z::EFFECT - 1.0 + (i % 50) as f32 * 0.01),
            );
            self.balls.push(Ball {
                node,
                pos,
                vel: Vec2::ZERO,
                sent: pos,
                by: None,
            });
        }
    }

    fn empty_pit(&mut self, ctx: &mut Ctx) {
        for b in self.balls.drain(..) {
            ctx.despawn(b.node);
        }
        for n in self.pit_decor.drain(..) {
            ctx.despawn(n);
        }
        self.clear_targets(ctx);
    }

    fn clear_targets(&mut self, ctx: &mut Ctx) {
        for t in self.targets.drain(..) {
            ctx.despawn(t.node);
        }
    }

    /// Somewhere new for a star: over the pit, on each player's side in turn.
    fn star_spot(&mut self, ctx: &Ctx) -> Vec2 {
        let half = ctx.field() * 0.5;
        let xs: Vec<f32> = ctx.players().filter_map(|b| body_x(&b)).collect();
        self.next_side += 1;
        let r = self.rand();
        let x = match xs.len() {
            0 => (r - 0.5) * half.x * 1.4,
            n => xs[self.next_side % n] + (r - 0.5) * 520.0,
        };
        let y = -60.0 + self.rand() * 380.0;
        Vec2::new(x.clamp(-half.x + 120.0, half.x - 120.0), y)
    }

    // ---- screens ----------------------------------------------------------

    fn enter_title(&mut self, ctx: &mut Ctx) {
        self.clear_balloons(ctx);
        self.clear_targets(ctx);
        ctx.avatar_fade(false);
        // (The card runs the seats, the ready check and the back choice,
        // and draws the title, the goal and the modes.)
        if let Some(m) = self.card.answer("mode").and_then(PlayMode::from_id) {
            self.mode = m;
        }
        self.ended = false;
        // Only this mode's things (the pit, the trampoline) stay.
        if self.mode != PlayMode::Pit {
            self.empty_pit(ctx);
        }
        if self.mode != PlayMode::Bounce {
            self.bounce.clear(ctx);
        }
        if self.mode == PlayMode::Bubbles {
            self.bubbles.rest(ctx);
        } else {
            self.bubbles.clear(ctx);
        }
        // The mode, live behind the card (its words are on the card).
        match self.mode {
            PlayMode::Bubbles => {}
            PlayMode::Bounce => self.bounce.show(ctx),
            PlayMode::Balloons => {
                // A few balloons to play with while everyone gets ready.
                for x in [-260.0, 260.0] {
                    self.add_balloon(ctx, x);
                }
            }
            PlayMode::Pit => self.fill_pit(ctx),
        }
    }

    /// The card's start (after the core's count-in, which carried the
    /// start line): the round, at once. Also after KEEP PLAYING.
    fn begin(&mut self, ctx: &mut Ctx) {
        if let Some(m) = self
            .card
            .answer("mode")
            .and_then(PlayMode::from_id)
            .filter(|&m| m != self.mode)
        {
            // (Not shown behind the card yet: set it out first.)
            self.mode = m;
            self.go(ctx, State::Title);
        }
        self.clear_balloons(ctx);
        self.clear_targets(ctx);
        // (Playing again from the results: the players clear again.)
        ctx.avatar_fade(false);
        self.bops = 0;
        self.by_player = [0; MAX_PLAYERS];
        self.played = [false; MAX_PLAYERS];
        self.longest = 0;
        self.bubbles.rest(ctx);
        // (Someone joined or left since the last round.)
        self.bounce.fit(ctx, true);
        self.go(ctx, State::Playing);
    }

    fn enter_playing(&mut self, ctx: &mut Ctx) {
        self.since_new = 0.0;
        match self.mode {
            PlayMode::Balloons => {
                // One balloon over each player to start.
                let xs: Vec<f32> = ctx.players().filter_map(|b| body_x(&b)).collect();
                if xs.is_empty() {
                    self.add_balloon(ctx, -200.0);
                }
                for x in xs {
                    self.add_balloon(ctx, x);
                }
            }
            PlayMode::Pit => {
                for _ in 0..STARS {
                    let pos = self.star_spot(ctx);
                    let node = ctx.spawn_mesh(self.star_mesh, None, Tf::at_v(pos, z::EFFECT + 0.5));
                    ctx.bot_target(node);
                    let phase = self.rand() * std::f32::consts::TAU;
                    self.targets.push(Target {
                        node,
                        pos,
                        phase,
                        away: 0.0,
                    });
                }
            }
            PlayMode::Bubbles => {}
            PlayMode::Bounce => self.bounce.start_round(ctx),
        }
        let half = ctx.field() * 0.5;
        // (Blank until the first one: never a "0".)
        let bops = self.label(
            ctx,
            "",
            54.0,
            Color::WHITE,
            5.0,
            Vec2::new(-half.x + 220.0, half.y - 60.0),
            z::HUD,
        );
        self.hud_bops = Some((bops, 0));
        // (Bounce House's short round: a bigger clock.)
        let size = if self.mode == PlayMode::Bounce {
            76.0
        } else {
            54.0
        };
        let time = self.label(
            ctx,
            "",
            size,
            gold(),
            6.0,
            Vec2::new(0.0, half.y - 64.0),
            z::HUD,
        );
        self.hud_time = Some((time, u32::MAX));
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        // The last flights count too.
        for b in &self.balloons {
            self.longest = self.longest.max(b.flight);
        }
        if self.mode == PlayMode::Balloons {
            // (For tuning: how many each player was keeping up at the end.)
            let xs: Vec<f32> = ctx.players().filter_map(|b| body_x(&b)).collect();
            let mut near = vec![0usize; xs.len()];
            for b in &self.balloons {
                if let Some(k) = (0..xs.len())
                    .min_by(|&i, &j| (xs[i] - b.pos.x).abs().total_cmp(&(xs[j] - b.pos.x).abs()))
                {
                    near[k] += 1;
                }
            }
            ctx.log(&format!(
                "balloons at the end: {} in all, nearest each player {:?}",
                self.balloons.len(),
                near
            ));
        }
        self.clear_balloons(ctx);
        self.clear_targets(ctx);
        self.bubbles.rest(ctx);
        self.ended = false;
        ctx.avatar_fade(true);
        ctx.sound("core:cheer", 0.45);
        ctx.sound("core:fanfare", 0.5);
        let mode = self.mode;
        // The cheer leads and doesn't grade (any of the four, not chosen by
        // the count; no star rating), and the counts are small, muted
        // details (never a zero).
        // ("Great teamwork!", the second, only when two played.)
        let mut pick = (self.bops as usize + who_count(&self.played)) % 4;
        if pick == 1 && who_count(&self.played) < 2 {
            pick = 0;
        }
        let headline = mode.headlines()[pick];
        self.bob(ctx, headline, 110.0, gold(), Vec2::new(0.0, 380.0), 0.0);
        let unit = |n: u32| mode.unit(n);
        let mut y = 210.0;
        if self.bops > 0 {
            // "together" only when two played (alone: just the count).
            let line = if who_count(&self.played) >= 2 {
                format!("{} {} together", self.bops, unit(self.bops))
            } else {
                format!("{} {}", self.bops, unit(self.bops))
            };
            self.label(ctx, &line, 34.0, muted(), 3.0, Vec2::new(0.0, y), z::HUD);
            y -= 46.0;
        }
        if mode == PlayMode::Balloons && self.longest > 1 {
            self.label(
                ctx,
                &format!("Longest flight: {} bops in a row", self.longest),
                30.0,
                muted(),
                3.0,
                Vec2::new(0.0, y),
                z::HUD,
            );
        }
        // Everyone's own line: the same friendly title for all (picked per
        // round, not per seat), each in their own colour. Each player's own
        // count is only logged, never shown side by side.
        let titles = mode.titles();
        let title = titles[(self.bops as usize + 1) % titles.len()];
        let who: Vec<usize> = (0..MAX_PLAYERS).filter(|&s| self.played[s]).collect();
        ctx.log(&format!(
            "results: {} together, each seat {:?}",
            self.bops, self.by_player
        ));
        let n = who.len().max(1) as f32;
        for (i, &slot) in who.iter().enumerate() {
            let x = (i as f32 - (n - 1.0) * 0.5) * 400.0;
            self.label(
                ctx,
                title,
                44.0,
                player_light(slot),
                4.0,
                Vec2::new(x, -110.0),
                z::HUD,
            );
        }
    }

    // ---- per frame --------------------------------------------------------

    fn title(&mut self, ctx: &mut Ctx) {
        self.chime_seats(ctx);
        match self.mode {
            PlayMode::Balloons => {
                // Keep a balloon floating to try.
                if self.balloons.is_empty() {
                    self.add_balloon(ctx, 300.0);
                }
                self.physics(ctx, false);
            }
            PlayMode::Pit => self.pit(ctx, false),
            PlayMode::Bubbles => self.bubble_step(ctx, false),
            PlayMode::Bounce => {
                // One player seated or two: one big trampoline or two.
                self.bounce.fit(ctx, false);
                self.bounce_step(ctx, false);
            }
        }
    }

    /// The card turned to another mode: set it out live behind the card.
    fn preview(&mut self, ctx: &mut Ctx) {
        if let Some(m) = self
            .card
            .answer("mode")
            .and_then(PlayMode::from_id)
            .filter(|&m| m != self.mode)
        {
            self.mode = m;
            ctx.sound("core:join", 0.5);
            self.go(ctx, State::Title);
        }
    }

    fn playing(&mut self, ctx: &mut Ctx) {
        for s in 0..MAX_PLAYERS {
            self.played[s] |= ctx.player(s).is_some();
        }
        match self.mode {
            PlayMode::Balloons => {
                // More balloons as the round goes on, over each player in
                // turn: everyone has four by 54 s (one each 18 s alone, each
                // 9 s for two).
                self.since_new += ctx.dt();
                let every = NEW_BALLOON_EVERY / ctx.player_count().max(1) as f32;
                if self.since_new >= every {
                    self.since_new = 0.0;
                    if let Some(x) = self.next_balloon_x(ctx) {
                        self.add_balloon(ctx, x);
                        self.announcer
                            .say(ctx, "Another balloon!", cream(), 64.0, 160.0, 1.4);
                        ctx.log(&format!(
                            "balloons: {} at {:.0} s for {} players",
                            self.balloons.len(),
                            self.clock,
                            ctx.player_count()
                        ));
                    }
                }
                self.physics(ctx, true);
            }
            PlayMode::Pit => self.pit(ctx, true),
            PlayMode::Bubbles => self.bubble_step(ctx, true),
            PlayMode::Bounce => self.bounce_step(ctx, true),
        }
        if let Some((node, shown)) = self.hud_bops {
            if shown != self.bops {
                ctx.set_text(
                    node,
                    &format!("{} {}", self.bops, self.mode.unit(self.bops)),
                );
                self.hud_bops = Some((node, self.bops));
            }
        }
        let round = self.mode.round_secs();
        let left = (round - self.clock).ceil().max(0.0) as u32;
        if let Some((node, shown)) = self.hud_time {
            if shown != left {
                ctx.set_text(node, &format!("{}:{:02}", left / 60, left % 60));
                self.hud_time = Some((node, left));
                // A short round's last seconds, counted big in the sky.
                if self.mode == PlayMode::Bounce
                    && (1..=FINAL_COUNT).contains(&left)
                    && shown != u32::MAX
                {
                    ctx.sound("core:tick", 0.5);
                    self.announcer
                        .say(ctx, &left.to_string(), gold(), 170.0, 120.0, 0.9);
                }
            }
        }
        if self.clock >= round {
            ctx.sound("core:whistle", 0.5);
            if self.mode == PlayMode::Bounce {
                // Time's up: one last big bounce for everyone's toys.
                for at in self.bounce.finale(ctx) {
                    self.spark(ctx, at);
                }
            }
            self.go(ctx, State::Results);
        }
    }

    fn results(&mut self, ctx: &mut Ctx) {
        match self.mode {
            PlayMode::Pit => self.pit(ctx, false),
            PlayMode::Bounce => self.bounce_step(ctx, false),
            _ => {}
        }
        // The core's end band (KEEP PLAYING: the same mode again; GO BACK
        // and its quiet time-out: home), once the cheer has had its moment.
        if !self.ended && self.clock >= RESULTS_INPUT_DELAY {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }

    /// Bubble Pop's frame: pops counted (and a chime for a surprise; a
    /// rainbow bubble counts more, and the sky celebrates).
    fn bubble_step(&mut self, ctx: &mut Ctx, counting: bool) {
        let pops = self.bubbles.step(ctx, self.clock, counting);
        for (k, p) in pops.iter().enumerate() {
            ctx.sound(
                ["core:pop", "core:pop2", "core:pop3"][(self.bops as usize + k) % 3],
                0.45,
            );
            if p.surprise {
                ctx.sound("core:golden", 0.5);
                self.spark(ctx, p.at);
            }
            let worth = if p.rainbow {
                ctx.sound("core:golden", 0.6);
                ctx.sound("core:combo", 0.45);
                self.spark(ctx, p.at);
                self.announcer.say(
                    ctx,
                    "Rainbow!",
                    Color::srgb(1.0, 0.6, 0.95),
                    90.0,
                    220.0,
                    1.6,
                );
                ctx.log(&format!(
                    "rainbow bubble popped at {:.1} s ({:.0}, {:.0})",
                    self.clock, p.at.x, p.at.y
                ));
                bubbles::RAINBOW_WORTH
            } else {
                1
            };
            if counting {
                self.bops += worth;
                self.by_player[p.by] += worth;
            }
        }
        self.age_sparks(ctx, ctx.dt().min(0.05));
    }

    /// Bounce House's frame: stars lit are counted; super bounces and a
    /// full row cheered.
    fn bounce_step(&mut self, ctx: &mut Ctx, counting: bool) {
        let ev = self.bounce.step(ctx, self.clock);
        // The boing rises with the bounce (bigger in a row, together).
        if let Some(b) = ev.boing {
            ctx.sound(
                ["boing.wav", "boing2.wav", "boing3.wav", "boing4.wav"]
                    [(b as usize).clamp(1, 4) - 1],
                0.55,
            );
        }
        if ev.super_bounce {
            ctx.sound("core:combo", 0.5);
        }
        for &at in &ev.bursts {
            self.spark(ctx, at);
        }
        for &(by, at) in &ev.stars {
            ctx.sound("core:golden", 0.55);
            self.spark(ctx, at);
            if counting {
                self.bops += 1;
                if let Some(s) = by {
                    self.by_player[s] += 1;
                }
            }
        }
        if ev.all_lit {
            ctx.sound("core:fanfare", 0.4);
            self.announcer
                .say(ctx, "All the stars!", gold(), 80.0, 200.0, 1.5);
        }
        self.age_sparks(ctx, ctx.dt().min(0.05));
    }

    /// A chime as each player sits down.
    fn chime_seats(&mut self, ctx: &mut Ctx) {
        for slot in 0..MAX_PLAYERS {
            let now = ctx.player(slot).is_some();
            if now && !self.seated[slot] {
                ctx.sound("core:join", 0.5);
            }
            self.seated[slot] = now;
        }
    }

    /// Moves the balloons, bops them off hands and heads, bounces them off
    /// the walls and the grass.
    fn physics(&mut self, ctx: &mut Ctx, counting: bool) {
        let dt = ctx.dt().min(0.05);
        let t = self.clock;
        let half = ctx.field() * 0.5;
        // Hands and heads, and how they moved since last frame.
        let mut touches: Vec<(usize, Vec2, Vec2)> = Vec::new();
        for slot in 0..MAX_PLAYERS {
            let body = ctx.player(slot);
            for (k, j) in [lm::LEFT_WRIST, lm::RIGHT_WRIST, lm::NOSE]
                .into_iter()
                .enumerate()
            {
                let p = body.and_then(|b| b.joint(j));
                if let Some(p) = p {
                    let v = self.last[slot][k].map_or(Vec2::ZERO, |q| (p - q) / dt.max(1e-3));
                    touches.push((slot, p, v));
                }
                self.last[slot][k] = p;
            }
        }
        let xs: Vec<f32> = ctx.players().filter_map(|b| body_x(&b)).collect();
        let mut bopped: Vec<(usize, Vec2)> = Vec::new();
        let mut boings = 0;
        for b in &mut self.balloons {
            b.cooldown = (b.cooldown - dt).max(0.0);
            // Only a falling balloon takes a bop: each bop sends it up and
            // it has to come back down first (a balloon resting on a still
            // head doesn't keep scoring).
            if b.cooldown <= 0.0 && b.vel.y < 0.0 {
                if let Some(&(slot, p, v)) = touches
                    .iter()
                    .filter(|(_, p, _)| p.distance(b.pos) < REACH)
                    .min_by(|a, c| a.1.distance(b.pos).total_cmp(&c.1.distance(b.pos)))
                {
                    // Away from the hand, mostly up, plus some of the hand's swing.
                    let away = (b.pos - p).normalize_or(Vec2::Y);
                    let up = (away + Vec2::new(0.0, 1.2)).normalize();
                    let swing = v.clamp_length_max(500.0) * 0.35;
                    b.vel = (up * BOP_SPEED + Vec2::new(swing.x, swing.y.max(0.0) * 0.3))
                        .clamp_length_max(MAX_SPEED);
                    b.cooldown = COOLDOWN;
                    b.flight += 1;
                    bopped.push((slot, (b.pos + p) * 0.5));
                }
            }
            // Floaty: gentle gravity, a slow top speed falling, a little sway.
            b.vel.y = (b.vel.y - GRAVITY * dt).max(-MAX_FALL);
            b.vel.x *= 1.0 - 0.6 * dt;
            b.pos += b.vel * dt + Vec2::new((t * 1.3 + b.phase).sin() * 14.0 * dt, 0.0);
            let side = half.x - RADIUS;
            if b.pos.x.abs() > side {
                b.pos.x = b.pos.x.clamp(-side, side);
                b.vel.x = -b.vel.x * 0.7;
            }
            // The top of the sky stops a balloon softly; it floats back down.
            let ceiling = half.y - RADIUS * 1.2;
            if b.pos.y > ceiling && b.vel.y > 0.0 {
                b.pos.y = ceiling;
                b.vel.y = 0.0;
            }
            // The grass: a soft bounce back up, and this flight starts again.
            // It bounces up towards the nearest player (the lawn slopes to
            // them), so one nobody reached comes back within reach and
            // nobody runs to the middle or a wall for it.
            if b.pos.y < FLOOR_Y + RADIUS {
                b.pos.y = FLOOR_Y + RADIUS;
                b.vel.y = 420.0;
                if let Some(n) = xs
                    .iter()
                    .copied()
                    .min_by(|a, c| (a - b.pos.x).abs().total_cmp(&(c - b.pos.x).abs()))
                {
                    b.vel.x =
                        ((n - b.pos.x) * BOUNCE_TO_PLAYER).clamp(-BOUNCE_ACROSS, BOUNCE_ACROSS);
                }
                if counting {
                    self.longest = self.longest.max(b.flight);
                }
                b.flight = 0;
                boings += 1;
            }
            let tilt = (-b.vel.x / 900.0).clamp(-0.3, 0.3) + (t * 1.7 + b.phase).sin() * 0.05;
            ctx.set_transform(b.node, Tf::at_v(b.pos, z::EFFECT).rotated(tilt));
        }
        for (slot, at) in bopped {
            ctx.sound(
                if self.bops % 2 == 0 {
                    "bop.wav"
                } else {
                    "bop2.wav"
                },
                0.6,
            );
            if counting {
                self.bops += 1;
                self.by_player[slot] += 1;
            }
            self.spark(ctx, at);
        }
        if boings > 0 {
            ctx.sound("boing.wav", 0.4);
        }
        self.age_sparks(ctx, dt);
    }

    fn spark(&mut self, ctx: &mut Ctx, at: Vec2) {
        let node = ctx.spawn_mesh(self.spark_mesh, None, Tf::at_v(at, z::EFFECT + 1.0));
        self.sparks.push(Spark {
            node,
            pos: at,
            age: 0.0,
        });
    }

    /// Sparkles: a quick burst that shrinks away.
    fn age_sparks(&mut self, ctx: &mut Ctx, dt: f32) {
        self.sparks.retain_mut(|s| {
            s.age += dt;
            if s.age > 0.4 {
                ctx.despawn(s.node);
                return false;
            }
            let k = s.age / 0.4;
            ctx.set_transform(
                s.node,
                Tf::at_v(s.pos, z::EFFECT + 1.0)
                    .scaled((1.0 - k) * (0.6 + k))
                    .rotated(k * 1.5),
            );
            true
        });
    }

    /// The ball pit: balls fall and roll, push off each other, and bounce
    /// off every limb (moving with it); stars catch splashed balls.
    fn pit(&mut self, ctx: &mut Ctx, counting: bool) {
        let dt = ctx.dt().min(0.05);
        let half = ctx.field() * 0.5;
        // The limbs: segments with their ends' speeds and a thickness.
        struct Limb {
            a: Vec2,
            b: Vec2,
            va: Vec2,
            vb: Vec2,
            r: f32,
            slot: usize,
        }
        let mut limbs: Vec<Limb> = Vec::new();
        let mut heads: Vec<(Vec2, Vec2, f32, usize)> = Vec::new();
        for slot in 0..MAX_PLAYERS {
            let body = ctx.player(slot);
            let mut now = [None; JOINTS.len()];
            let mut vel = [Vec2::ZERO; JOINTS.len()];
            for (k, &j) in JOINTS.iter().enumerate() {
                now[k] = body.and_then(|b| b.joint(j));
                if let (Some(p), Some(q)) = (now[k], self.last_joints[slot][k]) {
                    vel[k] = ((p - q) / dt.max(1e-3)).clamp_length_max(2500.0);
                }
            }
            self.last_joints[slot] = now;
            let Some(body) = body else { continue };
            let torso = match (
                body.joint(lm::LEFT_SHOULDER),
                body.joint(lm::RIGHT_SHOULDER),
                body.joint(lm::LEFT_HIP),
                body.joint(lm::RIGHT_HIP),
            ) {
                (Some(a), Some(b), Some(c), Some(d)) => {
                    ((a + b) * 0.5).distance((c + d) * 0.5).clamp(80.0, 400.0)
                }
                _ => 200.0,
            };
            let at = |j: usize| JOINTS.iter().position(|&x| x == j);
            for &(ja, jb, w) in &LIMBS {
                let (Some(ka), Some(kb)) = (at(ja), at(jb)) else {
                    continue;
                };
                if let (Some(a), Some(b)) = (now[ka], now[kb]) {
                    limbs.push(Limb {
                        a,
                        b,
                        va: vel[ka],
                        vb: vel[kb],
                        r: torso * w,
                        slot,
                    });
                }
            }
            if let Some(n) = now[0] {
                heads.push((n, vel[0], torso * 0.38, slot));
            }
        }
        let xs: Vec<f32> = ctx.players().filter_map(|b| body_x(&b)).collect();

        let mut whacks = 0u32;
        let steps = 2;
        let sdt = dt / steps as f32;
        let cell = BALL_R * 2.0;
        let cols = ((2.0 * half.x) / cell).ceil() as usize + 2;
        let rows = ((2.0 * half.y) / cell).ceil() as usize + 2;
        let mut grid: Vec<Vec<u16>> = vec![Vec::new(); cols * rows];
        let cell_of = |p: Vec2| {
            let c = (((p.x + half.x) / cell).floor().max(0.0) as usize).min(cols - 1);
            let r = (((p.y + half.y) / cell).floor().max(0.0) as usize).min(rows - 1);
            (c, r)
        };
        for _ in 0..steps {
            for b in &mut self.balls {
                b.vel.y -= PIT_GRAVITY * sdt;
                b.vel *= 1.0 - 0.25 * sdt;
                // Out of everyone's reach: the pit leans towards the nearest.
                // (Only the bottom layers roll over: leaning the whole pit
                // shoved balls into piles up a leg and walls up the sky.)
                let nearest = xs
                    .iter()
                    .copied()
                    .min_by(|a, c| (a - b.pos.x).abs().total_cmp(&(c - b.pos.x).abs()));
                if let Some(n) = nearest {
                    let off = n - b.pos.x;
                    if off.abs() > LEAN_FROM
                        && b.pos.y < FLOOR_Y + BALL_R * LEAN_LAYERS
                        && b.vel.length_squared() < 300.0 * 300.0
                    {
                        b.vel.x += off.signum() * LEAN_PUSH * sdt;
                    }
                }
                // A ball resting high on a pile slides off it (back down
                // into the pit: off a wall towards the middle, off a body
                // to the side), so the pit settles flat instead of stacking.
                if b.pos.y > FLOOR_Y + PILE_TOP && b.vel.length_squared() < 200.0 * 200.0 {
                    let away = if b.pos.x.abs() > half.x * 0.6 {
                        -b.pos.x.signum()
                    } else {
                        nearest.map_or(0.0, |n| if b.pos.x >= n { 1.0 } else { -1.0 })
                    };
                    b.vel.x += away * PILE_SLIDE * sdt;
                }
                // Still stuck high (a wall of balls between a body and the
                // pit's side): it drops in again from the sky, over the
                // open pit, away from everyone (a gentle ball rain).
                if b.pos.y > FLOOR_Y + PILE_TOP + PILE_REDROP
                    && b.vel.length_squared() < 120.0 * 120.0
                {
                    let jitter =
                        ((b.pos.x * 12.9898 + b.pos.y * 78.233).sin() * 43_758.547).fract();
                    let x = [-0.55f32, -0.3, 0.0, 0.3, 0.55]
                        .into_iter()
                        .map(|k| k * half.x + (jitter - 0.5) * 80.0)
                        .max_by(|a, c| {
                            let room =
                                |x: f32| xs.iter().map(|p| (p - x).abs()).fold(f32::MAX, f32::min);
                            room(*a).total_cmp(&room(*c))
                        })
                        .unwrap_or(0.0);
                    b.pos = Vec2::new(x, half.y - BALL_R);
                    b.vel = Vec2::new(0.0, -400.0);
                    b.by = None;
                }
                b.pos += b.vel * sdt;
                // The floor, the walls and the top of the sky.
                if b.pos.y < FLOOR_Y + BALL_R {
                    b.pos.y = FLOOR_Y + BALL_R;
                    if b.vel.y < 0.0 {
                        b.vel.y = -b.vel.y * PIT_BOUNCE;
                    }
                    b.vel.x *= 1.0 - 4.0 * sdt;
                }
                let side = half.x - BALL_R;
                if b.pos.x.abs() > side {
                    b.pos.x = b.pos.x.clamp(-side, side);
                    b.vel.x = -b.vel.x * 0.6;
                }
                let top = half.y - BALL_R;
                if b.pos.y > top {
                    b.pos.y = top;
                    b.vel.y = -b.vel.y.abs() * 0.4;
                }
                // Limbs and heads: pushed out, and sent off with their speed.
                let mut hit = |b: &mut Ball, point: Vec2, v: Vec2, r: f32, slot: usize| {
                    let d = b.pos - point;
                    let dist = d.length();
                    if dist >= r + BALL_R {
                        return;
                    }
                    let n = if dist > 1e-3 { d / dist } else { Vec2::Y };
                    b.pos = point + n * (r + BALL_R);
                    let rel = b.vel - v;
                    let vn = rel.dot(n);
                    if vn < 0.0 {
                        b.vel -= n * vn * 1.5;
                        // A moving limb carries the ball along (a scoop or a kick).
                        b.vel += v * 0.6;
                        if v.length_squared() > 500.0 * 500.0 {
                            whacks += 1;
                            b.by = Some(slot);
                        }
                    }
                    b.vel = b.vel.clamp_length_max(BALL_TOP_SPEED);
                };
                for l in &limbs {
                    let (p, t) = closest(l.a, l.b, b.pos);
                    hit(b, p, l.va.lerp(l.vb, t), l.r, l.slot);
                }
                for &(p, v, r, slot) in &heads {
                    hit(b, p, v, r, slot);
                }
            }
            // Balls against balls, through a grid of cells one ball wide.
            for g in &mut grid {
                g.clear();
            }
            for (i, b) in self.balls.iter().enumerate() {
                let (c, r) = cell_of(b.pos);
                grid[r * cols + c].push(i as u16);
            }
            for i in 0..self.balls.len() {
                let (c, r) = cell_of(self.balls[i].pos);
                for dr in 0..=1usize {
                    for dc in -1i32..=1 {
                        if dr == 0 && dc < 0 {
                            continue;
                        }
                        let (cc, rr) = (c as i32 + dc, r + dr);
                        if cc < 0 || cc as usize >= cols || rr >= rows {
                            continue;
                        }
                        let others = &grid[rr * cols + cc as usize];
                        for &j in others {
                            let j = j as usize;
                            if (dr == 0 && dc == 0 && j <= i) || j == i {
                                continue;
                            }
                            let d = self.balls[j].pos - self.balls[i].pos;
                            let dist2 = d.length_squared();
                            if dist2 >= (2.0 * BALL_R) * (2.0 * BALL_R) || dist2 < 1e-6 {
                                continue;
                            }
                            let dist = dist2.sqrt();
                            let n = d / dist;
                            let push = n * (2.0 * BALL_R - dist) * 0.5;
                            self.balls[i].pos -= push;
                            self.balls[j].pos += push;
                            let vn = (self.balls[j].vel - self.balls[i].vel).dot(n);
                            if vn < 0.0 {
                                let impulse = n * vn * 0.6;
                                self.balls[i].vel += impulse;
                                self.balls[j].vel -= impulse;
                            }
                        }
                    }
                }
            }
        }

        // Stars: a fast ball catches one; it comes back somewhere new.
        let t = self.clock;
        let mut caught: Vec<(usize, Option<usize>)> = Vec::new();
        for (k, s) in self.targets.iter_mut().enumerate() {
            if s.away > 0.0 {
                s.away -= dt;
                continue;
            }
            let at = s.pos + Vec2::new(0.0, (t * 2.0 + s.phase).sin() * 12.0);
            if let Some(b) = self.balls.iter().find(|b| {
                b.pos.distance(at) < STAR_R + BALL_R
                    && b.vel.length_squared() > STAR_SPEED * STAR_SPEED
            }) {
                caught.push((k, b.by));
            } else {
                ctx.set_transform(
                    s.node,
                    Tf::at_v(at, z::EFFECT + 0.5)
                        .rotated((t * 1.5 + s.phase).sin() * 0.25)
                        .scaled(1.0 + 0.05 * (t * 5.0 + s.phase).sin()),
                );
            }
        }
        for (k, by) in caught {
            let at = self.targets[k].pos;
            self.spark(ctx, at);
            ctx.sound("core:golden", 0.55);
            if counting {
                self.bops += 1;
                if let Some(slot) = by {
                    self.by_player[slot] += 1;
                }
            }
            let next = self.star_spot(ctx);
            let s = &mut self.targets[k];
            s.pos = next;
            s.away = 0.8;
            ctx.set_transform(s.node, Tf::at_v(next, z::EFFECT + 0.5).scaled(0.0));
        }

        // Draw: only the balls that moved.
        for b in &mut self.balls {
            if b.pos.distance_squared(b.sent) > 0.25 {
                b.sent = b.pos;
                ctx.set_transform(b.node, Tf::at_v(b.pos, z::EFFECT - 1.0));
            }
        }
        // A pop for a good whack (a few a second at most).
        if self.clock - self.pops.0 > 1.0 {
            self.pops = (self.clock, 0);
        }
        if whacks > 0 && self.pops.1 < 6 {
            self.pops.1 += 1;
            let sound = ["core:pop", "core:pop2", "core:pop3"][(self.pops.1 % 3) as usize];
            ctx.sound(sound, 0.3);
        }
        self.age_sparks(ctx, dt);
    }
}

impl Game for BalloonBop {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let music = ctx.music("music.wav", 0.35, true);

        // A deep summer sky over rolling hills (one opaque mesh), a bright
        // sun with rays; bold colours and ink edges, Popcorn-crisp.
        let field = ctx.field();
        let (w, h) = (field.x.max(1920.0) * 0.5 + 200.0, 560.0);
        let mut sky = Shape::new();
        sky.quad(
            [
                Vec2::new(-w, h),
                Vec2::new(w, h),
                Vec2::new(w, -h),
                Vec2::new(-w, -h),
            ],
            [
                Color::srgb(0.1, 0.42, 0.96),
                Color::srgb(0.1, 0.42, 0.96),
                Color::srgb(0.5, 0.84, 1.0),
                Color::srgb(0.5, 0.84, 1.0),
            ],
        );
        // The sun (blended over the sky: rays and glow are see-through).
        let sun = Vec2::new(field.x * 0.5 - 420.0, 370.0);
        let mut sunny = Shape::new();
        for k in 0..16 {
            let a0 = k as f32 * std::f32::consts::TAU / 16.0;
            let a1 = a0 + std::f32::consts::TAU / 32.0;
            let ray = Color::srgba(1.0, 0.98, 0.8, 0.13);
            sunny.quad(
                [
                    sun,
                    sun,
                    sun + Vec2::from_angle(a1) * 700.0,
                    sun + Vec2::from_angle(a0) * 700.0,
                ],
                [ray, ray, ray.with_alpha(0.0), ray.with_alpha(0.0)],
            );
        }
        sunny.glow(
            sun,
            Vec2::splat(170.0),
            Color::srgba(1.0, 0.96, 0.6, 0.6),
            Color::srgba(1.0, 0.9, 0.5, 0.0),
        );
        sunny.circle(sun, 62.0, Color::srgb(1.0, 0.62, 0.1));
        sunny.circle(sun, 54.0, Color::srgb(1.0, 0.86, 0.2));
        sunny.circle(
            sun + Vec2::new(-14.0, 14.0),
            30.0,
            Color::srgb(1.0, 0.95, 0.55),
        );
        let hill = |s: &mut Shape, cx: f32, top: f32, width: f32, light: Color, dark: Color| {
            let pts: Vec<Vec2> = (0..=24)
                .map(|i| {
                    let u = i as f32 / 24.0;
                    Vec2::new(
                        cx - width * 0.5 + u * width,
                        -h + (top + h) * (u * std::f32::consts::PI).sin().max(0.0).powf(0.7),
                    )
                })
                .collect();
            // (Its ends are on the ground line, -h: the polygon closes along
            // it. sin(pi) is a hair below zero, and a negative to the 0.7 is
            // NaN, which hid the hills entirely: hence the max.)
            // Ink edge first (the pushed-out polygon), the hill over it.
            s.outline(&pts, 7.0, shade(dark, 0.55));
            s.poly_vgrad(&pts, light, dark);
        };
        // The land in its own layer, over the sun's rays.
        let mut land = Shape::new();
        hill(
            &mut land,
            -600.0,
            -250.0,
            1500.0,
            Color::srgb(0.45, 0.88, 0.3),
            Color::srgb(0.2, 0.62, 0.22),
        );
        hill(
            &mut land,
            700.0,
            -290.0,
            1600.0,
            Color::srgb(0.35, 0.8, 0.26),
            Color::srgb(0.15, 0.55, 0.2),
        );
        // The grass's ink line, the grass, and its lit edge.
        land.line(
            Vec2::new(-w, FLOOR_Y + 28.0),
            Vec2::new(w, FLOOR_Y + 28.0),
            6.0,
            Color::srgb(0.08, 0.32, 0.12),
        );
        land.quad(
            [
                Vec2::new(-w, FLOOR_Y + 25.0),
                Vec2::new(w, FLOOR_Y + 25.0),
                Vec2::new(w, -h),
                Vec2::new(-w, -h),
            ],
            [
                Color::srgb(0.42, 0.9, 0.28),
                Color::srgb(0.42, 0.9, 0.28),
                Color::srgb(0.16, 0.56, 0.18),
                Color::srgb(0.16, 0.56, 0.18),
            ],
        );
        land.quad(
            [
                Vec2::new(-w, FLOOR_Y + 25.0),
                Vec2::new(w, FLOOR_Y + 25.0),
                Vec2::new(w, FLOOR_Y + 14.0),
                Vec2::new(-w, FLOOR_Y + 14.0),
            ],
            [Color::srgb(0.75, 1.0, 0.5); 4],
        );
        let sky = ctx.mesh(&sky, true);
        ctx.spawn_mesh(sky, None, Tf::at(0.0, 0.0, z::STAGE));
        let sunny = ctx.mesh(&sunny, false);
        ctx.spawn_mesh(sunny, None, Tf::at(0.0, 0.0, z::STAGE + 0.5));
        let land = ctx.mesh(&land, false);
        ctx.spawn_mesh(land, None, Tf::at(0.0, 0.0, z::STAGE + 1.0));

        // Clouds drifting slowly across: puffy, with a soft blue underside
        // and a crisp edge.
        let mut cloud = Shape::new();
        let puffs = [
            (-70.0, 0.0, 50.0),
            (0.0, 20.0, 66.0),
            (70.0, 0.0, 52.0),
            (0.0, -14.0, 60.0),
        ];
        for (x, y, r) in puffs {
            cloud.circle(Vec2::new(x, y), r + 5.0, Color::srgb(0.55, 0.72, 0.95));
        }
        for (x, y, r) in puffs {
            cloud.circle(Vec2::new(x, y - 6.0), r, Color::srgb(0.84, 0.92, 1.0));
        }
        for (x, y, r) in puffs {
            cloud.circle(Vec2::new(x - 4.0, y + 4.0), r - 8.0, Color::WHITE);
        }
        let cloud = ctx.mesh(&cloud, false);
        let mut clouds = Vec::new();
        for (i, (x, y, s)) in [
            (-700.0, 300.0, 1.0),
            (-100.0, 420.0, 0.7),
            (500.0, 250.0, 0.85),
            (900.0, 400.0, 0.6),
        ]
        .into_iter()
        .enumerate()
        {
            let n = ctx.spawn_mesh(cloud, None, Tf::at(x, y, z::STAGE_FRONT).scaled(s));
            clouds.push((n, Vec2::new(x, y), 12.0 + i as f32 * 5.0));
        }

        let balloon_meshes = (0..COLOURS.len())
            .map(|i| ctx.mesh(&balloon_shape(colour(i)), false))
            .collect();
        let ball_meshes = BALL_COLOURS
            .iter()
            .map(|&(r, g, b)| ctx.mesh(&ball_shape(Color::srgb(r, g, b)), false))
            .collect();
        let star_mesh = ctx.mesh(&star_shape(), false);
        let mut spark = Shape::new();
        spark.glow(
            Vec2::ZERO,
            Vec2::splat(70.0),
            Color::srgba(1.0, 1.0, 0.85, 0.7),
            Color::srgba(1.0, 1.0, 0.85, 0.0),
        );
        star(&mut spark, Vec2::ZERO, 34.0, Color::srgb(1.0, 0.95, 0.6));
        let spark_mesh = ctx.mesh(&spark, false);

        // Tests can start in the pit (`--es mode pit`, DAD_ARGS); Bubble
        // Pop's first rainbow bubble can come early (`rainbow=<n>`, the
        // n-th bubble).
        let mode = match ctx.arg("mode") {
            Some("pit") => PlayMode::Pit,
            Some("bubbles") => PlayMode::Bubbles,
            Some("bounce") => PlayMode::Bounce,
            _ => PlayMode::Balloons,
        };
        let bubbles = bubbles::Bubbles::new(ctx);
        let bounce = bounce::Bounce::new(ctx);
        let mut game = BalloonBop {
            state: State::Title,
            mode,
            clock: 0.0,
            _music: music,
            balloon_meshes,
            ball_meshes,
            star_mesh,
            spark_mesh,
            balloons: Vec::new(),
            balls: Vec::new(),
            targets: Vec::new(),
            pit_decor: Vec::new(),
            bubbles,
            bounce,
            sparks: Vec::new(),
            clouds,
            last: [[None; 3]; MAX_PLAYERS],
            last_joints: [[None; JOINTS.len()]; MAX_PLAYERS],
            seated: [false; MAX_PLAYERS],
            bops: 0,
            by_player: [0; MAX_PLAYERS],
            played: [false; MAX_PLAYERS],
            longest: 0,
            next_colour: 0,
            next_side: 0,
            seed: 12345,
            since_new: 0.0,
            pops: (0.0, 0),
            screen: Vec::new(),
            card: play_card(mode),
            ended: false,
            bobs: Vec::new(),
            announcer: Announcer::default(),
            hud_bops: None,
            hud_time: None,
        };
        // The card opens on the mode kept for this session (else the
        // `mode=` start option, else Balloons).
        game.card.open(ctx);
        game.go(ctx, State::Title);
        game
    }

    fn update(&mut self, ctx: &mut Ctx) {
        self.clock += ctx.dt();
        // The Play Card: the mode, the start (after the core's count-in),
        // KEEP PLAYING (the same mode again), back to the card.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => self.begin(ctx),
            Some(CardEvent::Changed(_)) => self.preview(ctx),
            // KEEP PLAYING: the results go while the core counts in.
            // (The players' colour comes back during the count-in, and no
            // trampoline words are left over it.)
            Some(CardEvent::Replaying) => {
                self.clear_screen(ctx);
                self.bounce.clear_words(ctx);
                ctx.avatar_fade(false);
            }
            Some(CardEvent::ToCard) => self.go(ctx, State::Title),
            _ => {}
        }
        for b in &self.bobs {
            b.update(ctx);
        }
        self.announcer.update(ctx);
        // Clouds drift right and wrap round.
        let w = ctx.field().x * 0.5 + 300.0;
        let t = ctx.time();
        for (node, base, speed) in &self.clouds {
            let x = (base.x + t * speed + w).rem_euclid(2.0 * w) - w;
            ctx.set_transform(
                *node,
                Tf::at(x, base.y, z::STAGE_FRONT).scaled(if base.y > 400.0 { 0.7 } else { 0.9 }),
            );
        }
        match self.state {
            State::Title => self.title(ctx),
            State::Playing => self.playing(ctx),
            State::Results => self.results(ctx),
        }
    }
}

export_game!(BalloonBop);

#[cfg(test)]
mod tests {
    use super::*;
    use dadtainment_sdk::playcard::StepKind;

    #[test]
    fn the_play_card_asks_for_the_mode_and_opens_on_the_start_option() {
        let card = play_card(PlayMode::Balloons);
        let rail = card.rail();
        // One step, the mode: four cards on a carousel, the last step (the
        // middle card is the choice; the ready check starts).
        assert_eq!(rail.steps.len(), 1);
        assert_eq!(rail.live_steps(), vec![0]);
        let step = &rail.steps[0];
        assert_eq!(step.key, "mode");
        assert_eq!(step.kind, StepKind::Group);
        assert_eq!(step.options.len(), 4);
        assert!(
            step.options.iter().all(|o| o.image.is_some()
                && !o.how.is_empty()
                && PlayMode::from_id(&o.id).is_some())
        );
        // Each mode has its own count-in line, alone and together; no
        // blurb (too small to read across the room).
        assert!(step.options.iter().all(|o| {
            o.blurb.is_empty()
                && o.start
                    .as_ref()
                    .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && a != b)
        }));
        assert_eq!(card.answer("mode"), Some("balloons"));
        // A `mode=` start option is the first visit's default.
        assert_eq!(play_card(PlayMode::Bounce).answer("mode"), Some("bounce"));
    }

    #[test]
    fn every_mode_has_an_id_that_comes_back() {
        for m in PlayMode::ALL {
            assert_eq!(PlayMode::from_id(m.id()), Some(m));
        }
        assert_eq!(PlayMode::from_id("slide"), None);
    }
}
