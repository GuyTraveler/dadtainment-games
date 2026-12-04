//! Slipstream: kart racing, open-wheel racing sized down to go-karts,
//! realistic and gritty, on three original circuits (package id `racing`;
//! design notes in docs/SLIPSTREAM.md). Each player races as an individual against three computer
//! challengers. Nothing shows a position or an order, and players are
//! never compared: the race celebrates overtakes, good lines, the kerbs,
//! clean sectors, personal bests and every finish.
//!
//! Controls: march in place for the throttle (the kart cruises on its own
//! when you stop, so nobody is ever stuck); turn your body to steer across
//! the road (square to the TV the kart follows the road). The line is the
//! skill: the yellow chevrons mark the turn-in, the green ones the apex at
//! the inside kerb, the white ones the exit.
//!
//! The shared Play Card: the circuit (Harbour first, Oakwood Parkland,
//! Ridgeback Hill), then each player's ride (Gentle or Lively). After the
//! core's count-in: the start lights, about two and a half minutes of
//! racing, the finish, then the core's KEEP PLAYING / GO BACK. Solo is
//! full screen; two players each get a half (Red on the left).
//!
//! Start options (DAD_GAME_ARGS on the desktop): `quality=0..3`,
//! `stats=1`, `track=harbour|parkland|ridge` (the card's answer),
//! `laps=<n>`, `at=<secs>` (skip into the race: the lights already out and
//! every kart that far on, for captures), `shot=card` (no card: a slow
//! orbit for the card pictures).

mod driver;
mod fx;
mod geom;
mod hud;
mod kart;
mod quality;
mod race;
mod scenery;
mod track;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Camera3, Mood, Quat, Tf3, Vec3, look_rotation};
use dadtainment_sdk::ui::{CardEvent, Opt, PlayCard, Step, z};
use dadtainment_sdk::{Color, Ctx, Game, Node, Tf, Vec2, Voice, export_game};

use driver::Reader;
use hud::{Lights, Panel, Toast, View, amber, cream, team};
use kart::KartNode;
use quality::Governor;
use race::{Assist, Event, Input, Mark, Race, Who};
use scenery::World;
use track::{Id, Track};

/// The game's name, in one place (with manifest.json's "title").
pub const TITLE: &str = "Slipstream";
const MAX_PLAYERS: usize = 2;
const TRACK: &str = "track";
const RIDE: &str = "ride";
/// The start lights: the first after this, one every LIGHT_STEP, out
/// LIGHTS_HOLD after the fifth.
const LIGHTS_FROM: f32 = 0.8;
const LIGHT_STEP: f32 = 0.55;
const LIGHTS_HOLD: f32 = 0.75;
/// Seconds between the last player's finish and the finish scene.
const FINISH_HOLD: f32 = 3.2;
/// The finish: the riders first (their own cheer), then each player's
/// card, then the core's end band.
const CARDS_DELAY: f32 = 2.4;
const RESULTS_INPUT_DELAY: f32 = 4.6;
/// Spoken lines: at least this far apart, never the same twice in a race.
const TALK_GAP: f32 = 20.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    NoEngine,
    Title,
    Race,
    Finish,
}

fn lights_out_at() -> f32 {
    LIGHTS_FROM + 4.0 * LIGHT_STEP + LIGHTS_HOLD
}

/// The Play Card: the circuit (three: a carousel), then each player's ride.
fn play_card() -> PlayCard {
    let mut circuit = Step::group(TRACK, "Which circuit?");
    for id in Id::ALL {
        let d = track::def(id);
        circuit = circuit.option(
            Opt::new(id.key(), &d.short.to_uppercase())
                .blurb(d.conditions)
                .image(&format!("cards/{}.jpg", id.key())),
        );
    }
    let ride = Step::per_player(RIDE, "How do you like to drive?")
        .option(
            Opt::new("gentle", "GENTLE")
                .blurb("Calm steering, the kart helps")
                .image("cards/gentle.jpg"),
        )
        .option(
            Opt::new("lively", "LIVELY")
                .blurb("Quick, sharp steering")
                .image("cards/lively.jpg"),
        )
        .default_id("gentle");
    PlayCard::new("March to race, turn to steer!")
        .title(&[(&TITLE.to_uppercase(), amber())])
        .start_line("Start your engine!", "Start your engines!")
        .step(circuit.default_id("harbour"))
        .step(ride)
}

#[derive(Default)]
struct Talk {
    last: f32,
    said: Vec<&'static str>,
}

type KartAssets = (
    kart::Meshes,
    kart::Mats,
    (
        dadtainment_sdk::MeshId,
        dadtainment_sdk::scene3d::MaterialId,
    ),
);

struct Slipstream {
    state: State,
    clock: f32,
    real: f32,
    card: PlayCard,
    ended: bool,
    gov: Governor,
    stats: bool,
    stats_clock: f32,
    shot_card: bool,
    skip_to: Option<f32>,
    laps_pin: Option<u32>,
    // ---- the circuit
    track_id: Id,
    track: Option<Track>,
    world: Option<World>,
    kmesh: Option<KartAssets>,
    karts: Vec<KartNode>,
    fx: Option<fx::Puffs>,
    // ---- the race
    race: Option<Race>,
    slots: Vec<usize>,
    readers: [Reader; MAX_PLAYERS],
    rides: [Assist; MAX_PLAYERS],
    marching: [f32; MAX_PLAYERS],
    finished_at: Option<f32>,
    // ---- views and 2D
    cams: [Camera3; 2],
    cam_yaw: [f32; 2],
    cam_init: bool,
    /// Each chase camera's lift (0..1) over a kart close beside or
    /// behind yours, so it never fills the view.
    cam_lift: [f32; 2],
    split: bool,
    panels: Vec<Panel>,
    lights: Vec<Lights>,
    screen: Vec<Node>,
    cover: Vec<Node>,
    cards_shown: bool,
    /// The lap a player's last CLEAN SECTOR! showed in (one a lap).
    clean_shown: [i32; MAX_PLAYERS],
    /// The lap a player's last GREAT LINE! words showed in.
    line_shown: [i32; MAX_PLAYERS],
    // ---- sound
    /// The engine: four looping layers (idle to full revs), crossfaded by
    /// the speed of the players' karts.
    engine: Vec<dadtainment_sdk::Music>,
    music: Option<dadtainment_sdk::Music>,
    talk: Talk,
    helmets: [Option<Node>; MAX_PLAYERS],
}

impl Slipstream {
    // ------------------------------------------------------------ helpers

    fn say(&mut self, ctx: &mut Ctx, line: &'static str) {
        if !self.talk.said.is_empty() && self.real - self.talk.last < TALK_GAP {
            return;
        }
        if self.talk.said.contains(&line) {
            return;
        }
        self.talk.last = self.real;
        self.talk.said.push(line);
        ctx.say(line, Voice::Bright);
    }

    fn seated(ctx: &Ctx) -> Vec<usize> {
        let mut s: Vec<usize> = ctx
            .players()
            .map(|b| b.slot)
            .filter(|&s| s < MAX_PLAYERS)
            .collect();
        s.sort_unstable();
        s
    }

    fn read_card(&mut self) {
        if let Some(id) = self.card.answer(TRACK).and_then(Id::from_key) {
            self.track_id = id;
        }
        for s in 0..MAX_PLAYERS {
            if let Some(a) = self.card.seat_answer(RIDE, s).and_then(Assist::from_key) {
                self.rides[s] = a;
            }
        }
    }

    /// Builds (or rebuilds) the circuit's world.
    fn ensure_world(&mut self, ctx: &mut Ctx) {
        if self.track.as_ref().is_some_and(|t| t.id == self.track_id) {
            return;
        }
        if let Some(w) = self.world.take() {
            w.despawn(ctx);
        }
        for k in self.karts.drain(..) {
            ctx.despawn(k.root);
        }
        if let Some(f) = self.fx.take() {
            f.despawn(ctx);
        }
        let t = Track::build(self.track_id);
        let tier = *self.gov.tier();
        let w = World::build(ctx, &t, &tier);
        if self.stats {
            ctx.log(&format!(
                "racing: built {} at tier {}: ~{}k triangles",
                t.def().name,
                tier.name,
                w.tris / 1000
            ));
        }
        if self.kmesh.is_none() {
            let (m, mats) = kart::upload(ctx, false);
            let blob = kart::blob_material(ctx);
            self.kmesh = Some((m, mats, blob));
        }
        self.world = Some(w);
        self.fx = Some(fx::Puffs::new(ctx, tier.puffs, t.def().wet));
        self.track = Some(t);
        self.race = None;
    }

    /// A fresh race (on the grid, lights not yet out) for these seats.
    fn new_race(&mut self, ctx: &mut Ctx) {
        self.ensure_world(ctx);
        let t = self.track.as_ref().unwrap();
        let players: Vec<(usize, Assist)> =
            self.slots.iter().map(|&s| (s, self.rides[s])).collect();
        let players = if players.is_empty() {
            vec![(0, self.rides[0])]
        } else {
            players
        };
        let laps = self.laps_pin.unwrap_or_else(|| race::laps_for(t));
        let r = Race::new(t, &players, laps, 17 + (self.real * 1000.0) as u32);
        for k in self.karts.drain(..) {
            ctx.despawn(k.root);
        }
        let (m, mats, blob) = self.kmesh.unwrap();
        // `livery=neutral` (desktop captures for pictures both seats share):
        // the players' karts in the neutral carbon-and-white livery, with a
        // suited rider in place of the avatar (whose shirt is the player's
        // colour).
        let neutral = ctx.arg("livery") == Some("neutral");
        for k in &r.karts {
            let player = matches!(k.who, Who::Player(_));
            let livery = if neutral && player {
                kart::NEUTRAL
            } else {
                k.livery
            };
            let node = kart::spawn(ctx, &m, &mats, livery, !player || neutral, blob);
            // (With real shadows, no blob under it as well.)
            if self.gov.tier().shadows > 0 {
                ctx.set_visible(node.blob, false);
            }
            self.karts.push(node);
        }
        // The players' open-face helmets on their avatars' heads.
        for h in self.helmets.iter_mut() {
            if let Some(n) = h.take() {
                ctx.detach3d(n);
                ctx.despawn(n);
            }
        }
        for &(s, _) in players.iter().filter(|_| !neutral) {
            let n = ctx.spawn3d(Some(m.helmet), Some(mats.helmet[s]), None, Tf3::IDENTITY);
            ctx.attach3d(n, s, op::JOINT_HEAD, Vec3::new(0.0, 0.03, 0.012), true);
            self.helmets[s] = Some(n);
        }
        self.race = Some(r);
        self.finished_at = None;
        self.cam_init = false;
    }

    fn avatars(&self, ctx: &mut Ctx, hold: bool) {
        let flags = op::AV3F_SHADOW
            | op::AV3F_SIT
            | if hold { op::AV3F_SIT_HOLD } else { 0 }
            | op::AV3F_REALISTIC;
        ctx.avatar3d(
            None,
            &Avatar3d {
                style: op::AV3_PLAIN,
                view: op::AV3_BEHIND,
                alpha: 1.0,
                rim: 0.0,
                outline: 0.0,
                variant: 255,
                flags,
            },
        );
    }

    fn clear_screen(&mut self, ctx: &mut Ctx) {
        for p in self.panels.drain(..) {
            p.despawn(ctx);
        }
        for l in self.lights.drain(..) {
            l.despawn(ctx);
        }
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
    }

    fn go(&mut self, ctx: &mut Ctx, next: State) {
        // (The finish keeps its halves' panels for the lap pills' places.)
        self.clear_screen(ctx);
        self.state = next;
        self.clock = 0.0;
        match next {
            State::NoEngine => {
                ctx.seats(op::SEATS_HIDDEN);
                let n = ctx.spawn_text(
                    &TITLE.to_uppercase(),
                    110.0,
                    amber(),
                    0.0,
                    None,
                    Tf::at(0.0, 160.0, z::HUD),
                );
                self.screen.push(n);
                let n = ctx.spawn_text(
                    "This game needs the newest DadTainment. Please update the app.",
                    44.0,
                    cream(),
                    0.0,
                    None,
                    Tf::at(0.0, 20.0, z::HUD),
                );
                self.screen.push(n);
            }
            State::Title => {
                ctx.seat_limit(MAX_PLAYERS);
                ctx.pause_gesture(true);
                self.split = false;
                self.slots = Self::seated(ctx);
                self.read_card();
                self.new_race(ctx);
                self.avatars(ctx, true);
            }
            State::Race => {
                ctx.pause_gesture(false);
                self.slots = Self::seated(ctx);
                self.read_card();
                self.new_race(ctx);
                self.talk = Talk::default();
                self.avatars(ctx, true);
                self.build_hud(ctx);
                for s in 0..MAX_PLAYERS {
                    self.readers[s] = Reader::default();
                    self.marching[s] = 0.0;
                }
                self.clean_shown = [-1; MAX_PLAYERS];
                self.line_shown = [-1; MAX_PLAYERS];
                self.cards_shown = false;
                ctx.avatar_mood_all(Mood::Auto, 0.3);
                // (The music steps back under the engines.)
                if let Some(m) = self.music {
                    ctx.music_control(m, op::MUSIC_VOLUME, 0.12);
                }
                if let Some(at) = self.skip_to {
                    self.fast_forward(at);
                }
            }
            State::Finish => {
                ctx.pause_gesture(true);
                self.ended = false;
                ctx.sound("core:cheer", 0.45);
                ctx.sound("cheer.wav", 0.5);
                self.say(ctx, "What a race!");
                // The riders' arms are their own again: a cheer is theirs.
                self.avatars(ctx, false);
                // Their faces light up with joy (their arms are their own).
                for s in self.racers() {
                    ctx.avatar_mood(s, Mood::Joy, 0.4);
                }
                self.cam_init = false;
                // The headline now; the cards once the riders have had a
                // moment on screen (finish_cards from update).
                let half = ctx.field() * 0.5;
                let n = ctx.spawn_text(
                    "FINISH!",
                    110.0,
                    amber(),
                    9.0,
                    None,
                    Tf::at(0.0, half.y - 105.0, z::HUD + 3.0),
                );
                self.screen.push(n);
                if let Some(m) = self.music {
                    ctx.music_control(m, op::MUSIC_VOLUME, 0.2);
                }
            }
        }
    }

    /// Desktop captures: straight into the race, `at` seconds on.
    fn fast_forward(&mut self, at: f32) {
        let (Some(r), Some(t)) = (self.race.as_mut(), self.track.as_ref()) else {
            return;
        };
        r.go();
        let dt = 1.0 / 30.0;
        let mut ev = Vec::new();
        let mut time = 0.0;
        while time < at {
            let inputs = [Input {
                steer: 0.0,
                march: 0.9,
                auto: true,
            }; 2];
            r.step(t, &inputs, dt, &mut ev);
            ev.clear();
            time += dt;
        }
        self.clock = lights_out_at() + at;
    }

    fn views(&self, ctx: &Ctx) -> Vec<View> {
        let f = ctx.field();
        if self.split {
            vec![
                View {
                    centre: Vec2::new(-f.x / 4.0, 0.0),
                    size: Vec2::new(f.x / 2.0, f.y),
                },
                View {
                    centre: Vec2::new(f.x / 4.0, 0.0),
                    size: Vec2::new(f.x / 2.0, f.y),
                },
            ]
        } else {
            vec![View {
                centre: Vec2::ZERO,
                size: f,
            }]
        }
    }

    /// The players racing (seat order: Red first).
    fn racers(&self) -> Vec<usize> {
        let Some(r) = self.race.as_ref() else {
            return Vec::new();
        };
        let mut s: Vec<usize> = r.players().filter_map(|(_, k)| k.player()).collect();
        s.sort_unstable();
        s
    }

    fn build_hud(&mut self, ctx: &mut Ctx) {
        self.clear_screen(ctx);
        let racers = self.racers();
        self.split = racers.len() >= 2 && ctx.split3d_available();
        let views = self.views(ctx);
        for (k, &s) in racers.iter().enumerate().take(views.len()) {
            self.panels
                .push(Panel::new(ctx, views[k], s, self.rides[s].label()));
        }
        if self.split {
            let m = hud::plate_mesh(
                ctx,
                Vec2::new(6.0, ctx.field().y + 20.0),
                Color::srgb(0.02, 0.02, 0.025),
                0.0,
            );
            self.screen
                .push(ctx.spawn_mesh(m, None, Tf::at(0.0, 0.0, z::HUD - 1.0)));
        }
        if self.state == State::Race && self.skip_to.is_none() {
            // One panel in each view, at its top centre (clear of the
            // split line and the chips).
            let y = ctx.field().y / 2.0 - if self.split { 210.0 } else { 150.0 };
            let views = self.views(ctx);
            self.lights = views
                .iter()
                .map(|v| Lights::new(ctx, v.centre.x, y))
                .collect();
        }
        let tier = if self.split {
            self.gov.split_tier()
        } else {
            self.gov.tier
        };
        let t = quality::TIERS[tier];
        if let Some(w) = self.world.as_mut() {
            w.apply_tier(ctx, &t);
        }
        self.cam_init = false;
    }

    fn panel(&mut self, slot: usize) -> Option<&mut Panel> {
        self.panels.iter_mut().find(|p| p.slot == slot)
    }

    #[allow(clippy::too_many_arguments)]
    fn toast(
        &mut self,
        slot: usize,
        text: &str,
        color: Color,
        size: f32,
        life: f32,
        sub: Option<String>,
        minor: bool,
    ) {
        if let Some(p) = self.panel(slot) {
            p.toast(Toast {
                text: text.to_string(),
                color,
                size,
                life,
                sub,
                minor,
            });
        }
    }

    // ------------------------------------------------------------ the race

    fn race_frame(&mut self, ctx: &mut Ctx, dt: f32) {
        let out_at = lights_out_at();
        let t_now = self.clock;
        let lit_at = |t: f32| {
            if t < LIGHTS_FROM {
                0
            } else {
                (((t - LIGHTS_FROM) / LIGHT_STEP) as usize + 1).min(5)
            }
        };
        let going = self.race.as_ref().is_some_and(|r| r.going);
        if !going {
            let lit = lit_at(t_now);
            for l in self.lights.iter_mut() {
                l.set(ctx, lit);
            }
            if let Some(w) = self.world.as_mut() {
                w.set_lights(ctx, lit);
            }
            if lit > lit_at(t_now - dt) {
                ctx.sound("light.wav", 0.5);
            }
            // Facing the TV now: the readers learn each player's square.
            if t_now > 0.3 && t_now - dt <= 0.3 {
                for &s in &self.slots {
                    if let Some(b) = ctx.player(s) {
                        self.readers[s].calibrate(&b);
                    }
                }
            }
            if t_now >= out_at {
                self.lights_out(ctx);
            }
        }
        // Each player's driving.
        let mut inputs = [Input {
            auto: true,
            ..Input::default()
        }; MAX_PLAYERS];
        for s in 0..MAX_PLAYERS {
            let body = ctx.player(s);
            let it = self.readers[s].update(body.as_ref(), dt);
            // The player's own rev as their march starts (each player's
            // own throttle sound, whoever is faster).
            if it.marching
                && self.marching[s] == 0.0
                && self.state == State::Race
                && self.slots.contains(&s)
            {
                ctx.sound("rev.wav", if self.split { 0.3 } else { 0.38 });
            }
            self.marching[s] = if it.marching {
                self.marching[s] + dt
            } else {
                0.0
            };
            inputs[s] = if ctx.autoplay() {
                Input {
                    steer: 0.0,
                    march: 0.85 + 0.15 * (s as f32),
                    auto: true,
                }
            } else if body.is_some() && self.slots.contains(&s) {
                Input {
                    steer: it.steer,
                    march: it.march,
                    auto: false,
                }
            } else {
                Input {
                    steer: 0.0,
                    march: 0.0,
                    auto: true,
                }
            };
        }
        let mut ev = Vec::new();
        if let (Some(r), Some(t)) = (self.race.as_mut(), self.track.as_ref()) {
            r.step(t, &inputs, dt, &mut ev);
        }
        for e in ev {
            self.on_event(ctx, e);
        }
        // Lap counters: each player's own progress.
        let shown: Vec<(usize, String)> = match (self.race.as_ref(), self.track.as_ref()) {
            (Some(r), Some(t)) => r
                .players()
                .filter_map(|(_, k)| {
                    let s = k.player()?;
                    let laps = r.laps;
                    let lap = (k.lap_count(t) + 1).clamp(1, laps as i32) as u32;
                    let text = if k.done.is_some() {
                        "FINISHED".to_string()
                    } else if lap == laps && laps > 1 {
                        "FINAL LAP".to_string()
                    } else {
                        format!("LAP {lap} / {laps}")
                    };
                    Some((s, text))
                })
                .collect(),
            _ => Vec::new(),
        };
        for (s, text) in shown {
            if let Some(p) = self.panel(s) {
                p.set_lap(ctx, &text);
            }
        }
        if self.race.as_ref().is_some_and(|r| r.all_players_done()) {
            let at = *self.finished_at.get_or_insert(self.clock);
            if self.clock - at > FINISH_HOLD {
                self.go(ctx, State::Finish);
            }
        }
    }

    fn lights_out(&mut self, ctx: &mut Ctx) {
        if let Some(r) = self.race.as_mut() {
            r.go();
        }
        for l in self.lights.drain(..) {
            l.despawn(ctx);
        }
        if let Some(w) = self.world.as_mut() {
            w.set_lights(ctx, 0);
        }
        ctx.sound("lights_out.wav", 0.7);
        self.say(ctx, "Lights out!");
        for s in self.racers() {
            let great = self.marching[s] > 0.0 || ctx.autoplay();
            if great {
                if let Some(i) = self.race.as_ref().and_then(|r| r.kart_of(s)) {
                    self.race.as_mut().unwrap().karts[i].stats.great_start = true;
                }
                self.toast(s, "GREAT START!", team(s), 92.0, 1.8, None, false);
            } else {
                self.toast(
                    s,
                    "LIGHTS OUT!",
                    cream(),
                    92.0,
                    1.8,
                    Some("March to go faster!".into()),
                    false,
                );
            }
        }
        if let (Some(f), Some(r), Some(t)) =
            (self.fx.as_mut(), self.race.as_ref(), self.track.as_ref())
        {
            for (_, k) in r.players() {
                for side in [-0.7, 0.7] {
                    // (Short and light: a wisp from each rear tyre.)
                    f.burst(t.at(k.s - 1.0, k.x + side, 0.25), 2, 0.4);
                }
            }
        }
    }

    fn on_event(&mut self, ctx: &mut Ctx, e: Event) {
        let Some(r) = self.race.as_ref() else { return };
        let slot = |i: usize| r.karts[i].player();
        match e {
            Event::Mark { kart, mark, .. } => {
                if let Some(s) = slot(kart) {
                    let (text, c) = match mark {
                        Mark::TurnIn => ("TURN IN", Color::srgb(1.0, 0.84, 0.25)),
                        Mark::Apex => ("APEX", Color::srgb(0.35, 0.9, 0.5)),
                        Mark::Exit => ("EXIT", cream()),
                    };
                    if let Some(p) = self.panel(s) {
                        p.mark(ctx, text, c);
                    }
                }
            }
            Event::GreatLine { kart } => {
                // The chime every time; the words once a lap (still counted
                // every time for the finish card), so they stay special.
                if let (Some(s), Some(t)) = (slot(kart), self.track.as_ref()) {
                    let lap = r.karts[kart].lap_count(t);
                    ctx.sound("chime.wav", 0.45);
                    if self.line_shown[s] != lap {
                        self.line_shown[s] = lap;
                        self.toast(s, "GREAT LINE!", team(s), 84.0, 1.5, None, false);
                    }
                }
            }
            Event::Kerb { kart } => {
                if let Some(s) = slot(kart) {
                    self.toast(s, "USED THE KERB!", team(s), 74.0, 1.3, None, true);
                    ctx.sound("kerb.wav", 0.45);
                }
            }
            Event::Overtake { kart, rival } => {
                if let Some(s) = slot(kart) {
                    let sub = format!("Past {}", race::RIVALS[rival].name);
                    self.toast(s, "OVERTAKE!", team(s), 96.0, 1.7, Some(sub), false);
                    ctx.sound("overtake.wav", 0.55);
                    self.say(ctx, "Great overtake!");
                }
            }
            Event::CleanSector { kart } => {
                // (Counted every time; shown once a lap, so it stays special.)
                if let (Some(s), Some(t)) = (slot(kart), self.track.as_ref()) {
                    let lap = r.karts[kart].lap_count(t);
                    if self.clean_shown[s] != lap {
                        self.clean_shown[s] = lap;
                        self.toast(s, "CLEAN SECTOR!", team(s), 70.0, 1.3, None, true);
                    }
                }
            }
            Event::Slipstream { kart } => {
                if let Some(s) = slot(kart) {
                    self.toast(
                        s,
                        "SLIPSTREAM!",
                        team(s),
                        74.0,
                        1.3,
                        Some("Tucked in behind".into()),
                        true,
                    );
                    ctx.sound("whoosh.wav", 0.35);
                }
            }
            Event::Lap {
                kart,
                lap,
                time,
                best,
            } => {
                if let Some(s) = slot(kart) {
                    let laps = r.laps;
                    if best {
                        self.toast(
                            s,
                            "PERSONAL BEST!",
                            amber(),
                            88.0,
                            2.0,
                            Some(format!("Lap {lap}: {time:.1} s")),
                            false,
                        );
                        ctx.sound("best.wav", 0.5);
                    } else if lap < laps {
                        self.toast(
                            s,
                            &format!("LAP {lap} DONE!"),
                            team(s),
                            76.0,
                            1.5,
                            Some(format!("{time:.1} s")),
                            false,
                        );
                        ctx.sound("lap.wav", 0.45);
                    }
                }
            }
            Event::FinalLap { kart } => {
                if let Some(s) = slot(kart) {
                    self.toast(s, "FINAL LAP!", amber(), 92.0, 1.8, None, false);
                    self.say(ctx, "Final lap!");
                }
            }
            Event::Finish { kart } => {
                if let Some(s) = slot(kart) {
                    if let Some(p) = self.panel(s) {
                        p.clear_toasts(ctx);
                    }
                    self.toast(
                        s,
                        "FINISH!",
                        team(s),
                        130.0,
                        3.0,
                        Some("What a drive!".into()),
                        false,
                    );
                    ctx.sound("finish.wav", 0.6);
                    ctx.sound("core:cheer", 0.35);
                }
            }
            Event::Bump { .. } => ctx.sound("bump.wav", 0.4),
            Event::Lockup { kart } => {
                ctx.sound("screech.wav", 0.4);
                let k = r.karts[kart].clone();
                if let (Some(f), Some(t)) = (self.fx.as_mut(), self.track.as_ref()) {
                    f.burst(t.at(k.s + 2.0, k.x, 0.25), 6, 0.4);
                }
            }
        }
    }

    // ------------------------------------------------------------ the finish

    /// A player's own highlights, in words only (no
    /// counts, so two cards side by side never read as scores), each only
    /// for something they did. At most four lines.
    fn summary(k: &race::Kart) -> Vec<String> {
        let st = k.stats;
        let mut lines: Vec<&str> = Vec::new();
        if st.overtakes > 1 {
            lines.push("GREAT OVERTAKES!");
        } else if st.overtakes == 1 {
            lines.push("A GREAT OVERTAKE!");
        }
        if st.great_lines > 0 {
            lines.push("LOVELY LINES!");
        }
        if st.best_lap.is_some_and(|(lap, _)| lap >= 2) {
            lines.push("A PERSONAL BEST LAP!");
        }
        if st.great_start {
            lines.push("A GREAT START!");
        }
        if st.kerbs > 0 {
            lines.push("USED THE KERBS!");
        }
        if st.slipstreams > 0 {
            lines.push("SLIPSTREAM SPEED!");
        }
        if st.clean_sectors > 0 {
            lines.push("CLEAN, TIDY DRIVING!");
        }
        lines.truncate(4);
        if lines.is_empty() {
            lines.push("RACED EVERY LAP!");
        }
        lines.into_iter().map(String::from).collect()
    }

    fn finish_cards(&mut self, ctx: &mut Ctx) {
        let Some(r) = self.race.as_ref() else { return };
        let half = ctx.field() * 0.5;
        let racers = self.racers();
        let cards: Vec<(usize, Vec<String>)> = racers
            .iter()
            .filter_map(|&s| r.kart_of(s).map(|i| (s, Self::summary(&r.karts[i]))))
            .collect();
        // The cards take the FINISH! headline's place at the top; the kart
        // stays in the clear strip between them and the core's end band.
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        for (k, (s, lines)) in cards.iter().enumerate() {
            let x = if cards.len() == 1 {
                0.0
            } else if k == 0 {
                -half.x * 0.5
            } else {
                half.x * 0.5
            };
            let h = 96.0 + lines.len() as f32 * 46.0;
            let nodes = hud::finish_card(ctx, Vec2::new(x, half.y - 50.0 - h / 2.0), *s, lines);
            self.screen.extend(nodes);
        }
    }

    // ------------------------------------------------------------ cameras

    fn kart_pose(t: &Track, k: &race::Kart) -> (Vec3, Quat, f32) {
        let (p, yaw) = t.frame(k.s);
        let pos = p + Track::right(yaw) * k.x;
        let yaw_k = yaw - k.slip_yaw;
        (pos, Quat::from_rotation_y(yaw_k), yaw_k)
    }

    fn cameras(&mut self, ctx: &mut Ctx, dt: f32) {
        let (Some(r), Some(t)) = (self.race.as_ref(), self.track.as_ref()) else {
            return;
        };
        let racers = self.racers();
        let views = if self.split { 2 } else { 1 };
        let fov = if self.split { 54.0 } else { 46.0 };
        for v in 0..views {
            let i = racers.get(v).and_then(|&s| r.kart_of(s)).unwrap_or(0);
            let k = &r.karts[i];
            let (pos, _, yaw_k) = Self::kart_pose(t, k);
            let (_, road) = t.frame(k.s);
            let init = !self.cam_init;
            // The chase heading: the road's, eased, with a little of the kart's.
            let want_yaw = road + track::wrap_angle(yaw_k - road) * 0.4;
            self.cam_yaw[v] = if init {
                want_yaw
            } else {
                self.cam_yaw[v]
                    + track::wrap_angle(want_yaw - self.cam_yaw[v]) * (1.0 - (-dt * 4.0).exp())
            };
            let cy = self.cam_yaw[v];
            // A kart close beside or just behind yours (between it and the
            // camera) lifts the camera and pulls it back a little, eased,
            // so it never fills the view.
            let close = r.karts.iter().enumerate().any(|(j, o)| {
                j != i && (-10.0..3.0).contains(&(o.s - k.s)) && (o.x - k.x).abs() < 3.5
            });
            let target = if close { 1.0 } else { 0.0 };
            self.cam_lift[v] +=
                (target - self.cam_lift[v]) * (1.0 - (-dt * if close { 3.0 } else { 1.2 }).exp());
            let lift = self.cam_lift[v];
            let (back, up) = if self.split { (5.0, 1.95) } else { (5.4, 1.75) };
            // (Up over it, looking down past it: a kart beside or behind
            // stays in the lower corner rather than filling the view.)
            let (back, up) = (back + 0.8 * lift, up + 2.4 * lift);
            let mut cam_pos = pos - Track::forward(cy) * back + Vec3::Y * up;
            let mut look = t.at(k.s + 11.0, k.x * 0.5 + t.line(k.s + 11.0) * 0.3, 0.45);
            let mut f = fov;
            let mut snap = false;
            match self.state {
                State::Title => {
                    // A slow orbit round the grid.
                    let a = self.real * 0.1 + v as f32;
                    let c = t.at(-16.0, 0.0, 0.0);
                    cam_pos = c + Vec3::new(a.cos() * 13.0, 3.2, a.sin() * 13.0);
                    look = c + Vec3::Y * 0.6;
                    f = 40.0;
                    snap = true;
                }
                State::Race if !r.going => {
                    // The grid: low and trackside ahead, looking back at
                    // the rider, with a slow push in; a clean cut to the
                    // chase just before the lights go out (never a move
                    // through the kart).
                    if self.clock < lights_out_at() - 0.7 {
                        let e = (self.clock / (lights_out_at() - 0.7)).clamp(0.0, 1.0);
                        // High over the grid ahead of the kart, looking
                        // down at its rider: over the karts in the slots
                        // in front, never beside one.
                        let side = if k.x > 0.0 { 1.0 } else { -1.0 };
                        cam_pos = t.at(k.s + 10.0 - 1.5 * e, side * 4.0, 4.2);
                        look = t.at(k.s - 1.0, k.x, 0.5);
                        f = 36.0;
                    }
                    snap = true;
                }
                State::Finish => {
                    // In front of the kart, looking back at the rider: the
                    // kart a little over the middle, in the clear strip
                    // between the cards (top) and the end band (bottom).
                    cam_pos = t.at(k.s + 12.0, k.x * 0.8, 1.8);
                    look = t.at(k.s - 0.3, k.x, -0.1);
                    f = 40.0;
                    snap = true;
                }
                _ => {}
            }
            let want = Camera3 {
                pos: cam_pos,
                rot: look_rotation(look - cam_pos, Vec3::Y),
                fov_y_deg: f,
                near: 0.1,
                far: 2400.0,
                layers: 1,
            };
            let c = &mut self.cams[v];
            if init || snap {
                *c = want;
            } else {
                let a = 1.0 - (-dt * 9.0).exp();
                c.pos = c.pos.lerp(want.pos, a);
                c.rot = c.rot.slerp(want.rot, a);
                c.fov_y_deg = want.fov_y_deg;
                c.far = want.far;
            }
        }
        self.cam_init = true;
        if self.split {
            ctx.camera3d_split(&self.cams[0], &self.cams[1]);
        } else {
            ctx.camera3d(&self.cams[0]);
        }
    }

    // ------------------------------------------------------------ drawing

    fn draw(&mut self, ctx: &mut Ctx, dt: f32) {
        let (Some(r), Some(t)) = (self.race.as_ref(), self.track.as_ref()) else {
            return;
        };
        for (i, k) in r.karts.iter().enumerate() {
            let Some(node) = self.karts.get(i) else {
                continue;
            };
            let (pos, rot, _) = Self::kart_pose(t, k);
            // A small pitch with the slope (the ridge climbs).
            let (p0, _) = t.frame(k.s - 1.0);
            let (p1, _) = t.frame(k.s + 1.0);
            let pitch = ((p1.y - p0.y) / 2.0).atan();
            let rot = rot * Quat::from_rotation_x(pitch);
            ctx.set_transform3d(node.root, Tf3::at_v(pos).rotated(rot));
            for w in 0..4 {
                ctx.set_transform3d(
                    node.wheels[w],
                    kart::wheel_tf(w, k.steer_drawn.clamp(-0.45, 0.45), k.spin),
                );
            }
            if let Who::Player(s) = k.who {
                // The rider in the seat.
                // (`livery=neutral` captures: the avatar is put away below
                // the ground; the kart carries its own suited rider.)
                let seat = if ctx.arg("livery") == Some("neutral") {
                    Vec3::new(0.0, -300.0, 0.0)
                } else {
                    pos + rot * kart::SEAT
                };
                ctx.avatar3d_place(s, seat, rot, 0.86, 0.0);
            }
        }
        if let Some(f) = self.fx.as_mut() {
            if t.def().wet && r.going {
                for k in &r.karts {
                    if k.v > 8.0 {
                        let (pos, rot, _) = Self::kart_pose(t, k);
                        f.spray(pos + rot * Vec3::new(0.0, 0.25, 1.5), k.v, dt);
                    }
                }
            }
            f.update(ctx, dt);
        }
        let time = self.real;
        let waving = self.state == State::Finish || r.players().any(|(_, k)| k.done.is_some());
        let (cam, yaw) = (self.cams[0], self.cam_yaw[0]);
        if let Some(w) = self.world.as_mut() {
            w.wave_flag(ctx, time, waving);
            w.rain(ctx, cam.pos, yaw, time);
        }
    }

    /// The engine: a continuous note. Four seamless loops (idle to full
    /// revs) play together, each one's volume following the fastest
    /// player's speed, so the note rises and falls smoothly with the kart.
    fn engine_sound(&mut self, ctx: &mut Ctx, _dt: f32) {
        let on = matches!(self.state, State::Race | State::Finish);
        if !on {
            for m in self.engine.drain(..) {
                ctx.music_control(m, op::MUSIC_STOP, 0.0);
            }
            return;
        }
        if self.engine.is_empty() {
            for k in 0..4 {
                self.engine
                    .push(ctx.music(&format!("engine_loop_{k}.ogg"), 0.0, true));
            }
        }
        let Some(r) = self.race.as_ref() else { return };
        let vmax = self.track.as_ref().map_or(24.0, |t| t.def().vmax);
        let v = r.players().map(|(_, k)| k.v).fold(0.0f32, f32::max);
        let idle = if r.going { 0.0 } else { 0.18 };
        let p = ((v / vmax).clamp(0.0, 1.0).max(idle)) * 3.0;
        let base = if self.split { 0.2 } else { 0.24 };
        for (k, m) in self.engine.iter().enumerate() {
            let w = (1.0 - (p - k as f32).abs()).max(0.0);
            ctx.music_control(*m, op::MUSIC_VOLUME, base * w);
        }
    }
}

impl Game for Slipstream {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let pinned = ctx.arg("quality").and_then(|q| q.parse().ok());
        let mut card = play_card();
        if let Some(t) = ctx.arg("track").filter(|t| Id::from_key(t).is_some()) {
            card.suggest(TRACK, t);
        }
        let mut g = Slipstream {
            state: State::Title,
            clock: 0.0,
            real: 0.0,
            card,
            ended: false,
            gov: Governor::new(ctx.phone(), pinned),
            stats: ctx.arg("stats") == Some("1"),
            stats_clock: 0.0,
            shot_card: ctx.arg("shot") == Some("card"),
            skip_to: ctx.arg("at").and_then(|v| v.parse().ok()),
            laps_pin: ctx.arg("laps").and_then(|v| v.parse().ok()),
            track_id: ctx
                .arg("track")
                .and_then(Id::from_key)
                .unwrap_or(Id::Harbour),
            track: None,
            world: None,
            kmesh: None,
            karts: Vec::new(),
            fx: None,
            race: None,
            slots: Vec::new(),
            readers: Default::default(),
            rides: [Assist::Gentle; MAX_PLAYERS],
            marching: [0.0; MAX_PLAYERS],
            finished_at: None,
            cams: [Camera3::default(); 2],
            cam_yaw: [0.0; 2],
            cam_init: false,
            cam_lift: [0.0; 2],
            split: false,
            panels: Vec::new(),
            lights: Vec::new(),
            screen: Vec::new(),
            cover: Vec::new(),
            cards_shown: false,
            clean_shown: [-1; MAX_PLAYERS],
            line_shown: [-1; MAX_PLAYERS],
            engine: Vec::new(),
            music: None,
            talk: Talk::default(),
            helmets: [None; MAX_PLAYERS],
        };
        if !ctx.has_3d() {
            g.go(ctx, State::NoEngine);
            return g;
        }
        // A cover with the name while the circuit's first frames warm up.
        let mut cs = dadtainment_sdk::Shape::new();
        let c = Color::srgb(0.06, 0.065, 0.075);
        cs.rounded_rect(Vec2::ZERO, ctx.field() + Vec2::splat(40.0), 0.0, c, c);
        let cm = ctx.mesh(&cs, true);
        g.cover
            .push(ctx.spawn_mesh(cm, None, Tf::at(0.0, 0.0, z::OVERLAY + 8.0)));
        g.cover.push(ctx.spawn_text(
            &TITLE.to_uppercase(),
            120.0,
            amber(),
            0.0,
            None,
            Tf::at(0.0, 30.0, z::OVERLAY + 9.0),
        ));
        g.music = Some(ctx.music("music.ogg", 0.2, true));
        g.read_card();
        if !g.shot_card && ctx.arg("shot") != Some("race") {
            g.card.open(ctx);
        }
        g.go(ctx, State::Title);
        // `shot=race` (desktop captures): straight into the race, no card.
        if ctx.arg("shot") == Some("race") {
            g.shot_card = true;
            g.go(ctx, State::Race);
        }
        g
    }

    fn update(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt().min(0.1);
        self.real += dt;
        self.clock += dt;
        if !self.cover.is_empty() && self.real > 1.2 {
            for n in self.cover.drain(..) {
                ctx.despawn(n);
            }
        }
        if self.state == State::NoEngine {
            return;
        }
        if self.gov.frame(dt, ctx.frame_load(), ctx.thermal_level()) {
            let tier = if self.split {
                self.gov.split_tier()
            } else {
                self.gov.tier
            };
            let t = quality::TIERS[tier];
            if let Some(w) = self.world.as_mut() {
                w.apply_tier(ctx, &t);
            }
        }
        let event = if self.shot_card {
            None
        } else {
            self.card.update(ctx)
        };
        match event {
            Some(CardEvent::Start) => {
                self.read_card();
                self.go(ctx, State::Race);
            }
            Some(CardEvent::Changed(_)) => {
                self.read_card();
                if self.state == State::Title {
                    self.slots = Self::seated(ctx);
                    self.new_race(ctx);
                }
            }
            Some(CardEvent::Replaying) | Some(CardEvent::ToCard) => self.go(ctx, State::Title),
            _ => {}
        }
        if self.state == State::Title && Self::seated(ctx) != self.slots {
            self.slots = Self::seated(ctx);
            self.new_race(ctx);
        }
        // `shot=race`: the bots take their seats over the first frames.
        if self.state == State::Race
            && ctx.arg("shot") == Some("race")
            && self.real < 3.0
            && Self::seated(ctx).len() > self.racers().len()
        {
            self.go(ctx, State::Race);
        }
        match self.state {
            State::Race => self.race_frame(ctx, dt),
            State::Finish => {
                if let (Some(r), Some(t)) = (self.race.as_mut(), self.track.as_ref()) {
                    let inputs = [Input {
                        auto: true,
                        ..Input::default()
                    }; 2];
                    r.step(t, &inputs, dt, &mut Vec::new());
                }
                if !self.cards_shown && self.clock >= CARDS_DELAY {
                    self.cards_shown = true;
                    self.finish_cards(ctx);
                }
                if !self.ended && self.clock >= RESULTS_INPUT_DELAY {
                    self.ended = true;
                    self.card.round_over(ctx);
                }
            }
            _ => {}
        }
        for p in self.panels.iter_mut() {
            p.update(ctx, dt);
        }
        self.engine_sound(ctx, dt);
        self.draw(ctx, dt);
        self.cameras(ctx, dt);
        if self.stats {
            self.stats_clock += dt;
            if self.stats_clock > 2.0 {
                self.stats_clock = 0.0;
                let tris = self.world.as_ref().map_or(0, |w| w.tris);
                ctx.log(&format!(
                    "racing: tier {}, {} view(s), ~{}k scene triangles, frame load {:.2}",
                    self.gov.tier().name,
                    if self.split { 2 } else { 1 },
                    tris / 1000,
                    ctx.frame_load()
                ));
            }
        }
    }
}

export_game!(Slipstream);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_asks_the_circuit_then_each_players_ride() {
        use dadtainment_sdk::playcard::StepKind;
        let card = play_card();
        let steps = &card.rail().steps;
        assert_eq!(steps.len(), 2);
        assert_eq!(
            (steps[0].kind, steps[0].key.as_str(), steps[0].options.len()),
            (StepKind::Group, TRACK, 3)
        );
        assert_eq!(steps[0].options[0].id, "harbour");
        assert_eq!(card.answer(TRACK), Some("harbour"));
        assert_eq!(
            (steps[1].kind, steps[1].key.as_str(), steps[1].options.len()),
            (StepKind::PerPlayer, RIDE, 2)
        );
        for s in steps {
            for o in &s.options {
                if let Some(img) = o.image.as_deref() {
                    assert!(
                        std::path::Path::new(&format!(
                            "{}/assets/{img}",
                            env!("CARGO_MANIFEST_DIR")
                        ))
                        .exists(),
                        "{img}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_title_is_in_one_place() {
        let m =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/manifest.json")).unwrap();
        assert!(m.contains(&format!("\"title\": \"{TITLE}\"")));
    }

    #[test]
    fn the_summary_never_ranks() {
        let t = Track::build(Id::Harbour);
        let r = Race::new(&t, &[(0, Assist::Gentle)], 3, 1);
        let mut k = r.karts[r.kart_of(0).unwrap()].clone();
        assert_eq!(
            Slipstream::summary(&k),
            vec!["RACED EVERY LAP!".to_string()]
        );
        // Words only (no counts), and only for what the player did.
        k.stats.overtakes = 3;
        k.stats.great_lines = 7;
        k.stats.clean_sectors = 5;
        k.stats.best_lap = Some((2, 40.1));
        let lines = Slipstream::summary(&k);
        assert_eq!(
            lines,
            [
                "GREAT OVERTAKES!",
                "LOVELY LINES!",
                "A PERSONAL BEST LAP!",
                "CLEAN, TIDY DRIVING!"
            ]
        );
        k.stats.overtakes = 1;
        assert_eq!(Slipstream::summary(&k)[0], "A GREAT OVERTAKE!");
        for l in &lines {
            assert!(!l.chars().any(|c| c.is_ascii_digit()), "{l}");
            for bad in [
                "1ST", "2ND", "3RD", "POSITION", "PLACE", "WIN", "LOST", "BEAT",
            ] {
                assert!(!l.contains(bad), "{l}");
            }
        }
    }

    #[test]
    fn every_spoken_line_is_listed_and_kind() {
        let listed =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/say-lines.txt")).unwrap();
        for l in [
            "Lights out!",
            "Final lap!",
            "Great overtake!",
            "What a race!",
        ] {
            // ctx.say(line, Voice::Bright): the clip is the bright voice's.
            assert!(listed.lines().any(|x| x == format!("bright|{l}")), "{l}");
        }
    }
}
