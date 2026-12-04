//! Lily Hop: one or two players are frogs hopping across a pond of lily
//! pads to the frog family's home lily.
//!
//! Each player is a little crowned frog in their colour, seen from behind
//! on its pad. Turning the body aims (the pad the frog would land on
//! lights up, with a dotted arc to it); jumping in place hops; crouching
//! low, then jumping, is a big leap (two rows, or over wide water, through
//! the fireflies). Buds bloom into water lilies in the frog's colour as it
//! lands, so the pond fills with the family's colours behind them. A
//! dragonfly guide shows the way. A hop into open water is a splash and a
//! swim to the pad: never a miss. With two frogs each has a lane, and they
//! meet on the big lilies, which bloom golden when both are there.
//!
//! The Play Card (the SDK's shared setup, docs/SETUP.md in
//! DadTainment: take a seat, the pond is the middle card, raise a hand; the
//! core's count-in says "Hop home, little frog!") -> the Hop (about two to
//! three minutes) -> Home (the family cheers) -> the End (the core's band:
//! KEEP PLAYING hops the same pond again, GO BACK goes home; nobody
//! choosing for a while: back to the card).
//!
//! The 3D scene is the engine's 3D tier (docs/SDK3D.md in DadTainment);
//! an older core gets a polite message. The quality governor (quality.rs)
//! starts the phone at Low and steps down on sustained frame load or heat.
//!
//! Start options (DAD_GAME_ARGS on the desktop): `pond=sunny|creek|night`,
//! `quality=0..3` (pin a tier), `stats=1` (log the tier and the frame
//! load), `skip=<row>` (start the frogs that far along), `splash=1` (the
//! desktop's bots hop into wide water, to see the splash and the swim).

mod art;
mod frog;
mod gesture;
mod pond;
mod quality;
mod shaders;
mod world;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Camera3, Card, Quat, Vec3, look_rotation};
use dadtainment_sdk::ui::{
    Announcer, Bob, CardEvent, Opt, PLAYER_COLORS, PlayCard, Step, cream, gold, muted,
    player_light, player_name, z,
};
use dadtainment_sdk::{Color, Ctx, Game, Music, Node, Shape, Tf, Vec2, export_game, mix};

use frog::{Autopilot, Event, Hop, Intent, Phase};
use gesture::{Reader, ema};
use pond::{Kind, PadKind, Pond, Spec};
use quality::Governor;
use world::World;

const MAX_FROGS: usize = 2;
/// The family cheering, then the end.
const HOME_SECS: f32 = 6.0;
/// The end card alone this long, then the core's end band over it.
const END_INPUT_DELAY: f32 = 2.5;
/// Spoken praise at most this often.
const PRAISE_EVERY: f32 = 4.5;
/// The card's pond cards.
const CARD: Vec2 = Vec2::new(380.0, 200.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    NoEngine,
    /// The Play Card (the pond, the ready check, the core's count-in).
    Title,
    Hop,
    Home,
    End,
}

/// The Play Card: one step, the pond (the middle card is the choice).
fn play_card(kind: Kind) -> PlayCard {
    let mut ponds = Step::group("pond", "Which pond?");
    for k in Kind::ALL {
        ponds = ponds.option(
            Opt::new(k.id(), k.name())
                .blurb(k.blurb())
                .image(k.card_image())
                .how("Jump to hop! Crouch low, then jump BIG"),
        );
    }
    PlayCard::new("Be a frog! Hop across the pond to the frog family's home.")
        .title(&[
            ("LILY", Color::srgb(1.0, 0.72, 0.82)),
            ("HOP", pond_green()),
        ])
        .start_line("Hop home, little frog!", "Hop home together, little frogs!")
        .card_size(CARD)
        .step(ponds.default_id(kind.id()))
}

/// The play screen's words and markers.
struct Hud {
    nodes: Vec<Node>,
    count: Node,
    mine: [Node; MAX_FROGS],
    prompt: Node,
    markers: [Node; MAX_FROGS],
    shown: (u32, u32, [u32; MAX_FROGS], String),
    track: (f32, f32),
}

/// A little water lily, for the HUD.
fn lily_icon(s: &mut Shape, c: Vec2, r: f32, petal: Color) {
    for k in 0..8 {
        let a = k as f32 / 8.0 * std::f32::consts::TAU;
        let d = Vec2::from_angle(a);
        s.ellipse_with(c + d * r * 0.55, Vec2::splat(r * 0.42), |q| {
            mix(Color::WHITE, petal, ((q - c).length() / r).min(1.0))
        });
    }
    s.circle(c, r * 0.3, Color::srgb(1.0, 0.82, 0.25));
}

/// A rounded glassy panel with a rim (the HUD's chips, the end card).
fn panel(size: Vec2, rim: Color) -> Shape {
    let mut s = Shape::new();
    let r = (size.y * 0.5).min(40.0);
    s.rounded_rect(
        Vec2::ZERO,
        size + Vec2::splat(6.0),
        r + 3.0,
        rim.with_alpha(0.9),
        mix(rim, Color::BLACK, 0.4).with_alpha(0.9),
    );
    s.rounded_rect(
        Vec2::ZERO,
        size,
        r,
        Color::srgba(0.08, 0.2, 0.16, 0.82),
        Color::srgba(0.03, 0.1, 0.08, 0.86),
    );
    s
}

fn pond_green() -> Color {
    Color::srgb(0.45, 0.85, 0.55)
}

struct LilyHop {
    state: State,
    clock: f32,
    round: u32,
    kind: Kind,
    hop: Hop,
    world: Option<World>,
    slots: Vec<usize>,
    readers: [Reader; MAX_FROGS],
    pilots: [Autopilot; MAX_FROGS],
    quality: Governor,
    cam: Camera3,
    cam_init: bool,
    events: Vec<Event>,
    stats: bool,
    stats_clock: f32,
    skip: usize,
    /// The bots hop into wide water instead of leaping (`splash=1`).
    splashy: bool,
    praise_cool: f32,
    /// Sound cool-downs: land, bloom, firefly, splash.
    gaps: [f32; 4],
    first_landed: bool,
    // 2D
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    announcer: Announcer,
    card: PlayCard,
    /// The core's end band has been asked for this round.
    ended: bool,
    hud: Option<Hud>,
    _music: Option<Music>,
    ambience: Option<Music>,
}

impl LilyHop {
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
            ctx.log(&format!("lily-pond: {next:?} at {:.1} s", ctx.time()));
        }
        match next {
            State::NoEngine => self.enter_no_engine(ctx),
            State::Title => self.enter_title(ctx),
            State::Hop => self.enter_hop(ctx),
            State::Home => self.enter_home(ctx),
            State::End => self.enter_end(ctx),
        }
    }

    // ---- screens ------------------------------------------------------

    fn enter_no_engine(&mut self, ctx: &mut Ctx) {
        ctx.seats(op::SEATS_HIDDEN);
        self.bob(ctx, "LILY HOP", 130.0, gold(), Vec2::new(0.0, 200.0), 0.0);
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
            "Please update the app, then come back and hop!",
            40.0,
            Color::srgb(0.85, 1.0, 0.9),
            4.0,
            Vec2::new(0.0, -50.0),
            z::HUD,
        );
    }

    /// Behind the Play Card (it draws the title, the goal, the ponds and
    /// runs the seats and the ready check): the pond, live, the frog in
    /// the middle (the camera keeps it there).
    fn enter_title(&mut self, ctx: &mut Ctx) {
        ctx.seat_limit(MAX_FROGS);
        ctx.avatar_fade(false);
        if let Some(k) = self.card.answer("pond").and_then(Kind::from_arg) {
            self.kind = k;
        }
        self.new_round(ctx);
        self.ambience(ctx);
    }

    /// The card's start (after the core's count-in, which carried our
    /// line): the round, at once.
    fn begin(&mut self, ctx: &mut Ctx) {
        if let Some(k) = self.card.answer("pond").and_then(Kind::from_arg) {
            if k != self.kind {
                self.kind = k;
                self.ambience(ctx);
            }
        }
        self.new_round(ctx);
        // Everyone just raised a hand facing the TV: their neutral facing.
        for &s in &self.slots {
            if let Some(b) = ctx.player(s) {
                self.readers[s].calibrate(&b);
            }
        }
        self.go(ctx, State::Hop);
    }

    fn enter_hop(&mut self, ctx: &mut Ctx) {
        let half = ctx.field() * 0.5;
        let mut nodes = Vec::new();
        // The count (with the fireflies on the evening ponds: a wider chip).
        let wide = !self.hop.pond.fireflies.is_empty();
        let w = if wide { 560.0 } else { 400.0 };
        let chip = ctx.mesh(&panel(Vec2::new(w, 84.0), pond_green()), false);
        nodes.push(ctx.spawn_mesh(
            chip,
            None,
            Tf::at(-half.x + 45.0 + w * 0.5, half.y - 62.0, z::HUD),
        ));
        let mut icon = Shape::new();
        lily_icon(&mut icon, Vec2::ZERO, 26.0, Color::srgb(1.0, 0.5, 0.7));
        let im = ctx.mesh(&icon, false);
        nodes.push(ctx.spawn_mesh(
            im,
            None,
            Tf::at(-half.x + 90.0, half.y - 62.0, z::HUD + 0.5),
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
        let mine = std::array::from_fn(|k| {
            ctx.spawn_text(
                "",
                38.0,
                player_light(k),
                4.0,
                None,
                Tf::at(-half.x + 140.0 + k as f32 * 200.0, half.y - 140.0, z::HUD),
            )
        });
        let prompt = ctx.spawn_text(
            "",
            54.0,
            cream(),
            6.0,
            None,
            Tf::at(0.0, half.y - 150.0, z::HUD),
        );
        // The way home, at the top in the middle: a line of little pads,
        // the home lily at the end, a dot for each frog.
        let (x0, x1) = (-200.0, 200.0);
        let y = half.y - 52.0;
        let mut track = Shape::new();
        track.rounded_rect(
            Vec2::new((x0 + x1) * 0.5, y),
            Vec2::new(x1 - x0 + 70.0, 54.0),
            27.0,
            Color::srgba(0.05, 0.15, 0.12, 0.75),
            Color::srgba(0.03, 0.1, 0.08, 0.8),
        );
        for k in 0..9 {
            let x = x0 + (x1 - x0) * k as f32 / 9.0;
            track.ellipse(
                Vec2::new(x, y - 4.0),
                Vec2::new(13.0, 6.0),
                Color::srgb(0.3, 0.62, 0.26),
            );
        }
        lily_icon(
            &mut track,
            Vec2::new(x1, y),
            20.0,
            Color::srgb(1.0, 0.78, 0.25),
        );
        let tm = ctx.mesh(&track, false);
        nodes.push(ctx.spawn_mesh(tm, None, Tf::at(0.0, 0.0, z::HUD)));
        let markers = std::array::from_fn(|k| {
            let mut s = Shape::new();
            s.circle(Vec2::ZERO, 15.0, Color::WHITE);
            s.circle(Vec2::ZERO, 12.0, PLAYER_COLORS[k]);
            let m = ctx.mesh(&s, false);
            ctx.spawn_mesh(m, None, Tf::at(x0, y + 4.0, z::HUD + 0.6))
        });
        nodes.extend([count, prompt]);
        nodes.extend(mine);
        nodes.extend(markers);
        self.hud = Some(Hud {
            nodes,
            count,
            mine,
            prompt,
            markers,
            shown: (u32::MAX, u32::MAX, [u32::MAX; MAX_FROGS], String::from("-")),
            track: (x0, x1),
        });
        ctx.sound("core:go", 0.5);
    }

    fn enter_home(&mut self, ctx: &mut Ctx) {
        let together = self.hop.frogs.len() > 1;
        self.announcer.say(
            ctx,
            if together { "Home together!" } else { "Home!" },
            gold(),
            110.0,
            300.0,
            3.2,
        );
        ctx.sound("home.wav", 0.6);
        ctx.sound("core:cheer", 0.35);
    }

    fn enter_end(&mut self, ctx: &mut Ctx) {
        ctx.sound("core:fanfare", 0.45);
        let together = self.hop.frogs.len() > 1;
        let card = ctx.mesh(&panel(Vec2::new(1060.0, 520.0), pond_green()), false);
        let c = ctx.spawn_mesh(card, None, Tf::at(0.0, 130.0, z::OVERLAY - 1.0));
        self.screen.push(c);
        self.label(
            ctx,
            "What a hop!",
            96.0,
            Color::srgb(0.85, 1.0, 0.9),
            8.0,
            Vec2::new(0.0, 310.0),
            z::OVERLAY,
        );
        // The cheer leads; the counts are small, muted details under it,
        // and a count of zero is left out.
        let cheer = if together {
            "You hopped all the way home together!"
        } else {
            "You hopped all the way home!"
        };
        self.label(
            ctx,
            cheer,
            54.0,
            Color::srgb(1.0, 0.72, 0.85),
            6.0,
            Vec2::new(0.0, 215.0),
            z::OVERLAY,
        );
        self.label(
            ctx,
            "The frog family is so happy you're home!",
            40.0,
            cream(),
            4.0,
            Vec2::new(0.0, 150.0),
            z::OVERLAY,
        );
        let mut lines = Vec::new();
        if self.hop.blooms > 0 {
            let n = self.hop.blooms;
            lines.push(format!(
                "{n} {} bloomed{}",
                if n == 1 { "flower" } else { "flowers" },
                if together { " together" } else { "" }
            ));
        }
        if self.hop.fireflies > 0 {
            lines.push(format!(
                "{} {} came to light the way",
                self.hop.fireflies,
                if self.hop.fireflies == 1 {
                    "firefly"
                } else {
                    "fireflies"
                }
            ));
        }
        if together && self.hop.together > 0 {
            lines.push(format!(
                "{} big {} bloomed golden together",
                self.hop.together,
                if self.hop.together == 1 {
                    "lily"
                } else {
                    "lilies"
                }
            ));
        }
        for (k, l) in lines.iter().enumerate() {
            self.label(
                ctx,
                l,
                30.0,
                muted(),
                3.0,
                Vec2::new(0.0, 85.0 - k as f32 * 42.0),
                z::OVERLAY,
            );
        }
        // (Each frog's own count side by side read as a comparison: gone
        // with the move to the Play Card. The blooms' colours already show
        // whose flowers they are. The choices are the core's end band.)
    }

    // ---- the round ------------------------------------------------------

    /// Who plays: everyone seated (at most two), left to right.
    fn seated(ctx: &Ctx) -> Vec<usize> {
        let mut s: Vec<usize> = ctx
            .players()
            .map(|b| b.slot)
            .filter(|&s| s < MAX_FROGS)
            .collect();
        s.sort_unstable();
        if s.is_empty() {
            s.push(0);
        }
        s
    }

    fn new_round(&mut self, ctx: &mut Ctx) {
        self.slots = Self::seated(ctx);
        let pond = Pond::new(self.kind, self.slots.len(), self.round);
        self.hop = Hop::new(pond, &self.slots);
        if self.skip > 0 {
            self.hop.skip_to(self.skip);
        }
        self.readers = Default::default();
        self.pilots = std::array::from_fn(|k| Autopilot::new(self.round * 13 + k as u32 + 1));
        for p in &mut self.pilots {
            p.splashy = self.splashy;
        }
        self.events.clear();
        self.cam_init = false;
        self.first_landed = false;
        if let Some(w) = self.world.as_mut() {
            w.set_pond_kind(ctx, &self.hop.pond);
            w.show_frogs(ctx, &self.hop);
        }
        // The players' own 3D figures wait under the pond (on, so the 2D
        // avatars stay hidden).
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
                rim: 0.0,
                outline: 0.0,
                variant: 255,
                flags: 0,
            },
        );
        for s in 0..MAX_FROGS {
            ctx.avatar3d_place(s, Vec3::new(0.0, -40.0, 10.0), Quat::IDENTITY, 1.0, 0.0);
        }
    }

    /// Someone sat down or left: the title starts afresh;
    /// mid-hop a newcomer's frog appears (a free lane, or beside the other
    /// frog), a leaver's frog goes. After the hop it waits for the next.
    fn reseat(&mut self, ctx: &mut Ctx) {
        let now = Self::seated(ctx);
        if now == self.slots {
            return;
        }
        // Nobody has hopped yet: still a safe moment to lay the pond out
        // afresh for the new count (a lane each for two).
        let unstarted = self.state == State::Hop
            && self
                .hop
                .frogs
                .iter()
                .all(|f| f.sitting() && self.hop.pond.pads[f.pad].row == 0);
        match self.state {
            _ if unstarted => {
                self.new_round(ctx);
                for &s in &self.slots {
                    if let Some(b) = ctx.player(s) {
                        self.readers[s].calibrate(&b);
                    }
                }
            }
            State::Title => self.new_round(ctx),
            State::Hop => {
                let mut ev = std::mem::take(&mut self.events);
                for s in self.slots.clone() {
                    if !now.contains(&s) {
                        self.hop.leave(s, &mut ev);
                    }
                }
                for &s in &now {
                    if !self.slots.contains(&s) {
                        self.hop.join(s);
                        self.readers[s] = Reader::default();
                        self.pilots[s] = Autopilot::new(s as u32 + 40);
                        if let Some(b) = ctx.player(s) {
                            self.readers[s].calibrate(&b);
                        }
                    }
                }
                self.events = ev;
                self.slots = now;
                if let Some(w) = self.world.as_mut() {
                    w.show_frogs(ctx, &self.hop);
                }
            }
            _ => {}
        }
    }

    /// This frame's intents, from the poses or the autopilot.
    fn intents(&mut self, ctx: &mut Ctx) -> Vec<Intent> {
        let dt = ctx.dt();
        let auto = ctx.autoplay();
        let mut out = Vec::with_capacity(self.hop.frogs.len());
        for i in 0..self.hop.frogs.len() {
            let slot = self.hop.frogs[i].slot;
            if auto {
                out.push(self.pilots[slot.min(MAX_FROGS - 1)].intent(&self.hop, i, dt));
                continue;
            }
            let r = &mut self.readers[slot.min(MAX_FROGS - 1)];
            if let Some(b) = ctx.player(slot) {
                r.update(&b, dt);
            }
            out.push(Intent {
                jump: r.jump,
                aim: r.aim,
                crouch: r.crouch,
                charged: r.charged,
                croak: r.croak,
            });
        }
        out
    }

    fn step_hop(&mut self, ctx: &mut Ctx, play: bool) {
        let dt = ctx.dt();
        let mut intents = self.intents(ctx);
        let mut events = std::mem::take(&mut self.events);
        if !play {
            // Warming up (the title) and after: turning and
            // crouching show, a jump is a hop on the spot.
            for f in self.hop.frogs.iter_mut() {
                f.waiting = true;
                f.idle = 0.0;
            }
            for it in intents.iter_mut() {
                it.charged = false;
            }
        }
        self.hop.step(&intents, dt, &mut events);
        if !play {
            for f in self.hop.frogs.iter_mut() {
                f.waiting = false;
            }
        }
        for g in &mut self.gaps {
            *g -= dt;
        }
        self.praise_cool -= dt;
        for e in &events {
            self.on_event(ctx, e);
        }
        events.clear();
        self.events = events;
    }

    fn sound(&mut self, ctx: &mut Ctx, which: usize, gap: f32, asset: &str, vol: f32) {
        if self.gaps[which] <= 0.0 {
            self.gaps[which] = gap;
            ctx.sound(asset, vol);
        }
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
        self.announcer.say(ctx, line, color, 66.0, 150.0, 1.5);
    }

    fn on_event(&mut self, ctx: &mut Ctx, e: &Event) {
        if let Some(w) = self.world.as_mut() {
            w.event(ctx, e, &self.hop);
        }
        let playing = self.state == State::Hop;
        match *e {
            Event::Jump { leap, help, .. } => {
                ctx.sound(
                    if leap { "leap.wav" } else { "hop.wav" },
                    if leap { 0.55 } else { 0.4 },
                );
                if help && playing {
                    ctx.sound("guide.wav", 0.35);
                }
            }
            Event::Land { leap, pad, .. } => {
                self.sound(ctx, 0, 0.15, "land.wav", 0.45);
                if playing && leap && self.hop.pond.pads[pad].kind == PadKind::Golden {
                    self.praise(ctx, "What a big leap!", gold(), true);
                }
                self.first_landed = true;
            }
            Event::Climb { .. } => self.sound(ctx, 0, 0.15, "land.wav", 0.35),
            Event::Bloom { slot, .. } => {
                self.sound(ctx, 1, 0.25, "bloom.wav", 0.5);
                if playing {
                    let line = [
                        "Pretty!",
                        "It bloomed!",
                        "Lovely flower!",
                        "Look at it bloom!",
                    ][(self.hop.blooms as usize) % 4];
                    self.praise(ctx, line, player_light(slot), false);
                }
            }
            Event::BigBloom { together, .. } => {
                ctx.sound("together.wav", 0.55);
                self.praise(
                    ctx,
                    if together {
                        "Together! A golden lily!"
                    } else {
                        "A golden lily!"
                    },
                    gold(),
                    true,
                );
            }
            Event::Firefly { .. } => self.sound(ctx, 2, 0.12, "firefly.wav", 0.4),
            Event::Splash { .. } => {
                if self.stats {
                    ctx.log(&format!("lily-pond: splash at {:.1} s", ctx.time()));
                }
                self.sound(ctx, 3, 0.3, "splash.wav", 0.55);
                if playing {
                    self.praise(
                        ctx,
                        "Splash! Swim, little frog!",
                        Color::srgb(0.75, 0.92, 1.0),
                        true,
                    );
                }
            }
            Event::Spot { .. } => ctx.sound("hop.wav", 0.25),
            Event::Croak { .. } => ctx.sound("croak.wav", 0.5),
            Event::Home { .. } | Event::AllHome => {}
        }
    }

    // ---- the camera ------------------------------------------------------

    /// Behind and above the frogs, looking on over the pond: calm, it
    /// follows the frog furthest back (so nobody leaves the picture), and
    /// pulls back when the two are apart.
    fn chase(&mut self, ctx: &mut Ctx) {
        let frogs = &self.hop.frogs;
        if frogs.is_empty() {
            return;
        }
        // Where each frog is headed: the camera sets off for the landing
        // as the frog jumps (calm, no chasing the arc).
        let at: Vec<Vec3> = frogs
            .iter()
            .map(|f| match f.phase {
                Phase::Air { to, .. } => to,
                Phase::Swim { pad } => {
                    let p = self.hop.pond.pads[pad].pos(self.hop.time);
                    Vec3::new(p.x, 0.0, p.y)
                }
                _ => f.pos,
            })
            .collect();
        let n = at.len() as f32;
        let mean = at.iter().copied().sum::<Vec3>() / n;
        let back_z = at.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        let spread_z = at.iter().map(|p| (p.z - back_z).abs()).fold(0.0, f32::max);
        let spread_x = at.iter().map(|p| (p.x - mean.x).abs()).fold(0.0, f32::max);
        let fz = back_z * 0.6 + mean.z * 0.4;
        let row = frogs
            .iter()
            .map(|f| f.row(&self.hop.pond))
            .min()
            .unwrap_or(0);
        let wide = self
            .hop
            .pond
            .rows
            .get(row + 1)
            .is_some_and(|r| r.spec == Spec::Wide);
        let lane_x = if self.hop.pond.lanes == 2 {
            pond::centre_x(fz)
        } else {
            mean.x * 0.75 + pond::centre_x(fz) * 0.25
        };
        // (Closer and lower than at first, 4.3 m back, 2.25 m up at 54°:
        // that left the frog only about 1/12 of the screen tall.)
        let back = 3.3
            + spread_z * 0.55
            + (spread_x * 2.0 - 5.0).max(0.0) * 0.5
            + if wide { 0.6 } else { 0.0 };
        let want = Vec3::new(lane_x, 1.8 + spread_z * 0.2 + back * 0.05, fz + back);
        let look = Vec3::new(lane_x, 0.1, fz - 5.0 - if wide { 1.0 } else { 0.0 });
        self.place_camera(ctx, want, look, 50.0, 0.6);
    }

    fn place_camera(&mut self, ctx: &mut Ctx, want: Vec3, look: Vec3, fov: f32, tau: f32) {
        let dt = ctx.dt();
        if !self.cam_init {
            self.cam_init = true;
            self.cam.pos = want;
            self.cam.rot = look_rotation(look - want, Vec3::Y);
            self.cam.fov_y_deg = fov;
        }
        let k = 1.0 - (-dt / tau.max(0.01)).exp();
        self.cam.pos = self.cam.pos.lerp(want, k);
        let target = look_rotation(look - self.cam.pos, Vec3::Y);
        self.cam.rot = self.cam.rot.slerp(target, k);
        self.cam.fov_y_deg = ema(self.cam.fov_y_deg, fov, dt, tau);
        self.cam.near = 0.1;
        self.cam.far = 700.0;
        self.cam.layers = world::L_MAIN | world::L_REFL;
        ctx.camera3d(&self.cam);
    }

    /// Where the guide hovers: over the pad the frog furthest behind
    /// should hop to next (the golden lotus over wide water).
    fn guide(&self) -> Option<Vec3> {
        let hop = &self.hop;
        let i = (0..hop.frogs.len())
            .filter(|&i| !hop.frogs[i].home)
            .min_by_key(|&i| hop.frogs[i].row(&hop.pond))?;
        let (pad, ..) = hop.suggest(i)?;
        let p = hop.spot(i, pad);
        let lift = if hop.pond.pads[pad].kind == PadKind::Golden {
            1.3
        } else {
            0.95
        };
        Some(Vec3::new(p.x, lift, p.y))
    }

    fn frame3d(&mut self, ctx: &mut Ctx, aiming: bool) {
        let guide = if matches!(self.state, State::Hop | State::Title) {
            self.guide()
        } else {
            None
        };
        let cam = self.cam;
        if let Some(w) = self.world.as_mut() {
            w.update(ctx, &self.hop, &cam, guide, aiming);
        }
        if self.stats {
            self.stats_clock += ctx.dt();
            if self.stats_clock > 2.0 {
                self.stats_clock = 0.0;
                let rows: Vec<String> = self
                    .hop
                    .frogs
                    .iter()
                    .map(|f| format!("{} row {}", player_name(f.slot), f.row(&self.hop.pond)))
                    .collect();
                ctx.log(&format!(
                    "lily-pond: tier {}, frame load {:.2}, {:.0} s, {} blooms, {} fireflies, {}",
                    self.quality.tier().name,
                    ctx.frame_load(),
                    self.hop.time,
                    self.hop.blooms,
                    self.hop.fireflies,
                    rows.join(", ")
                ));
            }
        }
    }

    // ---- the play screen ---------------------------------------------------

    fn hud(&mut self, ctx: &mut Ctx) {
        let prompt = self.prompt(ctx);
        let Some(h) = self.hud.as_mut() else { return };
        let counts = (self.hop.blooms, self.hop.fireflies);
        if (h.shown.0, h.shown.1) != counts {
            let word = if counts.0 == 1 { "flower" } else { "flowers" };
            // Fireflies once there are some (the creek's come out late).
            // (A count of zero isn't shown: each appears with its first.)
            let mut parts = Vec::new();
            if counts.0 > 0 {
                parts.push(format!("{} {word}", counts.0));
            }
            if counts.1 > 0 {
                parts.push(format!(
                    "{} {}",
                    counts.1,
                    if counts.1 == 1 {
                        "firefly"
                    } else {
                        "fireflies"
                    }
                ));
            }
            ctx.set_text(h.count, &parts.join("  "));
            h.shown.0 = counts.0;
            h.shown.1 = counts.1;
        }
        // During play only the shared count shows (each frog's flowers,
        // side by side, read as a race); the
        // blooms' colours already show who woke which. Each frog's own
        // count stays a small detail on the end card.
        for s in 0..MAX_FROGS {
            let mine = u32::MAX - 1;
            if h.shown.2[s] != mine {
                h.shown.2[s] = mine;
                let text = if mine == u32::MAX - 1 || mine == 0 {
                    String::new()
                } else {
                    format!("{}: {mine}", player_name(s))
                };
                ctx.set_text(h.mine[s], &text);
            }
        }
        if h.shown.3 != prompt {
            ctx.set_text(h.prompt, &prompt);
            h.shown.3 = prompt;
        }
        // The frogs' dots along the way home.
        let len = self.hop.pond.length.max(1.0);
        let (x0, x1) = h.track;
        let half = ctx.field() * 0.5;
        for s in 0..MAX_FROGS {
            match self.hop.frogs.iter().find(|f| f.slot == s) {
                Some(f) => {
                    let k = (-f.pos.z / len).clamp(0.0, 1.0);
                    let lift = if self.hop.frogs.len() > 1 {
                        if s == 0 { 8.0 } else { -8.0 }
                    } else {
                        0.0
                    };
                    ctx.set_transform(
                        h.markers[s],
                        Tf::at(x0 + (x1 - x0) * k, half.y - 48.0 + lift, z::HUD + 0.6),
                    );
                }
                None => ctx.set_transform(h.markers[s], Tf::at(-5000.0, 0.0, z::HUD)),
            }
        }
    }

    /// What to do now: the first hops teach; wide water asks for a big
    /// leap; a meeting lily asks the other frog to come.
    fn prompt(&self, ctx: &Ctx) -> String {
        let hop = &self.hop;
        if hop.done {
            return String::new();
        }
        // A frog waiting on a big lily: call the other one by colour.
        if let Some(w) = hop.frogs.iter().find(|f| f.waiting) {
            if let Some(o) = hop.frogs.iter().find(|f| f.slot != w.slot && !f.waiting) {
                return format!("{}, hop to the big lily!", player_name(o.slot));
            }
        }
        for f in &hop.frogs {
            if !f.sitting() {
                continue;
            }
            let row = hop.pond.pads[f.pad].row;
            if hop
                .pond
                .rows
                .get(row + 1)
                .is_some_and(|r| r.spec == Spec::Wide)
            {
                return if f.charged {
                    "Now JUMP!".into()
                } else {
                    "Wide water! Crouch down low... then jump BIG!".into()
                };
            }
        }
        if !self.first_landed {
            return "Jump to hop to the lily pad!".into();
        }
        let row = hop
            .frogs
            .iter()
            .map(|f| hop.pond.pads[f.pad].row)
            .max()
            .unwrap_or(0);
        if row <= 4
            && hop
                .pond
                .rows
                .get(row + 1)
                .is_some_and(|r| matches!(r.spec, Spec::Two | Spec::Three))
        {
            return "Turn your body to choose a lily pad".into();
        }
        if !ctx.autoplay() && hop.frogs.iter().all(|f| f.idle > 7.0 && f.sitting()) {
            return "Jump to hop!".into();
        }
        if row + 1 < hop.pond.rows.len() && hop.pond.rows[row + 1].spec == Spec::Home {
            return "Hop home to the frog family!".into();
        }
        if hop.pond.kind == Kind::Night && row < 9 {
            return "Catch the fireflies!".into();
        }
        String::new()
    }

    fn ambience(&mut self, ctx: &mut Ctx) {
        if let Some(m) = self.ambience.take() {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        let name = if self.kind == Kind::Night {
            "night.wav"
        } else {
            "pond.wav"
        };
        self.ambience = Some(ctx.music(name, 0.35, true));
    }

    fn make_world(&mut self, ctx: &mut Ctx) {
        let w = World::new(ctx, self.quality.tier(), &self.hop.pond);
        self.world = Some(w);
    }

    // ---- per state ----------------------------------------------------

    fn title(&mut self, ctx: &mut Ctx) {
        self.step_hop(ctx, false);
        // A slow drift behind the start, the pond leading away.
        let t = self.clock;
        let x = pond::centre_x(0.0);
        // (Looking down a little: the frog sits between the ponds above and
        // the how-to below.)
        let pos = Vec3::new(
            x + 1.6 * (t * 0.13).sin(),
            2.3 + 0.2 * (t * 0.21).sin(),
            4.6 + 0.3 * (t * 0.09).cos(),
        );
        self.place_camera(ctx, pos, Vec3::new(x, -1.3, -9.0), 52.0, 1.2);
    }

    /// The card turned to another pond: show it live behind the card.
    fn preview(&mut self, ctx: &mut Ctx) {
        if let Some(k) = self
            .card
            .answer("pond")
            .and_then(Kind::from_arg)
            .filter(|&k| k != self.kind)
        {
            self.kind = k;
            ctx.sound("core:join", 0.5);
            self.new_round(ctx);
            self.ambience(ctx);
        }
    }

    fn play(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.step_hop(ctx, true);
        self.chase(ctx);
        self.hud(ctx);
        if self.hop.done {
            self.go(ctx, State::Home);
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
                ctx.log(&format!("lily-pond: quality -> {}", t.name));
            }
        }
    }

    /// The family cheers; the camera swings round to the home lily.
    fn home(&mut self, ctx: &mut Ctx) {
        self.step_hop(ctx, false);
        let pond = &self.hop.pond;
        let c = pond.pads[pond.home].pos(0.0);
        let k = (self.clock / 3.0).min(1.0);
        let e = k * k * (3.0 - 2.0 * k);
        let a = 0.55 * e;
        let r = 5.6 - 1.4 * e;
        let pos = Vec3::new(c.x + a.sin() * r, 2.1 - 0.5 * e, c.y + 0.9 + a.cos() * r);
        self.place_camera(ctx, pos, Vec3::new(c.x, 0.45, c.y - 0.4), 50.0, 0.8);
        // The frogs croak for joy now and then.
        let before = self.clock - ctx.dt();
        if (before * 1.3).floor() != (self.clock * 1.3).floor()
            && self.clock < HOME_SECS - 1.0
            && !self.hop.frogs.is_empty()
        {
            let slot = self.hop.frogs[(self.clock * 1.3) as usize % self.hop.frogs.len()].slot;
            if let Some(w) = self.world.as_mut() {
                w.event(ctx, &Event::Croak { slot }, &self.hop);
            }
            ctx.sound("croak.wav", 0.35);
        }
        if self.clock > HOME_SECS {
            self.go(ctx, State::End);
        }
    }

    fn end(&mut self, ctx: &mut Ctx) {
        self.step_hop(ctx, false);
        // The core's end band (KEEP PLAYING: the same pond again; GO BACK:
        // home; its quiet time-out: back to the card), once the cheer has
        // had its moment.
        if !self.ended && self.clock >= END_INPUT_DELAY {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }
}

impl Game for LilyHop {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let pinned = ctx.arg("quality").and_then(|q| q.parse().ok());
        let kind = ctx
            .arg("pond")
            .and_then(Kind::from_arg)
            .unwrap_or(Kind::Sunny);
        let mut game = LilyHop {
            state: State::Title,
            clock: 0.0,
            round: 0,
            kind,
            hop: Hop::new(Pond::new(kind, 1, 0), &[0]),
            world: None,
            slots: vec![0],
            readers: Default::default(),
            pilots: [Autopilot::new(1), Autopilot::new(2)],
            quality: Governor::new(ctx.phone(), pinned),
            cam: Camera3::default(),
            cam_init: false,
            events: Vec::new(),
            stats: ctx.arg("stats") == Some("1"),
            stats_clock: 0.0,
            skip: ctx.arg("skip").and_then(|v| v.parse().ok()).unwrap_or(0),
            splashy: ctx.arg("splash") == Some("1"),
            praise_cool: 0.0,
            gaps: [0.0; 4],
            first_landed: false,
            screen: Vec::new(),
            bobs: Vec::new(),
            announcer: Announcer::default(),
            card: play_card(kind),
            ended: false,
            hud: None,
            _music: None,
            ambience: None,
        };
        if !ctx.has_3d() {
            game.go(ctx, State::NoEngine);
            return game;
        }
        game._music = Some(ctx.music("music.wav", 0.24, true));
        game.make_world(ctx);
        // The card opens on the pond kept for this session (else the
        // `pond=` start option, else the sunny pond).
        game.card.open(ctx);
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
        // The Play Card: the pond, the start (after the core's count-in),
        // KEEP PLAYING (the same pond again), back to the card.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => {
                if self.state != State::Title {
                    self.round += 1;
                }
                self.begin(ctx);
            }
            Some(CardEvent::Changed(_)) => self.preview(ctx),
            // KEEP PLAYING: the results go while the core counts in.
            Some(CardEvent::Replaying) => {
                for n in self.screen.drain(..) {
                    ctx.despawn(n);
                }
                self.announcer.clear(ctx);
            }
            Some(CardEvent::ToCard) => {
                self.round += 1;
                self.go(ctx, State::Title);
            }
            _ => {}
        }
        self.announcer.update(ctx);
        // Seats change at once (a late joiner plays from this frame).
        if ctx.players_changed() || Self::seated(ctx) != self.slots {
            self.reseat(ctx);
        }
        match self.state {
            State::Title => self.title(ctx),
            State::Hop => self.play(ctx),
            State::Home => self.home(ctx),
            State::End => self.end(ctx),
            State::NoEngine => {}
        }
        let aiming = self.state == State::Hop;
        self.frame3d(ctx, aiming);
    }
}

export_game!(LilyHop);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pond_has_a_name_a_blurb_and_an_arg() {
        for k in Kind::ALL {
            assert!(!k.name().is_empty() && !k.blurb().is_empty());
        }
        assert_eq!(Kind::from_arg("night"), Some(Kind::Night));
        assert_eq!(Kind::from_arg("moon"), None);
        for k in Kind::ALL {
            assert_eq!(Kind::from_arg(k.id()), Some(k));
        }
    }

    #[test]
    fn the_play_card_asks_for_the_pond_and_opens_on_the_start_option() {
        let card = play_card(Kind::Creek);
        let rail = card.rail();
        // One step, the pond: three cards on a carousel, the last step (the
        // middle card is the choice; the ready check starts).
        assert_eq!(rail.live_steps(), vec![0]);
        assert_eq!(rail.steps[0].options.len(), 3);
        assert!(
            rail.steps[0]
                .options
                .iter()
                .all(|o| o.image.is_some() && Kind::from_arg(&o.id).is_some())
        );
        assert_eq!(card.answer("pond"), Some("creek"));
    }

    #[test]
    fn a_skipped_start_lands_the_frogs_further_on() {
        let mut hop = Hop::new(Pond::new(Kind::Sunny, 2, 0), &[0, 1]);
        hop.skip_to(12);
        for f in &hop.frogs {
            assert!(hop.pond.pads[f.pad].row >= 10);
            assert!(f.sitting());
        }
    }
}
