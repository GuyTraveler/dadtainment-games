//! Sky Show: one or two players paint the night sky with fireworks over
//! the water.
//!
//! The family stands at the end of a wooden jetty (their 3D avatars, seen
//! from behind), looking out over a still bay at night: a town across the
//! water, hills, stars, the moon. Each player has a launch barge out on
//! the water with a lamp in their colour. Moves launch fireworks
//! (gesture.rs): throw both arms up from down to launch a shell, draw a
//! big circle with both arms for a ring, clap for crackles, jump for
//! comets, crouch and spring for a giant golden willow; turning the body
//! aims left or right. Every shell bursts on the music's beat, in key
//! (music.rs), and lights the town, the clouds and the water. Launching
//! together makes a heart; launching again and again makes a chain. After
//! about two minutes comes the grand finale, which everyone builds, then
//! "What a show!" with the counts, shared.
//!
//! Flow: the Play Card (the SDK's shared setup, docs/SETUP.md in
//! DadTainment: take a seat, the place is the middle card of its carousel,
//! shown live behind the card, where a warm-up show lets the family try
//! the moves; a raised hand starts, after the core's count-in) -> the
//! Show (about two and a half minutes) -> "What a show!" -> the core's end
//! band (KEEP PLAYING: the same place again; GO BACK: home). The core's
//! back choice goes from the show back to the card.
//!
//! The 3D scene is the engine's 3D tier (docs/SDK3D.md in
//! DadTainment); an older core gets a polite message. The quality governor
//! (quality.rs) starts the phone at Low and steps down on sustained frame
//! load or heat.
//!
//! Start options (DAD_GAME_ARGS on the desktop): `place=lake|harbour|
//! mountains` (the card's first-visit place), `quality=0..3` (pin a tier),
//! `stats=1` (log the tier and the frame load), `skip=<secs>` (start the
//! show that far in: 133 is just before the finale).

mod art;
mod gesture;
mod music;
mod place;
mod quality;
mod shaders;
mod show;
mod world;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Camera3, Card, Quat, Vec3, look_rotation};
use dadtainment_sdk::ui::{
    Announcer, Bob, CardEvent, Opt, PLAYER_COLORS, PlayCard, Step as CardStep, cream, gold, muted,
    player_light, player_name, z,
};
use dadtainment_sdk::{Color, Ctx, Game, Music, Node, Shape, Tf, Vec2, export_game, mix};

use gesture::{Move, Reader};
use music::{Clock, Intensity, Mixer, chime_asset, notes};
use place::{CAMERA, DECK, Place, STAND_Z};
use quality::Governor;
use show::{Autopilot, Event, Guide, Kind, Phase, SEATS, Show};
use world::World;

/// "What a show!" alone this long, then the core's end band over it.
const END_INPUT_DELAY: f32 = 2.5;
/// Spoken praise at most this often, and where (above the bursts, under
/// the guide).
const PRAISE_EVERY: f32 = 3.5;
const PRAISE_Y: f32 = 318.0;
/// The card's goal line (one line, clear of the title).
const GOAL: &str = "Paint the night sky with fireworks!";
/// The "how" line under the places.
const HOW: &str = "Arms down, then up high: launch! Turn to aim";
/// The backing's volume, and the full stem's at its fullest.
const MUSIC_VOLUME: f32 = 0.34;
const FULL_VOLUME: f32 = 0.36;
/// Where the camera looks: out over the barges, the sky above.
const LOOK_AT: Vec3 = Vec3::new(0.0, 58.0, -320.0);

/// The Play Card: one step, the place (three cards on a carousel; the
/// middle card is the choice, and a raised hand starts).
fn play_card(place: Place) -> PlayCard {
    let mut places = CardStep::group("place", "Where's the show?");
    for p in Place::ALL {
        places = places.option(
            Opt::new(p.id(), p.name())
                .blurb(p.blurb())
                .image(p.card_image())
                .how(HOW),
        );
    }
    PlayCard::new(GOAL)
        .title(&[
            ("SKY", Color::srgb(1.0, 0.8, 0.4)),
            ("SHOW", Color::srgb(0.7, 0.8, 1.0)),
        ])
        .start_line("Light up the sky!", "Light up the sky together!")
        // (The players are their own figures on the jetty: no ghosts.)
        .ghosts(false)
        .step(places.default_id(place.id()))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    NoEngine,
    /// Behind the Play Card: the place, live, with a warm-up show.
    Title,
    /// KEEP PLAYING: behind the core's count-in.
    Ready,
    Show,
    End,
}

/// The play screen's words and markers.
struct Hud {
    nodes: Vec<Node>,
    count: Node,
    hints: [Node; SEATS],
    dots: [Node; SEATS],
    marker: Node,
    shown: (u32, [String; SEATS]),
    track: (f32, f32, f32),
}

/// A little firework, for the HUD and the cards.
fn burst_icon(s: &mut Shape, c: Vec2, r: f32, col: Color) {
    for k in 0..12 {
        let a = k as f32 / 12.0 * std::f32::consts::TAU;
        let d = Vec2::from_angle(a);
        s.capsule(
            c + d * r * 0.35,
            c + d * r,
            r * 0.12,
            mix(Color::WHITE, col, 0.6),
        );
        s.circle(c + d * r, r * 0.11, Color::WHITE);
    }
    s.circle(c, r * 0.2, Color::srgb(1.0, 0.95, 0.8));
}

/// A rounded glassy panel with a rim (the HUD's chips, the end card).
fn panel(size: Vec2, rim: Color) -> Shape {
    let mut s = Shape::new();
    let r = (size.y * 0.5).min(40.0);
    s.rounded_rect(
        Vec2::ZERO,
        size + Vec2::splat(6.0),
        r + 3.0,
        rim.with_alpha(0.75),
        mix(rim, Color::BLACK, 0.45).with_alpha(0.75),
    );
    s.rounded_rect(
        Vec2::ZERO,
        size,
        r,
        Color::srgba(0.05, 0.06, 0.14, 0.78),
        Color::srgba(0.02, 0.02, 0.07, 0.84),
    );
    s
}

fn night_blue() -> Color {
    Color::srgb(0.62, 0.72, 1.0)
}

struct SkyShow {
    state: State,
    clock: f32,
    round: u32,
    place: Place,
    show: Show,
    world: Option<World>,
    slots: Vec<usize>,
    readers: [Reader; SEATS],
    pilots: [Autopilot; SEATS],
    guides: [Guide; SEATS],
    quality: Governor,
    cam: Camera3,
    beat: Clock,
    mixer: Mixer,
    intensity: Intensity,
    events: Vec<Event>,
    stats: bool,
    stats_clock: f32,
    skip: f32,
    /// The bots' moves (`bot=launch,circle`: screenshots of one kind).
    bot_order: Option<Vec<Move>>,
    praise_cool: f32,
    full_sent: f32,
    /// The simulator bots' hands (desktop): where they reach.
    reach: [[Node; 2]; SEATS],
    // 2D
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    announcer: Announcer,
    hud: Option<Hud>,
    /// The Play Card (the place, the ready check, the core's count-in and
    /// end band).
    card: PlayCard,
    /// The core's end band asked for (once per "What a show!").
    ended: bool,
    _calm: Option<Music>,
    full: Option<Music>,
}

impl SkyShow {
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

    fn bob(&mut self, ctx: &mut Ctx, text: &str, size: f32, color: Color, pos: Vec2, phase: f32) {
        let node = ctx.spawn_text(text, size, color, 10.0, None, Tf::at_v(pos, z::HUD));
        self.screen.push(node);
        self.bobs.push(Bob {
            node,
            base: pos,
            z: z::HUD,
            phase,
        });
    }

    fn go(&mut self, ctx: &mut Ctx, next: State) {
        // (The card runs the seats, the back choice, the ready check, the
        // count-in and the end band.)
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.announcer.clear(ctx);
        if let Some(h) = self.hud.take() {
            for n in h.nodes {
                ctx.despawn(n);
            }
        }
        self.ended = false;
        self.state = next;
        self.clock = 0.0;
        if self.stats {
            ctx.log(&format!("sky-show: {next:?} at {:.1} s", ctx.time()));
        }
        match next {
            State::NoEngine => self.enter_no_engine(ctx),
            State::Title => self.enter_title(ctx),
            State::Ready => {}
            State::Show => self.enter_show(ctx),
            State::End => self.enter_end(ctx),
        }
    }

    // ---- screens ------------------------------------------------------

    fn enter_no_engine(&mut self, ctx: &mut Ctx) {
        ctx.seats(op::SEATS_HIDDEN);
        self.bob(ctx, "SKY SHOW", 130.0, gold(), Vec2::new(0.0, 200.0), 0.0);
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
            "Please update the app, then come back for the show!",
            40.0,
            night_blue(),
            4.0,
            Vec2::new(0.0, -50.0),
            z::HUD,
        );
    }

    /// Behind the Play Card (it draws the title, the goal, the places and
    /// runs the seats and the ready check): the place, live, and a
    /// warm-up show to try the moves.
    fn enter_title(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(false);
        self.set_place(ctx);
        self.warm_up(ctx);
    }

    /// The place is the card's answer (its middle card).
    fn set_place(&mut self, ctx: &mut Ctx) -> bool {
        let Some(p) = self
            .card
            .answer("place")
            .and_then(Place::from_arg)
            .filter(|&p| p != self.place)
        else {
            return false;
        };
        self.place = p;
        if let Some(w) = self.world.as_mut() {
            w.set_place(ctx, p);
        }
        true
    }

    /// The card's start (after the core's count-in, which carried the
    /// start line): the show, at once.
    fn begin(&mut self, ctx: &mut Ctx) {
        self.set_place(ctx);
        self.slots = Self::seated(ctx);
        // Everyone just raised a hand facing the TV: their neutral facing.
        for &s in &self.slots {
            if let Some(b) = ctx.player(s) {
                self.readers[s].calibrate(&b);
            }
        }
        self.go(ctx, State::Show);
    }

    fn enter_show(&mut self, ctx: &mut Ctx) {
        self.slots = Self::seated(ctx);
        let now = ctx.time();
        self.show = Show::new(
            &self.slots,
            self.beat,
            now - self.skip,
            self.round * 31 + 7,
            true,
        );
        self.skip = 0.0;
        self.guides = Default::default();
        self.mixer.clear();
        self.quality.settle();
        let half = ctx.field() * 0.5;
        let mut nodes = Vec::new();
        // The shared count, top left.
        let w = 440.0;
        let chip = ctx.mesh(&panel(Vec2::new(w, 84.0), night_blue()), false);
        nodes.push(ctx.spawn_mesh(
            chip,
            None,
            Tf::at(-half.x + 45.0 + w * 0.5, half.y - 62.0, z::HUD),
        ));
        let mut icon = Shape::new();
        burst_icon(&mut icon, Vec2::ZERO, 28.0, gold());
        let im = ctx.mesh(&icon, false);
        nodes.push(ctx.spawn_mesh(
            im,
            None,
            Tf::at(-half.x + 92.0, half.y - 62.0, z::HUD + 0.5),
        ));
        let count = ctx.spawn_text(
            "",
            38.0,
            Color::WHITE,
            4.0,
            None,
            Tf::at(
                -half.x + 120.0 + (w - 85.0) * 0.5,
                half.y - 62.0,
                z::HUD + 0.5,
            ),
        );
        // The show's way to the finale, top middle: a line, a star at the
        // end, a little rocket travelling along it.
        let (x0, x1, y) = (-230.0, 230.0, half.y - 56.0);
        let mut track = Shape::new();
        track.rounded_rect(
            Vec2::new((x0 + x1) * 0.5, y),
            Vec2::new(x1 - x0 + 70.0, 50.0),
            25.0,
            Color::srgba(0.04, 0.05, 0.13, 0.72),
            Color::srgba(0.02, 0.02, 0.07, 0.78),
        );
        track.rounded_rect(
            Vec2::new((x0 + x1) * 0.5, y),
            Vec2::new(x1 - x0, 6.0),
            3.0,
            Color::srgba(0.6, 0.7, 1.0, 0.5),
            Color::srgba(0.6, 0.7, 1.0, 0.5),
        );
        let fx = x0
            + (x1 - x0)
                * (show::OPEN_SECS / (show::OPEN_SECS + show::BUILD_SECS + show::FINALE_SECS));
        track.circle(Vec2::new(fx, y), 7.0, Color::srgba(1.0, 0.85, 0.4, 0.8));
        burst_icon(&mut track, Vec2::new(x1, y), 20.0, gold());
        let tm = ctx.mesh(&track, false);
        nodes.push(ctx.spawn_mesh(tm, None, Tf::at(0.0, 0.0, z::HUD)));
        let mut rocket = Shape::new();
        rocket.circle(Vec2::ZERO, 13.0, Color::WHITE);
        rocket.circle(Vec2::ZERO, 9.0, Color::srgb(1.0, 0.8, 0.4));
        let rm = ctx.mesh(&rocket, false);
        let marker = ctx.spawn_mesh(rm, None, Tf::at(x0, y, z::HUD + 0.6));
        // The guide: one line per player, in their half (alone: the
        // middle), under the top bar; a dot in their colour.

        let hints = std::array::from_fn(|k| {
            let x = Self::half_x(ctx, k, &self.slots);
            ctx.spawn_text(
                "",
                32.0,
                cream(),
                4.0,
                None,
                Tf::at(x, half.y - 138.0, z::HUD),
            )
        });
        let dots = std::array::from_fn(|k| {
            let mut s = Shape::new();
            s.circle(Vec2::ZERO, 11.0, Color::WHITE);
            s.circle(Vec2::ZERO, 8.0, PLAYER_COLORS[k]);
            let m = ctx.mesh(&s, false);
            ctx.spawn_mesh(m, None, Tf::at(-5000.0, 0.0, z::HUD))
        });
        nodes.extend([count, marker]);
        nodes.extend(hints);
        nodes.extend(dots);
        self.hud = Some(Hud {
            nodes,
            count,
            hints,
            dots,
            marker,
            shown: (u32::MAX, Default::default()),
            track: (x0, x1, y),
        });
        ctx.sound("core:go", 0.5);
    }

    fn enter_end(&mut self, ctx: &mut Ctx) {
        ctx.sound("core:fanfare", 0.45);
        let together = self.show.seats.len() > 1;
        let c = self.show.counts.clone();
        let card = ctx.mesh(&panel(Vec2::new(1080.0, 430.0), night_blue()), false);
        let n = ctx.spawn_mesh(card, None, Tf::at(0.0, 175.0, z::OVERLAY - 1.0));
        self.screen.push(n);
        self.label(
            ctx,
            "What a show!",
            100.0,
            Color::srgb(1.0, 0.85, 0.5),
            8.0,
            Vec2::new(0.0, 310.0),
            z::OVERLAY,
        );
        // The cheer leads; the counts are small, muted details under it,
        // and a count of zero is left out.
        self.label(
            ctx,
            "The whole sky lit up!",
            56.0,
            Color::srgb(0.8, 0.88, 1.0),
            6.0,
            Vec2::new(0.0, 215.0),
            z::OVERLAY,
        );
        let mut cheers = Vec::new();
        if c.best_chain >= 4 {
            cheers.push("A sparkling chain across the water!");
        }
        cheers.push("And a grand finale everyone built!");
        for (k, l) in cheers.iter().enumerate() {
            self.label(
                ctx,
                l,
                38.0,
                cream(),
                4.0,
                Vec2::new(0.0, 150.0 - k as f32 * 48.0),
                z::OVERLAY,
            );
        }
        let mut lines = Vec::new();
        if c.fireworks > 0 {
            let n = c.fireworks;
            lines.push(format!(
                "{n} {}{}",
                if n == 1 { "firework" } else { "fireworks" },
                if together { " together" } else { "" }
            ));
        }
        let kinds = c.kinds_seen();
        if kinds > 1 {
            lines.push(format!("{kinds} kinds"));
        }
        if c.together > 0 {
            lines.push(format!(
                "{} {} from launching together",
                c.together,
                if c.together == 1 { "heart" } else { "hearts" }
            ));
        }
        if !lines.is_empty() {
            let y = 150.0 - cheers.len() as f32 * 48.0 - 4.0;
            self.label(
                ctx,
                &lines.join(", "),
                30.0,
                muted(),
                3.0,
                Vec2::new(0.0, y),
                z::OVERLAY,
            );
        }
        // Each one who launched, small, in their colour (no numbers: never
        // compared; one with none just isn't listed).
        if together {
            let seats: Vec<usize> = self
                .show
                .seats
                .iter()
                .copied()
                .filter(|&s| c.mine[s] > 0)
                .collect();
            let n = seats.len() as f32;
            for (k, slot) in seats.into_iter().enumerate() {
                let x = (k as f32 - (n - 1.0) * 0.5) * 430.0;
                let mut s = Shape::new();
                burst_icon(&mut s, Vec2::ZERO, 16.0, PLAYER_COLORS[slot]);
                let m = ctx.mesh(&s, false);
                let node = ctx.spawn_mesh(m, None, Tf::at(x - 175.0, 0.0, z::OVERLAY));
                self.screen.push(node);
                self.label(
                    ctx,
                    &format!("{} lit the sky!", player_name(slot)),
                    30.0,
                    player_light(slot).with_alpha(0.85),
                    3.0,
                    Vec2::new(x + 10.0, 0.0),
                    z::OVERLAY,
                );
            }
        }
        // (Showing again, or home, is the core's end band; see end.)
    }

    // ---- players -------------------------------------------------------

    /// Who plays: everyone seated (at most two), left to right.
    fn seated(ctx: &Ctx) -> Vec<usize> {
        let mut s: Vec<usize> = ctx
            .players()
            .map(|b| b.slot)
            .filter(|&s| s < SEATS)
            .collect();
        s.sort_unstable();
        if s.is_empty() {
            s.push(0);
        }
        s
    }

    /// The middle of a seat's half of the screen (alone: the middle).
    fn half_x(ctx: &Ctx, slot: usize, slots: &[usize]) -> f32 {
        let n = slots.len().max(1);
        let i = slots.iter().position(|&s| s == slot).unwrap_or(0);
        if n == 1 {
            0.0
        } else {
            (i as f32 + 0.5) / n as f32 * ctx.field().x - ctx.field().x * 0.5
        }
    }

    /// The title's show: a warm-up that counts nothing.
    fn warm_up(&mut self, ctx: &mut Ctx) {
        self.slots = Self::seated(ctx);
        let now = ctx.time();
        self.show = Show::new(&self.slots, self.beat, now, self.round * 17 + 3, false);
        self.readers = Default::default();
        self.place_avatars(ctx, true);
    }

    /// The players' own 3D figures at the end of the jetty, seen from
    /// behind: alone in the middle, two each in the middle of their half.
    fn place_avatars(&mut self, ctx: &mut Ctx, style: bool) {
        if style {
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
                    style: op::AV3_PLAIN,
                    view: op::AV3_BEHIND,
                    alpha: 1.0,
                    rim: 0.9,
                    outline: 0.012,
                    variant: 255,
                    flags: op::AV3F_CONTACT,
                },
            );
        }
        // At the stand, the screen's quarter is this far out.
        let quarter = (CAMERA.z - STAND_Z) * (25.0f32.to_radians().tan() * 16.0 / 9.0) * 0.5;
        for s in 0..SEATS {
            match self.slots.iter().position(|&k| k == s) {
                Some(i) => {
                    let x = if self.slots.len() == 1 {
                        0.0
                    } else {
                        (i as f32 * 2.0 - 1.0) * quarter
                    };
                    ctx.avatar3d_place(s, Vec3::new(x, DECK, STAND_Z), Quat::IDENTITY, 1.0, 0.0);
                }
                None => ctx.avatar3d_place(s, Vec3::new(0.0, -40.0, 0.0), Quat::IDENTITY, 1.0, 0.0),
            }
        }
    }

    /// Someone sat down or left: the barges, the avatars and the guide
    /// follow at once (the shells in the air fly on).
    fn reseat(&mut self, ctx: &mut Ctx) {
        let now = Self::seated(ctx);
        if now == self.slots {
            return;
        }
        for &s in &now {
            if !self.slots.contains(&s) {
                self.readers[s] = Reader::default();
                self.pilots[s] = Autopilot::new(s as u32 + 40 + self.round);
                if let Some(o) = &self.bot_order {
                    self.pilots[s].order = o.clone();
                }
                self.guides[s] = Guide::default();
                if let Some(b) = ctx.player(s) {
                    self.readers[s].calibrate(&b);
                }
            }
        }
        self.slots = now;
        self.show.set_seats(&self.slots);
        self.place_avatars(ctx, false);
        // The guide's lines move to the new halves.
        if let Some(h) = self.hud.as_mut() {
            let half = ctx.field() * 0.5;
            for k in 0..SEATS {
                let x = Self::half_x(ctx, k, &self.slots);
                ctx.set_transform(h.hints[k], Tf::at(x, half.y - 138.0, z::HUD));
                h.shown.1[k] = "-".into();
            }
        }
    }

    /// This frame's moves and aims, from the poses or the autopilot.
    fn moves(&mut self, ctx: &mut Ctx) -> Vec<(usize, Option<Move>, f32)> {
        let dt = ctx.dt();
        let auto = ctx.autoplay();
        let busy = self.show.phase == Phase::Build || self.show.phase == Phase::Finale;
        let mut out = Vec::new();
        for &slot in &self.slots.clone() {
            if auto {
                let p = &mut self.pilots[slot];
                let m = p.step(dt, busy);
                out.push((slot, m, p.aim));
                if m.is_some() {
                    self.bot_arms(ctx, slot, m);
                }
                continue;
            }
            let r = &mut self.readers[slot];
            if let Some(b) = ctx.player(slot) {
                r.update(&b, dt);
                out.push((slot, r.moved, r.aim));
            } else {
                out.push((slot, None, r.aim));
            }
        }
        out
    }

    /// The desktop's bots make the move with their arms too (both arms up,
    /// or a clap), so their avatars show it.
    fn bot_arms(&mut self, ctx: &mut Ctx, slot: usize, m: Option<Move>) {
        let Some(b) = ctx.player(slot) else { return };
        let (Some(ls), Some(rs)) = (
            b.joint(dadtainment_sdk::landmark::LEFT_SHOULDER),
            b.joint(dadtainment_sdk::landmark::RIGHT_SHOULDER),
        ) else {
            return;
        };
        let mid = (ls + rs) * 0.5;
        let w = (ls.x - rs.x).abs().max(40.0);
        let (l, r) = match m {
            Some(Move::Clap) => (
                mid + Vec2::new(-8.0, -w * 0.6),
                mid + Vec2::new(8.0, -w * 0.6),
            ),
            Some(Move::Circle) => (
                mid + Vec2::new(-w * 1.4, w * 2.2),
                mid + Vec2::new(w * 1.4, w * 2.2),
            ),
            _ => (
                mid + Vec2::new(-w * 0.7, w * 2.6),
                mid + Vec2::new(w * 0.7, w * 2.6),
            ),
        };
        let due = ctx.time() + 0.3;
        for (k, (p, right)) in [(l, false), (r, true)].into_iter().enumerate() {
            let node = self.reach[slot][k];
            ctx.set_transform(node, Tf::at_v(p, 0.0));
            ctx.bot_reach(node, right, due);
        }
    }

    fn step_show(&mut self, ctx: &mut Ctx, play: bool) {
        let now = ctx.time();
        let dt = ctx.dt();
        let mut events = std::mem::take(&mut self.events);
        let moves = self.moves(ctx);
        let mut aims = Vec::new();
        for &(slot, m, aim) in &moves {
            if let Some(m) = m {
                self.show.launch(slot, m, aim, &mut events);
            }
            aims.push((
                slot,
                self.show.aim_point(slot, aim),
                if play || self.state == State::Title {
                    1.0
                } else {
                    0.0
                },
            ));
        }
        self.show.step(now, &mut events);
        for e in &events {
            self.on_event(ctx, e);
        }
        events.clear();
        self.events = events;
        // The guide, for each player.
        if play {
            for &(slot, _, aim) in &moves {
                if self.guides[slot].step(slot, aim, &self.show, dt) {
                    let line = ["Lovely!", "Beautiful!", "Wonderful!", "Look at that!"]
                        [self.show.counts.fireworks as usize % 4];
                    self.praise(ctx, line, player_light(slot), false);
                }
            }
        }
        // The music: the full stem follows how busy the show is.
        let floor = if matches!(self.show.phase, Phase::Build | Phase::Finale) && self.show.counting
        {
            1.0
        } else {
            0.0
        };
        let level = self.intensity.step(dt, floor);
        let vol = FULL_VOLUME * level;
        if (vol - self.full_sent).abs() > 0.01 {
            self.full_sent = vol;
            if let Some(m) = self.full {
                ctx.music_control(m, op::MUSIC_VOLUME, vol);
            }
        }
        for c in self.mixer.due(now, dt).to_vec() {
            ctx.sound(&c.asset, c.volume);
        }
        if let Some(w) = self.world.as_mut() {
            w.update(ctx, &self.show, &aims);
        }
        self.praise_cool -= dt;
    }

    /// A line of praise (at most every PRAISE_EVERY s); an `urgent` one
    /// comes sooner, but never over one still on screen.
    fn praise(&mut self, ctx: &mut Ctx, line: &str, color: Color, urgent: bool) {
        if urgent && self.praise_cool < PRAISE_EVERY - 1.6 {
            self.praise_cool = 0.0;
        }
        if self.praise_cool > 0.0 {
            return;
        }
        self.praise_cool = PRAISE_EVERY;
        self.announcer.say(ctx, line, color, 58.0, PRAISE_Y, 1.5);
    }

    fn on_event(&mut self, ctx: &mut Ctx, e: &Event) {
        let now = ctx.time();
        let playing = self.state == State::Show;
        match *e {
            Event::Launch { kind, slot, .. } => {
                let (asset, vol) = if kind == Kind::Comet {
                    ("comet.ogg", 0.4)
                } else {
                    ("launch.ogg", if slot.is_some() { 0.32 } else { 0.18 })
                };
                self.mixer.add(now, asset.into(), vol);
                if slot.is_some() {
                    self.intensity
                        .launch(if kind == Kind::Willow { 1.5 } else { 1.0 });
                }
            }
            Event::Upgrade { kind, .. } => {
                if kind == Kind::Willow && playing {
                    self.praise(ctx, "A GIANT one!", gold(), true);
                }
            }
            Event::Burst {
                kind,
                pos,
                size,
                colour,
                slot,
                ..
            } => {
                if let Some(w) = self.world.as_mut() {
                    w.burst(ctx, pos, colour, size, now);
                }
                // A soft boom on the beat, and its chime in key.
                let big = size > 1.3;
                self.mixer.add(
                    now,
                    (if big { "boom_big.ogg" } else { "boom.ogg" }).into(),
                    (0.22 + 0.2 * size).min(0.55),
                );
                let high = ((pos.y - 60.0) / 90.0).clamp(0.0, 1.0);
                let sixteenth = self.beat.period * 0.25;
                let chord = self.beat.chord_at(now + 0.01);
                let vol = if slot.is_some() { 0.5 } else { 0.32 };
                for (d, n) in notes(&chord, kind.voice(high)) {
                    self.mixer
                        .add(now + d as f32 * sixteenth, chime_asset(n), vol);
                }
                match kind {
                    Kind::Crackle => {
                        self.mixer
                            .add(now + Kind::Crackle.life() * 0.4, "crackle.ogg".into(), 0.45)
                    }
                    Kind::Willow => self.mixer.add(now + 0.2, "willow.ogg".into(), 0.4),
                    Kind::Comet => self.mixer.add(now, "crackle.ogg".into(), 0.25),
                    _ => {}
                }
                if playing && kind == Kind::Willow && slot.is_some() {
                    self.praise(ctx, "A GIANT one!", gold(), true);
                }
            }
            Event::Together { .. } => {
                self.mixer.add(now, "together.ogg".into(), 0.45);
                if playing {
                    self.praise(ctx, "Together! A heart!", Color::srgb(1.0, 0.65, 0.8), true);
                }
            }
            Event::Chain { .. } => {
                self.mixer.add(now, "chain.ogg".into(), 0.4);
                self.praise(ctx, "What a chain!", gold(), true);
            }
            Event::Phase(p) => match p {
                Phase::Build => {
                    self.announcer.say(
                        ctx,
                        "Grand finale! Launch everything!",
                        gold(),
                        76.0,
                        PRAISE_Y,
                        3.2,
                    );
                    self.praise_cool = 3.5;
                    ctx.sound("core:cheer", 0.3);
                    self.mixer.add(now, "swell.ogg".into(), 0.45);
                }
                Phase::Finale => {
                    self.announcer.say(
                        ctx,
                        "Here it comes...",
                        Color::srgb(0.85, 0.9, 1.0),
                        66.0,
                        PRAISE_Y,
                        2.2,
                    );
                    self.praise_cool = 30.0;
                }
                Phase::After => {}
                Phase::Done | Phase::Open => {}
            },
        }
    }

    // ---- the camera ------------------------------------------------------

    /// From just behind and above the family, out over the water: still,
    /// so the sky never jitters.
    fn place_camera(&mut self, ctx: &mut Ctx) {
        self.cam.pos = CAMERA;
        self.cam.rot = look_rotation(LOOK_AT - CAMERA, Vec3::Y);
        self.cam.fov_y_deg = 50.0;
        self.cam.near = 0.3;
        self.cam.far = 20_000.0;
        self.cam.layers = world::L_MAIN | world::L_REFL;
        ctx.camera3d(&self.cam);
    }

    // ---- the play screen ---------------------------------------------------

    fn hud(&mut self, ctx: &mut Ctx) {
        let Some(h) = self.hud.as_mut() else { return };
        let n = self.show.counts.fireworks;
        if h.shown.0 != n {
            h.shown.0 = n;
            // (Blank until the first: never "0 fireworks".)
            let text = match n {
                0 => String::new(),
                1 => "1 firework".to_string(),
                _ => format!("{n} fireworks"),
            };
            ctx.set_text(h.count, &text);
        }
        let build = self.show.phase != Phase::Open;
        for k in 0..SEATS {
            let seated = self.slots.contains(&k);
            let text = if !seated || build {
                String::new()
            } else {
                self.guides[k].hint.text().to_string()
            };
            if h.shown.1[k] != text {
                ctx.set_text(h.hints[k], &text);
                let half = ctx.field() * 0.5;
                let x = Self::half_x(ctx, k, &self.slots);
                // The dot sits before the line (the font's letters average
                // about 0.47 em).
                let dx = text.chars().count() as f32 * 32.0 * 0.235 + 26.0;
                ctx.set_transform(
                    h.dots[k],
                    if text.is_empty() || self.slots.len() < 2 {
                        Tf::at(-5000.0, 0.0, z::HUD)
                    } else {
                        Tf::at(x - dx, half.y - 138.0, z::HUD)
                    },
                );
                h.shown.1[k] = text;
            }
        }
        let (x0, x1, y) = h.track;
        let p = self.show.progress();
        ctx.set_transform(h.marker, Tf::at(x0 + (x1 - x0) * p, y, z::HUD + 0.6));
    }

    fn make_world(&mut self, ctx: &mut Ctx) {
        let w = World::new(ctx, self.quality.tier(), self.place);
        self.world = Some(w);
    }

    // ---- per state ----------------------------------------------------

    /// The card turned to another place (its middle card): it shows live
    /// behind the card.
    fn preview(&mut self, ctx: &mut Ctx) {
        if self.set_place(ctx) {
            ctx.sound("core:join", 0.5);
        }
    }

    fn play(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.step_show(ctx, true);
        self.hud(ctx);
        if self.show.phase == Phase::Done {
            self.go(ctx, State::End);
            return;
        }
        if self
            .quality
            .frame(dt, ctx.frame_load(), ctx.thermal_level())
        {
            let t = *self.quality.tier();
            if let Some(w) = self.world.as_mut() {
                w.apply_tier(ctx, &t);
            }
            if self.stats {
                ctx.log(&format!("sky-show: quality -> {}", t.name));
            }
        }
        if self.stats {
            self.stats_clock += dt;
            if self.stats_clock > 2.0 {
                self.stats_clock = 0.0;
                let active = self.show.shells.iter().filter(|s| s.active).count();
                ctx.log(&format!("sky-show: tier {}, frame load {:.2}, {:.0} s, {:?}, {} fireworks, {} shells up, music {:.2}", self.quality.tier().name, ctx.frame_load(), self.show.elapsed(), self.show.phase, self.show.counts.fireworks, active, self.intensity.level));
            }
        }
    }

    fn end(&mut self, ctx: &mut Ctx) {
        self.step_show(ctx, false);
        // The celebration has had its moment: the core's end band (KEEP
        // PLAYING: the same place again; GO BACK and its quiet time-out:
        // home) goes up over it.
        if !self.ended && self.clock >= END_INPUT_DELAY {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }
}

impl Game for SkyShow {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let pinned = ctx.arg("quality").and_then(|q| q.parse().ok());
        let place = ctx
            .arg("place")
            .and_then(Place::from_arg)
            .unwrap_or(Place::Lake);
        let beat = Clock::new(ctx.time());
        let reach = std::array::from_fn(|_| {
            [
                ctx.spawn_empty(None, Tf::at(0.0, -2000.0, 0.0)),
                ctx.spawn_empty(None, Tf::at(0.0, -2000.0, 0.0)),
            ]
        });
        let mut game = SkyShow {
            state: State::Title,
            clock: 0.0,
            round: 0,
            place,
            show: Show::new(&[0], beat, ctx.time(), 1, false),
            world: None,
            slots: vec![0],
            readers: Default::default(),
            pilots: [Autopilot::new(1), Autopilot::new(2)],
            guides: Default::default(),
            quality: Governor::new(ctx.phone(), pinned),
            cam: Camera3::default(),
            beat,
            mixer: Mixer::default(),
            intensity: Intensity::default(),
            events: Vec::new(),
            stats: ctx.arg("stats") == Some("1"),
            stats_clock: 0.0,
            skip: ctx.arg("skip").and_then(|v| v.parse().ok()).unwrap_or(0.0),
            bot_order: ctx
                .arg("bot")
                .map(|v| v.split(',').filter_map(Move::from_arg).collect::<Vec<_>>())
                .filter(|v| !v.is_empty()),
            praise_cool: 0.0,
            full_sent: 0.0,
            reach,
            screen: Vec::new(),
            bobs: Vec::new(),
            announcer: Announcer::default(),
            hud: None,
            card: play_card(place),
            ended: false,
            _calm: None,
            full: None,
        };
        if let Some(o) = &game.bot_order {
            for p in &mut game.pilots {
                p.order = o.clone();
            }
        }
        if !ctx.has_3d() {
            game.go(ctx, State::NoEngine);
            return game;
        }
        ctx.seat_limit(SEATS);
        // The card opens on the place kept for this session (else the
        // `place=` start option, else the lake); the world is built there.
        game.card.open(ctx);
        if let Some(p) = game.card.answer("place").and_then(Place::from_arg) {
            game.place = p;
        }
        // The two stems start together, on the show's beat clock.
        game._calm = Some(ctx.music("music_calm.ogg", MUSIC_VOLUME, true));
        game.full = Some(ctx.music("music_full.ogg", 0.0, true));
        game.make_world(ctx);
        game.place_camera(ctx);
        game.go(ctx, State::Title);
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
        // Seats change at once (a late joiner plays from this frame).
        if ctx.players_changed() || Self::seated(ctx) != self.slots {
            self.reseat(ctx);
        }
        // The Play Card: the place, the start (after the core's count-in),
        // KEEP PLAYING (the same place again), back to the card.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => self.begin(ctx),
            Some(CardEvent::Changed(_)) => self.preview(ctx),
            // KEEP PLAYING: "What a show!" goes while the core counts in.
            Some(CardEvent::Replaying) => {
                self.round += 1;
                self.go(ctx, State::Ready);
            }
            Some(CardEvent::ToCard) => {
                if self.state == State::End {
                    self.round += 1;
                }
                self.go(ctx, State::Title);
            }
            _ => {}
        }
        match self.state {
            State::Title | State::Ready => self.step_show(ctx, false),
            State::Show => self.play(ctx),
            State::End => self.end(ctx),
            State::NoEngine => {}
        }
        self.place_camera(ctx);
    }
}

export_game!(SkyShow);

#[cfg(test)]
mod tests {
    use super::*;

    /// From the still camera, every player on the jetty shows from about
    /// the knees up: a grown-up (1.75 m) and a small child beside them
    /// (the core draws a child at least 0.92 of the grown-up's size), the
    /// whole head in the picture, the sky above them.
    #[test]
    fn the_players_on_the_jetty_show_from_the_knees_up() {
        let d = CAMERA.z - STAND_Z;
        let pitch = ((LOOK_AT.y - CAMERA.y) / (CAMERA.z - LOOK_AT.z)).atan();
        let half = 25.0f32.to_radians();
        // The heights seen at the players' distance, bottom and top edges.
        let bottom = CAMERA.y + d * (pitch - half).tan();
        let top = CAMERA.y + d * (pitch + half).tan();
        for height in [1.75, 1.75 * 0.92] {
            let knee = DECK + height * 0.29;
            assert!(
                bottom <= knee,
                "the picture starts {:.2} m over the deck, the knees are at {:.2}",
                bottom - DECK,
                knee - DECK
            );
            // Arms thrown up (about 1.25 of the height) still in view, with
            // most of the picture above for the sky.
            assert!(top > DECK + height * 1.25 + 1.0, "{top}");
        }
    }

    #[test]
    fn every_place_has_its_card_words() {
        for p in Place::ALL {
            assert!(
                p.name().len() <= 16 && p.blurb().len() <= 32,
                "{p:?} fits its card"
            );
        }
    }

    #[test]
    fn the_play_card_asks_only_for_the_place_on_a_carousel_of_three() {
        let card = play_card(Place::Lake);
        let rail = card.rail();
        // One step, the place: three cards on a carousel, the last step
        // (the middle card is the choice; the ready check starts). No
        // level, no per-player step, no grown-ups' setting.
        assert_eq!(rail.steps.len(), 1);
        assert_eq!(rail.live_steps(), vec![0]);
        let place = &rail.steps[0];
        assert_eq!(place.key, "place");
        assert_eq!(place.kind, dadtainment_sdk::playcard::StepKind::Group);
        assert_eq!(place.options.len(), 3);
        assert!(
            place
                .options
                .iter()
                .all(|o| o.image.is_some() && Place::from_arg(&o.id).is_some())
        );
        assert_eq!(card.answer("place"), Some("lake"));
        assert_eq!(card.setting_value("lights"), None);
    }

    #[test]
    fn the_card_opens_on_the_start_option_place() {
        for p in Place::ALL {
            assert_eq!(play_card(p).answer("place"), Some(p.id()));
            assert_eq!(Place::from_arg(p.id()), Some(p));
        }
        assert_eq!(Place::from_arg("harbor"), Some(Place::Harbour));
        assert_eq!(Place::from_arg("beach"), None);
    }

    #[test]
    fn the_goal_and_how_lines_fit_on_one_line() {
        // (About 40 characters, so the goal clears the title.)
        assert!(GOAL.len() <= 40, "{}", GOAL.len());
        assert!(HOW.len() <= 48, "{}", HOW.len());
    }

    #[test]
    fn the_show_lasts_two_to_three_minutes() {
        let t = show::total_secs();
        assert!((120.0..=180.0).contains(&t), "{t}");
    }
}
