//! Leisure Lounge (package id `game-room`): a pack of games for one or two
//! players (the house rule: two at most), set up on the SDK's Play Card
//! (docs/SETUP.md): "Which game?" (four cards: bowling, table tennis,
//! hoops and mini golf; the list is data, `GAMES`, so more can be added),
//! then that game's length (3 or 10 frames; 5 or 11 rallies, pong.rs;
//! 2 or 3 minutes of hoops; 3 or 6 holes of golf). The lights are the
//! grown-ups' setting on the card's chip: lights on in the retro lounge (world.rs,
//! alley3d.rs, table3d.rs; quality.rs for the phones) or Glow Night (Cosmic
//! Glow: the same rooms with the lights down). The card runs the ready
//! check, the core's one count-in (with the start line) and the end band
//! (KEEP PLAYING / GO BACK). A 60s lounge loop plays under everything
//! (tools/assetgen/src/bin/game_room_music.rs) and a few lines are spoken at real
//! moments (say-lines.txt).
//! `DAD_GAME_ARGS="game=bowling|pingpong|hoops|minigolf frames=3|10 to=5|11
//! minutes=2|3 holes=3|6 night=1"` presets the card's first answers.
//!
//! Hoops (hoops.rs: the gym corner, one hoop, a shared basket count, the
//! Glow Net finale) and Mini Golf (golf.rs: the putting room, twin
//! fairways, shared stars) are the newer additions.
//!
//! Bowling: alone (on either seat) it's one lane full screen, the camera
//! pushing down it to the pins as the ball rolls. Two get a lane each, side
//! by side, each in front of their own half, both bowling at their own
//! pace. Seats taken or given up re-lay the lanes in that same frame
//! (PLATFORM.md, "Players joining and leaving"): as the game begins at
//! once; mid-game someone joining a lone lane's game from the other side
//! gets their lane at once unless the bowler is mid-swing (then as the ball
//! goes), and a side whose bowler has gone leaves the other lane alone,
//! full screen. (The lane code still keeps turns for two bowlers a lane,
//! from the four-player days; with two seats each lane has one.)
//!
//! Begin -> both lanes bowl their frames (Aim -> Rolling -> Sweep, once
//! or twice a frame, three times in the last frame after a strike or a
//! spare) -> Results once both cards are finished (then the card's end
//! band). The core's zones keep each bowler on their own side.
//!
//! Bowling is by motion, a real delivery (swing.rs): hold the ball up in
//! both hands, then swing it back and forward and let it go. The release
//! decides the whole roll (physics.rs): where it starts, its line, speed
//! and hook; nothing steers it. Where it starts is where the bowler
//! stands; its line is the way they face as they hold the ball (turned
//! towards the pins at an angle, a guide of dots angling with them) and
//! the swing's lean. Scoring is real (score.rs); the celebrating is for
//! everyone: strikes, spares and every pin get a cheer, nobody "misses",
//! no totals or counts are shown side by side (two bowlers' strikes and
//! spares are one shared tally), and the end of a game cheers each
//! bowler by colour.

mod alley3d;
mod arms;
mod golf;
mod grip;
mod hoops;
mod lane;
mod mesh;
#[allow(dead_code)]
mod paint;
mod physics;
mod pong;
mod quality;
mod score;
mod swing;
mod table3d;
#[cfg(test)]
mod testkit;
mod tex;
mod turns;
mod world;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Camera3, Quat, Vec3};
use dadtainment_sdk::ui::{
    Bob, CardEvent, Opt, PlayCard, Setting, Step as CardStep, cream, gold, muted, player_light,
    player_name, z,
};
use dadtainment_sdk::{Color, Ctx, Game, MeshId, Node, Tf, Vec2, export_game};

use alley3d::{BallAt, Lane3d, LaneArt};
use physics::{Lane, Release};
use quality::Governor;
use score::Card;
use swing::{BotPlan, Swing};
use turns::{Act, Event, Lineup};
use world::{Mats, Place, World, cams};

const LANES: usize = 2;
/// Seat slots the bowling code keeps (seat i bowls on lane i % 2). Only
/// seats 0 and 1 (Red and Blue) are ever used: the manifest allows two
/// players. Slots 2 and 3, and the lane turns for two bowlers a lane
/// (turns.rs), are left from the four-player days and stay dormant;
/// they're kept so the arrays match the core's seat numbers safely.
const SEATS: usize = 4;
/// Looking at the result before the sweep.
const SETTLE_SECS: f32 = 1.4;
const SWEEP_SECS: f32 = 1.7;
/// A new ball ignores swings briefly (the hand may still be up).
const AIM_GRACE: f32 = 0.9;
/// Both cards done: a moment to see the last pins before the results.
const RESULTS_AFTER: f32 = 2.0;
/// The results' cheer has had its moment: the Play Card's end band (s).
const END_BAND_AFTER: f32 = 2.5;
/// With nobody to bowl (they left the camera), the game rolls for them
/// (turns.rs: after 15 s a ball, or a shared lane's last frames after
/// 30 s), each ball a beat after the last.
const HOUSE_BEAT: f32 = 1.6;
/// The close-up of the pin action pops in with the ball this far (m) short
/// of the head pin (about a third of a second), and stays this long after
/// everything has come to rest (s).
const CAM_FROM: f32 = 2.0;
const CAM_HOLD: f32 = 1.2;
/// Two lanes: how far the camera eases towards the pins at most (0..1).
const DUO_PUSH: f32 = 0.35;
/// A lane's lines on screen: its headline, the cue under it.
const PANEL_Y: f32 = 470.0;
/// Where the pin close-ups show (screen fractions x, y, w, h): one lane's
/// at the top right; two lanes', each in its own lane's top outer corner.
const INSET_SOLO: [f32; 4] = [0.70, 0.14, 0.27, 0.27];
const INSET_DUO: [[f32; 4]; 2] = [[0.02, 0.2, 0.23, 0.23], [0.75, 0.2, 0.23, 0.23]];
/// The bowler up stands this far behind the foul line.
const UP_SPOT: f32 = 0.5;
/// One lane moves to its bowlers between frames only if they've moved
/// this far from where it is (px): a sway doesn't shift the picture.
const SLIDE_STEP: f32 = 40.0;
/// After the other lane goes, the one left follows its bowlers this long
/// whatever the frame (s): the core's zones move them as the screen
/// becomes one.
const RESETTLE_SECS: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    /// Off stage (the Play Card is up).
    Title,
    /// A new game laid out (after the core's count-in: the Play Card): the
    /// lanes for who's here, then play on the same frame.
    Begin,
    Playing,
    Results,
}

/// Where a lane's bowler is in their frame.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Aim,
    Rolling,
    Sweep,
    Done,
}

/// Strikes and spares as words ("2 strikes and 1 spare"), None when there
/// were neither (the cheer then says "Great bowling!", never a "0").
fn tally(strikes: usize, spares: usize) -> Option<String> {
    let mut parts = Vec::new();
    if strikes > 0 {
        parts.push(format!(
            "{strikes} strike{}",
            if strikes == 1 { "" } else { "s" }
        ));
    }
    if spares > 0 {
        parts.push(format!(
            "{spares} spare{}",
            if spares == 1 { "" } else { "s" }
        ));
    }
    (!parts.is_empty()).then(|| parts.join(" and "))
}

/// The lanes for who's seated: a side (lane) for each side someone's on
/// (Red left, Blue right), the left lane if nobody is (autoplay, the
/// keyboard).
fn sides(here: &[bool; SEATS]) -> Vec<usize> {
    let sides: Vec<usize> = (0..LANES)
        .filter(|&side| (side..SEATS).step_by(LANES).any(|s| here[s]))
        .collect();
    if sides.is_empty() { vec![0] } else { sides }
}

fn rand(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

/// Big messages that pop in over a lane, hold and shrink away. One
/// message to a place: a new one replaces any still showing where it would
/// overlap (never two lines printed over each other; the SDK's Announcer,
/// with a place across too, for two lanes' messages side by side).
#[derive(Default)]
struct Pops {
    /// Node, place, age, life, half size (across, up).
    items: Vec<(Node, Vec2, f32, f32, Vec2)>,
    /// When a line was last spoken, and which; strikes spoken this game.
    spoke: Option<(f32, String)>,
    strikes: usize,
}

/// A strike's spoken lines, in turn; at most STRIKES_SAID a game (a strong
/// bowler would otherwise hear one every frame).
const STRIKE_LINES: [&str; 3] = [
    "Strike! Wow!",
    "Another strike! Amazing!",
    "Strike! What a roll!",
];
const STRIKES_SAID: usize = 2;

/// Spoken lines are sparing: only at real moments, at least this long
/// apart (s), never the same line twice running.
const SPEECH_GAP: f32 = 22.0;

impl Pops {
    /// Speaks `text` (prerendered: say-lines.txt) if it's been a while
    /// since the last line and it isn't the same one again.
    fn speak(&mut self, ctx: &mut Ctx, text: &str, voice: dadtainment_sdk::Voice) {
        let now = ctx.time();
        if let Some((at, last)) = &self.spoke {
            if now - at < SPEECH_GAP || last == text {
                return;
            }
        }
        ctx.say(text, voice);
        self.spoke = Some((now, text.to_string()));
    }

    fn say(&mut self, ctx: &mut Ctx, text: &str, color: Color, size: f32, pos: Vec2, life: f32) {
        let lines = text.lines().count().max(1) as f32;
        let longest = text.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f32;
        let half = Vec2::new(size * 0.3 * longest * 1.3, size * 0.5 * lines * 1.3);
        self.items.retain(|(n, p, _, _, h)| {
            let overlaps = (p.x - pos.x).abs() < h.x + half.x && (p.y - pos.y).abs() < h.y + half.y;
            if overlaps {
                ctx.despawn(*n);
            }
            !overlaps
        });
        let n = ctx.spawn_text(
            text,
            size,
            color,
            7.0,
            None,
            Tf::at_v(pos, z::OVERLAY).scaled(1.6),
        );
        self.items.push((n, pos, 0.0, life, half));
    }

    fn update(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.items.retain_mut(|(n, pos, age, life, _)| {
            *age += dt;
            if *age > *life {
                ctx.despawn(*n);
                return false;
            }
            let s = if *age < 0.25 {
                let k = *age / 0.25;
                1.0 + (1.0 - k) * 0.6 - (k * std::f32::consts::PI).sin() * 0.15
            } else if *age > *life - 0.25 {
                ((*life - *age) / 0.25).max(0.01)
            } else {
                1.0
            };
            ctx.set_transform(*n, Tf::at_v(*pos, z::OVERLAY).scaled(s));
            true
        });
    }

    fn clear(&mut self, ctx: &mut Ctx) {
        for (n, ..) in self.items.drain(..) {
            ctx.despawn(n);
        }
    }
}

/// A text node and what it shows (sent only when it changes).
struct Label(Node, String);

impl Label {
    fn set(&mut self, ctx: &mut Ctx, s: &str) {
        if self.1 != s {
            ctx.set_text(self.0, s);
            self.1 = s.to_string();
        }
    }
}

/// One lane and its bowlers (up to two: seats `side` and `side + 2`, in
/// that order): their cards, the ball and pins, whose turn it is.
struct Alley {
    side: usize,
    /// How it's seen: alone in the middle, or one of two side by side.
    view: lane::View,
    /// Someone bowls here this game.
    bowling: bool,
    /// By position in the lane's order (seat side + 2k): their card, and
    /// whether they're in this game.
    cards: [Card; 2],
    joined: [bool; 2],
    frames: usize,
    /// Whose turn (turns.rs).
    lineup: Lineup,
    lane: Lane,
    swing: Swing,
    /// Each of the lane's bowlers' aim (their body's turn, swing.rs), by
    /// position in the lane's order; an autoplay bot's pretend turn.
    aims: [swing::Aim; 2],
    bot_turn: f32,
    step: Step,
    clock: f32,
    aim_x: f32,
    bot_x: f32,
    bot_wait: f32,
    standing_before: u8,
    frame_before: usize,
    settled_at: Option<f32>,
    reset_rack: bool,
    racked: bool,
    knock_cooldown: f32,
    /// The lane's moving parts in 3D (alley3d.rs), and the materials they
    /// wear.
    art: Lane3d,
    mats: Mats,
    /// Autoplay: the bot's delivery, and the points its hands reach for.
    bot: Option<BotPlan>,
    bot_hands: [Node; 2],
    headline: Label,
    hint: Label,
    /// The close-up of the pin action: whether this ball has had it, and
    /// how long it has been up since everything came to rest (None: not
    /// up).
    cam_had: bool,
    cam: Option<f32>,
    /// Its frame and label on screen while it's up.
    cam_frame: Node,
    cam_label: Label,
    /// Where its messages pop up on screen (over the middle of the lane, as
    /// the camera sees it).
    pop: Vec2,
}

/// What a lane's frame did, for the game to follow up.
#[derive(Default)]
struct Outcome {
    scored: bool,
    finished: bool,
}

impl Alley {
    fn new(
        ctx: &mut Ctx,
        side: usize,
        art: &LaneArt,
        world: &World,
        frames: &[MeshId; 2],
    ) -> Alley {
        let bot_hands = [0, 1].map(|_| ctx.spawn_empty(None, Tf::IDENTITY));
        let x = Self::panel_x(ctx, lane::DUO, side);
        let headline = Label(
            ctx.spawn_text(
                "",
                46.0,
                player_light(side),
                5.0,
                None,
                Tf::at(x, PANEL_Y, z::HUD),
            ),
            String::new(),
        );
        let hint = Label(
            ctx.spawn_text(
                "",
                38.0,
                cream(),
                5.0,
                None,
                Tf::at(x, PANEL_Y - 70.0, z::HUD),
            ),
            String::new(),
        );
        let cam_frame = ctx.spawn_mesh(frames[0], None, Tf::at(0.0, 0.0, z::HUD - 1.0));
        ctx.set_visible(cam_frame, false);
        let cam_label = Label(
            ctx.spawn_text(
                "",
                32.0,
                player_light(side),
                4.0,
                Some(cam_frame),
                Tf::at(0.0, 0.0, 0.5),
            ),
            String::new(),
        );
        Alley {
            side,
            view: lane::DUO,
            bowling: false,
            cards: [Card::new(3), Card::new(3)],
            joined: [false; 2],
            frames: 3,
            lineup: Lineup::new(&[side, side + 2]),
            lane: Lane::default(),
            swing: Swing::default(),
            aims: [swing::Aim::default(); 2],
            bot_turn: 0.0,
            step: Step::Done,
            clock: 0.0,
            aim_x: 0.0,
            bot_x: 0.0,
            bot_wait: 1.6,
            standing_before: 10,
            frame_before: 0,
            settled_at: None,
            reset_rack: false,
            racked: true,
            knock_cooldown: 0.0,
            art: Lane3d::new(ctx, side, art, world),
            mats: world.mats,
            bot: None,
            bot_hands,
            headline,
            hint,
            cam_had: false,
            cam: None,
            cam_frame,
            cam_label,
            pop: Vec2::new(0.0, 40.0),
        }
    }

    /// The bowler up (seat), and their card.
    fn up(&self) -> usize {
        self.lineup.up.unwrap_or(self.side)
    }

    fn card(&self) -> &Card {
        &self.cards[self.up() / 2]
    }

    fn card_mut(&mut self) -> &mut Card {
        let k = self.up() / 2;
        &mut self.cards[k]
    }

    /// The lane's bowlers this game (seats, in order).
    fn bowlers(&self) -> Vec<usize> {
        (0..2)
            .filter(|&k| self.bowling && self.joined[k])
            .map(|k| self.side + 2 * k)
            .collect()
    }

    /// Who's here, by seat.
    fn here(ctx: &Ctx) -> [bool; 4] {
        core::array::from_fn(|s| ctx.player(s).is_some())
    }

    /// Which of the lane's seats have frames left.
    fn left_of(
        cards: &[Card; 2],
        joined: &[bool; 2],
        side: usize,
    ) -> impl Fn(usize) -> bool + use<> {
        let left: [bool; 4] =
            core::array::from_fn(|s| s % 2 == side && joined[s / 2] && !cards[s / 2].done());
        move |s: usize| left.get(s).copied().unwrap_or(false)
    }

    /// The ball and the light in the bowler up's colour.
    fn dress(&mut self, ctx: &mut Ctx) {
        let mats = self.mats;
        self.art.dress(ctx, self.up(), &mats);
        ctx.set_text_color(self.headline.0, player_light(self.up()));
        ctx.set_text_color(self.cam_label.0, player_light(self.up()));
    }

    /// Says what the turn moving on means: a saved turn, a new bowler up.
    fn announce(&self, ctx: &mut Ctx, pops: &mut Pops, events: &[Event], before: Option<usize>) {
        let at = self.pop_at();
        let mut y = 0.0;
        for e in events {
            match *e {
                Event::Saved(s) => ctx.log(&format!(
                    "bowling: P{}'s turn saved (away), lane {}",
                    s + 1,
                    self.side + 1
                )),
                Event::Up(s) => ctx.log(&format!(
                    "bowling: P{} up, frame {}, lane {}",
                    s + 1,
                    self.cards[s / 2].frame() + 1,
                    self.side + 1
                )),
            }
            match *e {
                Event::Saved(s) => {
                    pops.say(
                        ctx,
                        &format!("{}'s turn is saved!", player_name(s)),
                        player_light(s),
                        56.0,
                        at + Vec2::new(0.0, 90.0 - y),
                        2.2,
                    );
                    y += 70.0;
                }
                Event::Up(s) if Some(s) != before && self.bowlers().len() > 1 => {
                    ctx.sound("core:join", 0.4);
                    pops.say(
                        ctx,
                        &format!("{}'s turn!", player_name(s)),
                        player_light(s),
                        84.0,
                        at + Vec2::new(0.0, -y),
                        1.8,
                    );
                }
                _ => {}
            }
        }
    }

    /// Where the lane's lines (whose go, the frame, what to do) stand:
    /// one lane's at the top left, two lanes' each over their own half
    /// (clear of the core's pause chip at the top right).
    fn panel_x(ctx: &Ctx, view: lane::View, side: usize) -> f32 {
        let half = ctx.field().x * 0.5;
        if view.solo {
            -half + 330.0
        } else if side == 0 {
            -half + 470.0
        } else {
            half - 520.0
        }
    }

    /// One lane full screen or one of two: the lines move with it.
    fn set_view(&mut self, ctx: &mut Ctx, view: lane::View) {
        if self.view == view {
            return;
        }
        let before = Self::panel_x(ctx, self.view, self.side);
        self.view = view;
        let x = Self::panel_x(ctx, view, self.side);
        if x != before {
            self.place_headline(ctx);
            ctx.set_transform(self.hint.0, Tf::at(x, PANEL_Y - 70.0, z::HUD));
        }
    }

    /// The panel's top line ("GREEN  FRAME 2 of 3", "Blue and Purple's
    /// lane"), shrunk a little when long so it stays on screen.
    fn set_headline(&mut self, ctx: &mut Ctx, s: &str) {
        if self.headline.1 != s {
            self.headline.set(ctx, s);
            self.place_headline(ctx);
        }
    }

    fn place_headline(&self, ctx: &mut Ctx) {
        let x = Self::panel_x(ctx, self.view, self.side);
        let k = (19.0 / self.headline.1.chars().count().max(1) as f32).min(1.0);
        ctx.set_transform(self.headline.0, Tf::at(x, PANEL_Y, z::HUD).scaled(k));
    }

    /// Between frames (or done): nobody is mid-frame, the ball isn't in
    /// anyone's hands, so the lane can slide under its bowlers.
    fn between_frames(&self) -> bool {
        self.step == Step::Done
            || (self.step == Step::Aim
                && self.card().current().is_empty()
                && self.swing.held().is_none())
    }

    /// The bowler up is swinging the ball (from the push-away to letting
    /// go): the picture mustn't change under them now. Any other moment
    /// the lanes can be laid out afresh.
    fn mid_delivery(&self) -> bool {
        use swing::Phase;
        self.step == Step::Aim
            && matches!(
                self.swing.phase(),
                Phase::PushAway | Phase::Backswing | Phase::Forward
            )
    }

    /// Seat `s` (one of this lane's) has someone new, or nobody: their aim
    /// starts afresh (learning their facing-the-TV neutral from their
    /// first moments, then as they pick up each ball).
    fn fresh_aim(&mut self, s: usize) {
        self.aims[s / 2].reset();
    }

    /// The heading the bowler up aims at now (radians, + right), kept to
    /// what reaches the pins from where the ball waits.
    fn heading(&self) -> f32 {
        swing::reach(self.aim_x, self.aims[self.up() / 2].heading())
    }

    /// Where its messages pop up: over the middle of the lane.
    fn pop_at(&self) -> Vec2 {
        self.pop
    }

    /// Between games: a full rack, the ball at the line, the lane's name.
    fn idle(&mut self, ctx: &mut Ctx) {
        self.lane.rack();
        self.racked = true;
        self.step = Step::Done;
        self.bowling = false;
        self.set_headline(ctx, &format!("{}'s lane", player_name(self.side)));
        ctx.set_text_color(self.headline.0, player_light(self.side));
        self.hint.set(ctx, "");
    }

    /// Off stage (the pack's menu is up): nothing of the lane shows.
    fn hide(&mut self, ctx: &mut Ctx) {
        self.art.hide(ctx);
        self.cam = None;
        ctx.set_visible(self.cam_frame, false);
        self.headline.set(ctx, "");
        self.hint.set(ctx, "");
    }

    /// The game starts: whoever of the lane's seats is `here` bowls (the
    /// first seat if nobody is: autoplay, the keyboard).
    fn start(&mut self, ctx: &mut Ctx, frames: usize, here: &[bool; 4], seed: &mut u32) {
        self.bowling = true;
        self.frames = frames;
        self.cards = [Card::new(frames), Card::new(frames)];
        self.joined = [0, 1].map(|k| here[self.side + 2 * k]);
        if !self.joined.contains(&true) {
            self.joined[0] = true;
        }
        self.lineup = Lineup::new(&[self.side, self.side + 2]);
        let left = Self::left_of(&self.cards, &self.joined, self.side);
        self.lineup.advance(|s| here[s], left);
        // Everyone faces the TV as the game starts: their aim's neutral.
        for s in [self.side, self.side + 2] {
            self.fresh_aim(s);
        }
        self.lane.rack();
        self.racked = true;
        self.enter_aim(ctx, seed);
    }

    /// Someone took one of the lane's free seats mid-game: they join with
    /// a fresh card, into the turns (and a lane nobody was bowling on, or
    /// that had finished, starts up again for them). True if they did.
    fn join(&mut self, ctx: &mut Ctx, pops: &mut Pops, here: &[bool; 4], seed: &mut u32) -> bool {
        let new: Vec<usize> = (0..2)
            .filter(|&k| here[self.side + 2 * k] && !(self.bowling && self.joined[k]))
            .collect();
        if new.is_empty() {
            return false;
        }
        if !self.bowling {
            self.joined = [false; 2];
            self.bowling = true;
        }
        for &k in &new {
            self.joined[k] = true;
            self.cards[k] = Card::new(self.frames);
            let seat = self.side + 2 * k;
            self.fresh_aim(seat);
            ctx.log(&format!(
                "bowling: P{} joins lane {} mid-game",
                seat + 1,
                self.side + 1
            ));
            ctx.sound("core:join", 0.5);
            pops.say(
                ctx,
                &format!("Welcome, {}!", player_name(seat)),
                player_light(seat),
                80.0,
                self.pop_at() + Vec2::new(0.0, 60.0),
                2.0,
            );
        }
        if self.step == Step::Done {
            // Back on: a full rack for them.
            self.lineup.up = None;
            let left = Self::left_of(&self.cards, &self.joined, self.side);
            self.lineup.advance(|s| here[s], left);
            self.lane.rack();
            self.racked = true;
            self.enter_aim(ctx, seed);
        }
        true
    }

    fn enter_aim(&mut self, ctx: &mut Ctx, seed: &mut u32) {
        self.step = Step::Aim;
        self.clock = 0.0;
        self.swing.reset();
        self.settled_at = None;
        self.bot_x = (rand(seed) - 0.5) * 0.5;
        self.bot_wait = 1.2 + 1.8 * rand(seed);
        self.bot = Some(BotPlan::random(|| rand(seed)));
        // A bot angles in now and then (it can't turn its body).
        self.bot_turn = if rand(seed) < 0.5 {
            0.0
        } else {
            (rand(seed) - 0.5) * 1.4
        };
        let k = self.up() / 2;
        self.aims[k].new_ball();
        self.dress(ctx);
        self.set_headline(ctx, &self.frame_line());
        self.hint
            .set(ctx, self.swing.cue(self.card().current().is_empty()));
    }

    /// "GREEN  FRAME 2 of 3" for the bowler up.
    fn frame_line(&self) -> String {
        let (up, frame, frames) = (self.up(), self.card().frame(), self.card().frames);
        let name = player_name(up);
        if frame + 1 == frames {
            format!("{name}  ·  Last frame")
        } else {
            format!("{name}  ·  Frame {} of {}", frame + 1, frames)
        }
    }

    /// One frame of this lane's play.
    fn update(&mut self, ctx: &mut Ctx, pops: &mut Pops, seed: &mut u32) -> Outcome {
        self.clock += ctx.dt();
        match self.step {
            Step::Aim => self.aim_step(ctx, pops, seed),
            Step::Rolling => self.rolling(ctx, pops),
            Step::Sweep => self.sweep_step(ctx, pops, seed),
            Step::Done => Outcome::default(),
        }
    }

    fn aim_step(&mut self, ctx: &mut Ctx, pops: &mut Pops, seed: &mut u32) -> Outcome {
        // Whose turn, and are they here (turns.rs): only the bowler up's
        // body can roll; their partner's swings are ignored.
        let here = Self::here(ctx);
        let fresh = self.card().current().is_empty();
        let lone = self.bowlers().len() <= 1;
        let left = Self::left_of(&self.cards, &self.joined, self.side);
        let act = self.lineup.tick(ctx.dt(), |s| here[s], left, fresh, lone);
        let up = self.up();
        match &act {
            Act::Switched(events) => {
                self.announce(ctx, pops, events, None);
                self.enter_aim(ctx, seed);
                return Outcome {
                    scored: true,
                    finished: false,
                };
            }
            Act::Wait { asking: true } => {
                self.set_headline(ctx, &format!("Waiting for {}", player_name(up)));
                self.hint.set(
                    ctx,
                    &format!(
                        "Raise a hand on the {} spot!",
                        player_name(up).to_lowercase()
                    ),
                );
            }
            _ if self.lineup.house(up) => {
                self.set_headline(ctx, &self.frame_line());
                self.hint
                    .set(ctx, &format!("Come back any time, {}!", player_name(up)));
            }
            _ => {
                self.set_headline(ctx, &self.frame_line());
                self.hint.set(ctx, self.swing.cue(fresh));
            }
        }
        let body = if act == Act::Bowl {
            ctx.player(up)
        } else {
            None
        };
        let line = self.view.line(self.side);
        let target = body
            .and_then(|b| swing::start_x(&b, line))
            .unwrap_or(if ctx.autoplay() {
                self.bot_x
            } else {
                self.aim_x
            });
        self.aim_x += (target - self.aim_x) * (1.0 - (-6.0 * ctx.dt()).exp());
        // Which way they face: turned towards the pins at an angle, the
        // ball heads that way (read before this frame's swing moves on, so
        // it's kept from the push-away).
        let k = up / 2;
        if let Some(b) = &body {
            self.aims[k].update(b, ctx.dt(), self.swing.phase());
        }
        if ctx.autoplay() {
            self.aims[k].set_turn(self.bot_turn);
        }
        let heading = self.heading();
        let mut release: Option<Release> = None;
        if let Some(b) = body {
            // Autoplay: the bot's hands are led through a delivery (the
            // simulator's bots reach where they're told), read like anyone's.
            let plan = self
                .bot
                .filter(|_| ctx.autoplay() && self.clock > self.bot_wait);
            if let Some(hands) = plan.and_then(|p| p.hands(self.clock - self.bot_wait, &b)) {
                for (k, p) in hands.into_iter().enumerate() {
                    ctx.set_transform(self.bot_hands[k], Tf::at_v(p, 0.0));
                    ctx.bot_reach(self.bot_hands[k], k == 1, ctx.time() + 0.1);
                }
            }
            if let Some(d) = self.swing.update(ctx.time(), &b, line) {
                let mut r = d.release;
                let lean = r.angle;
                r.angle = swing::reach(r.x, lean + self.aims[k].heading());
                ctx.log(&format!(
                    "bowling: P{} {:?} hand, {} steps: board {:.2} m, {:.1} m/s, angle {:.3} (turned {:.3}), {:.0} rad/s, axis {:.2} (swing {:.2}, lean {:.2}, sweep {:.2})",
                    up + 1, d.hand, d.steps, r.x, r.speed, r.angle, self.aims[k].heading(), r.revs, r.axis, d.swing, d.lean, d.sweep
                ));
                if self.clock > AIM_GRACE {
                    release = Some(r);
                } else {
                    self.swing.reset();
                }
            }
        }
        // Bots bowl for the bowler up (on a shared lane, only while they're
        // here: someone away waits, as with people); if their delivery
        // didn't read, the game rolls it.
        let bot_secs = self.bot.map_or(0.0, |p| p.secs()) + 1.5;
        let bot_due = ctx.autoplay() && self.clock > self.bot_wait + bot_secs && (lone || here[up]);
        // Away too long: the game rolls for them (a beat after the last
        // ball, when the house is bowling their frames).
        let roll_for_them = act == Act::House && self.clock > HOUSE_BEAT;
        if roll_for_them {
            ctx.log(&format!(
                "bowling: rolling for P{} (away), frame {}",
                up + 1,
                self.card().frame() + 1
            ));
            pops.say(
                ctx,
                &format!("Rolling for {}!", player_name(up)),
                cream(),
                60.0,
                self.pop_at(),
                1.3,
            );
        }
        // Enter on the desktop bowls for the left lane (then the right).
        let key = ctx.key_enter() && self.side == 0;
        if release.is_none() && (key || bot_due || roll_for_them) {
            // A release like a person's: from the ball's spot, a swing of
            // the speeds people swing, a little lean and sweep either way.
            let r = swing::roll(
                8.0 + 8.0 * rand(seed),
                (rand(seed) - 0.5) * 2.0,
                (rand(seed) - 0.5) * 9.0,
            );
            // Rolled for someone away: straight down from their spot.
            let turned = if roll_for_them { 0.0 } else { heading };
            release = Some(Release {
                x: self.aim_x,
                angle: swing::reach(self.aim_x, r.angle + turned),
                ..r
            });
        }
        if let Some(r) = release {
            self.standing_before = self.lane.standing();
            self.frame_before = self.card().frame();
            self.lane.roll(r);
            self.cam_had = false;
            ctx.sound("roll.wav", 0.6 + 0.05 * (r.speed - 6.0));
            self.hint.set(ctx, "");
            self.step = Step::Rolling;
            self.clock = 0.0;
        }
        Outcome::default()
    }

    fn rolling(&mut self, ctx: &mut Ctx, pops: &mut Pops) -> Outcome {
        let ev = self.lane.step(ctx.dt().min(0.05));
        // The ball nearly at the pins: the close-up pops in, for every ball
        // (one down the gutter too); it goes once everything is at rest.
        if !self.cam_had
            && self
                .lane
                .ball
                .is_some_and(|b| b.pos.y > physics::HEAD_PIN - CAM_FROM)
        {
            self.cam_had = true;
            self.cam = Some(0.0);
        }
        self.knock_cooldown -= ctx.dt();
        if let Some(speed) = ev.ball_hit {
            ctx.sound("crash.wav", (0.4 + speed * 0.06).min(0.85));
            self.knock_cooldown = 0.6;
        }
        if ev.pin_hits > 0 && self.knock_cooldown <= 0.0 {
            ctx.sound("knock.wav", 0.45);
            self.knock_cooldown = 0.5;
        }
        let mut out = Outcome::default();
        if self.settled_at.is_none() && self.lane.settled() {
            self.settled_at = Some(self.clock);
            self.score_roll(ctx, pops);
            out.scored = true;
        }
        if self
            .settled_at
            .is_some_and(|at| self.clock - at > SETTLE_SECS)
        {
            ctx.sound("sweep.wav", 0.45);
            let frame_done = self.card().frame() != self.frame_before || self.card().done();
            self.reset_rack = frame_done || self.card().standing() == 10;
            self.racked = false;
            self.step = Step::Sweep;
            self.clock = 0.0;
        }
        out
    }

    /// The roll has come to rest: count it and cheer it.
    fn score_roll(&mut self, ctx: &mut Ctx, pops: &mut Pops) {
        let knocked = self.lane.knocked();
        let before = self.standing_before;
        self.card_mut().add(knocked);
        ctx.log(&format!(
            "bowling: P{} frame {}: {knocked} of {before} pins, {} in all",
            self.up() + 1,
            self.frame_before + 1,
            self.card().score()
        ));
        let more = !self.card().done() && self.card().frame() == self.frame_before;
        let at = self.pop_at();
        if knocked == before && before == 10 {
            ctx.sound("core:fanfare", 0.5);
            ctx.sound("core:cheer", 0.4);
            pops.say(ctx, "STRIKE!", gold(), 140.0, at, 1.6);
            if pops.strikes < STRIKES_SAID {
                let line = STRIKE_LINES[pops.strikes % STRIKE_LINES.len()];
                let before = pops.spoke.clone();
                pops.speak(ctx, line, dadtainment_sdk::Voice::Bright);
                if pops.spoke != before {
                    pops.strikes += 1;
                }
            }
        } else if knocked == before {
            ctx.sound("core:combo", 0.5);
            ctx.sound("core:cheer", 0.3);
            pops.say(ctx, "SPARE!", gold(), 130.0, at, 1.6);
            pops.speak(ctx, "A spare! Nice!", dadtainment_sdk::Voice::Bright);
        } else if knocked > 0 {
            ctx.sound("core:golden", 0.35);
            // One line (a second under it would replace it: one call a place).
            let line = if knocked == 1 {
                "1 pin! Nice roll!".to_string()
            } else {
                format!("{knocked} pins! Nice roll!")
            };
            pops.say(ctx, &line, player_light(self.up()), 72.0, at, 1.4);
        } else if more {
            pops.say(ctx, "Here comes another ball!", cream(), 46.0, at, 1.4);
        } else {
            pops.say(ctx, "Great effort!", cream(), 60.0, at, 1.4);
        }
    }

    fn sweep_step(&mut self, ctx: &mut Ctx, pops: &mut Pops, seed: &mut u32) -> Outcome {
        if self.clock >= 1.0 && !self.racked {
            self.racked = true;
            if self.reset_rack {
                self.lane.rack();
            } else {
                self.lane.clear_down();
            }
        }
        if self.clock < SWEEP_SECS {
            return Outcome::default();
        }
        // A frame finished: the turn moves on (turns.rs), maybe to their
        // partner, maybe back to them.
        let frame_done = self.card().frame() != self.frame_before || self.card().done();
        if frame_done {
            let here = Self::here(ctx);
            let before = self.lineup.up;
            let left = Self::left_of(&self.cards, &self.joined, self.side);
            let events = self.lineup.advance(|s| here[s], left);
            self.announce(ctx, pops, &events, before);
        }
        if self.lineup.up.is_none() {
            self.step = Step::Done;
            self.hint.set(ctx, "All done!");
            let bowlers = self.bowlers();
            let line = match bowlers.as_slice() {
                [s] => format!("Great bowling, {}!", player_name(*s)),
                _ => "Great bowling!".to_string(),
            };
            self.set_headline(ctx, &line);
            ctx.set_text_color(
                self.headline.0,
                player_light(bowlers.first().copied().unwrap_or(self.side)),
            );
            return Outcome {
                scored: true,
                finished: true,
            };
        }
        self.enter_aim(ctx, seed);
        Outcome {
            scored: frame_done,
            finished: false,
        }
    }

    /// Draws this lane's moving parts in 3D (alley3d.rs): the pins and
    /// the sweep, the ball (on the return, in the bowler's hands, rolling),
    /// the aim dots and the ring at the bowler's feet; and keeps the pin
    /// close-up's clock. `showing_ball`: the count-in (the ball waits on
    /// the return).
    fn draw(&mut self, ctx: &mut Ctx, showing_ball: bool) {
        let t = self.clock;
        let dt = ctx.dt();
        let sweep = (self.step == Step::Sweep).then_some((t, self.reset_rack));
        self.art.pins(ctx, &self.lane, sweep, ctx.time());
        let up = self.up();
        let hands = [false, true].map(|r| ctx.avatar_hand(up, r));
        let ball = self.lane.ball.filter(|b| !b.gone);
        let at = match (self.step, ball) {
            (Step::Rolling, Some(b)) => BallAt::Rolling {
                pos: b.pos,
                turn: b.turn,
                vel: b.vel,
                gutter: b.gutter,
                since: t,
            },
            (Step::Rolling, None) => BallAt::Hidden,
            (Step::Aim, _) if self.swing.held().is_some() && ctx.player(up).is_some() => {
                use swing::{Hand, Phase};
                let hand = match (self.swing.phase(), self.swing.hand()) {
                    (
                        Phase::PushAway | Phase::Backswing | Phase::Forward | Phase::Released,
                        Hand::Left,
                    ) => Some(false),
                    (
                        Phase::PushAway | Phase::Backswing | Phase::Forward | Phase::Released,
                        Hand::Right,
                    ) => Some(true),
                    _ => None,
                };
                BallAt::Held(up, hand)
            }
            (Step::Aim, _) => BallAt::Rack,
            _ if showing_ball => BallAt::Rack,
            _ => BallAt::Hidden,
        };
        self.art.ball(ctx, at, hands, dt);
        let aiming = (self.step == Step::Aim && self.bowling).then(|| (self.aim_x, self.heading()));
        self.art.dots(ctx, aiming, ctx.time());
        let feet = (self.bowling
            && matches!(self.step, Step::Aim | Step::Rolling)
            && ctx.player(up).is_some())
        .then(|| self.stand_at(up));
        self.art.ring(ctx, feet, ctx.time());
        // The close-up stays a moment after everything is at rest.
        if let Some(c) = self.cam.as_mut() {
            if self.settled_at.is_some() || self.step != Step::Rolling {
                *c += dt;
            }
            if *c > CAM_HOLD || self.step == Step::Sweep {
                self.cam = None;
            }
        }
    }

    /// Where a lane's bowler stands (between their feet): at the foul line
    /// where their ball starts.
    fn stand_at(&self, _seat: usize) -> Vec3 {
        world::on_lane(self.side, self.aim_x.clamp(-0.45, 0.45), -UP_SPOT, 0.0)
    }
}

/// The bowling game (its `Title` state is off stage: the pack's menu).
struct Bowling {
    state: State,
    clock: f32,
    frames: usize,
    /// The layout this game: one lane (everyone bowling on it) full
    /// screen, or two side by side.
    view: lane::View,
    /// Seats waiting for their lane to open (a lone lane's swing to end).
    opening: [bool; SEATS],
    /// Someone left: see whether a lane is left alone (regroup); then the
    /// lane left finds its bowlers for a moment, whatever the frame (s).
    regroup: bool,
    resettle: f32,
    /// One lane: where it's sliding to (px), and the frame it was chosen
    /// for (bowler, frame).
    slide_to: f32,
    slide_frame: Option<(usize, usize)>,
    alleys: Vec<Alley>,
    seed: u32,
    done_at: Option<f32>,
    /// Per seat: drawn faint (waiting for their turn), and who was here.
    dimmed: [bool; SEATS],
    here: [bool; SEATS],
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    pops: Pops,
    /// The pin close-up's frame on screen: one lane's size, two lanes'.
    frame_meshes: [MeshId; 2],
    /// Where each seat's avatar was last placed.
    placed: [Option<Vec3>; SEATS],
    /// The camera this frame (for what follows things in 3D on screen),
    /// and how many pin close-ups may show at once (the quality tier).
    cam: Camera3,
    max_insets: usize,
    /// Seats cheering at the results (a game-given pose).
    cheering: [bool; SEATS],
    /// One lane: how far the camera has pushed towards the pins (0..1).
    push: f32,
}

impl Bowling {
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
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.pops.clear(ctx);
        self.state = next;
        self.clock = 0.0;
        match next {
            State::Title => self.enter_title(ctx),
            State::Begin => self.enter_begin(ctx),
            State::Playing => self.enter_playing(ctx),
            State::Results => self.enter_results(ctx),
        }
    }

    /// The game is over: how long its cheer has been up (s).
    fn finished_for(&self) -> Option<f32> {
        (self.state == State::Results).then_some(self.clock)
    }

    /// KEEP PLAYING: the cheer goes while the core counts in again.
    fn put_away(&mut self, ctx: &mut Ctx) {
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.pops.clear(ctx);
        self.uncheer(ctx);
    }

    /// Back to the card: off stage.
    fn park(&mut self, ctx: &mut Ctx) {
        if self.state != State::Title {
            self.go(ctx, State::Title);
        }
    }

    /// From the Play Card (after the core's count-in): a game of `frames`.
    fn start(&mut self, ctx: &mut Ctx, frames: usize) {
        self.frames = frames;
        self.go(ctx, State::Begin);
    }

    /// One lane full screen, or two side by side: the alley, every lane's
    /// view and panel. (Changed only between games, or as a lone lane's
    /// frame ends.)
    fn layout(&mut self, ctx: &mut Ctx, view: lane::View) {
        ctx.log(if view.solo {
            "bowling: one lane, full screen"
        } else {
            "bowling: two lanes"
        });
        self.slide(ctx, view, 0.0);
        self.slide_to = 0.0;
        self.slide_frame = None;
        self.opening = [false; SEATS];
    }

    /// The view slid `shift` px sideways (one lane: the alley, pins, ball,
    /// aiming dots and panel all go with it).
    fn slide(&mut self, ctx: &mut Ctx, view: lane::View, shift: f32) {
        self.view = view.slid(shift);
        for a in &mut self.alleys {
            a.set_view(ctx, self.view);
        }
    }

    /// Where one lane goes: its middle under where its bowlers stand
    /// (their hips; partners: between them), kept whole on screen. None
    /// with nobody in view.
    fn lane_spot(&self, ctx: &Ctx) -> Option<f32> {
        let a = self.bowling().next()?;
        let xs: Vec<f32> = a
            .bowlers()
            .iter()
            .filter_map(|&s| ctx.player(s))
            .filter_map(|b| swing::body_x(&b))
            .collect();
        if xs.is_empty() {
            return None;
        }
        let room = self.view.slide_room(ctx.field().x * 0.5);
        Some((xs.iter().sum::<f32>() / xs.len() as f32).clamp(-room, room))
    }

    /// One lane follows its bowlers between frames: at each new frame its
    /// spot is chosen again (if they've moved a good step) and it glides
    /// there while nobody has the ball; mid-frame it stays put. Just after
    /// the other lane went (`resettle`), it finds them at once, whatever
    /// the frame (the core's zones move them as the screen becomes one).
    fn follow_bowlers(&mut self, ctx: &mut Ctx) {
        let Some(a) = self.bowling().next().filter(|_| self.view.solo) else {
            return;
        };
        let (busy, between, done, frame) = (
            a.mid_delivery() || a.step == Step::Rolling,
            a.between_frames(),
            a.step == Step::Done,
            (a.up(), a.card().frame()),
        );
        if self.resettle > 0.0 {
            self.resettle -= ctx.dt();
            if busy {
                return;
            }
            if let Some(x) = self
                .lane_spot(ctx)
                .filter(|x| (x - self.slide_to).abs() > SLIDE_STEP)
            {
                self.slide_to = x;
            }
        } else {
            if !between || done {
                return;
            }
            if self.slide_frame != Some(frame) {
                self.slide_frame = Some(frame);
                if let Some(x) = self
                    .lane_spot(ctx)
                    .filter(|x| (x - self.slide_to).abs() > SLIDE_STEP)
                {
                    ctx.log(&format!("bowling: the lane slides to {x:.0} px"));
                    self.slide_to = x;
                }
            }
        }
        let now = self.view.shift;
        if now != self.slide_to {
            let mut x = now + (self.slide_to - now) * (1.0 - (-6.0 * ctx.dt()).exp());
            if (x - self.slide_to).abs() < 0.5 {
                x = self.slide_to;
            }
            self.slide(ctx, lane::SOLO, x);
        }
    }

    /// Everyone on one side gone for good (the core gave their seats up)
    /// while the other side bowls on: the lane left is laid out alone, full
    /// screen, as soon as its bowler isn't mid-swing or watching their ball
    /// roll (the other lane's card goes with its bowlers; back, they join
    /// afresh).
    fn regroup(&mut self, ctx: &mut Ctx, here: &[bool; SEATS]) {
        if !std::mem::take(&mut self.regroup) || self.view.solo {
            return;
        }
        let staying = sides(here);
        let [stay] = staying[..] else { return };
        if !here.iter().any(|&h| h) || !self.alleys[stay].bowling {
            return;
        }
        let gone = 1 - stay;
        let a = &self.alleys[stay];
        if a.mid_delivery() || a.step == Step::Rolling {
            // Not under their swing or their rolling ball: next frame.
            self.regroup = true;
            return;
        }
        ctx.log(&format!(
            "bowling: lane {} left (its bowlers gone): one lane, full screen",
            gone + 1
        ));
        let a = &mut self.alleys[gone];
        a.idle(ctx);
        a.hide(ctx);
        self.layout(ctx, lane::SOLO);
        if let Some(x) = self.lane_spot(ctx) {
            self.slide(ctx, lane::SOLO, x);
            self.slide_to = x;
        }
        self.resettle = RESETTLE_SECS;
    }

    fn bowling(&self) -> impl Iterator<Item = &Alley> {
        self.alleys.iter().filter(|a| a.bowling)
    }

    /// The partner waiting on a shared lane is drawn faint (the core's
    /// player dim), so it's clear whose turn it is.
    fn dim_waiting(&mut self, ctx: &mut Ctx) {
        let mut dim = [false; SEATS];
        if self.state == State::Playing {
            for a in self.bowling().filter(|a| a.step != Step::Done) {
                let bowlers = a.bowlers();
                if bowlers.len() > 1 {
                    for &s in bowlers.iter().filter(|&&s| s != a.up()) {
                        dim[s] = true;
                    }
                }
            }
        }
        for s in 0..SEATS {
            if dim[s] != self.dimmed[s] {
                ctx.player_dim(s, dim[s]);
                self.dimmed[s] = dim[s];
            }
        }
    }

    // ---- screens ----------------------------------------------------------

    /// Off stage: the pack's menu takes over the screen.
    fn enter_title(&mut self, ctx: &mut Ctx) {
        for a in &mut self.alleys {
            a.idle(ctx);
            a.hide(ctx);
        }
        self.done_at = None;
        self.dim_waiting(ctx);
        self.placed = [None; SEATS];
        self.uncheer(ctx);
        ctx.seat_limit(0);
    }

    /// Two or more bowling: the free seats' floor spots would sit under
    /// the bowlers (each lane's bowler stands where the core lays out its
    /// seats), so the seats in play are those taken, from the count-in on;
    /// the rest open again at the results. Alone, anyone can still join (a
    /// lane opens).
    fn limit_seats(ctx: &mut Ctx, here: &[bool; SEATS]) {
        let taken: Vec<usize> = (0..SEATS).filter(|&s| here[s]).collect();
        let limit = if taken.len() >= 2 {
            taken.last().map_or(0, |&s| s + 1)
        } else {
            0
        };
        ctx.seat_limit(limit);
    }

    /// The results' cheer pose off again (back to the players' own).
    fn uncheer(&mut self, ctx: &mut Ctx) {
        for s in 0..SEATS {
            if std::mem::take(&mut self.cheering[s]) {
                ctx.avatar3d_pose(Some(s), None);
            }
        }
    }

    /// Where a lane's lines and calls stand across the screen.
    fn lane_x(field: Vec2, side: usize) -> f32 {
        let half = field.x * 0.5;
        if side == 0 {
            -half + 470.0
        } else {
            half - 520.0
        }
    }

    /// A new game (the core's count-in has run on the Play Card, with the
    /// start line: no count-in of its own).
    fn enter_begin(&mut self, ctx: &mut Ctx) {
        self.uncheer(ctx);
        ctx.seats(op::SEATS_ROUND);
        ctx.avatar_fade(false);
        // Behind the bowlers, looking down the lanes with them.
        ctx.avatar_view(true);
        self.dim_waiting(ctx);
        self.set_lanes(ctx);
    }

    /// The lanes for who's here: a lane for each side someone's seated on
    /// (Red, Green left; Blue, Purple right), lane 1 if nobody is
    /// (autoplay, the keyboard). As a game begins.
    fn set_lanes(&mut self, ctx: &mut Ctx) {
        let here = Alley::here(ctx);
        self.here = here;
        self.pops.clear(ctx);
        let sides = sides(&here);
        Bowling::limit_seats(ctx, &here);
        self.pops.strikes = 0;
        // Everyone on one lane (one bowler, whichever seat, or partners):
        // that lane alone, full screen. Both: two lanes.
        self.layout(
            ctx,
            if sides.len() == 1 {
                lane::SOLO
            } else {
                lane::DUO
            },
        );
        let frames = self.frames;
        for a in &mut self.alleys {
            a.idle(ctx);
            a.bowling = sides.contains(&a.side);
            a.frames = frames;
            a.cards = [Card::new(frames), Card::new(frames)];
            a.joined = [0, 1].map(|k| here[a.side + 2 * k]);
            if a.bowling && !a.joined.contains(&true) {
                a.joined[0] = true;
            }
            a.lineup = Lineup::new(&[a.side, a.side + 2]);
            match a.bowlers().as_slice() {
                [] => a.hide(ctx),
                &[s] => {
                    a.set_headline(ctx, &format!("{}'s lane", player_name(s)));
                    ctx.set_text_color(a.headline.0, player_light(s));
                    // Their ball waiting on the return, in their colour.
                    let mats = a.mats;
                    a.art.dress(ctx, s, &mats);
                }
                both => a.set_headline(
                    ctx,
                    &format!(
                        "{} and {}'s lane",
                        player_name(both[0]),
                        player_name(both[1])
                    ),
                ),
            }
        }
        // One lane: under where its bowlers stand (and following them a
        // moment, as the core's zones settle).
        if self.view.solo {
            self.resettle = RESETTLE_SECS;
            if let Some(x) = self.lane_spot(ctx) {
                ctx.log(&format!("bowling: the lane slides to {x:.0} px"));
                self.slide(ctx, lane::SOLO, x);
                self.slide_to = x;
            }
        }
        self.done_at = None;
    }

    fn enter_playing(&mut self, ctx: &mut Ctx) {
        let frames = self.frames;
        let mut seed = self.seed;
        let here = Alley::here(ctx);
        Bowling::limit_seats(ctx, &here);
        for a in self.alleys.iter_mut().filter(|a| a.bowling) {
            a.start(ctx, frames, &here, &mut seed);
        }
        self.seed = seed;
        self.here = here;
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        ctx.seat_limit(0);
        ctx.avatar_fade(true);
        ctx.avatar_view(false);
        self.dim_waiting(ctx);
        let totals: Vec<String> = self
            .bowling()
            .flat_map(|a| {
                a.bowlers()
                    .into_iter()
                    .map(|s| format!("P{} {}", s + 1, a.cards[s / 2].score()))
            })
            .collect();
        ctx.log(&format!(
            "bowling: game over after {} frames: {}",
            self.frames,
            totals.join(", ")
        ));
        ctx.sound("core:cheer", 0.45);
        ctx.sound("core:fanfare", 0.5);
        for a in &mut self.alleys {
            a.hint.set(ctx, "");
            a.headline.set(ctx, "");
            a.cam = None;
        }
        // Everyone cheers (their avatars, arms up), then their own lines.
        if ctx.avatar_pose_available() {
            if let Some(pose) = dadtainment_sdk::poses::named("cheer") {
                let seated: Vec<usize> = (0..SEATS).filter(|&s| ctx.player(s).is_some()).collect();
                for s in seated {
                    ctx.avatar3d_pose(Some(s), Some(&pose));
                    self.cheering[s] = true;
                }
            }
        }
        let alone = self.bowling().map(|a| a.bowlers().len()).sum::<usize>() <= 1;
        let field = ctx.field();
        self.bob(
            ctx,
            "What a game!",
            120.0,
            gold(),
            Vec2::new(0.0, 250.0),
            0.0,
        );
        self.pops.spoke = None;
        self.pops.speak(
            ctx,
            "What a game! Great bowling!",
            dadtainment_sdk::Voice::Guide,
        );
        // Strikes and spares: alone, the bowler's own; two bowlers share
        // one tally under the headline ("3 strikes and 2 spares
        // together!"), never one count per lane side by side.
        let (mut all_x, mut all_sp) = (0, 0);
        for a in self.bowling() {
            for s in a.bowlers() {
                let card = &a.cards[s / 2];
                all_x += card.strikes();
                all_sp += card.spares();
            }
        }
        if !alone && let Some(t) = tally(all_x, all_sp) {
            self.label(
                ctx,
                &format!("{t} together!"),
                46.0,
                cream(),
                4.0,
                Vec2::new(0.0, 145.0),
                z::HUD,
            );
        }
        // Each bowler, celebrated by colour over their own lane (partners
        // one under the other).
        let lines: Vec<(usize, Vec2, String, String)> = self
            .bowling()
            .flat_map(|a| {
                a.bowlers().into_iter().enumerate().map(|(k, s)| {
                    let card = &a.cards[s / 2];
                    let extra = match tally(card.strikes(), card.spares()) {
                        Some(t) if alone => format!("{t}!"),
                        _ => "Great bowling!".to_string(),
                    };
                    // Pins only for someone bowling alone: never two totals
                    // side by side.
                    let pins = card.score();
                    let total = if alone && pins > 0 {
                        format!("{pins} pins")
                    } else {
                        String::new()
                    };
                    let x = if self.view.solo {
                        0.0
                    } else {
                        Bowling::lane_x(field, a.side)
                    };
                    (s, Vec2::new(x, -140.0 * k as f32), extra, total)
                })
            })
            .collect();
        // The shared cheer above leads; each bowler gets a cheer by colour
        // over their own lane (their strikes, spares and pins only alone).
        for (seat, at, extra, total) in lines {
            self.label(
                ctx,
                player_name(seat),
                52.0,
                player_light(seat),
                5.0,
                at + Vec2::new(0.0, 112.0),
                z::HUD,
            );
            self.label(
                ctx,
                &extra,
                40.0,
                cream(),
                4.0,
                at + Vec2::new(0.0, 58.0),
                z::HUD,
            );
            if !total.is_empty() {
                self.label(
                    ctx,
                    &total,
                    28.0,
                    muted(),
                    3.0,
                    at + Vec2::new(0.0, 14.0),
                    z::HUD,
                );
            }
        }
        // (What next is the Play Card's end band: KEEP PLAYING / GO BACK.)
    }

    // ---- per frame --------------------------------------------------------

    fn playing(&mut self, ctx: &mut Ctx) {
        let mut seed = self.seed;
        let mut changed = false;
        let mut finished = Vec::new();
        // Someone took a free seat: they join their lane's turns, from
        // frame 1.
        let here = Alley::here(ctx);
        // A seat taken or given up: that seat's aim starts afresh.
        if ctx.players_changed() {
            for s in (0..SEATS).filter(|&s| here[s] != self.here[s]) {
                self.alleys[s % LANES].fresh_aim(s);
            }
            self.regroup = true;
        }
        // On the other side from a lone lane: their lane opens (two lanes)
        // at once, unless someone is mid-swing (then as the ball goes).
        if self.view.solo {
            let new: Vec<usize> = (0..SEATS)
                .filter(|&s| here[s] && !self.alleys[s % LANES].bowling)
                .collect();
            if !new.is_empty() {
                if self.bowling().all(|a| !a.mid_delivery()) {
                    ctx.seats(op::SEATS_ROUND);
                    self.layout(ctx, lane::DUO);
                } else {
                    // The core's line between the halves would run down
                    // the one lane meanwhile: its marks are hidden (no new
                    // seats taken) for these few seconds.
                    if !self.opening.contains(&true) {
                        ctx.seats(op::SEATS_HIDDEN);
                    }
                    for s in new {
                        if std::mem::replace(&mut self.opening[s], true) {
                            continue;
                        }
                        ctx.log(&format!(
                            "bowling: P{s} waits for the swing to finish for a lane",
                            s = s + 1
                        ));
                        let at = Vec2::new(0.0, 160.0);
                        self.pops.say(
                            ctx,
                            &format!("Welcome, {}! Your lane opens in a moment", player_name(s)),
                            player_light(s),
                            50.0,
                            at,
                            2.6,
                        );
                    }
                }
            } else if self.opening.contains(&true) {
                // They left again before it opened: back as it was.
                self.opening = [false; SEATS];
                ctx.seats(op::SEATS_ROUND);
            }
        }
        self.regroup(ctx, &here);
        self.follow_bowlers(ctx);
        let mut joined = false;
        for a in self.alleys.iter_mut().filter(|a| a.bowling || !a.view.solo) {
            joined |= a.join(ctx, &mut self.pops, &here, &mut seed);
        }
        if joined {
            self.done_at = None;
        }
        for a in self.alleys.iter_mut().filter(|a| a.bowling) {
            let out = a.update(ctx, &mut self.pops, &mut seed);
            changed |= out.scored || out.finished;
            if out.finished {
                finished.push(a.side);
            }
        }
        self.seed = seed;
        // A lane that finishes first cheers the other one on.
        for side in finished {
            changed = true;
            let others: Vec<usize> = self
                .alleys
                .iter()
                .filter(|a| a.bowling && a.step != Step::Done)
                .map(|a| a.up())
                .collect();
            let at = self.alleys[side].pop_at();
            if let Some(&other) = others.first() {
                self.alleys[side]
                    .hint
                    .set(ctx, &format!("Cheer on {}!", player_name(other)));
                self.pops.say(ctx, "All done!", gold(), 90.0, at, 1.6);
            }
        }
        let _ = changed;
        self.here = here;
        self.dim_waiting(ctx);
        if self.done_at.is_none() && self.bowling().all(|a| a.step == Step::Done) {
            self.done_at = Some(self.clock);
        }
        if self
            .done_at
            .is_some_and(|at| self.clock - at > RESULTS_AFTER)
        {
            self.go(ctx, State::Results);
        }
    }
}

impl Bowling {
    /// Built once, off stage until the Play Card starts it.
    fn new(ctx: &mut Ctx, world: &World, max_insets: usize) -> Self {
        let art = LaneArt::new(ctx);
        let field = ctx.field();
        let frame_meshes = [INSET_SOLO, INSET_DUO[0]].map(|r| {
            ctx.mesh(
                &alley3d::inset_frame(Vec2::new(r[2] * field.x, r[3] * field.y)),
                false,
            )
        });
        let alleys = (0..LANES)
            .map(|side| Alley::new(ctx, side, &art, world, &frame_meshes))
            .collect();
        let mut game = Bowling {
            state: State::Title,
            clock: 0.0,
            frames: 3,
            view: lane::DUO,
            opening: [false; SEATS],
            regroup: false,
            resettle: 0.0,
            slide_to: 0.0,
            slide_frame: None,
            alleys,
            seed: 0x2545_f491,
            done_at: None,
            dimmed: [false; SEATS],
            here: [false; SEATS],
            screen: Vec::new(),
            bobs: Vec::new(),
            pops: Pops::default(),
            frame_meshes,
            placed: [None; SEATS],
            cam: cams::duo(),
            max_insets,
            cheering: [false; SEATS],
            push: 0.0,
        };
        game.go(ctx, State::Title);
        game
    }

    fn update(&mut self, ctx: &mut Ctx) {
        if self.state == State::Title {
            return;
        }
        self.clock += ctx.dt();
        // (Back to the card, KEEP PLAYING and GO BACK are the Play Card's.)
        for b in &self.bobs {
            b.update(ctx);
        }
        self.pops.update(ctx);
        match self.state {
            State::Title => {}
            State::Begin => {
                // Someone came or went since the lanes were laid: the lanes
                // for who's here now, this frame; then play.
                let laid: Vec<usize> = self.bowling().map(|a| a.side).collect();
                if ctx.players_changed() || sides(&Alley::here(ctx)) != laid {
                    ctx.log("bowling: players changed as the game began: the lanes again");
                    self.set_lanes(ctx);
                }
                self.go(ctx, State::Playing);
            }
            State::Playing => self.playing(ctx),
            State::Results => {}
        }
        if self.state == State::Title {
            return;
        }
        // In the count-in every lane in play shows its ball; in a game, only
        // the lanes being bowled. With one lane full screen, the other
        // isn't there at all.
        let between = self.state == State::Begin;
        let solo = self.view.solo;
        for a in &mut self.alleys {
            if solo && !a.bowling {
                // The lane next door: racked and quiet, no lines.
                a.headline.set(ctx, "");
                a.hint.set(ctx, "");
            }
            let show =
                a.bowling && (between || (self.state == State::Playing && a.step != Step::Done));
            a.draw(ctx, show);
        }
        self.stage(ctx);
    }

    /// The camera (one lane, or both), the pin close-ups, where messages
    /// pop up, and each bowler's avatar at their lane.
    fn stage(&mut self, ctx: &mut Ctx) {
        let lone = self
            .bowling()
            .next()
            .map(|a| a.side)
            .filter(|_| self.view.solo);
        // One lane: the camera eases down the lane towards the pins while the
        // ball rolls (so a child on the sofa sees the hit), and back as the
        // pins are swept.
        let progress = |a: &Alley| match (a.step, a.lane.ball) {
            (Step::Rolling, Some(b)) if a.settled_at.is_none() => {
                ((b.pos.y - 3.0) / 9.0).clamp(0.0, 1.0)
            }
            (Step::Rolling, _) => 1.0,
            _ => 0.0,
        };
        // Two lanes: one camera between them, so it only eases straight
        // forward (centred, never sideways), a third of the way at most,
        // following whichever ball is further along, and only while both
        // balls are away; slower both ways.
        let want = match lone {
            Some(side) => progress(&self.alleys[side]),
            // (Never while the other bowler is lining up a ball: the picture
            // mustn't move under someone's delivery.)
            None if self.alleys.iter().any(|a| a.bowling && a.step == Step::Aim) => 0.0,
            None => {
                self.alleys
                    .iter()
                    .filter(|a| a.bowling)
                    .map(|a| progress(a))
                    .fold(0.0, f32::max)
                    * DUO_PUSH
            }
        };
        let rate = match (lone.is_some(), want > self.push) {
            (true, true) => 1.6,
            (true, false) => 1.1,
            (false, true) => 0.9,
            (false, false) => 0.7,
        };
        self.push += (want - self.push) * (1.0 - (-rate * ctx.dt()).exp());
        self.cam = match lone {
            Some(side) => cams::pushed(side, self.push),
            None => cams::duo_pushed(self.push),
        };
        let field = ctx.field();
        let solo = self.view.solo;
        for a in &mut self.alleys {
            // Calls over their own lane's side, never over the pins or a
            // close-up: one lane, to the left of the masking unit (its
            // close-up is on the right); two lanes, under the close-ups in the
            // top corners.
            a.pop = if solo {
                Vec2::new(-500.0, 190.0)
            } else {
                Vec2::new(Bowling::lane_x(field, a.side), -70.0)
            };
        }
        // The cue beside the bowler (low, to their outside).
        let cam = self.cam;
        for a in &mut self.alleys {
            let up = a.up();
            let active = a.bowling && a.step == Step::Aim && ctx.player(up).is_some();
            let feet = a.stand_at(up);
            let outside = if solo || a.side == 0 { -1.0 } else { 1.0 };
            let beside = cam.project(feet + Vec3::new(outside * 0.75, 1.15, 0.0), field);
            if let Some(p) = beside.filter(|_| active) {
                let x = p.x.clamp(-field.x * 0.5 + 220.0, field.x * 0.5 - 220.0);
                ctx.set_transform(a.hint.0, Tf::at(x, p.y.clamp(-380.0, 120.0), z::HUD));
            } else {
                let x = Alley::panel_x(ctx, a.view, a.side);
                ctx.set_transform(a.hint.0, Tf::at(x, PANEL_Y - 70.0, z::HUD));
            }
        }
        // The close-ups (each one another view of the scene: as many as
        // the quality tier allows, the first up first).
        let mut insets: Vec<(usize, [f32; 4])> = Vec::new();
        for a in &self.alleys {
            if a.cam.is_some() && a.bowling && insets.len() < self.max_insets {
                let rect = if self.view.solo {
                    INSET_SOLO
                } else {
                    INSET_DUO[a.side]
                };
                insets.push((a.side, rect));
            }
        }
        let can_split = ctx.split3d_available();
        if insets.is_empty() || !can_split {
            ctx.camera3d(&self.cam);
        } else {
            ctx.camera3d_view(0, &self.cam, [0.0, 0.0, 1.0, 1.0]);
            for k in 0..2 {
                match insets.get(k) {
                    Some(&(side, rect)) => ctx.camera3d_view(1 + k as u8, &cams::pins(side), rect),
                    None => ctx.camera3d_view(1 + k as u8, &cams::pins(0), [0.0; 4]),
                }
            }
        }
        for a in &mut self.alleys {
            let shown = insets
                .iter()
                .find(|(s, _)| *s == a.side)
                .filter(|_| can_split);
            match shown {
                Some(&(_, r)) => {
                    let centre = Vec2::new(
                        (r[0] + r[2] * 0.5 - 0.5) * field.x,
                        (0.5 - r[1] - r[3] * 0.5) * field.y,
                    );
                    ctx.set_mesh(
                        a.cam_frame,
                        self.frame_meshes[if self.view.solo { 0 } else { 1 }],
                    );
                    ctx.set_transform(a.cam_frame, Tf::at_v(centre, z::HUD - 1.0));
                    ctx.set_visible(a.cam_frame, true);
                    ctx.set_transform(
                        a.cam_label.0,
                        Tf::at(0.0, -r[3] * field.y * 0.5 - 30.0, 0.5),
                    );
                    let line = format!("{}'s ball", player_name(a.up()));
                    a.cam_label.set(ctx, &line);
                }
                None => ctx.set_visible(a.cam_frame, false),
            }
        }
        // Each bowler at their lane: the one up at the foul line where their
        // ball starts, a partner waiting back on the approach.
        for s in 0..SEATS {
            let a = &self.alleys[s % LANES];
            let at = (ctx.player(s).is_some() && a.bowling).then(|| a.stand_at(s));
            if let Some(p) = at {
                if self.placed[s].is_none_or(|q| q.distance(p) > 0.004) {
                    ctx.avatar3d_place(s, p, Quat::IDENTITY, 1.0, 0.0);
                    self.placed[s] = Some(p);
                }
            }
        }
    }
}

// ---- the pack ------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pick {
    Bowling,
    Pong,
    Hoops,
    Golf,
}

/// A game's length, asked on the Play Card only after that game: its own
/// step (its key and question), its options (id, label), the one a first
/// visit opens on, and the start option that presets it (`DAD_GAME_ARGS`).
struct Length {
    key: &'static str,
    question: &'static str,
    options: &'static [(&'static str, &'static str)],
    default: &'static str,
    arg: &'static str,
}

/// One of the pack's games: a card on the "Which game?" step (its key art
/// from assets/cards), and its length step.
struct PackGame {
    id: &'static str,
    pick: Pick,
    label: &'static str,
    blurb: &'static str,
    how: &'static str,
    image: &'static str,
    length: Length,
}

/// The pack's games, in the order their cards show: four, so the card shows
/// them as its carousel (the card's rule: three or more).
const GAMES: [PackGame; 4] = [
    PackGame {
        id: "bowling",
        pick: Pick::Bowling,
        label: "BOWLING",
        blurb: "1 or 2 bowlers, a lane each",
        how: "Swing the ball and let it go!",
        image: "cards/bowling.jpg",
        length: Length {
            key: "frames",
            question: "How many frames?",
            options: &[("3", "3 FRAMES"), ("10", "10 FRAMES")],
            default: "3",
            arg: "frames",
        },
    },
    PackGame {
        id: "pingpong",
        pick: Pick::Pong,
        label: "TABLE TENNIS",
        blurb: "Keep a rally going together",
        how: "Swing to hit the ball back!",
        image: "cards/table_tennis.jpg",
        length: Length {
            key: "rallies",
            question: "How many rallies?",
            options: &[("5", "5 RALLIES"), ("11", "11 RALLIES")],
            default: "5",
            arg: "to",
        },
    },
    PackGame {
        id: "hoops",
        pick: Pick::Hoops,
        label: "HOOPS",
        blurb: "Shoot baskets together",
        how: "Both hands up, then push the ball up!",
        image: "cards/hoops.jpg",
        length: Length {
            key: "minutes",
            question: "How long?",
            options: &[("2", "2 MINUTES"), ("3", "3 MINUTES")],
            default: "2",
            arg: "minutes",
        },
    },
    PackGame {
        id: "minigolf",
        pick: Pick::Golf,
        label: "MINI GOLF",
        blurb: "1 or 2 golfers, a fairway each",
        how: "Hands together, swing to putt!",
        image: "cards/mini_golf.jpg",
        length: Length {
            key: "holes",
            question: "How many holes?",
            options: &[("3", "3 HOLES"), ("6", "6 HOLES")],
            default: "3",
            arg: "holes",
        },
    },
];

/// The start options' presets (`DAD_GAME_ARGS="game=bowling|pingpong
/// frames=3|10 to=5|11 night=1"`): the game, each game's length, the
/// lights.
struct Presets {
    game: &'static str,
    lengths: [&'static str; GAMES.len()],
    night: bool,
}

impl Presets {
    fn from_args(ctx: &Ctx) -> Presets {
        let game = match ctx.arg("game") {
            Some("pingpong") | Some("pong") | Some("tabletennis") => "pingpong",
            Some("golf") | Some("mini_golf") | Some("minigolf") => "minigolf",
            Some("basketball") | Some("hoops") => "hoops",
            Some(id) => GAMES
                .iter()
                .find(|g| g.id == id)
                .map_or(GAMES[0].id, |g| g.id),
            None => GAMES[0].id,
        };
        let lengths = core::array::from_fn(|k| {
            let l = &GAMES[k].length;
            ctx.arg(l.arg)
                .and_then(|a| l.options.iter().find(|o| o.0 == a))
                .map_or(l.default, |o| o.0)
        });
        Presets {
            game,
            lengths,
            night: ctx.arg("night") == Some("1"),
        }
    }
}

impl Default for Presets {
    fn default() -> Presets {
        Presets {
            game: GAMES[0].id,
            lengths: core::array::from_fn(|k| GAMES[k].length.default),
            night: false,
        }
    }
}

/// The Play Card: which game (one card each), then that game's length
/// (a step only after its game); the lights are the grown-ups' setting,
/// not a child's choice.
fn play_card(p: &Presets) -> PlayCard {
    let mut which = CardStep::group("game", "Which game?");
    for g in &GAMES {
        which = which.option(
            Opt::new(g.id, g.label)
                .blurb(g.blurb)
                .how(g.how)
                .image(g.image),
        );
    }
    let mut card = PlayCard::new("Classic games in the lounge!")
        .title(&[("LEISURE", gold()), ("LOUNGE", cream())])
        .start_line("Let's play!", "Let's play together!")
        .step(which.default_id(p.game));
    for (g, &length) in GAMES.iter().zip(&p.lengths) {
        let id = g.id;
        let mut step =
            CardStep::group(g.length.key, g.length.question).when(move |a| a.is("game", id));
        for &(value, label) in g.length.options {
            step = step.option(Opt::new(value, label));
        }
        card = card.step(step.default_id(length));
    }
    card.setting(
        Setting::new("lights", "LIGHTS")
            .option(Opt::new("on", "LIGHTS ON"))
            .option(Opt::new("glow", "GLOW NIGHT"))
            .default(p.night as usize),
    )
}

/// The players in both games: the Cartoon avatar, solid (the 2D game's
/// see-through figures hid the pins), its player-colour rim and outline,
/// lit like the room, with its ground shadow.
const AVATAR: Avatar3d = Avatar3d {
    style: op::AV3_PLAIN,
    view: op::AV3_BEHIND,
    alpha: 1.0,
    rim: 0.7,
    outline: 0.012,
    variant: 255,
    flags: op::AV3F_SHADOW | op::AV3F_CONTACT | op::AV3F_REALISTIC,
};

/// Leisure Lounge: the Play Card over the alley, and whichever game is on.
struct Room {
    card: PlayCard,
    bowling: Bowling,
    pong: pong::Pong,
    hoops: hoops::Hoops,
    golf: golf::Golf,
    playing: Option<Pick>,
    clock: f32,
    /// The lounge in 3D (both rooms), and the quality governor.
    world: World,
    quality: Governor,
    /// The lounge's music (one loop, card and games).
    _music: Option<dadtainment_sdk::Music>,
    /// This round's end band has been asked for.
    ended: bool,
}

impl Room {
    /// Behind the card: the alley, the slow camera, the players drawn the
    /// core's way.
    fn backdrop(&mut self, ctx: &mut Ctx) {
        self.playing = None;
        self.clock = 0.0;
        ctx.avatar3d_off(None);
        self.world.go(ctx, Place::Alley);
        ctx.camera3d(&cams::menu(0.0));
        // Everyone seated is back in play (table tennis had only Red and
        // Blue).
        ctx.seat_limit(0);
        ctx.avatar_fade(false);
        ctx.avatar_view(false);
    }

    /// The grown-ups' lights: lights on (the retro lounge), or Glow Night (the same
    /// rooms with the lights down).
    fn lights(&mut self, ctx: &mut Ctx) {
        let night = self.card.setting_value("lights") == Some("glow");
        if night != self.world.night {
            let tier = *self.quality.tier();
            self.world.set_night(ctx, night, &tier);
            ctx.log(&format!(
                "game-room: {}",
                if night { "glow night" } else { "lights on" }
            ));
        }
    }

    /// The card's answers, after the core's count-in: play.
    fn start(&mut self, ctx: &mut Ctx) {
        let g = self
            .card
            .answer("game")
            .and_then(|id| GAMES.iter().find(|g| g.id == id))
            .unwrap_or(&GAMES[0]);
        let length = self
            .card
            .answer(g.length.key)
            .unwrap_or(g.length.default)
            .parse::<u32>()
            .unwrap_or(3);
        self.lights(ctx);
        self.ended = false;
        self.playing = Some(g.pick);
        ctx.log(&format!("game-room: {} to {length}", g.id));
        // The players as the Cartoon avatar, solid, seen from behind. (At
        // night their finish glows: dark body, neon edge.)
        let look = if self.world.night {
            Avatar3d {
                flags: op::AV3F_SHADOW | op::AV3F_CONTACT | op::AV3F_NEON,
                ..AVATAR
            }
        } else {
            AVATAR
        };
        ctx.avatar3d(None, &look);
        match g.pick {
            Pick::Bowling => {
                self.world.go(ctx, Place::Alley);
                self.bowling.start(ctx, length as usize)
            }
            Pick::Pong => {
                self.world.go(ctx, Place::Table);
                self.pong.start(ctx, length)
            }
            Pick::Hoops => self.hoops.start(ctx, &mut self.world, length),
            Pick::Golf => self.golf.start(ctx, &mut self.world, length as usize),
        }
    }

    /// Back on the card: the game off stage.
    fn park(&mut self, ctx: &mut Ctx) {
        self.bowling.park(ctx);
        self.pong.park(ctx);
        self.hoops.park(ctx);
        self.golf.park(ctx);
        self.backdrop(ctx);
    }
}

impl Game for Room {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let quality = Governor::new(ctx.phone(), ctx.arg("quality").and_then(|q| q.parse().ok()));
        let mut world = World::new(ctx, quality.tier());
        ctx.log(&format!("game-room: quality {}", quality.tier().name));
        let bowling = Bowling::new(ctx, &world, quality.tier().insets);
        let pong = pong::Pong::new(ctx, &world);
        let hoops = hoops::Hoops::new(ctx, &mut world);
        let golf = golf::Golf::new(ctx, &mut world);
        let card = play_card(&Presets::from_args(ctx));
        let mut room = Room {
            card,
            bowling,
            pong,
            hoops,
            golf,
            playing: None,
            clock: 0.0,
            world,
            quality,
            _music: None,
            ended: false,
        };
        // A warm 60s lounge loop under everything, kept low.
        room._music = Some(ctx.music("music.ogg", 0.22, true));
        room.backdrop(ctx);
        // The card opens on the answers kept for this session (else the
        // start options, else the defaults); the lights as kept.
        room.card.open(ctx);
        room.lights(ctx);
        room
    }

    fn update(&mut self, ctx: &mut Ctx) {
        self.clock += ctx.dt();
        // The governor: sustained load or a warm phone steps the tier down;
        // table tennis for two draws the room twice (a lower cap).
        let split = (self.playing == Some(Pick::Pong) && self.pong.split())
            || (self.playing == Some(Pick::Golf) && self.golf.split());
        if self
            .quality
            .frame(ctx.dt(), ctx.frame_load(), ctx.thermal_level())
            || (split && self.quality.split())
        {
            let t = *self.quality.tier();
            self.world.apply_tier(ctx, &t);
            self.bowling.max_insets = t.insets;
            ctx.log(&format!("game-room: quality -> {}", t.name));
        }
        // The Play Card: the start after the core's count-in, KEEP PLAYING
        // (the same game again), back to the card, the lights.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => self.start(ctx),
            Some(CardEvent::Replaying) => {
                self.bowling.put_away(ctx);
                self.pong.put_away(ctx);
                self.hoops.put_away(ctx);
                self.golf.put_away(ctx);
            }
            Some(CardEvent::ToCard) => self.park(ctx),
            Some(CardEvent::Setting(key)) if key == "lights" => self.lights(ctx),
            _ => {}
        }
        let finished = match self.playing {
            None => {
                ctx.camera3d(&cams::menu(self.clock));
                None
            }
            Some(Pick::Bowling) => {
                self.bowling.update(ctx);
                self.bowling.finished_for()
            }
            Some(Pick::Pong) => {
                self.pong.update(ctx);
                self.pong.finished_for()
            }
            Some(Pick::Hoops) => {
                self.hoops.update(ctx);
                self.hoops.finished_for()
            }
            Some(Pick::Golf) => {
                self.golf.update(ctx, &mut self.world);
                self.golf.finished_for()
            }
        };
        // The one end choice, once the cheer has had its moment: the core's
        // band (KEEP PLAYING: the same game again; GO BACK: home).
        if !self.ended && finished.is_some_and(|t| t > END_BAND_AFTER) {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }
}

export_game!(Room);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Noise, frame, person};
    use dadtainment_sdk::protocol::LANDMARKS;

    const DT: f32 = 1.0 / 30.0;

    /// Who's seated, each standing on their side (even seats left, odd
    /// right; only Red and Blue, seats 0 and 1, are used now) on a noisy
    /// phone camera.
    fn seated(on: [bool; 4], n: &mut Noise) -> [Option<[[f32; 3]; LANDMARKS]>; 4] {
        core::array::from_fn(|s| {
            on[s].then(|| {
                person(
                    if s % 2 == 0 { -480.0 } else { 480.0 } + (s / 2) as f32 * 120.0,
                    0.0,
                    [None, None],
                    Some(n),
                )
            })
        })
    }

    /// 2026-11-09: a game started with one player didn't switch to two
    /// until something in play happened to update it. Each seat taken or given up lays the lanes
    /// out in that same frame: as the game begins (the count-in is the
    /// core's, on the Play Card), and mid-game between swings (one or two
    /// bowlers: the game is for two at most).
    #[test]
    fn the_lanes_are_laid_out_the_frame_someone_joins_or_leaves() {
        let mut ctx = Ctx::new();
        let mut n = Noise(1);
        let mut t = 0.0;
        let mut step = |b: &mut Bowling, ctx: &mut Ctx, on: [bool; 4], changed: bool| {
            t += DT;
            frame(ctx, t, DT, seated(on, &mut n), changed);
            b.update(ctx);
        };
        let red = [true, false, false, false];
        frame(&mut ctx, 0.0, DT, [None; 4], false);
        let world = World::new(&mut ctx, &quality::TIERS[0]);
        let mut b = Bowling::new(&mut ctx, &world, 1);
        frame(&mut ctx, 0.0, DT, seated(red, &mut Noise(2)), false);
        b.start(&mut ctx, 3);
        assert!(b.view.solo, "Red alone: one lane");
        // Blue sits down as the game begins: two lanes at once, and play
        // starts that frame (no count-in of the game's own); and gets up.
        step(&mut b, &mut ctx, [true, true, false, false], true);
        assert!(
            !b.view.solo && b.alleys[1].bowling,
            "Blue as the game began"
        );
        assert_eq!(b.state, State::Playing);
        step(&mut b, &mut ctx, red, true);
        assert!(b.view.solo && !b.alleys[1].bowling, "Blue gone at once");
        assert_eq!(b.alleys[0].step, Step::Aim);
        // Mid-game, Red's ball waiting at the line: Blue's lane opens the
        // frame they sit down.
        step(&mut b, &mut ctx, [true, true, false, false], true);
        assert!(
            !b.view.solo && b.alleys[1].bowling && b.alleys[1].step == Step::Aim,
            "Blue mid-game"
        );
        // Blue leaves for good (the core gives their seat up): Red's lane
        // alone, full screen, that frame.
        step(&mut b, &mut ctx, red, true);
        assert!(b.view.solo && !b.alleys[1].bowling, "the right side gone");
        assert_eq!(b.alleys[0].bowlers(), vec![0]);
        // A moment out of view (no seat change) changes nothing.
        step(&mut b, &mut ctx, [false; 4], false);
        assert!(b.view.solo && b.alleys[0].bowling);
    }

    #[test]
    fn the_pack_is_leisure_lounge_for_two_at_most() {
        let manifest = include_str!("../manifest.json");
        assert!(
            manifest.contains("\"title\": \"Leisure Lounge\""),
            "{manifest}"
        );
        assert!(manifest.contains("\"id\": \"game-room\""), "{manifest}");
        assert!(manifest.contains("\"max_players\": 2"), "{manifest}");
    }

    /// Strikes and spares in words: never a "0", and None with neither.
    #[test]
    fn the_strike_and_spare_tally_reads_well() {
        assert_eq!(tally(0, 0), None);
        assert_eq!(tally(1, 0).as_deref(), Some("1 strike"));
        assert_eq!(tally(0, 2).as_deref(), Some("2 spares"));
        assert_eq!(tally(3, 1).as_deref(), Some("3 strikes and 1 spare"));
    }

    /// The Play Card: "Which game?" (a card each, from `GAMES`), then that
    /// game's own length (a step only after its game).
    #[test]
    fn the_card_asks_the_game_then_its_length() {
        use dadtainment_sdk::playcard::StepKind;
        let card = play_card(&Presets::default());
        let steps = &card.rail().steps;
        assert_eq!(steps.len(), 1 + GAMES.len());
        assert!(steps.iter().all(|s| s.kind == StepKind::Group));
        // The games: one card each, four (the card's carousel), bowling
        // first.
        let ids: Vec<&str> = steps[0].options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["bowling", "pingpong", "hoops", "minigolf"]);
        let labels0: Vec<String> = steps[0].options.iter().map(|o| o.label.clone()).collect();
        assert_eq!(labels0, ["BOWLING", "TABLE TENNIS", "HOOPS", "MINI GOLF"]);
        assert!((2..=8).contains(&steps[0].options.len()));
        assert_eq!(card.answer("game"), Some("bowling"));
        // Each length has two options; the first visit opens on the short
        // game for both (the gentlest: 3 frames, 5 rallies).
        let labels = |i: usize| {
            steps[i]
                .options
                .iter()
                .map(|o| o.label.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(1), ["3 FRAMES", "10 FRAMES"]);
        assert_eq!(labels(2), ["5 RALLIES", "11 RALLIES"]);
        assert_eq!(
            (card.answer("frames"), card.answer("rallies")),
            (Some("3"), Some("5"))
        );
        // Bowling asks frames only; table tennis rallies only.
        assert_eq!(card.rail().live_steps(), [0, 1]);
        let pong = play_card(&Presets {
            game: "pingpong",
            ..Presets::default()
        });
        assert_eq!(pong.rail().live_steps(), [0, 2]);
        assert_eq!(pong.answer("game"), Some("pingpong"));
        // Hoops: 2 or 3 minutes; mini golf: 3 or 6 holes, the shorter
        // first.
        assert_eq!(labels(3), ["2 MINUTES", "3 MINUTES"]);
        assert_eq!(labels(4), ["3 HOLES", "6 HOLES"]);
        assert_eq!(
            (card.answer("minutes"), card.answer("holes")),
            (Some("2"), Some("3"))
        );
        let hoops = play_card(&Presets {
            game: "hoops",
            ..Presets::default()
        });
        assert_eq!(hoops.rail().live_steps(), [0, 3]);
        let golf = play_card(&Presets {
            game: "minigolf",
            ..Presets::default()
        });
        assert_eq!(golf.rail().live_steps(), [0, 4]);
    }

    #[test]
    fn every_game_card_has_its_picture_and_a_length() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for g in &GAMES {
            assert!(dir.join(g.image).exists(), "{}", g.image);
            assert!(g.length.options.len() >= 2, "{}", g.id);
            assert!(
                g.length.options.iter().any(|o| o.0 == g.length.default),
                "{}",
                g.id
            );
        }
    }

    /// The lights are the grown-ups' setting, not a step: lights on
    /// unless the start options ask for Glow Night.
    #[test]
    fn the_lights_are_a_grown_ups_setting() {
        assert_eq!(
            play_card(&Presets::default()).setting_value("lights"),
            Some("on")
        );
        assert_eq!(
            play_card(&Presets {
                night: true,
                ..Presets::default()
            })
            .setting_value("lights"),
            Some("glow")
        );
    }
}
