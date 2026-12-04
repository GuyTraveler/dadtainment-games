//! Pet Pals (a working name): look after adorable animals together, close
//! up, with your hands. One or two players, each with an animal of their
//! own right in front of them (alone: in the middle, filling the screen;
//! two: one each, in their own half).
//!
//! Three places (and Pet Paradise), chosen on the Play Card's carousel
//! (the SDK's shared setup; the card in the middle is played), each what
//! real vets, groomers and owners do with that very
//! animal (plans.rs), in two to five steps an animal:
//! - The vet clinic: weigh it, listen to the heart and lungs, then its own
//!   check (the puppy's thorn and bandage, the kitten's itchy ear, the
//!   bunny's teeth and microchip, the guinea pig's teeth, the duckling's
//!   eyes) and its proper treat.
//! - The grooming salon: the muddy puppy's bath (shampoo, rinse, towel:
//!   it shakes!, a brush, a bandana); cats and rabbits are never bathed:
//!   brush, comb, nails, a damp cloth, ears and teeth; fresh hay for the
//!   guinea pig; a swim for the duckling.
//! - Play time in the garden: fetch, the feather wand, hand-fed greens,
//!   hay and veg, peas in the splash pool.
//!
//! Each kind of care is the motion it is in real life, read by the SDK's
//! shared gesture library (gesture.rs): brushing is strokes along the fur,
//! petting gentle pats, shampoo little scrubbing circles, a bandage wrapped
//! round in big circles, rinsing water scooped up with both hands,
//! drying both hands rubbing side to side, treats and the vet's tools a
//! hand held out to the animal, fetch an overhand throw, the feather a
//! raised hand wiggling, a cuddle a hug, tickles hands fluttering low,
//! rocking to sleep cradled arms swaying. Each step is quick and shows a
//! little picture of its motion; the animal answers the motion all the way
//! through, its own way, never the same twice in a row (care.rs,
//! react.rs).
//!
//! The animals are 3D, in two looks, a grown-ups' setting behind the card's
//! GROWN-UPS chip (not a child's step; the lawn's animals show
//! it at once; kept for the session; style.rs):
//! - **Cosy** (the default): original chubby kawaii beans with flat bases
//!   and stubby paws, dot eyes with a sparkle, pink blush, a soft cocoa
//!   outline, pastel toon shading with one gentle highlight, in pastel
//!   rounded sets (cosy.rs, cosyset.rs, assets/shaders/toon.wgsl).
//! - **Fluffy**: premium-cute with shell fur (pets3d.rs,
//!   assets/shaders/fur.wgsl) in soft PBR sets (scene.rs).
//!
//! Biscuit the puppy, Pepper the kitten (cream with a ginger patch when
//! Cosy, a grey tabby when Fluffy), Clover the lop bunny, Peanut the
//! guinea pig and Sunny the duckling: the same five, the same care and
//! reactions in both. Everyone meets them all: each round starts the
//! queue further on, the two players apart.
//!
//! Family rules: nothing scary or sad (no needles), no failing and no
//! clock on screen, players by colour; the end is everyone's animals
//! together, never a score.
//!
//! Flow: the Play Card over the lawn (the place; everyone raises a hand)
//! -> the core's count-in, with the place's start line -> the care (about
//! two to three minutes) -> the animals together, then the core's end band
//! (KEEP PLAYING: the same place again; GO BACK: home). The core's back
//! choice goes from the care back to the card, and from the card home.
//!
//! Start options (`DAD_GAME_ARGS`): `station=vet|salon|play|paradise` (the
//! card's first answer), `animal=puppy|kitten|bunny|guinea|duckling` (who
//! comes first), `quality=0..2` (pin a tier: 0 high), `round=<secs>` (how
//! long a round goes on; 140 by default), `style=cosy|fluffy` (the look's
//! first answer).

mod care;
mod cosy;
mod cosyset;
mod fur;
mod gear;
mod gesture;
mod mesh;
mod paint;
mod paradise;
mod pets3d;
mod plans;
mod props;
mod quality;
mod react;
mod scene;
mod style;
mod tools;

use dadtainment_sdk::protocol::{MAX_PLAYERS as SLOTS, op};
use dadtainment_sdk::scene3d::{Avatar3d, Quat, Vec3};
use dadtainment_sdk::ui::{
    Bob, CardEvent, Opt, PlayCard, Setting, Step, cream, gold, player_light, player_name, z,
};
use dadtainment_sdk::{Body, Color, Ctx, Game, Node, Tf, Vec2, export_game, landmark};

use care::{Cared, Station};
use pets3d::{Act, Pet3, Species, Worn, Zoo};
use plans::Place;
use quality::Governor;
use scene::{Mats, Stage};
use style::Style;
use tools::Library;

/// The end's animals alone this long, then the core's end band.
const RESULTS_INPUT_DELAY_SECS: f32 = 2.5;
/// The places' cards on the Play Card (the key art's shape).
const MENU_CARD: Vec2 = Vec2::new(420.0, 248.0);
const MAX_PLAYERS: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Vet,
    Salon,
    Play,
    /// Pet Paradise: a walk round the animals' own sunny paradise.
    Paradise,
}

/// The places on the Play Card's carousel (four: it turns).
const MENUS: [Kind; 4] = [Kind::Vet, Kind::Salon, Kind::Play, Kind::Paradise];

impl Kind {
    /// The card's id (kept in the session's memory).
    fn id(self) -> &'static str {
        match self {
            Kind::Vet => "vet",
            Kind::Salon => "salon",
            Kind::Play => "play",
            Kind::Paradise => "paradise",
        }
    }

    fn from_arg(s: &str) -> Option<Kind> {
        match s {
            "vet" | "clinic" => Some(Kind::Vet),
            "salon" | "grooming" | "groom" => Some(Kind::Salon),
            "play" | "garden" => Some(Kind::Play),
            "paradise" | "walk" => Some(Kind::Paradise),
            _ => None,
        }
    }

    fn card(self) -> &'static str {
        match self {
            Kind::Vet => "VET CLINIC",
            Kind::Salon => "GROOMING",
            Kind::Play => "PLAY TIME",
            Kind::Paradise => "PET PARADISE",
        }
    }

    /// The core's count-in line with this place chosen (alone, together).
    fn start_line(self) -> (&'static str, &'static str) {
        match self {
            Kind::Vet => ("Let's be a kind vet!", "Let's be kind vets together!"),
            Kind::Salon => ("Let's pamper the pets!", "Let's pamper the pets together!"),
            Kind::Play => (
                "Let's play with the pets!",
                "Let's play with the pets together!",
            ),
            Kind::Paradise => (
                "Let's explore Pet Paradise!",
                "Let's explore Pet Paradise together!",
            ),
        }
    }

    fn how(self) -> &'static str {
        match self {
            Kind::Vet => "Listen, check and care, like a real vet!",
            Kind::Salon => "Brush, wash and pamper every pet!",
            Kind::Play => "Fetch, feathers and treats!",
            Kind::Paradise => "March to walk, turn to steer: meet every pet!",
        }
    }

    /// A visit's place (Pet Paradise isn't a visit: it has its own world).
    fn place(self) -> Place {
        match self {
            Kind::Vet => Place::Vet,
            Kind::Salon => Place::Salon,
            Kind::Play | Kind::Paradise => Place::Play,
        }
    }

    fn art(self) -> &'static str {
        match self {
            Kind::Vet => "vet",
            Kind::Salon => "salon",
            Kind::Play => "play",
            Kind::Paradise => "paradise",
        }
    }
}

/// The Play Card: one step, the place (four cards on a carousel, the
/// middle card is the choice), and the look as the grown-ups' setting
/// (not a child's step). The places' key art is in the look the card opens with.
fn play_card(kind: Kind, style: Style) -> PlayCard {
    let look = style.name().to_lowercase();
    let mut places = Step::group("place", "Where shall we go?");
    for k in MENUS {
        let (solo, together) = k.start_line();
        places = places.option(
            Opt::new(k.id(), k.card())
                .image(&format!("cards/{}_{look}.jpg", k.art()))
                .how(k.how())
                .start_line(solo, together),
        );
    }
    let mut looks = Setting::new("look", "LOOK");
    for s in Style::ALL {
        let art = s.name().to_lowercase();
        looks = looks.option(
            Opt::new(&art, s.name())
                .blurb(s.line())
                .image(&format!("cards/look_{art}.jpg")),
        );
    }
    let start = Style::ALL.iter().position(|&s| s == style).unwrap_or(0);
    PlayCard::new("Care for cute animals with your hands!")
        .title(&[
            ("PET", Color::srgb(1.0, 0.6, 0.7)),
            ("PALS", Color::srgb(0.55, 0.85, 1.0)),
        ])
        .start_line(
            "Let's care for the pets!",
            "Let's care for the pets together!",
        )
        .card_size(MENU_CARD)
        .step(places.default_id(kind.id()))
        .setting(looks.default(start))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Behind the Play Card: the lawn and its animals.
    Title,
    Playing,
    Results,
}

struct Pals {
    state: State,
    kind: Kind,
    clock: f32,
    /// The round's clock (the care).
    round: f32,
    lib: Library,
    /// The chosen look (kept for the session), its animals, and the other
    /// look's once it has been built (switching back costs nothing).
    style: Style,
    zoo: Option<Zoo>,
    spare: Option<Zoo>,
    /// The Play Card (the place, the look, the ready check, the core's
    /// count-in and end band).
    card: PlayCard,
    /// This round's end band has been asked for.
    ended: bool,
    mats: Option<Mats>,
    stage: Option<Stage>,
    stations: Vec<Station>,
    quality: Governor,
    cared: Vec<(usize, Vec<Cared>)>,
    /// Rounds played (the animals' queue turns each time), and who comes
    /// first if asked for.
    turn: usize,
    first: Option<Species>,
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    pets: Vec<Pet3>,
    pet_clock: f32,
    errors_logged: bool,
    /// Pet Paradise (built behind the card once it's chosen).
    paradise: paradise::Paradise,
}

fn body_x(b: &Body) -> Option<f32> {
    b.joint(landmark::NOSE).map(|n| n.x).or_else(|| {
        b.joint(landmark::LEFT_HIP)
            .zip(b.joint(landmark::RIGHT_HIP))
            .map(|(l, r)| (l.x + r.x) * 0.5)
    })
}

impl Pals {
    #[allow(clippy::too_many_arguments)]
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

    /// The players, left to right (at most two).
    fn seated(&self, ctx: &Ctx) -> Vec<usize> {
        let mut who: Vec<(usize, f32)> = (0..SLOTS)
            .filter_map(|s| ctx.player(s).map(|b| (s, body_x(&b).unwrap_or(0.0))))
            .collect();
        who.sort_by(|a, b| a.1.total_cmp(&b.1));
        who.truncate(MAX_PLAYERS);
        let mut slots: Vec<usize> = who.into_iter().map(|w| w.0).collect();
        if slots.is_empty() {
            slots.push(0);
        }
        slots
    }

    fn clear_pets(&mut self, ctx: &mut Ctx) {
        for p in self.pets.drain(..) {
            p.despawn(ctx);
        }
    }

    fn clear_stage(&mut self, ctx: &mut Ctx) {
        for mut s in self.stations.drain(..) {
            s.clear(ctx);
        }
        if let Some(mut s) = self.stage.take() {
            s.clear(ctx);
        }
    }

    fn go(&mut self, ctx: &mut Ctx, next: State) {
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.clear_pets(ctx);
        self.state = next;
        self.clock = 0.0;
        self.ended = false;
        if self.zoo.is_none() {
            self.no_3d(ctx);
            return;
        }
        match next {
            State::Title => self.enter_title(ctx),
            State::Playing => self.enter_play(ctx),
            State::Results => self.enter_results(ctx),
        }
    }

    /// An older core without the 3D tier: a friendly note.
    fn no_3d(&mut self, ctx: &mut Ctx) {
        ctx.seats(op::SEATS_OPEN);
        self.bob(
            ctx,
            "PET PALS",
            120.0,
            Color::srgb(1.0, 0.6, 0.7),
            Vec2::new(0.0, 200.0),
            0.0,
        );
        self.label(
            ctx,
            "The animals need the newest DadTainment.",
            48.0,
            cream(),
            6.0,
            Vec2::new(0.0, 40.0),
            z::HUD,
        );
        self.label(
            ctx,
            "Please update it to play!",
            44.0,
            gold(),
            6.0,
            Vec2::new(0.0, -30.0),
            z::HUD,
        );
    }

    /// The players are drawn by the core in 2D at the title and the end
    /// (faded at the end, so the animals in front show); during the care
    /// only their hands are, at the animals.
    fn avatars(&self, ctx: &mut Ctx, shown: bool) {
        if shown {
            ctx.avatar3d_off(None);
            ctx.avatar_fade(self.state == State::Results);
        } else {
            ctx.avatar3d(
                None,
                &Avatar3d {
                    alpha: 0.0,
                    rim: 0.0,
                    outline: 0.0,
                    flags: 0,
                    ..Avatar3d::default()
                },
            );
            for s in 0..SLOTS {
                ctx.avatar3d_place(s, Vec3::new(0.0, -50.0, 0.0), Quat::IDENTITY, 0.01, 0.0);
            }
        }
    }

    /// Makes `style` the look: its animals built the first time it's
    /// chosen, the other look's kept aside.
    fn use_style(&mut self, ctx: &mut Ctx, style: Style) {
        self.style = style;
        if self.zoo.as_ref().is_some_and(|z| z.style == style) || !ctx.has_3d() {
            return;
        }
        if self.spare.as_ref().is_some_and(|z| z.style == style) {
            std::mem::swap(&mut self.zoo, &mut self.spare);
        } else {
            let mut zoo = Zoo::new(ctx, style, quality::shells_built(ctx.phone()));
            zoo.set_shells(self.quality.tier().shells);
            self.spare = self.zoo.replace(zoo);
        }
        if let Some(z) = &mut self.zoo {
            z.set_shells(self.quality.tier().shells);
        }
    }

    fn set_stage(&mut self, ctx: &mut Ctx, stage: Stage) {
        Stage::look(ctx, self.quality.tier(), stage.place, stage.style);
        ctx.camera3d(&stage.cam);
        self.stage = Some(stage);
        self.quality.settle();
    }

    /// Behind the Play Card (it draws the title, the goal and the places,
    /// and runs the seats and the ready check): the lawn, its animals in
    /// the chosen look.
    fn enter_title(&mut self, ctx: &mut Ctx) {
        self.clear_stage(ctx);
        self.paradise.clear(ctx);
        self.avatars(ctx, true);
        ctx.zone_centre(false);
        let (Some(mats), Some(zoo)) = (self.mats.take(), self.zoo.take()) else {
            return;
        };
        let mut stage = Stage::lawn(ctx, &mats, self.style);
        // The animals sitting on the lawn along the bottom, waiting to
        // meet everyone (in the chosen look: the title shows it off).
        let s = if self.style == Style::Cosy { 0.5 } else { 0.55 };
        for (i, sp) in Species::ALL.into_iter().enumerate() {
            let x = [-0.9, -0.58, 0.4, 0.68, 0.96][i];
            let at = Vec3::new(x, 0.0, 0.35);
            let mut pet = Pet3::spawn(ctx, &zoo, sp, at, (-x * 0.35).clamp(-0.4, 0.4), s);
            pet.joy = 0.6;
            stage.shadow_at(ctx, &mats, at, s);
            self.pets.push(pet);
        }
        self.zoo = Some(zoo);
        self.mats = Some(mats);
        self.set_stage(ctx, stage);
    }

    /// The card's start (after the core's count-in, which carried the
    /// place's line): the round, at once.
    fn enter_play(&mut self, ctx: &mut Ctx) {
        if self.kind == Kind::Paradise {
            // The paradise: everything built behind the card goes on
            // screen, the players as their 3D avatars from behind.
            self.clear_stage(ctx);
            ctx.zone_centre(false);
            let slots = self.seated(ctx);
            let round = ctx.arg("round").and_then(|r| r.parse::<f32>().ok());
            self.paradise
                .start(ctx, &mut self.lib, &slots, self.style, round);
            self.paradise.begin(ctx);
            return;
        }
        self.paradise.clear(ctx);
        self.avatars(ctx, false);
        // Each player centred in their own half (alone: the middle). The
        // desktop's bots reach in the simulator's own frame, so autoplay
        // leaves them where they stand.
        ctx.zone_centre(!ctx.autoplay());
        self.start_care(ctx);
    }

    fn start_care(&mut self, ctx: &mut Ctx) {
        self.clear_stage(ctx);
        self.round = 0.0;
        let slots = self.seated(ctx);
        let Some(mats) = self.mats.take() else { return };
        let stage = Stage::new(ctx, &mats, self.kind.place(), slots.len(), self.style);
        self.mats = Some(mats);
        self.set_stage(ctx, stage);
        ctx.log(&format!(
            "pet-pals: {:?} ({:?}) for {} player(s), round {}",
            self.kind,
            self.style,
            slots.len(),
            self.turn
        ));
        for (i, slot) in slots.iter().enumerate() {
            self.add_station(ctx, *slot, i, slots.len());
        }
    }

    fn add_station(&mut self, ctx: &mut Ctx, slot: usize, lane: usize, n: usize) {
        let first = self.first.map_or(self.turn, |f| f as usize) + lane * 2;
        let x = scene::lane_x(n, lane);
        let mut st = Station::new(ctx, &mut self.lib, self.kind.place(), slot, x, first, n > 1);
        if let Some(secs) = ctx.arg("round").and_then(|r| r.parse::<f32>().ok()) {
            st.round_secs = secs;
        }
        self.stations.push(st);
    }

    /// The players changed during the care: a newcomer gets an animal of
    /// their own; someone who left takes theirs along; everyone's animal
    /// moves to its new place (this very frame).
    fn reseat(&mut self, ctx: &mut Ctx) {
        let slots = self.seated(ctx);
        let mut kept = Vec::new();
        for mut s in self.stations.drain(..) {
            if slots.contains(&s.slot) {
                kept.push(s);
            } else {
                if !s.cared.is_empty() {
                    self.cared.push((s.slot, s.cared.clone()));
                }
                s.clear(ctx);
            }
        }
        self.stations = kept;
        let n = slots.len();
        for (lane, slot) in slots.iter().enumerate() {
            if !self.stations.iter().any(|s| s.slot == *slot) {
                self.add_station(ctx, *slot, lane, n);
            }
        }
        self.stations
            .sort_by_key(|s| slots.iter().position(|x| *x == s.slot));
        let (Some(stage), Some(mats)) = (self.stage.as_mut(), self.mats.as_ref()) else {
            return;
        };
        stage.cam = scene::camera(n);
        stage.retain_lanes(ctx, n);
        for (lane, s) in self.stations.iter_mut().enumerate() {
            s.relocate(ctx, stage, mats, lane, scene::lane_x(n, lane), n > 1);
        }
        ctx.camera3d(&stage.cam);
        ctx.log(&format!("pet-pals: now {n} player(s)"));
    }

    fn update_care(&mut self, ctx: &mut Ctx, live: bool) {
        let (Some(zoo), Some(stage), Some(mats)) =
            (self.zoo.as_ref(), self.stage.as_mut(), self.mats.as_ref())
        else {
            return;
        };
        for (lane, s) in self.stations.iter_mut().enumerate() {
            s.update(ctx, zoo, &mut self.lib, stage, mats, lane, self.round, live);
        }
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        if self.kind == Kind::Paradise && self.paradise.picnic() {
            // The sunset picnic is the end: it plays on in the paradise
            // (calm: no cheer), and the core's end band comes once
            // everyone has gathered.
            self.pet_clock = 0.0;
            return;
        }
        for s in &self.stations {
            if !s.cared.is_empty() {
                self.cared.push((s.slot, s.cared.clone()));
            }
        }
        self.clear_stage(ctx);
        self.avatars(ctx, true);
        ctx.zone_centre(false);
        ctx.sound("core:cheer", 0.45);
        ctx.sound("core:fanfare", 0.5);
        let (Some(mats), Some(zoo)) = (self.mats.take(), self.zoo.take()) else {
            return;
        };
        let mut stage = Stage::lawn(ctx, &mats, self.style);
        let headline = match self.kind {
            Kind::Vet => "Everyone's all better!",
            Kind::Salon => "So fluffy and fabulous!",
            Kind::Play | Kind::Paradise => "Best friends forever!",
        };
        self.bob(ctx, headline, 96.0, gold(), Vec2::new(0.0, 410.0), 0.0);
        // Each player's animals sitting together on the lawn, under their
        // colour.
        let cared = std::mem::take(&mut self.cared);
        let groups = cared.len().max(1) as f32;
        let field = ctx.field();
        for (g, (slot, animals)) in cared.iter().enumerate() {
            let gx = (g as f32 - (groups - 1.0) * 0.5) * 1.05;
            let n = animals.len().max(1) as f32;
            let gap = (0.95 / n).min(0.36);
            for (i, c) in animals.iter().enumerate() {
                let x = gx + (i as f32 - (n - 1.0) * 0.5) * gap;
                let at = Vec3::new(x, 0.0, 0.35 + if i % 2 == 1 { -0.06 } else { 0.0 });
                let mut pet = Pet3::spawn(ctx, &zoo, c.sp, at, (-x * 0.3).clamp(-0.4, 0.4), 0.62);
                pet.joy = 1.0;
                if c.bandana {
                    pet.wear(ctx, &zoo, Worn::Bandana);
                }
                stage.shadow_at(ctx, &mats, at, 0.62);
                self.pets.push(pet);
            }
            let title = if cared.len() > 1 {
                format!("{}'s friends", player_name(*slot))
            } else {
                String::from("Your new friends")
            };
            let at = stage
                .cam
                .project(Vec3::new(gx, 0.5, 0.35), field)
                .unwrap_or(Vec2::ZERO);
            self.label(
                ctx,
                &title,
                44.0,
                player_light(*slot),
                6.0,
                Vec2::new(at.x, 60.0),
                z::HUD,
            );
            let line = match self.kind {
                Kind::Vet => "Kind and gentle, like a real vet!",
                Kind::Salon => "Every one of them looks wonderful!",
                Kind::Play | Kind::Paradise => "They loved playing with you!",
            };
            self.label(ctx, line, 32.0, cream(), 4.0, Vec2::new(at.x, 12.0), z::HUD);
        }
        self.zoo = Some(zoo);
        self.mats = Some(mats);
        self.set_stage(ctx, stage);
        self.pet_clock = 0.0;
    }

    // ---- per frame ------------------------------------------------------

    fn title(&mut self, ctx: &mut Ctx) {
        // Pet Paradise chosen: build it all now, behind the card, a little
        // each frame (the start builds anything still left).
        if self.kind == Kind::Paradise && self.zoo.is_some() {
            self.paradise.prepare(ctx, self.style);
        }
    }

    /// The card turned to another place.
    fn preview(&mut self, ctx: &mut Ctx) {
        if let Some(k) = self
            .card
            .answer("place")
            .and_then(Kind::from_arg)
            .filter(|&k| k != self.kind)
        {
            self.kind = k;
            ctx.sound("core:join", 0.5);
        }
    }

    /// The grown-ups chose a look: the lawn again, in it (the place stays).
    fn restyle(&mut self, ctx: &mut Ctx) {
        let Some(style) = self
            .card
            .setting_value("look")
            .and_then(Style::from_arg)
            .filter(|&s| s != self.style)
        else {
            return;
        };
        self.use_style(ctx, style);
        ctx.log(&format!("pet-pals: the {} look", style.name()));
        if self.state == State::Title {
            self.go(ctx, State::Title);
        }
    }

    fn playing(&mut self, ctx: &mut Ctx) {
        self.round += ctx.dt();
        if self.kind == Kind::Paradise {
            self.paradise
                .update(ctx, &mut self.lib, self.quality.tier, true);
            if self.paradise.picnic() {
                self.turn += 1;
                self.go(ctx, State::Results);
            }
            return;
        }
        self.update_care(ctx, true);
        if !self.stations.is_empty() && self.stations.iter().all(|s| s.finished) {
            self.turn += 1;
            self.first = None;
            self.go(ctx, State::Results);
        }
    }

    /// Pet Paradise's sunset picnic: once everyone has gathered, the core's
    /// end band (KEEP PLAYING walks the paradise again).
    fn picnic(&mut self, ctx: &mut Ctx) {
        self.paradise
            .update(ctx, &mut self.lib, self.quality.tier, true);
        if !self.ended && self.paradise.gathered() {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }

    fn results(&mut self, ctx: &mut Ctx) {
        if self.kind == Kind::Paradise && self.paradise.running() {
            self.picnic(ctx);
            return;
        }
        // Now and then one of them does a happy hop.
        self.pet_clock += ctx.dt();
        if self.pet_clock > 1.4 && !self.pets.is_empty() {
            self.pet_clock = 0.0;
            let i = (self.clock * 7.3) as usize % self.pets.len();
            let act = if i.is_multiple_of(2) {
                Act::Special
            } else {
                Act::Happy
            };
            self.pets[i].play(act);
        }
        // The core's end band (KEEP PLAYING: the same place again; GO
        // BACK and its quiet time-out: home), once the cheer has had its
        // moment.
        if !self.ended && self.clock >= RESULTS_INPUT_DELAY_SECS {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }
}

impl Game for Pals {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        ctx.music("music.wav", 0.28, true);
        let kind = ctx
            .arg("station")
            .and_then(Kind::from_arg)
            .unwrap_or(Kind::Vet);
        let first = ctx.arg("animal").and_then(Species::from_arg);
        let pinned = ctx.arg("quality").and_then(|q| q.parse::<usize>().ok());
        let phone = ctx.phone();
        let quality = Governor::new(phone, pinned);
        // The look (the one kept for this session, else the start option,
        // else Cosy); everything 3D in it is built once, here (the meshes
        // never change); the other look's when chosen.
        let style = ctx
            .memo("set.look")
            .or(ctx.arg("style"))
            .and_then(Style::from_arg)
            .unwrap_or_default();
        let (zoo, mats) = if ctx.has_3d() {
            let mut zoo = Zoo::new(ctx, style, quality::shells_built(phone));
            zoo.set_shells(quality.tier().shells);
            (Some(zoo), Some(Mats::new(ctx)))
        } else {
            (None, None)
        };
        let mut game = Pals {
            state: State::Title,
            kind,
            clock: 0.0,
            round: 0.0,
            lib: Library::default(),
            style,
            zoo,
            spare: None,
            card: play_card(kind, style),
            ended: false,
            mats,
            stage: None,
            stations: Vec::new(),
            quality,
            cared: Vec::new(),
            turn: 0,
            first,
            screen: Vec::new(),
            bobs: Vec::new(),
            pets: Vec::new(),
            pet_clock: 0.0,
            errors_logged: false,
            paradise: paradise::Paradise::default(),
        };
        if game.zoo.is_some() {
            // The card opens on the place kept for this session (else the
            // `station=` start option, else the vet clinic).
            game.card.open(ctx);
            if let Some(k) = game.card.answer("place").and_then(Kind::from_arg) {
                game.kind = k;
            }
        }
        game.go(ctx, State::Title);
        game
    }

    fn update(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.clock += dt;
        for b in &self.bobs {
            b.update(ctx);
        }
        if let Some(zoo) = &self.zoo {
            for p in &mut self.pets {
                p.update(ctx, zoo, dt);
            }
        }
        if !self.errors_logged && ctx.material_errors().next().is_some() {
            ctx.log("pet-pals: a shader (fur.wgsl or toon.wgsl) failed to compile");
            self.errors_logged = true;
        }
        if self
            .quality
            .frame(dt, ctx.frame_load(), ctx.thermal_level())
        {
            let tier = self.quality.tier();
            ctx.log(&format!("pet-pals: quality {}", tier.name));
            if let Some(zoo) = &mut self.zoo {
                zoo.set_shells(tier.shells);
            }
            // (Pet Paradise applies its own tiers from the governor's.)
            if !self.paradise.running() {
                Stage::look(
                    ctx,
                    tier,
                    self.stage.as_ref().and_then(|s| s.place),
                    self.style,
                );
            }
        }
        if self.zoo.is_none() {
            return;
        }
        // The Play Card: the place, the look, the start (after the core's
        // count-in), KEEP PLAYING (the same place again), back to the card.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => {
                if let Some(k) = self.card.answer("place").and_then(Kind::from_arg) {
                    self.kind = k;
                }
                self.go(ctx, State::Playing);
                return;
            }
            Some(CardEvent::Changed(_)) => self.preview(ctx),
            Some(CardEvent::Setting(key)) if key == "look" => self.restyle(ctx),
            // KEEP PLAYING: the end's words go while the core counts in.
            Some(CardEvent::Replaying) => {
                for n in self.screen.drain(..) {
                    ctx.despawn(n);
                }
                self.bobs.clear();
            }
            Some(CardEvent::ToCard) => {
                self.go(ctx, State::Title);
                return;
            }
            _ => {}
        }
        if ctx.players_changed() && self.state == State::Playing {
            if self.paradise.running() {
                let slots = self.seated(ctx);
                self.paradise.reseat(ctx, &mut self.lib, &slots);
            } else {
                self.reseat(ctx);
            }
        }
        match self.state {
            State::Title => self.title(ctx),
            State::Playing => self.playing(ctx),
            State::Results => self.results(ctx),
        }
    }
}

export_game!(Pals);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_play_card_asks_for_the_place_and_opens_on_the_start_option() {
        let card = play_card(Kind::Salon, Style::Cosy);
        let rail = card.rail();
        // One step, the place: four cards on a carousel, the last step (the
        // middle card is the choice; the ready check starts).
        assert_eq!(rail.live_steps(), vec![0]);
        assert_eq!(rail.steps.len(), 1);
        let places = &rail.steps[0].options;
        assert_eq!(places.len(), 4);
        for (o, k) in places.iter().zip(MENUS) {
            assert_eq!(Kind::from_arg(&o.id), Some(k));
            assert_eq!(
                o.image.as_deref(),
                Some(format!("cards/{}_cosy.jpg", k.art()).as_str())
            );
            assert!(!o.how.is_empty());
            // Each place's own count-in line, alone and together.
            let (solo, together) = o.start.clone().expect("a start line");
            assert!(!solo.is_empty() && !together.is_empty() && solo != together);
        }
        assert_eq!(card.answer("place"), Some("salon"));
        assert_eq!(
            play_card(Kind::Vet, Style::Cosy).answer("place"),
            Some("vet")
        );
    }

    #[test]
    fn the_look_is_the_grown_ups_setting_not_a_step() {
        let card = play_card(Kind::Vet, Style::Cosy);
        // Not on the rail: only the place is asked.
        assert!(card.rail().steps.iter().all(|s| s.key != "look"));
        assert_eq!(card.setting_value("look"), Some("cosy"));
        let card = play_card(Kind::Paradise, Style::Fluffy);
        assert_eq!(card.setting_value("look"), Some("fluffy"));
        assert_eq!(card.answer("place"), Some("paradise"));
        // The places' art follows the look the card opens with.
        assert!(card.rail().steps[0].options.iter().all(|o| {
            o.image
                .as_deref()
                .is_some_and(|i| i.ends_with("_fluffy.jpg"))
        }));
        for s in Style::ALL {
            assert_eq!(Style::from_arg(&s.name().to_lowercase()), Some(s));
        }
    }

    #[test]
    fn every_place_has_an_id_its_start_option_finds() {
        for k in MENUS {
            assert_eq!(Kind::from_arg(k.id()), Some(k));
        }
        assert_eq!(Kind::from_arg("grooming"), Some(Kind::Salon));
        assert_eq!(Kind::from_arg("moon"), None);
    }
}
