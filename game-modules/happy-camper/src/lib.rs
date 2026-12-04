//! Happy Camper: a day at camp for one or two players, an outdoors pack
//! built like Holiday Cheer: one camp world (the hub) and a carousel of
//! activities, each a complete round (design notes in
//! docs/HAPPY-CAMPER.md; the Northern Pine look).
//!
//! - **Canoe Trip** (canoe.rs): each player captains their own canoe down
//!   the river, steering round the rock gardens, over the gentle falls and
//!   across the lake home to camp. Paddle strokes move you, the body turn
//!   steers. About two minutes.
//! - **Campfire** (campfire.rs): split three logs each, light the fire with
//!   a ferro rod, toast marshmallows as a skill, from the golden afternoon
//!   into the night.
//!
//! Lakeside Fishing and the Trail Hike come next (the same hub and card).
//!
//! Screens: the Play Card (the SDK's shared setup: one step, the activity,
//! the middle card is the choice, a raised hand starts, the core's count-in
//! shows the activity's start line) over the camp seen from above, the
//! camera drifting to the corner of the camp the middle card is about and
//! the light following its hour -> Play -> End (the celebration, then the
//! core's KEEP PLAYING / GO BACK).
//!
//! Positive only, players by colour (Red, Blue), solo full screen, two
//! side by side; everyone wears a ranger hat (a band in their colour) and
//! a backpack.
//!
//! Start options (DAD_GAME_ARGS): `game=canoe|campfire`, `quality=0..3`,
//! `stats=1`, `at=<m>` (the canoes start that far down the river),
//! `beat=chop|light|toast` (the campfire starts at that beat), `card=1`
//! (key art: no words, no Play Card).

mod art;
mod body;
mod campfire;
mod canoe;
mod common;
mod fishing;
mod hike;
mod hud;
mod mesh;
mod objs;
mod quality;
mod shaders;
mod world;

use dadtainment_sdk::gestures::Gesture;
use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Card, Mood, Quat, Scene3d, Vec3};
use dadtainment_sdk::ui::{
    Bob, CardEvent, Opt, PLAYER_COLORS, PlayCard, Step, cream, gold, muted, z,
};
use dadtainment_sdk::{Color, Ctx, Game, Music, Node, Shape, Tf, Vec2, Voice, export_game};

use body::{Moves, Reader};
use common::{Cams, Line, Out, Talk, Weight, cam, ease3};
use quality::Governor;
use world::{Tod, World};

const MAX_PLAYERS: usize = 2;
/// The Play Card's activity cards (the art's shape).
const CARD: Vec2 = Vec2::new(470.0, 264.0);
/// The celebration alone this long, then the core's end band over it.
const END_INPUT_DELAY: f32 = 2.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Activity {
    Fishing,
    Canoe,
    Hike,
    Campfire,
}

impl Activity {
    /// In the day's order (dawn to night).
    pub const ALL: [Activity; 4] = [
        Activity::Fishing,
        Activity::Canoe,
        Activity::Hike,
        Activity::Campfire,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Activity::Fishing => "fishing",
            Activity::Canoe => "canoe",
            Activity::Hike => "hike",
            Activity::Campfire => "campfire",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Activity::Fishing => "Lakeside Fishing",
            Activity::Canoe => "Canoe Trip",
            Activity::Hike => "Trail Hike",
            Activity::Campfire => "Campfire",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Activity::Fishing => "Cast, wait for a bite, reel it in",
            Activity::Canoe => "Paddle and steer round the rocks",
            Activity::Hike => "March up the trail, spot the animals",
            Activity::Campfire => "Chop wood, light it, toast marshmallows",
        }
    }
    /// The line the guide says as it starts.
    pub fn intro(self) -> &'static str {
        match self {
            Activity::Fishing => "Cast it out! Hand up by your head, then throw forward.",
            Activity::Canoe => {
                "Paddle down one side, then the other. Turn your body to follow your line round the rocks!"
            }
            Activity::Hike => "Let's go! March to walk.",
            Activity::Campfire => "Let's chop wood! Hands up high, then swing down.",
        }
    }
    fn from_arg(s: &str) -> Option<Activity> {
        match s {
            "fishing" | "fish" => Some(Activity::Fishing),
            "canoe" | "river" => Some(Activity::Canoe),
            "hike" | "trail" => Some(Activity::Hike),
            "campfire" | "fire" => Some(Activity::Campfire),
            _ => None,
        }
    }
    /// The core's count-in shows this while it's the pick (alone, two).
    pub fn start_line(self) -> (&'static str, &'static str) {
        match self {
            Activity::Fishing => ("Lakeside Fishing!", "Lakeside Fishing together!"),
            Activity::Canoe => ("Canoe Trip!", "Canoe Trip together!"),
            Activity::Hike => ("Trail Hike!", "Trail Hike together!"),
            Activity::Campfire => ("Campfire!", "Campfire together!"),
        }
    }
    fn listen(self) -> &'static [Gesture] {
        match self {
            Activity::Canoe | Activity::Hike => &[],
            Activity::Fishing => &[
                Gesture::Stir,
                Gesture::Scrub,
                Gesture::Towel,
                Gesture::Stroke,
            ],
            Activity::Campfire => &[
                Gesture::Stir,
                Gesture::Scrub,
                Gesture::Towel,
                Gesture::Stroke,
                Gesture::Squat,
            ],
        }
    }
    /// Its hour of the day (the hub's light while it's the middle card).
    fn hour(self) -> Tod {
        match self {
            Activity::Fishing => Tod::dawn(),
            Activity::Canoe => Tod::morning(),
            Activity::Hike => Tod::midday(),
            Activity::Campfire => Tod::afternoon(),
        }
    }
    /// The hub's camera on its corner of the camp: (pos, look).
    fn hub_view(self) -> (Vec3, Vec3) {
        match self {
            Activity::Fishing => (Vec3::new(2.0, 9.0, -414.0), Vec3::new(12.0, 0.0, -436.0)),
            Activity::Canoe => (Vec3::new(-14.0, 12.0, -410.0), Vec3::new(-3.0, 0.0, -446.0)),
            Activity::Hike => (Vec3::new(-4.0, 14.0, -438.0), Vec3::new(10.0, 4.0, -495.0)),
            Activity::Campfire => (Vec3::new(3.0, 6.5, -447.0), Vec3::new(-3.0, 0.6, -463.0)),
        }
    }
    /// The place's own sound under the music.
    fn ambience(self) -> &'static str {
        match self {
            Activity::Canoe => "river.ogg",
            Activity::Fishing => "lake.ogg",
            _ => "birds.ogg",
        }
    }
}

/// Every fixed line the guide speaks (say-lines.txt lists them all, for
/// the pre-rendered voice): (text, the bright voice).
pub fn spoken() -> Vec<(&'static str, bool)> {
    let mut v: Vec<(&'static str, bool)> = Vec::new();
    for a in Activity::ALL {
        v.push((a.intro(), false));
    }
    for s in [
        "Paddle together!",
        "Here comes the waterfall!",
        "Home to camp!",
        "Feed it gently.",
        "Now strike the rod, down low, for sparks!",
        "Marshmallows! Hold your stick low, and turn it.",
        "A bit toasty! Turn it.",
        "It's a big one! Reel together!",
        "Binoculars up!",
    ] {
        v.push((s, false));
    }
    for s in [
        "What a ride!",
        "What a trip!",
        "The tinder's caught!",
        "The fire's going!",
        "Golden brown!",
        "Cosy campfire!",
        "A bite!",
        "What a catch!",
        "Look at that view!",
        "What a view!",
    ] {
        v.push((s, true));
    }
    v.sort();
    v.dedup();
    v
}

/// The Play Card: one step, the activity. No level (calm, nothing
/// time-critical) and no grown-ups' setting. The players show as their own
/// figures in the camp behind the card, so no ghosts.
fn play_card(a: Activity) -> PlayCard {
    let mut acts = Step::group("game", "What shall we do?");
    for m in Activity::ALL {
        let (solo, two) = m.start_line();
        acts = acts.option(
            Opt::new(m.id(), m.name())
                .blurb(m.blurb())
                .image(&format!("cards/{}.jpg", m.id()))
                .start_line(solo, two),
        );
    }
    PlayCard::new("A day at camp!")
        .title(&[("HAPPY", gold()), ("CAMPER", Color::srgb(0.55, 0.85, 0.5))])
        .start_line("Off to camp!", "Off to camp together!")
        .card_size(CARD)
        .ghosts(false)
        .step(acts.default_id(if Activity::ALL.contains(&a) {
            a.id()
        } else {
            Activity::Canoe.id()
        }))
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

struct Camper {
    screen: Screen,
    act: Activity,
    world: Option<World>,
    canoe: Option<canoe::Stage>,
    fire: Option<campfire::Stage>,
    fish: Option<fishing::Stage>,
    hike: Option<hike::Stage>,
    readers: [Reader; 4],
    present: [bool; 4],
    slots: Vec<usize>,
    quality: Governor,
    card: PlayCard,
    ended: bool,
    nodes: Vec<Node>,
    bobs: Vec<Bob>,
    music: Option<Music>,
    ambience: Option<(Music, &'static str)>,
    ambience_vol: f32,
    talk: Talk,
    clock: f32,
    rounds: u32,
    last_cams: Option<Cams>,
    split_on: bool,
    stats_at: f32,
    keyart: bool,
    /// The ranger hats, one per seat (their band in the seat's colour).
    hats: [Node; 4],
    /// The avatars' look now (re-sent only when it changes).
    look: Option<(u8, u8)>,
    hub_cam: (Vec3, Vec3),
}

impl Camper {
    fn seated(ctx: &Ctx) -> Vec<usize> {
        let mut v: Vec<usize> = ctx.players().map(|b| b.slot).filter(|&s| s < 4).collect();
        v.sort_unstable();
        v.truncate(MAX_PLAYERS);
        v
    }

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

    /// The avatars for this screen: from behind on the hub and the river,
    /// facing us (a mirror) at the campfire; seated in the canoe and on the
    /// log for marshmallows.
    fn avatars(&mut self, ctx: &mut Ctx) {
        let playing = !matches!(self.screen, Screen::Title { .. });
        let (view, sit) = match (playing, self.act) {
            (false, _) => (op::AV3_BEHIND, false),
            (true, Activity::Canoe) => (op::AV3_BEHIND, true),
            (true, Activity::Fishing | Activity::Hike) => (op::AV3_BEHIND, false),
            (true, Activity::Campfire) => (
                op::AV3_FRONT,
                self.fire.as_ref().is_some_and(|f| f.seated()),
            ),
        };
        let pose = if sit { op::AV3F_SIT } else { op::AV3F_CONTACT };
        if self.look == Some((view, pose)) {
            return;
        }
        self.look = Some((view, pose));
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
                style: op::AV3_EXPLORER,
                view,
                alpha: 1.0,
                rim: 0.45,
                outline: 0.004,
                variant: 255,
                flags: op::AV3F_SHADOW | pose | op::AV3F_REALISTIC,
            },
        );
    }

    /// Each seated player wears their hat.
    fn hats(&mut self, ctx: &mut Ctx) {
        let seated = Self::seated(ctx);
        for (slot, h) in self.hats.iter().enumerate() {
            ctx.set_visible(
                *h,
                seated.contains(&slot) && !matches!(self.screen, Screen::NoEngine),
            );
        }
    }

    fn music(&mut self, ctx: &mut Ctx) {
        if self.music.is_none() {
            self.music = Some(ctx.music("music.ogg", 0.36, true));
        }
    }

    /// The place's own sound under the music (the river, the fire).
    fn ambience(&mut self, ctx: &mut Ctx, want: Option<&'static str>) {
        if self.ambience.map(|a| a.1) == want {
            return;
        }
        if let Some((m, _)) = self.ambience.take() {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        if let Some(a) = want {
            self.ambience = Some((ctx.music(a, 0.3, true), a));
        }
    }

    fn apply_quality(&mut self, ctx: &mut Ctx) {
        let t = *self.quality.tier();
        ctx.scene3d(&Scene3d {
            msaa: t.msaa,
            render_scale: t.render_scale,
            sharpen: 0.4,
            clear: Color::srgb(0.5, 0.65, 0.85),
        });
        if let Some(w) = self.world.as_mut() {
            w.set_tier(ctx, t);
        }
        if let Some(c) = self.canoe.as_mut() {
            c.set_tier(ctx, t.forest, t.glint_reach);
        }
        ctx.log(&format!("happy-camper: quality {}", t.name));
    }

    fn hide_all(&mut self, ctx: &mut Ctx) {
        let w = self.world.as_mut().unwrap();
        if let Some(c) = self.canoe.as_mut() {
            c.show(ctx, w, false);
        }
        if let Some(f) = self.fire.as_mut() {
            f.show(ctx, false);
        }
        if let Some(f) = self.fish.as_mut() {
            f.show(ctx, false);
        }
        if let Some(h) = self.hike.as_mut() {
            h.show(ctx, false);
        }
        w.show_camp(ctx, true);
        w.puffs.clear(ctx);
        w.sparks.clear(ctx);
        w.chips.clear(ctx);
    }

    // ---- screens ------------------------------------------------------------

    fn enter_title(&mut self, ctx: &mut Ctx) {
        self.clear_words(ctx);
        self.hide_all(ctx);
        self.screen = Screen::Title { since: 0.0 };
        self.ended = false;
        if let Some(m) = self.card.answer("game").and_then(Activity::from_arg) {
            self.act = m;
        }
        let w = self.world.as_mut().unwrap();
        w.light_to(self.act.hour(), 1.5);
        w.fire.level = 0.35;
        w.fire.ember = 0.0;
        self.avatars(ctx);
        self.music(ctx);
        self.ambience(ctx, Some("birds.ogg"));
        ctx.avatar_mood_all(Mood::Auto, 0.5);
    }

    fn preview(&mut self, ctx: &mut Ctx) {
        if let Some(m) = self
            .card
            .answer("game")
            .and_then(Activity::from_arg)
            .filter(|&m| m != self.act)
        {
            self.act = m;
            ctx.sound("core:join", 0.4);
            // The camp's light follows the card's hour.
            if let Some(w) = self.world.as_mut() {
                w.light_to(m.hour(), 2.5);
            }
        }
    }

    /// The camp from above (the real camp, not a diorama), the camera
    /// drifting to the middle card's corner of it; the players stand on
    /// the shore in their hats.
    fn title_scene(&mut self, ctx: &mut Ctx, since: f32) {
        let (p, l) = self.act.hub_view();
        let sway = Vec3::new((since * 0.06).sin() * 2.0, (since * 0.09).sin() * 0.5, 0.0);
        let dt = ctx.dt().min(0.1);
        self.hub_cam = if since < 0.05 && self.hub_cam.0 == Vec3::ZERO {
            (p, l)
        } else {
            (
                ease3(self.hub_cam.0, p + sway, 1.4, dt),
                ease3(self.hub_cam.1, l, 1.2, dt),
            )
        };
        let c = cam(self.hub_cam.0, self.hub_cam.1, 50.0);
        ctx.camera3d(&c);
        self.last_cams = Some(Cams::One(c));
        let slots = Self::seated(ctx);
        let n = slots.len().max(1) as f32;
        // (In the corner the card is about, a few steps towards the camera.)
        // (The camera's eased look: the figures walk over with it.)
        let (p, l) = self.hub_cam;
        let to_cam = Vec3::new(p.x - l.x, 0.0, p.z - l.z).normalize_or(Vec3::Z);
        let b = l + to_cam * 5.0;
        let base = Vec3::new(b.x, world::terrain_h(b.x, b.z).max(world::CAMP_Y), b.z);
        for (k, &slot) in slots.iter().enumerate() {
            let x = (k as f32 - (n - 1.0) * 0.5) * 1.4;
            ctx.avatar3d_place(
                slot,
                base + Vec3::new(x, 0.0, 0.0),
                Quat::IDENTITY,
                1.0,
                1.0,
            );
        }
    }

    fn begin(&mut self, ctx: &mut Ctx) {
        if let Some(m) = self.card.answer("game").and_then(Activity::from_arg) {
            self.act = m;
        }
        // (`game=hike`: the hike, off the card for now, for testing.)
        if ctx.arg("game").and_then(Activity::from_arg) == Some(Activity::Hike) {
            self.act = Activity::Hike;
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
            self.readers[s].listen(self.act.listen());
            if let Some(b) = ctx.player(s) {
                self.readers[s].calibrate(&b);
            }
        }
        let slots = self.slots.clone();
        let w = self.world.as_mut().unwrap();
        match self.act {
            Activity::Canoe => {
                let c = self.canoe.as_mut().unwrap();
                c.start(ctx, w, &slots);
                if let Some(at) = ctx.arg("at").and_then(|v| v.parse::<f32>().ok()) {
                    for k in 0..2 {
                        if c.sim.canoes[k].on {
                            c.sim.canoes[k].s =
                                at.clamp(0.0, c.sim.course.len - 5.0) - k as f32 * 1.5;
                        }
                    }
                    c.snap_camera();
                }
            }
            Activity::Campfire => {
                let f = self.fire.as_mut().unwrap();
                f.start(ctx, w, &slots);
                if let Some(b) = ctx.arg("beat") {
                    skip_to(f, w, b);
                }
            }
            Activity::Fishing => self.fish.as_mut().unwrap().start(ctx, w, &slots),
            Activity::Hike => self.hike.as_mut().unwrap().start(ctx, w, &slots),
        }
        self.look = None;
        self.avatars(ctx);
        self.ambience(ctx, Some(self.act.ambience()));
        let intro = self.act.intro();
        self.talk.new_round();
        self.say(ctx, intro, false);
        self.rounds += 1;
        ctx.avatar_mood_all(Mood::Auto, 0.5);
        ctx.log(&format!(
            "happy-camper: {} with {} player(s)",
            self.act.name(),
            self.slots.len()
        ));
    }

    fn enter_end(&mut self, ctx: &mut Ctx) {
        self.clear_words(ctx);
        self.screen = Screen::End { since: 0.0 };
        let (title, detail) = match self.act {
            Activity::Canoe => {
                let c = self.canoe.as_mut().unwrap();
                c.hide_hud(ctx);
                c.summary()
            }
            Activity::Campfire => {
                let f = self.fire.as_mut().unwrap();
                f.hide_hud(ctx);
                f.summary()
            }
            Activity::Fishing => {
                let f = self.fish.as_mut().unwrap();
                f.hide_hud(ctx);
                f.summary()
            }
            Activity::Hike => {
                let h = self.hike.as_mut().unwrap();
                h.hide_hud(ctx);
                h.summary()
            }
        };
        ctx.sound("core:fanfare", 0.4);
        ctx.avatar_mood_all(Mood::Joy, 0.6);
        let field = ctx.field();
        let y = field.y * 0.5 - 150.0;
        if !self.keyart {
            let mut panel = Shape::new();
            panel.rounded_rect(
                Vec2::ZERO,
                Vec2::new(980.0, 230.0),
                40.0,
                Color::srgba(0.1, 0.08, 0.05, 0.7),
                Color::srgba(0.06, 0.08, 0.05, 0.7),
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
        if self.act == Activity::Canoe {
            let c = self.canoe.as_ref().unwrap().finish_cam();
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
                    self.readers[slot].listen(self.act.listen());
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
        let now = Self::seated(ctx);
        if ctx.players_changed() && !now.is_empty() && now != self.slots {
            self.slots = now.clone();
            for &s in &self.slots {
                if let Some(b) = ctx.player(s) {
                    self.readers[s].calibrate(&b);
                }
            }
            match self.act {
                Activity::Canoe => self.canoe.as_mut().unwrap().reseat(ctx, &now),
                Activity::Campfire => self.fire.as_mut().unwrap().reseat(ctx, &now),
                Activity::Fishing => self.fish.as_mut().unwrap().reseat(ctx, &now),
                Activity::Hike => self.hike.as_mut().unwrap().reseat(ctx, &now),
            }
            ctx.log(&format!("happy-camper: players now {:?}", now));
        }
        let mut out = Out::default();
        let w = self.world.as_mut().unwrap();
        let done = match self.act {
            Activity::Canoe => self
                .canoe
                .as_mut()
                .unwrap()
                .step(ctx, w, &moves, auto, &mut out),
            Activity::Campfire => self
                .fire
                .as_mut()
                .unwrap()
                .step(ctx, w, &moves, auto, &mut out),
            Activity::Fishing => self
                .fish
                .as_mut()
                .unwrap()
                .step(ctx, w, &moves, auto, &mut out),
            Activity::Hike => self
                .hike
                .as_mut()
                .unwrap()
                .step(ctx, w, &moves, auto, &mut out),
        };
        for (s, v) in out.sounds {
            if s.contains('.') {
                ctx.sound(s, v)
            } else {
                ctx.sound(&format!("{s}.wav"), v)
            }
        }
        self.voice(ctx, out.line);
        // The river's sound follows the trip (speed, rapids, the falls).
        if self.act == Activity::Canoe {
            let want = 0.12 + 0.4 * self.canoe.as_ref().map_or(0.3, |c| c.water_loudness());
            if let Some((m, _)) = self.ambience {
                if (want - self.ambience_vol).abs() > 0.02 {
                    self.ambience_vol = want;
                    ctx.music_control(m, op::MUSIC_VOLUME, want);
                }
            }
        }
        // (Sitting down on the log for marshmallows.)
        self.avatars(ctx);
        if self.act == Activity::Campfire {
            // (The fire's crackle from the moment the tinder catches.)
            let toasting = self
                .fire
                .as_ref()
                .is_some_and(|f| f.seated() || f.sim.caught);
            self.ambience(ctx, Some(if toasting { "fire.ogg" } else { "birds.ogg" }));
        }
        self.frame_view(ctx);
        done
    }

    fn frame_view(&mut self, ctx: &mut Ctx) {
        let cams = match self.act {
            Activity::Canoe => {
                let c = self.canoe.as_ref().unwrap();
                c.place_avatars(ctx);
                c.cams(ctx)
            }
            Activity::Campfire => {
                let f = self.fire.as_ref().unwrap();
                f.place_avatars(ctx);
                Cams::One(f.camera())
            }
            Activity::Fishing => {
                let f = self.fish.as_ref().unwrap();
                f.place_avatars(ctx);
                Cams::One(f.camera())
            }
            Activity::Hike => {
                let h = self.hike.as_ref().unwrap();
                h.place_avatars(ctx);
                h.cams(ctx)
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

/// Starts the campfire at a later beat (pictures and testing).
fn skip_to(f: &mut campfire::Stage, w: &mut World, beat: &str) {
    let target = match beat {
        "light" => campfire::Beat::Light,
        "toast" => campfire::Beat::Toast,
        _ => return,
    };
    let on = f.sim.on;
    let mut bots = [campfire::Bot::new(5), campfire::Bot::new(6)];
    let dt = 1.0 / 30.0;
    while f.sim.beat != target && f.sim.t < 300.0 {
        let mut ins = [campfire::CampIn::default(); 2];
        for k in 0..2 {
            if on[k] {
                ins[k] = bots[k].play(&f.sim, k, dt);
            }
        }
        f.sim.step(dt, ins);
    }
    w.light_to(
        if target == campfire::Beat::Light {
            Tod::dusk()
        } else {
            Tod::night()
        },
        0.0,
    );
}

impl Game for Camper {
    fn new(ctx: &mut Ctx) -> Self {
        let act = ctx
            .arg("game")
            .and_then(Activity::from_arg)
            .unwrap_or(Activity::Canoe);
        let mut g = Camper {
            screen: Screen::NoEngine,
            act,
            world: None,
            canoe: None,
            fire: None,
            fish: None,
            hike: None,
            readers: std::array::from_fn(|_| Reader::new()),
            present: [false; 4],
            slots: Vec::new(),
            quality: Governor::new(ctx.phone(), ctx.arg("quality").and_then(|q| q.parse().ok())),
            card: play_card(act),
            ended: false,
            nodes: Vec::new(),
            bobs: Vec::new(),
            music: None,
            ambience: None,
            ambience_vol: 0.3,
            talk: Talk::default(),
            clock: 0.0,
            rounds: 0,
            last_cams: None,
            split_on: false,
            stats_at: 0.0,
            keyart: ctx.arg("card") == Some("1"),
            hats: [Node(0); 4],
            look: None,
            hub_cam: (Vec3::ZERO, Vec3::ZERO),
        };
        if !ctx.has_3d() {
            ctx.seats(op::SEATS_HIDDEN);
            ctx.spawn_text(
                "HAPPY CAMPER",
                110.0,
                gold(),
                8.0,
                None,
                Tf::at(0.0, 120.0, z::HUD),
            );
            ctx.spawn_text(
                "Happy Camper needs the newest DadTainment.",
                50.0,
                cream(),
                5.0,
                None,
                Tf::at(0.0, 0.0, z::HUD),
            );
            ctx.spawn_text(
                "Please update the app, then come back to camp!",
                40.0,
                cream(),
                4.0,
                None,
                Tf::at(0.0, -70.0, z::HUD),
            );
            return g;
        }
        // Everything is built now, on the title (the camp, the river,
        // every activity's props), so nothing is built during play.
        let tier = *g.quality.tier();
        ctx.scene3d(&Scene3d {
            msaa: tier.msaa,
            render_scale: tier.render_scale,
            sharpen: 0.4,
            clear: Color::srgb(0.5, 0.65, 0.85),
        });
        let mut w = World::spawn(ctx, tier);
        let mut c = canoe::Stage::spawn(ctx, &mut w);
        c.set_tier(ctx, tier.forest, tier.glint_reach);
        g.canoe = Some(c);
        g.fire = Some(campfire::Stage::spawn(ctx, &mut w));
        g.fish = Some(fishing::Stage::spawn(ctx, &mut w));
        g.hike = Some(hike::Stage::spawn(ctx, &mut w));
        // The ranger hats.
        for slot in 0..4 {
            let hat = art::ranger_hat(dadtainment_sdk::mix(
                PLAYER_COLORS[slot],
                Color::srgb(0.2, 0.15, 0.1),
                0.25,
            ));
            let m = ctx.mesh3d(&hat);
            let n = ctx.spawn3d_with(
                Some(m),
                Some(w.mats.vcol),
                None,
                dadtainment_sdk::scene3d::Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            ctx.attach3d(n, slot, op::JOINT_HEAD, Vec3::new(0.0, 0.085, -0.005), true);
            g.hats[slot] = n;
        }
        ctx.log("happy-camper: built");
        g.world = Some(w);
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
        if !self.keyart {
            match self.card.update(ctx) {
                Some(CardEvent::Start) => self.begin(ctx),
                Some(CardEvent::Changed(_)) => self.preview(ctx),
                Some(CardEvent::Replaying) => self.clear_words(ctx),
                Some(CardEvent::ToCard) => self.enter_title(ctx),
                _ => {}
            }
        } else if matches!(self.screen, Screen::Title { .. }) && self.clock > 0.5 {
            self.begin(ctx);
        }
        self.hats(ctx);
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
                match self.act {
                    Activity::Canoe => {
                        let c = self.canoe.as_mut().unwrap();
                        c.celebrate(ctx, w, t, dt);
                        c.place_avatars(ctx);
                    }
                    Activity::Campfire => {
                        self.fire.as_mut().unwrap().celebrate(ctx, w, t, dt);
                        self.frame_view(ctx);
                    }
                    Activity::Fishing => {
                        self.fish.as_mut().unwrap().celebrate(ctx, w, t, dt);
                        self.frame_view(ctx);
                    }
                    Activity::Hike => {
                        self.hike.as_mut().unwrap().celebrate(ctx, w, t, dt);
                        self.frame_view(ctx);
                    }
                }
                if !self.ended && s >= END_INPUT_DELAY {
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
        let errs: Vec<u32> = ctx.material_errors().map(|m| m.0).collect();
        for e in errs {
            ctx.log(&format!("happy-camper: material {e} failed its shader"));
        }
        if ctx.arg("stats") == Some("1") && self.clock - self.stats_at > 10.0 {
            self.stats_at = self.clock;
            let msg = format!(
                "happy-camper: {} tier {} load {:.2} split {}",
                self.act.name(),
                self.quality.tier().name,
                ctx.frame_load(),
                self.split_on
            );
            ctx.log(&msg);
        }
    }
}

export_game!(Camper);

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
            "defeat", "crash", "fanning", "fan it", "wave",
        ];
        let mut words: Vec<&str> = spoken().iter().map(|(l, _)| *l).collect();
        for m in Activity::ALL {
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
    fn the_play_card_asks_one_question_the_activity() {
        let card = play_card(Activity::Canoe);
        let rail = card.rail();
        assert_eq!(rail.steps.len(), 1);
        // The cards in the day's order, on a carousel (3+).
        assert_eq!(Activity::ALL.len(), 4);
        let step = &rail.steps[0];
        assert_eq!(step.key, "game");
        assert_eq!(step.options.len(), Activity::ALL.len());
        for (o, m) in step.options.iter().zip(Activity::ALL) {
            assert_eq!(Activity::from_arg(&o.id), Some(m));
            assert_eq!(
                o.image.as_deref(),
                Some(format!("cards/{}.jpg", m.id()).as_str())
            );
            assert_eq!(
                o.start.as_ref().map(|(a, b)| (a.as_str(), b.as_str())),
                Some(m.start_line())
            );
        }
        for m in Activity::ALL {
            assert_eq!(play_card(m).answer("game"), Some(m.id()));
        }
    }
}
