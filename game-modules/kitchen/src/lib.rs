//! Kitchen Crew: cook together in a realistically drawn kitchen. One or
//! two cooks, each with a whole station of their own (alone: one big
//! station in the middle of the screen).
//!
//! One dish at a time, chosen on the Play Card's carousel (the card in the
//! middle is cooked). Things are picked up by holding a hand over them (a
//! ring fills) and put down by holding them over where they go (grab.rs);
//! what a cook reaches for is read from their own body, so small children
//! reach everything:
//! - Salad, at the cutting board: chop (swing a hand down) your lettuce
//!   and vegetables; each one chopped goes in your salad bowl.
//! - Pancakes, on your hob: hold the batter jug over your pan and it
//!   pours, flip the pancake with the spatula (slide under, flick up or
//!   hold), then lift it onto your plate.
//! - Cookies: put each ingredient from the counter into your bowl, stir it
//!   together (big circles), scoop the dough onto your baking sheet, and
//!   into the oven they go.
//! - Burgers, on your grill: tongs in hand, three burgers and three ears
//!   of corn each: grill, flip and turn them, then dress each burger on
//!   its bun (cheese, lettuce, tomato, then the top bun).
//!
//! Family rules: nothing burns or is lost (food waits for its flip), every
//! move helps, and the end is the dish on the table with what the family
//! made together: no stars, grades or ranking.
//!
//! Flow: the Play Card (the SDK's shared setup, docs/SETUP.md in
//! DadTainment: take a seat, the dish is the middle card, raise a hand; the
//! core's count-in carries the dish's start line) -> the station -> the
//! dinner table -> the core's end band (KEEP PLAYING cooks the same dish
//! again, GO BACK goes home). The core's back choice goes from a station
//! back to the card.
//!
//! Start option (DAD_GAME_ARGS on the desktop): `station=salad|pancakes|
//! cookies|burgers` (the card's first-visit dish).

mod art;
mod bake;
mod dress;
mod grab;
mod grill;
mod motion;
mod paint;
mod pieces;
mod stations;
mod stove;

use dadtainment_sdk::ui::{
    Bob, CardEvent, Opt, PlayCard, Step as CardStep, gold, player_light, player_name, z,
};
use dadtainment_sdk::{Body, Color, Ctx, Game, Node, Tf, Vec2, export_game, landmark};

use motion::MAX_PLAYERS;
use stations::{Bake, Chop, Grill, Kit, Lane, Library, Step, Stove};

/// The dinner table alone this long, then the core's end band over it.
const RESULTS_INPUT_DELAY_SECS: f32 = 2.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Chop,
    Stove,
    Bake,
    Grill,
}

/// The dishes on the card's carousel (three or more: it turns).
const MENUS: [Kind; 4] = [Kind::Chop, Kind::Stove, Kind::Bake, Kind::Grill];
const MENU_CARD: Vec2 = Vec2::new(420.0, 240.0);
/// The card's goal line (one line, clear of the title).
const GOAL: &str = "Cook a yummy dinner with your hands!";

/// The Play Card: one step, the dish (four cards on a carousel; the middle
/// card is the choice, and a raised hand starts).
fn play_card(kind: Kind) -> PlayCard {
    let mut dishes = CardStep::group("dish", "What shall we cook?");
    for k in MENUS {
        let (solo, together) = k.start_line();
        dishes = dishes.option(
            Opt::new(k.id(), k.card())
                .image(k.image())
                .how(k.how())
                .start_line(solo, together),
        );
    }
    PlayCard::new(GOAL)
        .title(&[
            ("KITCHEN", Color::srgb(1.0, 0.62, 0.3)),
            ("CREW", Color::srgb(1.0, 0.86, 0.4)),
        ])
        .start_line("Let's cook!", "Let's cook together!")
        .card_size(MENU_CARD)
        // (The cooks are their own figures on screen: no ghosts.)
        .ghosts(false)
        .step(dishes.default_id(kind.id()))
}

impl Kind {
    /// Its id on the card (and in the `station=` start option).
    fn id(self) -> &'static str {
        match self {
            Kind::Chop => "salad",
            Kind::Stove => "pancakes",
            Kind::Bake => "cookies",
            Kind::Grill => "burgers",
        }
    }

    fn from_arg(arg: &str) -> Option<Kind> {
        match arg {
            "salad" | "chop" => Some(Kind::Chop),
            "pancakes" | "stove" => Some(Kind::Stove),
            "cookies" | "bake" => Some(Kind::Bake),
            "burgers" | "grill" => Some(Kind::Grill),
            _ => None,
        }
    }

    /// Its card's key art, captured from its station.
    fn image(self) -> &'static str {
        match self {
            Kind::Chop => "cards/salad.jpg",
            Kind::Stove => "cards/pancakes.jpg",
            Kind::Bake => "cards/cookies.jpg",
            Kind::Grill => "cards/burgers.jpg",
        }
    }

    /// The core's count-in line with this dish: alone, and together.
    fn start_line(self) -> (&'static str, &'static str) {
        match self {
            Kind::Chop => ("Let's make a salad!", "Let's make a salad together!"),
            Kind::Stove => ("Let's make pancakes!", "Let's make pancakes together!"),
            Kind::Bake => ("Let's bake cookies!", "Let's bake cookies together!"),
            Kind::Grill => ("Let's grill burgers!", "Let's grill burgers together!"),
        }
    }

    /// A timed station's length (cookies and burgers end when they're
    /// made).
    fn secs(self) -> Option<f32> {
        match self {
            Kind::Chop => Some(40.0),
            Kind::Stove => Some(60.0),
            Kind::Bake | Kind::Grill => None,
        }
    }

    /// How big a station is drawn: one cook (in the middle, the screen to
    /// themselves), or two (one each, filling their own half). Close up:
    /// the work surface fills the screen.
    fn scale(self, pair: bool) -> f32 {
        match (self, pair) {
            (Kind::Chop, false) => 1.0,
            (Kind::Chop, true) => 0.62,
            (Kind::Bake, false) => 1.3,
            (_, false) => 1.35,
            (_, true) => 1.0,
        }
    }

    fn dish(self) -> &'static str {
        match self {
            Kind::Chop => "Salad",
            Kind::Stove => "Pancakes",
            Kind::Bake => "Cookies",
            Kind::Grill => "Burgers",
        }
    }

    /// The name on its card.
    fn card(self) -> &'static str {
        match self {
            Kind::Chop => "SALAD",
            Kind::Stove => "PANCAKES",
            Kind::Bake => "COOKIES",
            Kind::Grill => "BURGERS",
        }
    }

    fn how(self) -> &'static str {
        match self {
            Kind::Chop => "Swing a hand down to chop!",
            Kind::Stove => "Hold the jug over the pan to pour, then flip!",
            Kind::Bake => "Fill the bowl, stir, then scoop the dough!",
            Kind::Grill => "Make 3 burgers and 3 ears of corn!",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Behind the Play Card: the kitchen board.
    Title,
    /// KEEP PLAYING: the station set out behind the core's count-in.
    Ready,
    Cooking,
    Results,
}

enum Station {
    Chop(Chop),
    Stove(Stove),
    Bake(Bake),
    Grill(Grill),
}

impl Station {
    fn clear(&mut self, ctx: &mut Ctx) {
        match self {
            Station::Chop(s) => s.clear(ctx),
            Station::Stove(s) => s.clear(ctx),
            Station::Bake(s) => s.clear(ctx),
            Station::Grill(s) => s.clear(ctx),
        }
    }

    /// What it made so far, as the table says it.
    /// (A count of zero is left out, so the line never shows a "0".)
    fn made(&self) -> String {
        let parts: Vec<(u32, &str, &str)> = match self {
            Station::Chop(s) => vec![(s.count as u32, "chopped veggie", "chopped veggies")],
            Station::Stove(s) => vec![(s.count as u32, "pancake", "pancakes")],
            Station::Bake(s) => vec![(s.cookies as u32, "cookie", "cookies")],
            Station::Grill(s) => vec![
                (s.burgers as u32, "burger", "burgers"),
                (s.corn as u32, "corn", "corn"),
            ],
        };
        parts
            .into_iter()
            .filter(|&(n, ..)| n > 0)
            .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// What the family made, for the table.
struct Made {
    line: String,
}

/// The dinner table's headline, one per dish (never by how it went). The
/// grill's "Chefs together!" only when two cooked; a cook alone gets a
/// line of their own.
fn headline(dish: usize, cooks: usize) -> &'static str {
    match dish % 4 {
        0 => "Dinner is served!",
        1 => "Yum, dinner time!",
        2 => "What a feast!",
        _ if cooks >= 2 => "Chefs together!",
        _ => "Hot off the grill!",
    }
}

/// The table's shared line: what everyone made, together. None when
/// nothing was counted (the cheer then stands alone, never a "0").
fn made_line(made: &str, cooks: usize) -> Option<String> {
    if made.is_empty() {
        None
    } else if cooks >= 2 {
        Some(format!("Together you made {made}!"))
    } else {
        Some(format!("You made {made}!"))
    }
}

struct Crew {
    state: State,
    kind: Kind,
    clock: f32,
    lib: Library,
    kit: Kit,
    station: Option<Station>,
    made: Made,
    played: [bool; MAX_PLAYERS],
    title_bg: Node,
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    /// The Play Card (the dish, the ready check, the core's count-in and
    /// end band).
    card: PlayCard,
    /// The core's end band asked for (once per dinner table).
    ended: bool,
    /// How many cooks the station set out behind a count-in was laid out
    /// for.
    set_for: usize,
    hud_count: Option<(Node, String)>,
    hud_time: Option<(Node, u32)>,
}

fn body_x(b: &Body) -> Option<f32> {
    b.joint(landmark::NOSE).map(|n| n.x).or_else(|| {
        b.joint(landmark::LEFT_HIP)
            .zip(b.joint(landmark::RIGHT_HIP))
            .map(|(l, r)| (l.x + r.x) * 0.5)
    })
}

impl Crew {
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

    /// The cooks' stations, left to right, each in front of its seat's
    /// spot: one cook alone stands in the middle (the core centres a lone
    /// player's spot) and gets one big station there; two get one each in
    /// their own half (the spots 30% in from the sides, where the zones
    /// put them), drawn smaller to fit.
    fn lanes(&self, ctx: &Ctx, kind: Kind) -> Vec<Lane> {
        let mut who: Vec<(usize, f32)> = (0..MAX_PLAYERS)
            .filter_map(|s| ctx.player(s).map(|b| (s, body_x(&b).unwrap_or(0.0))))
            .collect();
        if who.is_empty() {
            who.push((0, 0.0));
        }
        who.sort_by(|a, b| a.1.total_cmp(&b.1));
        if who.len() == 1 {
            return vec![Lane {
                slot: who[0].0,
                x: 0.0,
                k: kind.scale(false),
            }];
        }
        let k = kind.scale(true);
        let half = ctx.field().x * 0.5;
        // (Kept whole on screen: the board is the widest.)
        let reach = if kind == Kind::Chop { 650.0 } else { 470.0 };
        let x = (half * 0.6).min(half - reach * k).max(300.0);
        vec![
            Lane {
                slot: who[0].0,
                x: -x,
                k,
            },
            Lane {
                slot: who[1].0,
                x,
                k,
            },
        ]
    }

    fn go(&mut self, ctx: &mut Ctx, next: State) {
        // (The card runs the seats, the back choice, the ready check and
        // the end band.)
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.kit.clear(ctx);
        self.hud_count = None;
        self.hud_time = None;
        self.ended = false;
        self.state = next;
        self.clock = 0.0;
        // Cooking, the cooks are seen from behind (see-through, in their
        // own colour), standing at their counter and reaching in; the
        // card and the dinner table face them.
        let cooking = matches!(next, State::Ready | State::Cooking);
        ctx.avatar_view(cooking);
        // At the hands-on stations the body is drawn faint, so it never
        // covers the work; the station draws the hands and forearms solid
        // where they reach (stations::Arms).
        let faint = cooking && self.kind != Kind::Chop;
        for slot in 0..MAX_PLAYERS {
            ctx.player_dim(slot, faint);
        }
        match next {
            State::Title => self.enter_title(ctx),
            State::Ready => self.enter_ready(ctx),
            State::Cooking => self.enter_cooking(ctx),
            State::Results => self.enter_results(ctx),
        }
    }

    fn drop_station(&mut self, ctx: &mut Ctx) {
        if let Some(mut s) = self.station.take() {
            s.clear(ctx);
        }
    }

    /// Behind the Play Card (it draws the title, the goal, the dishes and
    /// runs the seats and the ready check): the kitchen board.
    fn enter_title(&mut self, ctx: &mut Ctx) {
        self.drop_station(ctx);
        ctx.avatar_fade(false);
        ctx.set_visible(self.title_bg, true);
        if let Some(k) = self.card.answer("dish").and_then(Kind::from_arg) {
            self.kind = k;
        }
    }

    /// KEEP PLAYING: the dinner table goes and the station is set out
    /// again behind the core's count-in.
    fn enter_ready(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(false);
        self.start_station(ctx);
    }

    /// The card's start (after the core's count-in, which carried the
    /// dish's line): cooking, at once.
    fn begin(&mut self, ctx: &mut Ctx) {
        if let Some(k) = self.card.answer("dish").and_then(Kind::from_arg) {
            self.kind = k;
        }
        self.played = [false; MAX_PLAYERS];
        // (Set out during a KEEP PLAYING count-in, for these cooks: kept.)
        let set_out = self.state == State::Ready
            && self.station.is_some()
            && self.set_for == self.lanes(ctx, self.kind).len();
        if !set_out {
            self.start_station(ctx);
        }
        self.go(ctx, State::Cooking);
    }

    fn start_station(&mut self, ctx: &mut Ctx) {
        self.drop_station(ctx);
        ctx.set_visible(self.title_bg, false);
        let kind = self.kind;
        let lanes = self.lanes(ctx, kind);
        ctx.log(&format!(
            "kitchen: {} for {} cook(s)",
            kind.dish(),
            lanes.len()
        ));
        self.set_for = lanes.len();
        self.station = Some(match kind {
            Kind::Chop => Station::Chop(Chop::new(ctx, &mut self.lib, &lanes)),
            Kind::Stove => Station::Stove(Stove::new(ctx, &mut self.lib, &lanes)),
            Kind::Bake => Station::Bake(Bake::new(ctx, &mut self.lib, &lanes)),
            Kind::Grill => Station::Grill(Grill::new(ctx, &mut self.lib, &lanes)),
        });
    }

    fn enter_cooking(&mut self, ctx: &mut Ctx) {
        let half = ctx.field() * 0.5;
        // (The grill shows each cook's own three-and-three instead.)
        if self.kind != Kind::Grill {
            let count = self.label(
                ctx,
                "",
                50.0,
                Color::WHITE,
                5.0,
                Vec2::new(-half.x + 260.0, half.y - 60.0),
                z::HUD,
            );
            self.hud_count = Some((count, String::from("-")));
        }
        if self.kind.secs().is_some() {
            let time = self.label(
                ctx,
                "",
                60.0,
                gold(),
                6.0,
                Vec2::new(0.0, half.y - 60.0),
                z::HUD,
            );
            self.hud_time = Some((time, u32::MAX));
        }
    }

    fn finish_station(&mut self, ctx: &mut Ctx) {
        if let Some(s) = &self.station {
            self.made = Made { line: s.made() };
        }
        ctx.sound("ding.wav", 0.6);
        self.go(ctx, State::Results);
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        self.drop_station(ctx);
        ctx.avatar_fade(true);
        ctx.sound("core:cheer", 0.45);
        ctx.sound("core:fanfare", 0.5);
        let table = self.lib.get(ctx, "table", false, pieces::table);
        let t = ctx.spawn_mesh(table, None, Tf::at(0.0, 0.0, z::STAGE));
        self.screen.push(t);
        // The dish, on the table.
        self.lay_dish(ctx, self.kind, Vec2::new(0.0, -170.0));
        // The cheer leads, and under it what the family made together (the
        // shared total). No stars or grade: every dinner is a good one.
        let pick = MENUS.iter().position(|&m| m == self.kind).unwrap_or(0);
        let cooks = self.played.iter().filter(|&&p| p).count();
        let headline = headline(pick, cooks);
        self.bob(ctx, headline, 104.0, gold(), Vec2::new(0.0, 410.0), 0.0);
        if let Some(line) = made_line(&self.made.line, cooks) {
            self.label(
                ctx,
                &line,
                46.0,
                Color::WHITE,
                6.0,
                Vec2::new(0.0, 318.0),
                z::HUD,
            );
        }
        // Everyone's a chef: the same title for every cook, named by their
        // colour ("Red Chef", "Blue Chef"; no player numbers, and nothing
        // that could read as a ranking).
        let who: Vec<usize> = (0..MAX_PLAYERS).filter(|&s| self.played[s]).collect();
        let n = who.len().max(1) as f32;
        for (i, &slot) in who.iter().enumerate() {
            let x = (i as f32 - (n - 1.0) * 0.5) * 380.0;
            self.label(
                ctx,
                &format!("{} Chef", player_name(slot)),
                38.0,
                player_light(slot),
                5.0,
                Vec2::new(x, 180.0),
                z::HUD,
            );
        }
        // (Cooking again, or home, is the core's end band; see results.)
    }

    fn lay_dish(&mut self, ctx: &mut Ctx, dish: Kind, at: Vec2) {
        let plate = self
            .lib
            .get(ctx, "plate_big", false, || pieces::plate(150.0));
        let put = |ctx: &mut Ctx, screen: &mut Vec<Node>, mesh, off: Vec2, s: f32, zz: f32| {
            screen.push(ctx.spawn_mesh(
                mesh,
                None,
                Tf::at_v(at + off, z::STAGE + 2.0 + zz).scaled(s),
            ));
        };
        match dish {
            Kind::Chop => {
                let back = self
                    .lib
                    .get(ctx, "salad_back", false, pieces::salad_bowl_back);
                let heap = self.lib.get(ctx, "salad_heap", false, pieces::salad_heap);
                let front = self
                    .lib
                    .get(ctx, "salad_front", false, pieces::salad_bowl_front);
                put(ctx, &mut self.screen, back, Vec2::new(0.0, 20.0), 0.9, 0.0);
                put(ctx, &mut self.screen, heap, Vec2::new(0.0, 20.0), 0.9, 0.1);
                put(ctx, &mut self.screen, front, Vec2::new(0.0, 20.0), 0.9, 0.2);
            }
            Kind::Stove => {
                put(ctx, &mut self.screen, plate, Vec2::ZERO, 1.0, 0.0);
                let cake = self
                    .lib
                    .get(ctx, "stacked_cake", false, pieces::stacked_pancake);
                for k in 0..7 {
                    put(
                        ctx,
                        &mut self.screen,
                        cake,
                        Vec2::new(0.0, 6.0 + k as f32 * 11.0),
                        1.0,
                        0.1 + k as f32 * 0.01,
                    );
                }
                let butter = self.lib.get(ctx, "butter", false, pieces::butter_pat);
                put(
                    ctx,
                    &mut self.screen,
                    butter,
                    Vec2::new(0.0, 88.0),
                    1.0,
                    0.2,
                );
            }
            Kind::Bake => {
                put(ctx, &mut self.screen, plate, Vec2::ZERO, 1.0, 0.0);
                let c = self.lib.get(ctx, "cookie_baked", false, || {
                    pieces::oven_cookie(Vec2::new(52.0, 21.0), 7, true)
                });
                for (k, off) in [
                    (-60.0, 0.0),
                    (0.0, -14.0),
                    (60.0, 0.0),
                    (-30.0, 22.0),
                    (30.0, 22.0),
                    (0.0, 40.0),
                ]
                .into_iter()
                .enumerate()
                {
                    put(
                        ctx,
                        &mut self.screen,
                        c,
                        Vec2::new(off.0, off.1),
                        1.0,
                        0.1 + 0.01 * (6 - k) as f32,
                    );
                }
            }
            Kind::Grill => {
                put(ctx, &mut self.screen, plate, Vec2::ZERO, 1.0, 0.0);
                let b = self.lib.get(ctx, "burger", false, pieces::burger);
                let corn = self
                    .lib
                    .get(ctx, "corn_grilled", false, || pieces::corn_cob(true));
                put(ctx, &mut self.screen, corn, Vec2::new(0.0, 30.0), 0.5, 0.05);
                put(ctx, &mut self.screen, b, Vec2::new(-50.0, 0.0), 1.0, 0.1);
                put(ctx, &mut self.screen, b, Vec2::new(55.0, -6.0), 1.0, 0.12);
            }
        }
    }

    // ---- per frame --------------------------------------------------------

    /// The card turned to another dish (its middle card is the one
    /// cooked).
    fn preview(&mut self, ctx: &mut Ctx) {
        if let Some(k) = self
            .card
            .answer("dish")
            .and_then(Kind::from_arg)
            .filter(|&k| k != self.kind)
        {
            self.kind = k;
            ctx.sound("core:join", 0.5);
        }
    }

    fn update_station(&mut self, ctx: &mut Ctx, live: bool) {
        let (kit, lib) = (&mut self.kit, &mut self.lib);
        match &mut self.station {
            Some(Station::Chop(s)) => s.update(ctx, kit, lib, live),
            Some(Station::Stove(s)) => s.update(ctx, kit, lib, live),
            Some(Station::Bake(s)) => s.update(ctx, kit, lib, live),
            Some(Station::Grill(s)) => s.update(ctx, kit, lib, live),
            None => {}
        }
        self.kit.step(ctx);
        self.kit.announcer.update(ctx);
    }

    fn cooking(&mut self, ctx: &mut Ctx) {
        for s in 0..MAX_PLAYERS {
            if ctx.player(s).is_some() {
                self.played[s] = true;
            }
        }
        self.update_station(ctx, true);
        // (Blank until the first one is made: never a "0".)
        let text = match &self.station {
            Some(Station::Chop(s)) if s.count > 0 => format!("Salad: {}", s.count),
            Some(Station::Stove(s)) if s.count > 0 => format!("Pancakes: {}", s.count),
            Some(Station::Bake(s)) if s.cookies > 0 => format!("Cookies: {}", s.cookies),
            _ => String::new(),
        };
        if let Some((node, shown)) = &mut self.hud_count {
            if *shown != text {
                ctx.set_text(*node, &text);
                *shown = text;
            }
        }
        let over = match self.kind.secs() {
            Some(secs) => {
                let left = (secs - self.clock).ceil().max(0.0) as u32;
                if let Some((node, shown)) = &mut self.hud_time {
                    if *shown != left {
                        ctx.set_text(*node, &format!("{}:{:02}", left / 60, left % 60));
                        if left <= 5 && left > 0 {
                            ctx.sound("core:tick", 0.4);
                        }
                        *shown = left;
                    }
                }
                self.clock >= secs
            }
            None => match &self.station {
                Some(Station::Bake(b)) => b.step == Step::Done,
                Some(Station::Grill(g)) => g.finished(),
                _ => false,
            },
        };
        if over {
            self.finish_station(ctx);
        }
    }

    fn results(&mut self, ctx: &mut Ctx) {
        // The core's end band (KEEP PLAYING: the same dish again; GO BACK
        // and its quiet time-out: home), once the dinner has had its
        // moment.
        if !self.ended && self.clock >= RESULTS_INPUT_DELAY_SECS {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }
}

impl Game for Crew {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        ctx.music("music.wav", 0.3, true);
        let mut lib = Library::default();
        let bg = lib.get(ctx, "title_bg", false, art::board_scene);
        let title_bg = ctx.spawn_mesh(bg, None, Tf::at(0.0, 0.0, z::STAGE));
        let kind = ctx
            .arg("station")
            .and_then(Kind::from_arg)
            .unwrap_or(Kind::Chop);
        let mut game = Crew {
            state: State::Title,
            kind,
            clock: 0.0,
            lib,
            kit: Kit::new(),
            station: None,
            made: Made {
                line: String::new(),
            },
            played: [false; MAX_PLAYERS],
            title_bg,
            screen: Vec::new(),
            bobs: Vec::new(),
            card: play_card(kind),
            ended: false,
            set_for: 0,
            hud_count: None,
            hud_time: None,
        };
        // The card opens on the dish kept for this session (else the
        // `station=` start option, else the salad).
        game.card.open(ctx);
        game.go(ctx, State::Title);
        game
    }

    fn update(&mut self, ctx: &mut Ctx) {
        self.clock += ctx.dt();
        self.kit.motion.track(ctx);
        for b in &self.bobs {
            b.update(ctx);
        }
        // The Play Card: the dish, the start (after the core's count-in),
        // KEEP PLAYING (the same dish again), back to the card.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => {
                self.begin(ctx);
                return;
            }
            Some(CardEvent::Changed(_)) => self.preview(ctx),
            // KEEP PLAYING: the dinner table goes and the station is set
            // out again while the core counts in.
            Some(CardEvent::Replaying) => {
                self.go(ctx, State::Ready);
                return;
            }
            Some(CardEvent::ToCard) => {
                self.go(ctx, State::Title);
                return;
            }
            _ => {}
        }
        match self.state {
            State::Title => {}
            State::Ready => self.update_station(ctx, false),
            State::Cooking => self.cooking(ctx),
            State::Results => self.results(ctx),
        }
    }
}

export_game!(Crew);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_play_card_asks_only_for_the_dish_on_a_carousel_of_four() {
        let card = play_card(Kind::Chop);
        let rail = card.rail();
        // One step, the dish: four cards on a carousel, the last step (the
        // middle card is the choice; the ready check starts). No level, no
        // grown-ups' setting.
        assert_eq!(rail.steps.len(), 1);
        assert_eq!(rail.live_steps(), vec![0]);
        let dish = &rail.steps[0];
        assert_eq!(dish.key, "dish");
        assert_eq!(dish.kind, dadtainment_sdk::playcard::StepKind::Group);
        assert_eq!(dish.options.len(), 4);
        assert!(
            dish.options
                .iter()
                .all(|o| o.image.is_some() && o.start.is_some() && Kind::from_arg(&o.id).is_some())
        );
        assert_eq!(card.answer("dish"), Some("salad"));
        assert_eq!(card.setting_value("lights"), None);
    }

    #[test]
    fn the_card_opens_on_the_start_option_dish() {
        for k in MENUS {
            assert_eq!(play_card(k).answer("dish"), Some(k.id()));
        }
    }

    #[test]
    fn every_dish_has_an_id_art_and_start_lines_and_old_args_still_work() {
        for k in MENUS {
            assert_eq!(Kind::from_arg(k.id()), Some(k));
            assert!(k.image().starts_with("cards/"));
            let (solo, together) = k.start_line();
            assert!(!solo.is_empty() && together.ends_with("together!"));
        }
        assert_eq!(Kind::from_arg("stove"), Some(Kind::Stove));
        assert_eq!(Kind::from_arg("grill"), Some(Kind::Grill));
        assert_eq!(Kind::from_arg("soup"), None);
    }

    #[test]
    fn the_table_celebrates_what_was_made_together_with_no_grade() {
        assert_eq!(
            made_line("6 pancakes", 2).as_deref(),
            Some("Together you made 6 pancakes!")
        );
        assert_eq!(
            made_line("3 burgers, 3 corn", 1).as_deref(),
            Some("You made 3 burgers, 3 corn!")
        );
        // Nothing counted: the cheer stands alone (never a "0").
        assert_eq!(made_line("", 2), None);
    }

    #[test]
    fn chefs_together_only_when_two_cooked() {
        let grill = MENUS.iter().position(|&m| m == Kind::Grill).unwrap();
        assert_eq!(headline(grill, 2), "Chefs together!");
        assert_eq!(headline(grill, 1), "Hot off the grill!");
        for dish in 0..MENUS.len() {
            assert!(!headline(dish, 1).contains("together"));
        }
    }

    #[test]
    fn the_goal_line_fits_on_one_line() {
        // (About 40 characters, so it clears the title.)
        assert!(GOAL.len() <= 40);
    }
}
