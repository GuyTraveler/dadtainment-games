//! Holiday Cheer: four wintry mini-games in a snowy village at dusk, for
//! one or two players (docs/HOLIDAY-CHEER.md).
//!
//! - **Snowball Fight** (fight.rs): forts across the square; throw, turn to
//!   aim, squat to duck, scoop for snowballs. Alone against Flurry the
//!   penguin (who adapts), two on a split screen.
//! - **Sledding** (sled.rs): down the hill through the forest into the
//!   village; turn to steer, crouch for speed, stars and presents.
//! - **Tree Trimming** (decor.rs): decorate the big tree together; both
//!   arms up for the star.
//! - **Snowman Builders** (snowman.rs): roll, stack, dress, and wake them.
//!
//! Screens: the Play Card (the SDK's shared setup, docs/SETUP.md in
//! DadTainment: one step, the game, a carousel of four where the middle card
//! is the choice; a raised hand starts, and the core's count-in shows the
//! game's start line) -> Play -> End (the celebration, then the core's end
//! band: KEEP PLAYING plays the same game again, GO BACK goes home). The
//! core's back choice goes from a game to the card.
//!
//! Positive only, players by colour, solo full screen, two each centred in
//! their own half; split screen only for the fight (versus) and for sleds
//! that drift apart.
//!
//! Start options (DAD_GAME_ARGS): `game=fight|sled|tree|snowman` (the
//! card's first answer, before one is remembered), `quality=0..3`,
//! `stats=1`, `apart=<m>` (sled bots ride apart: the split), `at=<m>` (the
//! sled starts that far down), `stage=1..3` (the tree starts with that many
//! stages hung), `step=<n>` (the snowmen start at that step), `round=<s>` (a
//! shorter snowball round), `card=1` (key art: no words, no Play Card).

mod art;
mod body;
mod budget;
mod common;
mod decor;
mod fight;
mod mesh;
mod quality;
mod shaders;
mod sled;
mod snowman;
mod world;

use dadtainment_sdk::gestures::Gesture;
use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Card, Quat, Scene3d, Vec3};
use dadtainment_sdk::ui::{Bob, CardEvent, Opt, PlayCard, Step, cream, gold, muted, z};
use dadtainment_sdk::{Color, Ctx, Game, Music, Node, Shape, Tf, Vec2, Voice, export_game};

use body::{Moves, Reader};
use common::{Cams, Line, Out, Talk, Weight, cam};
use quality::Governor;
use world::World;

const MAX_PLAYERS: usize = 2;
/// The Play Card's game cards (the art's shape).
const CARD: Vec2 = Vec2::new(470.0, 264.0);
/// The celebration alone this long, then the core's end band over it.
const END_INPUT_DELAY: f32 = 2.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mini {
    Fight,
    Sled,
    Tree,
    Snowman,
}

impl Mini {
    pub const ALL: [Mini; 4] = [Mini::Fight, Mini::Sled, Mini::Tree, Mini::Snowman];
    pub fn index(self) -> usize {
        Mini::ALL.iter().position(|m| *m == self).unwrap()
    }
    pub fn id(self) -> &'static str {
        match self {
            Mini::Fight => "fight",
            Mini::Sled => "sled",
            Mini::Tree => "tree",
            Mini::Snowman => "snowman",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Mini::Fight => "Snowball Fight",
            Mini::Sled => "Sledding",
            Mini::Tree => "Tree Trimming",
            Mini::Snowman => "Snowman Builders",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Mini::Fight => "Throw, duck and scoop!",
            Mini::Sled => "Turn to steer, crouch for speed",
            Mini::Tree => "Decorate the big tree together",
            Mini::Snowman => "Roll, stack and dress a snowman",
        }
    }
    /// The line the guide says as it starts.
    pub fn intro(self) -> &'static str {
        match self {
            Mini::Fight => "Throw snowballs! Turn to aim, and squat to duck!",
            Mini::Sled => "Turn your body to steer. Crouch down to go faster!",
            Mini::Tree => {
                "Let's decorate the tree! Hold your hand over the box to pick something up."
            }
            Mini::Snowman => "Let's build a snowman! Move your hands to roll the snow.",
        }
    }
    fn from_arg(s: &str) -> Option<Mini> {
        match s {
            "fight" | "snowball" | "snowballs" | "0" => Some(Mini::Fight),
            "sled" | "sledding" | "1" => Some(Mini::Sled),
            "tree" | "decorate" | "2" => Some(Mini::Tree),
            "snowman" | "snowmen" | "3" => Some(Mini::Snowman),
            _ => None,
        }
    }
    /// The core's count-in shows this while the game is the pick (alone,
    /// two). The fight with two is a friendly match, so no "together".
    pub fn start_line(self) -> (&'static str, &'static str) {
        match self {
            Mini::Fight => ("Snowball Fight!", "Snowball Fight!"),
            Mini::Sled => ("Sledding!", "Sledding together!"),
            Mini::Tree => ("Tree Trimming!", "Tree Trimming together!"),
            Mini::Snowman => ("Snowman Builders!", "Snowman Builders together!"),
        }
    }
    fn listen(self) -> &'static [Gesture] {
        match self {
            Mini::Fight => &[Gesture::Throw, Gesture::Scoop, Gesture::Squat],
            Mini::Sled => &[Gesture::Squat],
            Mini::Tree => &[Gesture::ArmsUp],
            Mini::Snowman => &[
                Gesture::Stir,
                Gesture::Scrub,
                Gesture::Towel,
                Gesture::Stroke,
                Gesture::Scoop,
                Gesture::Hug,
                Gesture::ArmsWide,
                Gesture::ArmsUp,
            ],
        }
    }
    fn fast_music(self) -> bool {
        matches!(self, Mini::Fight | Mini::Sled)
    }
}

/// Every fixed line the guide speaks (say-lines.txt lists them all, for
/// the pre-rendered voice): (text, the bright voice).
pub fn spoken() -> Vec<(&'static str, bool)> {
    let mut v: Vec<(&'static str, bool)> = Vec::new();
    for m in Mini::ALL {
        v.push((m.intro(), false));
    }
    v.push(("Scoop up some snow to make snowballs!", false));
    for s in decor::STAGE_WORDS.iter().chain(decor::STAGE_DONE.iter()) {
        v.push((s, false));
    }
    v.push((decor::STAR_ASK, false));
    for s in snowman::Step::ALL {
        v.push((s.prompt(), false));
    }
    for s in [
        "Great throw!",
        "What a dodge!",
        "Ha ha, a snow hat!",
        "A present!",
        "Hooray! The tree is lit!",
        "Hooray! They're alive!",
        "Snow champions!",
        "What a ride!",
        "What a beautiful tree!",
        "Hello, snowmen!",
    ] {
        v.push((s, true));
    }
    v.sort();
    v.dedup();
    v
}

/// The Play Card: one step, the game (a carousel of four; the middle card
/// is the choice, a raised hand starts). No level (co-op, nothing
/// time-critical) and no grown-ups' setting. The players show as their own
/// figures in the village behind the card, so no ghosts.
fn play_card(mini: Mini) -> PlayCard {
    let mut games = Step::group("game", "Which game?");
    for m in Mini::ALL {
        let (solo, two) = m.start_line();
        games = games.option(
            Opt::new(m.id(), m.name())
                .blurb(m.blurb())
                .image(&format!("cards/{}.jpg", m.id()))
                .start_line(solo, two),
        );
    }
    PlayCard::new("Four snowy games in the village!")
        .title(&[("HOLIDAY", gold()), ("CHEER", Color::srgb(0.95, 0.4, 0.38))])
        .start_line(
            "Let's play in the snow!",
            "Let's play in the snow together!",
        )
        .card_size(CARD)
        .ghosts(false)
        .step(games.default_id(mini.id()))
}

enum Screen {
    NoEngine,
    /// Behind the Play Card.
    Title {
        since: f32,
    },
    Play,
    End {
        since: f32,
    },
}

struct Holiday {
    screen: Screen,
    mini: Mini,
    world: Option<World>,
    fight: Option<fight::Stage>,
    sled: Option<sled::Stage>,
    decor: Option<decor::Stage>,
    snow: Option<snowman::Stage>,
    readers: [Reader; 4],
    present: [bool; 4],
    slots: Vec<usize>,
    quality: Governor,
    /// The setup (the SDK's shared Play Card).
    card: PlayCard,
    /// The core's end band has been asked for this round.
    ended: bool,
    nodes: Vec<Node>,
    bobs: Vec<Bob>,
    music: Option<(Music, bool)>,
    /// The voice, sparing (common.rs Talk).
    talk: Talk,
    clock: f32,
    rounds: u32,
    last_cams: Option<Cams>,
    split_on: bool,
    stats_at: f32,
    /// Key art (`card=1`): no words, no Play Card.
    keyart: bool,
}

impl Holiday {
    fn seated(ctx: &Ctx) -> Vec<usize> {
        let mut v: Vec<usize> = ctx.players().map(|b| b.slot).filter(|&s| s < 4).collect();
        v.sort_unstable();
        v.truncate(MAX_PLAYERS);
        v
    }

    /// The start or the finish: said now (after a breath if a line just
    /// played).
    fn say(&mut self, ctx: &mut Ctx, text: &str, bright: bool) {
        self.voice(
            ctx,
            Some(Line {
                text: text.to_string(),
                bright,
                weight: Weight::Must,
            }),
        );
    }

    /// Offers a line to the voice (None: lets a waiting one through).
    fn voice(&mut self, ctx: &mut Ctx, line: Option<Line>) {
        if self.keyart {
            return;
        }
        if let Some(l) = self.talk.offer(self.clock, line) {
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

    fn label(
        &mut self,
        ctx: &mut Ctx,
        text: &str,
        size: f32,
        color: Color,
        pos: Vec2,
        layer: f32,
    ) -> Node {
        let n = ctx.spawn_text(
            if self.keyart { "" } else { text },
            size,
            color,
            size * 0.09,
            None,
            Tf::at(pos.x, pos.y, layer),
        );
        self.nodes.push(n);
        n
    }

    fn clear_words(&mut self, ctx: &mut Ctx) {
        for n in self.nodes.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
    }

    fn avatars(&self, ctx: &mut Ctx) {
        let alpha = match (&self.screen, self.mini) {
            (Screen::Title { .. }, _) => 1.0,
            (_, Mini::Tree) => 0.62,
            (_, Mini::Snowman) => 0.72,
            _ => 1.0,
        };
        ctx.player_card(
            None,
            &Card {
                mode: op::CARD_OFF,
                ..Card::default()
            },
        );
        // On the sled: seated, legs forward, hands on its sides.
        let sitting = self.mini == Mini::Sled && !matches!(self.screen, Screen::Title { .. });
        let pose = if sitting {
            op::AV3F_SIT | op::AV3F_SIT_HOLD
        } else {
            op::AV3F_CONTACT
        };
        ctx.avatar3d(
            None,
            &Avatar3d {
                style: op::AV3_PLAIN,
                view: op::AV3_BEHIND,
                alpha,
                rim: 0.45,
                outline: 0.004,
                variant: 255,
                flags: op::AV3F_SHADOW | pose | op::AV3F_REALISTIC,
            },
        );
    }

    fn music(&mut self, ctx: &mut Ctx, fast: bool) {
        if self.music.is_some_and(|m| m.1 == fast) {
            return;
        }
        if let Some((m, _)) = self.music.take() {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        let m = ctx.music(
            if fast { "music_fast.ogg" } else { "music.ogg" },
            0.42,
            true,
        );
        self.music = Some((m, fast));
    }

    fn apply_quality(&mut self, ctx: &mut Ctx) {
        let t = *self.quality.tier();
        ctx.scene3d(&Scene3d {
            msaa: t.msaa,
            render_scale: t.render_scale,
            sharpen: 0.4,
            clear: Color::srgb(0.05, 0.05, 0.12),
        });
        if let Some(w) = self.world.as_mut() {
            w.set_tier(ctx, t);
        }
        if let Some(s) = self.sled.as_mut() {
            s.set_forest(t.forest);
        }
        ctx.log(&format!("holiday-cheer: quality {}", t.name));
    }

    /// Hides every mini-game's props (the title and between games).
    fn hide_all(&mut self, ctx: &mut Ctx) {
        let w = self.world.as_mut().unwrap();
        if let Some(s) = self.fight.as_mut() {
            s.show(ctx, false);
        }
        if let Some(s) = self.sled.as_mut() {
            s.show(ctx, w, false);
        }
        if let Some(s) = self.decor.as_mut() {
            s.leave(ctx, w);
        }
        if let Some(s) = self.snow.as_mut() {
            s.show(ctx, false);
        }
        w.warmth = 0.0;
        w.tree.pulse = 0.0;
        w.puffs.clear(ctx);
        w.sparks.clear(ctx);
    }

    // ---- screens ------------------------------------------------------------

    /// Behind the Play Card (it draws the title, the goal and the games,
    /// and runs the seats, the ready check and the count-in): the village,
    /// the players in it.
    fn enter_title(&mut self, ctx: &mut Ctx) {
        self.clear_words(ctx);
        self.hide_all(ctx);
        self.screen = Screen::Title { since: 0.0 };
        self.ended = false;
        if let Some(m) = self.card.answer("game").and_then(Mini::from_arg) {
            self.mini = m;
        }
        self.avatars(ctx);
        self.music(ctx, false);
    }

    /// The card turned to another game (no preview beyond the pick itself).
    fn preview(&mut self, ctx: &mut Ctx) {
        if let Some(m) = self
            .card
            .answer("game")
            .and_then(Mini::from_arg)
            .filter(|&m| m != self.mini)
        {
            self.mini = m;
            ctx.sound("core:join", 0.4);
        }
    }

    fn title_scene(&mut self, ctx: &mut Ctx, since: f32) {
        // A slow drift round the square, the lit tree beyond the players.
        let t = since;
        let pos = Vec3::new(
            4.5 * (t * 0.07).sin(),
            2.4 + 0.3 * (t * 0.11).sin(),
            6.5 + 1.2 * (t * 0.05).cos(),
        );
        let c = cam(pos, Vec3::new(0.0, 3.2, world::TREE_AT.z), 54.0);
        ctx.camera3d(&c);
        self.last_cams = Some(Cams::One(c));
        let slots = Self::seated(ctx);
        let n = slots.len().max(1) as f32;
        for (k, &slot) in slots.iter().enumerate() {
            let x = (k as f32 - (n - 1.0) * 0.5) * 1.6;
            ctx.avatar3d_place(slot, Vec3::new(x, 0.0, 1.5), Quat::IDENTITY, 1.0, 1.2);
        }
        if let Some(w) = self.world.as_mut() {
            w.stage_lamps(ctx, &[Vec3::new(-3.0, 3.4, 0.0), Vec3::new(3.0, 3.4, -6.0)]);
        }
    }

    /// The card's start (after the core's count-in, which showed the
    /// game's line): play, at once.
    fn begin(&mut self, ctx: &mut Ctx) {
        if let Some(m) = self.card.answer("game").and_then(Mini::from_arg) {
            self.mini = m;
        }
        self.clear_words(ctx);
        self.hide_all(ctx);
        self.ended = false;
        self.screen = Screen::Play;
        self.slots = Self::seated(ctx);
        if self.slots.is_empty() {
            self.slots.push(0);
        }
        for &s in &self.slots {
            self.readers[s].listen(self.mini.listen());
            if let Some(b) = ctx.player(s) {
                self.readers[s].calibrate(&b);
            }
        }
        self.avatars(ctx);
        self.music(ctx, self.mini.fast_music());
        self.start_mini(ctx);
        let intro = self.mini.intro();
        self.talk.new_round();
        self.say(ctx, intro, false);
        self.rounds += 1;
        ctx.log(&format!(
            "holiday-cheer: {} with {} player(s)",
            self.mini.name(),
            self.slots.len()
        ));
    }

    fn start_mini(&mut self, ctx: &mut Ctx) {
        let w = self.world.as_mut().unwrap();
        let slots = self.slots.clone();
        match self.mini {
            Mini::Fight => {
                let s = self.fight.as_mut().unwrap();
                s.start(ctx, &slots, self.rounds as u64 * 7 + 3);
                if let Some(r) = ctx.arg("round").and_then(|v| v.parse::<f32>().ok()) {
                    s.sim.length = r.clamp(5.0, 600.0);
                }
                s.centre_on(ctx);
                // The first (on the phone, the only) lamp warms the far
                // fort, so Flurry (or Blue) reads clearly from the near end.
                w.stage_lamps(
                    ctx,
                    &[
                        fight::in_square(Vec3::new(0.0, 3.4, fight::fort_z(1) + 1.6)),
                        fight::in_square(Vec3::new(1.5, 3.4, fight::fort_z(0) - 1.5)),
                    ],
                );
            }
            Mini::Sled => {
                let s = self.sled.as_mut().unwrap();
                let apart = ctx
                    .arg("apart")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0f32);
                s.start(ctx, w, &slots, apart);
                if let Some(at) = ctx.arg("at").and_then(|v| v.parse::<f32>().ok()) {
                    for r in s.sim.riders.iter_mut() {
                        r.s = at.clamp(0.0, sled::LENGTH - 5.0);
                    }
                    s.snap_camera();
                }
                w.stage_lamps(ctx, &[Vec3::new(0.0, -50.0, 0.0)]);
            }
            Mini::Tree => {
                let s = self.decor.as_mut().unwrap();
                s.start(ctx, w, &slots);
                if let Some(n) = ctx.arg("stage").and_then(|v| v.parse::<usize>().ok()) {
                    // Pictures: start with that many stages hung.
                    let mut bots = [decor::Bot::new(11), decor::Bot::new(12)];
                    let dt = 1.0 / 30.0;
                    let two = s.sim.two();
                    while s.sim.stage < n.min(3) && s.sim.t < 600.0 {
                        let ins = [
                            bots[0].play(&s.sim, 0, dt),
                            if two {
                                bots[1].play(&s.sim, 1, dt)
                            } else {
                                decor::DecIn::default()
                            },
                        ];
                        s.sim.step(dt, ins);
                    }
                }
                w.stage_lamps(
                    ctx,
                    &[Vec3::new(-3.5, 3.4, -6.5), Vec3::new(3.5, 3.4, -6.5)],
                );
            }
            Mini::Snowman => {
                let s = self.snow.as_mut().unwrap();
                s.start(ctx, &slots);
                if let Some(n) = ctx.arg("step").and_then(|v| v.parse::<usize>().ok()) {
                    let step = snowman::Step::ALL[n.min(snowman::Step::ALL.len() - 1)];
                    for b in s.sim.b.iter_mut() {
                        b.step = step;
                    }
                }
                w.stage_lamps(ctx, &[Vec3::new(-3.0, 3.4, 5.5), Vec3::new(3.0, 3.4, 5.5)]);
            }
        }
    }

    fn enter_end(&mut self, ctx: &mut Ctx) {
        self.clear_words(ctx);
        self.screen = Screen::End { since: 0.0 };
        let (title, detail) = match self.mini {
            Mini::Fight => self.fight.as_ref().unwrap().summary(),
            Mini::Sled => self.sled.as_ref().unwrap().summary(),
            Mini::Tree => self.decor.as_ref().unwrap().summary(),
            Mini::Snowman => self.snow.as_ref().unwrap().summary(),
        };
        match self.mini {
            Mini::Fight => self.fight.as_mut().unwrap().hide_hud(ctx),
            Mini::Sled => self.sled.as_mut().unwrap().hide_hud(ctx),
            _ => {}
        }
        ctx.sound("core:fanfare", 0.45);
        ctx.sound("core:cheer", 0.4);
        let field = ctx.field();
        let y = field.y * 0.5 - 150.0;
        if !self.keyart {
            let mut panel = Shape::new();
            panel.rounded_rect(
                Vec2::ZERO,
                Vec2::new(980.0, 230.0),
                40.0,
                Color::srgba(0.05, 0.06, 0.16, 0.72),
                Color::srgba(0.12, 0.05, 0.1, 0.72),
            );
            let pm = ctx.mesh(&panel, false);
            let p = ctx.spawn_mesh(pm, None, Tf::at(0.0, y - 20.0, z::OVERLAY - 1.0));
            self.nodes.push(p);
        }
        let t = self.label(
            ctx,
            &title,
            104.0,
            gold(),
            Vec2::new(0.0, y + 20.0),
            z::OVERLAY,
        );
        self.bobs.push(Bob {
            node: t,
            base: Vec2::new(0.0, y + 20.0),
            z: z::OVERLAY,
            phase: 0.0,
        });
        self.label(
            ctx,
            &detail,
            34.0,
            muted(),
            Vec2::new(0.0, y - 75.0),
            z::OVERLAY,
        );
        self.say(ctx, &title, true);
        if let Some(w) = self.world.as_mut() {
            w.more_snow(0.6);
            w.warmth = 1.0;
        }
        if self.mini == Mini::Sled {
            let c = self.sled.as_ref().unwrap().finish_cam();
            self.split_on = false;
            self.show_cams(ctx, Cams::One(c));
        }
    }

    // ---- per frame ----------------------------------------------------------

    fn read_moves(&mut self, ctx: &Ctx) -> [Option<Moves>; 4] {
        let dt = ctx.dt();
        let mut out = [None; 4];
        for slot in 0..4 {
            let b = ctx.player(slot);
            if b.is_some() != self.present[slot] {
                self.present[slot] = b.is_some();
                if b.is_some() {
                    self.readers[slot].reset();
                    self.readers[slot].listen(self.mini.listen());
                }
            }
            if b.is_some() || self.slots.contains(&slot) {
                out[slot] = Some(self.readers[slot].read(b.as_ref(), dt));
            }
        }
        out
    }

    fn play(&mut self, ctx: &mut Ctx) -> bool {
        let auto = ctx.autoplay();
        let moves = self.read_moves(ctx);
        // Someone joined or left: lay out again at once.
        let now = Self::seated(ctx);
        if ctx.players_changed() && !now.is_empty() && now != self.slots {
            let before = self.slots.len();
            self.slots = now.clone();
            for &s in &self.slots {
                if let Some(b) = ctx.player(s) {
                    self.readers[s].calibrate(&b);
                }
            }
            match self.mini {
                Mini::Fight => {
                    // A new side (or Flurry back): a fresh round, cheerfully.
                    let s = self.fight.as_mut().unwrap();
                    s.start(ctx, &now, self.rounds as u64 * 7 + 5);
                    s.centre_on(ctx);
                    if now.len() > before {
                        ctx.sound("core:join", 0.5);
                    }
                }
                Mini::Sled => self.sled.as_mut().unwrap().reseat(ctx, &now),
                Mini::Tree => self.decor.as_mut().unwrap().reseat(ctx, &now),
                Mini::Snowman => self.snow.as_mut().unwrap().reseat(ctx, &now),
            }
            ctx.log(&format!("holiday-cheer: players now {:?}", now));
        }
        let mut out = Out::default();
        let w = self.world.as_mut().unwrap();
        // (No count of the game's own: the core's count-in ran on the card.)
        let done = match self.mini {
            Mini::Fight => self
                .fight
                .as_mut()
                .unwrap()
                .step(ctx, w, &moves, auto, &mut out),
            Mini::Sled => self
                .sled
                .as_mut()
                .unwrap()
                .step(ctx, w, &moves, auto, &mut out),
            Mini::Tree => self
                .decor
                .as_mut()
                .unwrap()
                .step(ctx, w, &moves, auto, &mut out),
            Mini::Snowman => self
                .snow
                .as_mut()
                .unwrap()
                .step(ctx, w, &moves, auto, &mut out),
        };
        for (s, v) in out.sounds {
            ctx.sound(s, v);
        }
        self.voice(ctx, out.line);
        self.frame_view(ctx);
        done
    }

    /// Avatars and cameras for the mini-game this frame.
    fn frame_view(&mut self, ctx: &mut Ctx) {
        let split_ok = ctx.split3d_available();
        let cams = match self.mini {
            Mini::Fight => {
                let s = self.fight.as_ref().unwrap();
                s.place_avatars(ctx);
                s.cams(split_ok)
            }
            Mini::Sled => {
                let s = self.sled.as_ref().unwrap();
                s.place_avatars(ctx);
                s.cams(ctx)
            }
            Mini::Tree => {
                let s = self.decor.as_ref().unwrap();
                s.place_avatars(ctx);
                Cams::One(s.camera())
            }
            Mini::Snowman => {
                let s = self.snow.as_ref().unwrap();
                s.place_avatars(ctx);
                Cams::One(s.camera())
            }
        };
        self.show_cams(ctx, cams);
    }

    fn show_cams(&mut self, ctx: &mut Ctx, cams: Cams) {
        match cams {
            Cams::One(c) => {
                ctx.camera3d(&c);
                self.split_on = false;
            }
            Cams::Two(a, b, share) => {
                if !self.split_on && self.quality.split() {
                    self.apply_quality(ctx);
                }
                self.split_on = true;
                let w0 = 1.0 - share;
                ctx.camera3d_view(0, &a, [0.0, 0.0, w0, 1.0]);
                ctx.camera3d_view(1, &b, [w0, 0.0, share, 1.0]);
            }
        }
        self.last_cams = Some(cams);
    }
}

impl Game for Holiday {
    fn new(ctx: &mut Ctx) -> Self {
        let mini = ctx
            .arg("game")
            .and_then(Mini::from_arg)
            .unwrap_or(Mini::Fight);
        let mut g = Holiday {
            screen: Screen::NoEngine,
            mini,
            world: None,
            fight: None,
            sled: None,
            decor: None,
            snow: None,
            readers: std::array::from_fn(|_| Reader::new()),
            present: [false; 4],
            slots: Vec::new(),
            quality: Governor::new(ctx.phone(), ctx.arg("quality").and_then(|q| q.parse().ok())),
            card: play_card(mini),
            ended: false,
            nodes: Vec::new(),
            bobs: Vec::new(),
            music: None,
            talk: Talk::default(),
            clock: 0.0,
            rounds: 0,
            last_cams: None,
            split_on: false,
            stats_at: 0.0,
            keyart: ctx.arg("card") == Some("1"),
        };
        if !ctx.has_3d() {
            ctx.seats(op::SEATS_HIDDEN);
            ctx.spawn_text(
                "HOLIDAY CHEER",
                110.0,
                gold(),
                8.0,
                None,
                Tf::at(0.0, 120.0, z::HUD),
            );
            ctx.spawn_text(
                "Holiday Cheer needs the newest DadTainment.",
                50.0,
                cream(),
                5.0,
                None,
                Tf::at(0.0, 0.0, z::HUD),
            );
            ctx.spawn_text(
                "Please update the app, then come back and play in the snow!",
                40.0,
                cream(),
                4.0,
                None,
                Tf::at(0.0, -70.0, z::HUD),
            );
            return g;
        }
        // Everything is built now, on the title (the village, the hill,
        // every mini-game's props), so nothing is built during play.
        let tier = *g.quality.tier();
        ctx.scene3d(&Scene3d {
            msaa: tier.msaa,
            render_scale: tier.render_scale,
            sharpen: 0.4,
            clear: Color::srgb(0.05, 0.05, 0.12),
        });
        let mut w = World::spawn(ctx, tier);
        g.fight = Some(fight::Stage::spawn(ctx, &w));
        let mut sl = sled::Stage::spawn(ctx, &mut w);
        sl.set_forest(tier.forest);
        g.sled = Some(sl);
        g.decor = Some(decor::Stage::spawn(ctx, &w));
        g.snow = Some(snowman::Stage::spawn(ctx, &w));
        ctx.log(&format!("holiday-cheer: built ({} pieces)", w.pieces.len()));
        g.world = Some(w);
        // The card opens on the game kept for this session (else the
        // `game=` start option, else the snowball fight). Key art has none.
        if !g.keyart {
            g.card.open(ctx);
        }
        g.enter_title(ctx);
        g
    }

    fn update(&mut self, ctx: &mut Ctx) {
        if self.world.is_none() {
            return;
        }
        let dt = ctx.dt();
        self.clock += dt;
        // A key line waiting for its breath.
        self.voice(ctx, None);
        if self
            .quality
            .frame(dt, ctx.frame_load(), ctx.thermal_level())
        {
            self.apply_quality(ctx);
        }
        for b in &self.bobs {
            b.update(ctx);
        }
        // The Play Card: the game, the start (after the core's count-in),
        // KEEP PLAYING (the same game again), back to the card.
        if !self.keyart {
            match self.card.update(ctx) {
                Some(CardEvent::Start) => self.begin(ctx),
                Some(CardEvent::Changed(_)) => self.preview(ctx),
                // KEEP PLAYING: the results go while the core counts in.
                Some(CardEvent::Replaying) => self.clear_words(ctx),
                Some(CardEvent::ToCard) => self.enter_title(ctx),
                _ => {}
            }
        }
        let mut finished = false;
        match &mut self.screen {
            Screen::NoEngine => {}
            Screen::Title { since } => {
                *since += dt;
                let s = *since;
                self.title_scene(ctx, s);
            }
            Screen::Play => finished = self.play(ctx),
            Screen::End { since } => {
                *since += dt;
                let s = *since;
                let w = self.world.as_mut().unwrap();
                let t = self.clock;
                match self.mini {
                    Mini::Fight => self.fight.as_mut().unwrap().celebrate(ctx, w, t, dt),
                    Mini::Sled => self.sled.as_mut().unwrap().celebrate(ctx, w, t, dt),
                    Mini::Tree => self.decor.as_mut().unwrap().celebrate(ctx, w, t, dt),
                    Mini::Snowman => self.snow.as_mut().unwrap().celebrate(ctx, w, t, dt),
                }
                if self.mini != Mini::Sled {
                    self.frame_view(ctx);
                } else if let Some(s) = self.sled.as_ref() {
                    s.place_avatars(ctx);
                }
                if !self.ended && s >= END_INPUT_DELAY {
                    // The core's end band (KEEP PLAYING / GO BACK) over the
                    // celebration.
                    self.ended = true;
                    if !self.keyart {
                        self.card.round_over(ctx);
                    }
                }
            }
        }
        if finished {
            self.enter_end(ctx);
        }
        if let (Some(w), Some(c)) = (self.world.as_mut(), self.last_cams) {
            w.update(ctx, &c.main(), dt);
        }
        // Errors in the WGSL (drawn plain): logged once each.
        let errs: Vec<u32> = ctx.material_errors().map(|m| m.0).collect();
        for e in errs {
            ctx.log(&format!("holiday-cheer: material {e} failed its shader"));
        }
        if ctx.arg("stats") == Some("1") && self.clock - self.stats_at > 10.0 {
            self.stats_at = self.clock;
            let msg = format!(
                "holiday-cheer: {} tier {} load {:.2} split {}",
                self.mini.name(),
                self.quality.tier().name,
                ctx.frame_load(),
                self.split_on
            );
            ctx.log(&msg);
        }
    }
}

export_game!(Holiday);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn say_lines_lists_every_spoken_line() {
        let file = include_str!("../say-lines.txt");
        let listed: Vec<(String, bool)> = file
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| match l.strip_prefix("bright|") {
                Some(t) => (t.to_string(), true),
                None => (l.to_string(), false),
            })
            .collect();
        for (line, bright) in spoken() {
            assert!(
                listed.iter().any(|(l, b)| l == line && *b == bright),
                "say-lines.txt lacks {}{line}",
                if bright { "bright|" } else { "" }
            );
        }
    }

    #[test]
    fn players_are_named_by_colour_and_words_are_kind() {
        let banned = [
            "p1", "p2", "player 1", "player 2", "miss", "lose", "lost", "fail", "wrong", "loser",
            "defeat",
        ];
        let mut words: Vec<&str> = spoken().iter().map(|(l, _)| *l).collect();
        for m in Mini::ALL {
            words.push(m.name());
            words.push(m.blurb());
            words.push(m.start_line().0);
            words.push(m.start_line().1);
        }
        for w in words {
            let l = w.to_lowercase();
            assert!(banned.iter().all(|b| !l.contains(b)), "{w}");
        }
    }

    #[test]
    fn the_play_card_asks_one_question_the_game() {
        let card = play_card(Mini::Fight);
        let rail = card.rail();
        // One step: the game, four cards on a carousel (the middle card is
        // the choice; the ready check starts). No level, no grown-ups'
        // setting, nothing only for two.
        assert_eq!(rail.steps.len(), 1);
        assert_eq!(rail.live_steps(), vec![0]);
        let step = &rail.steps[0];
        assert_eq!(step.key, "game");
        assert_eq!(step.kind, dadtainment_sdk::playcard::StepKind::Group);
        assert_eq!(step.options.len(), 4);
        for (o, m) in step.options.iter().zip(Mini::ALL) {
            assert_eq!(Mini::from_arg(&o.id), Some(m));
            assert_eq!(
                o.image.as_deref(),
                Some(format!("cards/{}.jpg", m.id()).as_str())
            );
            // Each game's own line on the core's count-in.
            assert_eq!(
                o.start.as_ref().map(|(a, b)| (a.as_str(), b.as_str())),
                Some(m.start_line())
            );
        }
        assert_eq!(card.answer("game"), Some("fight"));
    }

    #[test]
    fn the_card_opens_on_the_start_option() {
        for m in Mini::ALL {
            assert_eq!(play_card(m).answer("game"), Some(m.id()));
        }
    }

    #[test]
    fn the_title_speech_is_gone() {
        assert!(spoken().iter().all(|(l, _)| !l.contains("raise your hand")));
    }
}
