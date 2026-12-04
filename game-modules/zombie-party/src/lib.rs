//! Phantasma (package zombie-party; formerly Spooky Party): the players
//! pick who they party with on the title's carousel - zombies, Day of the
//! Dead skeletons, ghosts, mummies or monsters (creature.rs) - and the game
//! plays with each one's figures, setting and music.
//!
//! **The Day of the Dead plays Wake the Fiesta** (wake.rs, a redesign of
//! the loop): sleepers doze round each spot, the
//! players choose whom to wake with a lantern turned by the body, each
//! wake adds a part to the band's song or lights the place and stays, the
//! spot ends when its band is up and its Big Sleeper (a giant puppet) is
//! woken with a combo, and the round ends with a parade the players lead
//! round the kiosk. The words on screen come from one copy system
//! (copy.rs). The other creatures still play the queue below.
//!
//! Told with the zombies:
//! at nightfall a town square fills with friendly, lonely
//! zombies dressed for a party that never started (droopy party hats,
//! crooked bow ties, a tuba player without a tuba). One or two players
//! are the party starters.
//!
//! The players stand in place and the zombies shuffle up to them, each
//! with a thought bubble saying what it wants: a high five (a bent-elbow
//! slap on one side), a double high five, a low five, a hug, a dance-off
//! (copy its silly move), or a conga line (turn the body to face it).
//! Every zombie they celebrate with wakes up: colour warms into it, its
//! hat pops perky, music and lights come on, and the gloomy, foggy square
//! becomes a block party. A zombie nobody reaches wanders off happy;
//! nothing is ever missed. The count is the zombies woken up together.
//!
//! Between spots the camera glides on, no walking: the creature's three
//! places. After the last, the creature's own finale there: everyone
//! dances, and both arms thrown up together set off its celebration.
//!
//! Flow: the Play Card (the SDK's shared setup, docs/SETUP.md in
//! DadTainment: take a seat, the creature is the middle card of its
//! carousel, raise a hand; the core counts in with the start line) -> the
//! Party (three spots, gliding between them) -> the Finale -> the End (the
//! party's moment, then the core's end band: KEEP PLAYING, the same
//! creatures again; GO BACK, home). Back from a round goes to the card.
//!
//! The 3D scene is the engine's 3D tier (docs/SDK3D.md in DadTainment);
//! an older core gets a polite message. The quality governor (quality.rs)
//! starts the phone at Low and steps down on sustained frame load or heat.
//!
//! Start options (DAD_GAME_ARGS on the desktop): `spot=0..3` (start at
//! that spot; 3 is the rooftop), `quality=0..3` (pin a tier), `stats=1`
//! (log the tier and the frame load), `awake=1` (the first spot starts
//! lit, its sleepers dancing, for pictures), `card=1` (the launcher card's
//! picture: no words or bubbles, a closer camera, the bots holding their
//! hands up to the zombies'), `zlook=0..4` (the zombies' look, zlooks.rs:
//! 0 the party zombie (the default, and the family look), 1 the classic shambler, 2 ragged townsfolk, 3 the
//! frightful one, 4 the shambler on the townsfolk: desktop pictures only), `closeup=1` (for pictures: the camera close on the
//! nearest sleepy zombie), `creature=<name>` (start with that creature).

mod art;
mod copy;
mod creature;
mod fiesta;
mod gesture;
mod hud;
mod party;
mod quality;
mod scenes;
mod shaders;
mod stems;
mod town;
mod wake;
mod world;
mod zlooks;
mod zombie;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Camera3, Card, Quat, Vec3, look_rotation};
use dadtainment_sdk::ui::{Announcer, Bob, cream, gold, muted, player_light, player_name, z};
use dadtainment_sdk::ui::{CardEvent, Opt, PlayCard, Step as CardStep};
use dadtainment_sdk::{Color, Ctx, Game, MeshId, Music, Node, Shape, Tf, Vec2, export_game};

use copy::Banner;
use creature::Creature;
use gesture::{Move, Reader, ema};
use hud::Bubble;
use party::{Autopilot, Event, Hands, Intent, MAX_LANES, Party, Phase, SPOTS, Want};
use quality::Governor;
use wake::{Role, STEMS, Stem};
use world::{Guide, World};

/// Gliding from one spot to the next, and up to the rooftop.
const GLIDE_SECS: f32 = 5.0;
/// The party's end has its moment before the core's end band goes up.
const END_INPUT_DELAY: f32 = 2.5;
/// Spoken praise at most this often.
const PRAISE_EVERY: f32 = 3.2;
/// The card's goal line (one line, clear of the title).
const GOAL: &str = "Wake the sleepy ones for a party!";
/// The creature cards' size on the card's carousel (their key art's).
const CREATURE_CARD: Vec2 = Vec2::new(400.0, 220.0);

/// The Play Card: one step, the creature (five cards on a carousel; the
/// middle card is the choice, and a raised hand starts). No level (the
/// lanes adapt in play), no grown-ups' setting.
fn play_card(first: Creature) -> PlayCard {
    let mut who = CardStep::group("creature", "Who's at the party?");
    for c in Creature::ALL {
        who = who.option(
            Opt::new(c.arg(), c.title())
                .blurb(c.tagline())
                .image(&format!("cards/{}.jpg", c.arg()))
                .how(c.how()),
        );
    }
    PlayCard::new(GOAL)
        .title(&[(GAME_NAME, Color::srgb(1.0, 0.62, 0.2))])
        .start_line("Start the party!", "Start the party together!")
        .card_size(CREATURE_CARD)
        // (The players are their own 3D figures among the creatures: no
        // ghosts.)
        .ghosts(false)
        .step(who.default_id(first.arg()))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    NoEngine,
    /// Behind the Play Card: the creature's place, its sleepers about.
    Title,
    /// The first spot set out (behind the core's count-in after KEEP
    /// PLAYING, or for a moment before the party starts).
    Ready,
    Party,
    Glide,
    /// The creature's own finale after the last spot (no fireworks: Sky
    /// Show is the fireworks game).
    Finale,
    End,
}

/// The game's name on screen (the logo, the back button).
const GAME_NAME: &str = "PHANTASMA";
/// The parade's look back along the column (s), and from one to the next
/// at the least (s).
const LOOK_BACK: f32 = 3.0;
const LOOK_WAIT: f32 = 9.0;

fn party_pink() -> Color {
    Color::srgb(1.0, 0.45, 0.7)
}

/// "3 skeletons woke up (together)".
fn woke_line(n: u32, together: bool) -> String {
    let c = Creature::now();
    let who = if n == 1 { c.one() } else { c.many() };
    format!(
        "{n} {who} woke up{}",
        if together { " together" } else { "" }
    )
}

/// "The trumpets join the band!" / "The guitarrón joins the band!"
fn joins(s: Stem) -> String {
    let plural = s.name().ends_with('s');
    format!(
        "{} {} the band!",
        capitalise(s.name()),
        if plural { "join" } else { "joins" }
    )
}

/// "the trumpets" -> "The trumpets".
fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The fiesta's end: one shared line, the round's (a count of friends, as
/// a celebration: never compared).
fn fiesta_line(p: &Party) -> String {
    let n = p.woken;
    let stems = p.fiesta.stems.iter().filter(|&&k| k > 0).count();
    let petals = if p.fiesta.parade.bursts > 0 {
        format!(", and the {} flew!", Creature::now().burst())
    } else {
        "!".to_string()
    };
    match stems {
        0 => format!("Our {}: {n} friends{petals}", Creature::now().party_word()),
        1 => format!(
            "Our {}: {n} friends, 1 instrument{petals}",
            Creature::now().party_word()
        ),
        s => format!(
            "Our {}: {n} friends, {s} instruments{petals}",
            Creature::now().party_word()
        ),
    }
}

/// Each player's own moment at the fiesta's end, by what they did:
/// distinct lines (the second player never gets the first's).
fn fiesta_cheers(p: &Party, slots: &[usize]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (k, _) in slots.iter().enumerate() {
        let d = p.fiesta.deeds[k.min(MAX_LANES - 1)];
        let mut lines: Vec<String> = Stem::ALL
            .iter()
            .filter(|s| d.stems[s.index()])
            .map(|s| format!("Woke {}!", s.name()))
            .collect();
        if d.big_steps > 0 {
            lines.push("Woke a Big Sleeper!".into());
        }
        if d.joined > 0 {
            lines.push("Gathered friends for the parade!".into());
        }
        if d.catches > 0 {
            lines.push(Creature::now().gift_caught().into());
        }
        if d.stomps > 0 {
            lines.push("Stomped the big drum!".into());
        }
        if d.bursts > 0 {
            lines.push(format!("Made the {} fly!", Creature::now().burst()));
        }
        if d.wakes > 0 {
            lines.push("Lit up the plaza!".into());
        }
        lines.extend([
            "Led the parade!".to_string(),
            "Fiesta star!".to_string(),
            "Danced all night!".to_string(),
        ]);
        // Each player's first line nobody has yet (a different one each
        // round for the same deeds: rotated by the round).
        let pick = lines
            .iter()
            .find(|l| !out.contains(l))
            .cloned()
            .unwrap_or_else(|| "Fiesta star!".into());
        out.push(pick);
    }
    out
}

/// The queue's end cheers (the other creatures): each player's most
/// done move, never the same line as the other's.
fn queue_cheers(p: &Party, slots: &[usize]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for &slot in slots {
        let m = p.moves[slot.min(MAX_LANES - 1)];
        let mut kinds: Vec<usize> = (0..m.len()).filter(|&i| m[i] > 0).collect();
        kinds.sort_by_key(|&i| (std::cmp::Reverse(m[i]), i));
        let mut lines: Vec<String> = kinds
            .iter()
            .map(|&i| party::CHEERS[i].to_string())
            .collect();
        lines.extend(["Party star!".to_string(), "Dance champion!".to_string()]);
        let pick = lines
            .iter()
            .find(|l| !out.contains(l))
            .cloned()
            .unwrap_or_else(|| "Party star!".into());
        out.push(pick);
    }
    out
}

/// The creature's own colour (the HUD, the end).
fn creature_tone() -> Color {
    let [r, g, b] = Creature::now().colour();
    Color::srgb(r, g, b)
}

/// Where a lane's player stands across a spot (alone: the middle; two:
/// Red left, Blue right, each in the middle of their half).
fn lane_x(lane: usize, lanes: usize) -> f32 {
    if lanes <= 1 {
        0.0
    } else {
        (lane as f32 - 0.5) * 2.0 * party::LANE_X
    }
}

/// The play screen's words and markers.
struct Hud {
    nodes: Vec<Node>,
    count: Node,
    prompt: Node,
    /// The top line's parts, one over each player (players asked different
    /// moves), and what they show.
    /// what they show.
    halves: [Node; MAX_LANES],
    shown_halves: [String; MAX_LANES],
    /// The dozing sleepers' chips (one per character), and which picture
    /// each shows (usize::MAX: hidden).
    chips: Vec<(Node, usize)>,
    stops: Vec<Node>,
    shown: (u32, String, usize),
    born: bool,
}

struct ZombieParty {
    state: State,
    clock: f32,
    round: u32,
    party: Party,
    /// The finale: how far it has come (0..1), the next burst, done.
    finale: f32,
    finale_burst: f32,
    finale_done: f32,
    /// The parade's look-back at the column (s left), and the wait
    /// before the next.
    look_back: f32,
    look_wait: f32,
    world: Option<World>,
    slots: Vec<usize>,
    readers: [Reader; MAX_LANES],
    pilots: [Autopilot; MAX_LANES],
    quality: Governor,
    cam: Camera3,
    cam_init: bool,
    /// The spot the camera is at (3: the rooftop), and a glide's start.
    spot: usize,
    glide_from: usize,
    began_next: bool,
    start_spot: usize,
    awake_start: bool,
    /// A picture for the launcher card: no words or bubbles, a closer
    /// camera, the bots holding up their hands to the zombies'.
    card: bool,
    /// The Play Card (the creature, the ready check, the core's count-in
    /// and end band), and the end band asked for (once per party).
    setup: PlayCard,
    ended: bool,
    /// The zombie look chosen.
    zlook: u32,
    /// For pictures: the camera close on a sleepy zombie (and which).
    closeup: bool,
    close_on: Option<usize>,
    stats: bool,
    stats_clock: f32,
    praise_cool: f32,
    groan_cool: f32,
    events: Vec<Event>,
    zones_on: bool,
    pause_on: bool,
    /// The desktop's bots' hand targets (per seat, per hand).
    bot_hands: [[Node; 2]; MAX_LANES],
    // 2D
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    announcer: Announcer,
    hud: Option<Hud>,
    bubbles: Vec<Bubble>,
    music: Option<Music>,
    gloom: Option<Music>,
    volumes: (f32, f32),
    /// The dance crew's mirror per lane: how long the player's arms have
    /// been up and about (or resting), so it starts and stops calmly.
    crew_on: [f32; MAX_LANES],
    /// The copy system (copy.rs): the banner's queue and its line on
    /// screen (node, age); the top line's halves for two players.
    banner: Banner,
    banner_node: Option<(Node, f32)>,
    /// The fiesta's band (wake.rs): each stem's music, its volume now.
    stems: Vec<Music>,
    stem_vol: [f32; STEMS],
    /// The fiesta: a lantern has chosen yet (the first line teaches it);
    /// the desktop bots' figures hop with their stomps.
    chose_once: bool,
    hop: [f32; MAX_LANES],
    /// The sleepers' chips' pictures (hud.rs `chip`), made once.
    chip_meshes: Vec<MeshId>,
    /// `demo=1|2`: that many in-game bots play whole rounds by themselves.
    demo: usize,
}

impl ZombieParty {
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
        // The banner's news carries on through the round (a spot's name
        // over the glide), never into the screens around it.
        if !matches!(next, State::Glide | State::Party | State::Finale) {
            self.banner.clear();
            if let Some((n, _)) = self.banner_node.take() {
                ctx.despawn(n);
            }
        }
        // The play HUD stays up from spot to spot.
        if !matches!(next, State::Glide | State::Party | State::Finale)
            || (next == State::Finale && !self.party.is_fiesta())
        {
            if let Some(h) = self.hud.take() {
                for n in h.nodes {
                    ctx.despawn(n);
                }
            }
        }
        self.ended = false;
        let from = self.state;
        self.state = next;
        self.clock = 0.0;
        if self.stats {
            ctx.log(&format!("zombie-party: {next:?} at {:.1} s", ctx.time()));
        }
        match next {
            State::NoEngine => self.enter_no_engine(ctx),
            State::Title => self.enter_title(ctx),
            State::Ready => self.enter_ready(ctx),
            State::Party => self.enter_party(ctx, from),
            State::Glide => self.enter_glide(ctx),
            State::Finale => self.enter_finale(ctx),
            State::End => self.enter_end(ctx),
        }
    }

    /// Sets the creature: its figures and its setting (the scene built
    /// again, reusing the last one's meshes) and its music.
    fn pick(&mut self, ctx: &mut Ctx, c: Creature) {
        if self.world.is_some() && Creature::now() == c {
            return;
        }
        c.set();
        art::set_zlook(c.look(self.zlook));
        let meshes = self
            .world
            .take()
            .map(|w| w.despawn(ctx))
            .unwrap_or_default();
        self.world = Some(World::new(ctx, self.quality.tier(), meshes));
        for m in [self.music.take(), self.gloom.take()].into_iter().flatten() {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        for m in self.stems.drain(..) {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        self.music = Some(ctx.music(c.music(), 0.1, true));
        self.gloom = Some(ctx.music(c.quiet(), 0.45, true));
        self.volumes = (0.1, 0.45);
        self.cam_init = false;
        if self.stats {
            ctx.log(&format!("zombie-party: creature {}", c.arg()));
        }
    }

    /// The fiesta's band: every stem starts at once, silent, so they stay
    /// together as one song; each comes up as its musicians wake. The
    /// title's full tune stops meanwhile.
    fn start_stems(&mut self, ctx: &mut Ctx) {
        self.stop_stems(ctx);
        if let Some(m) = self.music.take() {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        self.stems = Stem::ALL
            .iter()
            .map(|s| ctx.music(s.asset(), 0.0, true))
            .collect();
        self.stem_vol = [0.0; STEMS];
    }

    /// Back to the title's tune.
    fn stop_stems(&mut self, ctx: &mut Ctx) {
        for m in self.stems.drain(..) {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        if self.music.is_none() && self.world.is_some() {
            self.music = Some(ctx.music(Creature::now().music(), 0.1, true));
            self.volumes.0 = 0.1;
        }
    }

    /// A line of news in the banner (copy.rs), in `color`.
    fn news(&mut self, line: &str, color: Color, size: f32, secs: f32, urgent: bool) {
        self.banner.say(line, color.0, size, secs, urgent);
    }

    /// The banner's line on screen: one at a time, popping in.
    fn banner_frame(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        if let Some(change) = self.banner.step(dt) {
            if let Some((n, _)) = self.banner_node.take() {
                ctx.despawn(n);
            }
            if let Some(l) = change {
                let n = ctx.spawn_text(
                    &l.text,
                    l.size,
                    Color(l.color),
                    7.0,
                    None,
                    Tf::at(0.0, copy::BANNER_Y, z::OVERLAY).scaled(1.3),
                );
                self.banner_node = Some((n, 0.0));
            }
        }
        if let Some((n, age)) = self.banner_node.as_mut() {
            *age += dt;
            let k = (*age / 0.22).min(1.0);
            let s = 1.0 + (1.0 - k) * 0.3 - (k * std::f32::consts::PI).sin() * 0.08;
            if *age < 0.4 {
                ctx.set_transform(*n, Tf::at(0.0, copy::BANNER_Y, z::OVERLAY).scaled(s));
            }
        }
    }

    // ---- screens ------------------------------------------------------

    fn enter_no_engine(&mut self, ctx: &mut Ctx) {
        ctx.seats(op::SEATS_HIDDEN);
        self.bob(
            ctx,
            GAME_NAME,
            120.0,
            creature_tone(),
            Vec2::new(0.0, 200.0),
            0.0,
        );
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
            "Please update the app, then come back to party!",
            40.0,
            Color::srgb(0.9, 1.0, 0.9),
            4.0,
            Vec2::new(0.0, -50.0),
            z::HUD,
        );
    }

    /// Behind the Play Card (it draws the title, the goal, the creatures'
    /// carousel and runs the seats and the ready check): the creature's
    /// place, its sleepers about.
    fn enter_title(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(false);
        self.stop_stems(ctx);
        self.set_creature(ctx);
        self.spot = 0;
        self.new_party(ctx);
        self.party.title_sleepers(5);
        self.cam_init = false;
    }

    /// The creature is the card's answer (its middle card); its place and
    /// music come up behind the card. True if it changed.
    fn set_creature(&mut self, ctx: &mut Ctx) -> bool {
        let Some(c) = self.setup.answer("creature").and_then(Creature::from_arg) else {
            return false;
        };
        if self.world.is_some() && c == Creature::now() {
            return false;
        }
        self.pick(ctx, c);
        true
    }

    /// The card turned to another creature: its place, live, behind it.
    fn preview(&mut self, ctx: &mut Ctx) {
        if self.state == State::Title && self.set_creature(ctx) {
            self.new_party(ctx);
            self.party.title_sleepers(5);
        }
    }

    /// The card's start (after the core's count-in, which carried the
    /// start line): the first spot (already set out after KEEP PLAYING),
    /// then the party at once.
    fn begin(&mut self, ctx: &mut Ctx) {
        if self.set_creature(ctx) || self.state != State::Ready {
            self.go(ctx, State::Ready);
        }
        // Everyone just raised a hand facing the TV: their neutral facing.
        for &s in &self.slots {
            if let Some(b) = ctx.player(s) {
                self.readers[s.min(MAX_LANES - 1)].calibrate(&b);
            }
        }
        self.go(ctx, State::Party);
    }

    /// The first spot set out (no count of the game's own: the core's
    /// count-in runs over it after KEEP PLAYING).
    fn enter_ready(&mut self, ctx: &mut Ctx) {
        self.new_party(ctx);
        self.spot = self.start_spot.min(3);
        if self.spot < SPOTS {
            self.party
                .begin_spot(self.spot, town::spot(self.spot).origin);
            if self.awake_start {
                self.party.lit_floor[self.spot] = 1.0;
                if self.card {
                    // More of the street dancing, and both hands up for the
                    // picture (a double high five: no single arm raised).
                    self.party.title_sleepers(4);
                    for l in 0..self.party.lanes.len() {
                        if let Some(i) = self.party.lanes[l].asking {
                            self.party.zombies[i].want = Some(Want::Double);
                        }
                    }
                }
                self.party.wake_sleepers();
            }
        }
        self.cam_init = false;
        self.chose_once = false;
        if self.party.is_fiesta() {
            self.start_stems(ctx);
        }
    }

    fn enter_party(&mut self, ctx: &mut Ctx, from: State) {
        if self.hud.is_none() && !self.card {
            self.make_hud(ctx);
        }
        for r in &mut self.readers {
            r.settle();
        }
        let name = Creature::now().spot_names()[self.spot.min(3)];
        self.news(name, cream(), 84.0, 2.2, true);
        if self.party.is_fiesta()
            && self.party.fiesta.surprise_spot == self.spot.min(SPOTS - 1)
            && self.state == State::Party
        {
            self.news(
                "Look for the star: a surprise sleeps here!",
                gold(),
                56.0,
                2.4,
                false,
            );
        }
        if from == State::Ready {
            ctx.sound("core:go", 0.5);
        }
    }

    fn enter_glide(&mut self, ctx: &mut Ctx) {
        self.glide_from = self.spot;
        self.began_next = false;
        ctx.sound("whoosh.wav", 0.5);
        let line = if self.party.is_fiesta() {
            "The band moves on!"
        } else {
            "The party moves on!"
        };
        self.news(line, gold(), 70.0, 2.0, false);
    }
    /// The finale, where the last spot's party is: everyone woken dances
    /// round the players, who dance along and throw both arms up
    /// together (arms down first, then up: never one arm alone); each time
    /// the creature's celebration bursts, and the meter fills to the end.
    fn enter_finale(&mut self, ctx: &mut Ctx) {
        self.finale = 0.0;
        self.look_back = 0.0;
        self.look_wait = 4.0;
        self.finale_burst = 0.0;
        self.finale_done = 0.0;
        for r in &mut self.readers {
            r.settle();
        }
        if self.party.is_fiesta() {
            // The parade: led round the kiosk by the players, everyone
            // woken in it (wake.rs).
            self.party.parade_begin(wake::route(Creature::now()));
            self.cam_init = false;
            self.news(Creature::now().procession(), gold(), 84.0, 2.4, true);
            ctx.sound("core:go", 0.45);
            return;
        }
        self.party.lit = [1.0; SPOTS];
        let line = match Creature::now() {
            Creature::Zombies => "The whole town dances!",
            Creature::Skeletons => "The procession to the church!",
            Creature::Ghosts => "Send up the lanterns!",
            Creature::Mummies => "Open the great door!",
            Creature::Monsters => "The grand waltz!",
        };
        self.news(line, gold(), 84.0, 2.6, true);
        ctx.sound("core:go", 0.45);
    }

    /// The fiesta's parade: marching moves it, turning steers it, both
    /// arms up burst petals; it ends at the kiosk's steps, then (a few
    /// seconds on, the moment seen) the end card.
    fn parade_step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.read(ctx);
        let auto = self.auto(ctx);
        let lanes = self.party.lanes.len();
        let intents: Vec<Intent> = (0..lanes)
            .map(|lane| {
                let slot = self.party.lanes[lane].slot.min(MAX_LANES - 1);
                if auto {
                    let it = self.pilots[slot].parade_intent(&self.party, lane, dt);
                    let hands = self.pilots[slot].hands;
                    self.bot_reach(ctx, slot, hands);
                    it
                } else {
                    Intent::of(&self.readers[slot])
                }
            })
            .collect();
        let mut ev = std::mem::take(&mut self.events);
        self.party.step(&intents, dt, &mut ev);
        for e in ev.drain(..) {
            self.on_event(ctx, e);
        }
        self.events = ev;
        // M2b: a chase camera high behind the players and to their right,
        // the band's first rows low in the picture beside and under them
        // (`parade_view`); on each burst and each friend gathered, a 3 s
        // look back along the whole column; at the kiosk, the whole band.
        // (Seen from behind, their left is the screen's left, and turning
        // right steers right.)
        let (head, dir) = self.party.parade_head();
        let arrived = self.party.fiesta.parade.arrived.is_some();
        let dt = ctx.dt();
        self.look_back = (self.look_back - dt).max(0.0);
        self.look_wait = (self.look_wait - dt).max(0.0);
        let stage = arrived.then(|| wake::arrival_view(&self.party));
        let swing_t = self.party.fiesta.parade.arrived.unwrap_or(0.0) / wake::SWING_SECS;
        let (pos, look, fov) = if stage.is_some() {
            wake::arrival_swing(&self.party, swing_t)
        } else if self.look_back > 0.0 {
            wake::look_back_view(&self.party)
        } else {
            let pp = &self.party.fiesta.parade;
            wake::parade_view(head, pp.start, pp.centre, pp.s, self.party.lanes.len())
        };
        // (Calm swings to the look-back and back; the chase itself close.)
        let swing = self.look_back > 0.0 || self.look_wait > LOOK_WAIT - LOOK_BACK - 1.2;
        // (The swing is already smooth: followed closely.)
        self.place_camera(
            ctx,
            pos,
            look,
            fov,
            if arrived {
                0.08
            } else if swing {
                0.55
            } else {
                wake::chase_tau(self.party.fiesta.parade.centre)
            },
        );
        let n = self.slots.len().clamp(1, MAX_LANES);
        // (Side by side at the head, Red on the left.)
        let way = {
            let pp = &self.party.fiesta.parade;
            wake::parade_dir(pp.start, pp.centre, pp.s)
        };
        // (Arrived: they step out in front of the band, facing the camera.)
        let ease = self
            .party
            .fiesta
            .parade
            .arrived
            .map_or(0.0, |t| wake::step_out(t / wake::SWING_SECS));
        let curtain = if stage.is_some() {
            wake::curtain_players(&self.party, swing_t)
        } else {
            Vec::new()
        };
        for (i, &slot) in self.slots.iter().enumerate().take(MAX_LANES) {
            let gap = wake::parade_gap(self.party.fiesta.parade.centre);
            let mut at = wake::parade_player(head, way, i, n, gap);
            if stage.is_some() {
                // (Through the swing, side by side across the camera's view:
                // Red on the left all the way round.)
                let _ = ease;
                at = curtain.get(i).copied().unwrap_or(at);
            }
            let at = at + Vec3::Y * self.hop[slot.min(MAX_LANES - 1)];
            let face = if let Some((cam, _, _, _)) = stage {
                (cam - at).with_y(0.0)
            } else {
                dir
            };
            let yaw = (-face.x).atan2(-face.z);
            ctx.avatar3d_place(slot, at, Quat::from_rotation_y(yaw), 1.0, 0.0);
        }
        if self.party.parade_done() {
            self.go(ctx, State::End);
        }
    }

    /// A burst or a friend gathered in the parade: look back along the
    /// column (not again for a while).
    fn start_look_back(&mut self) {
        if self.state == State::Finale
            && self.party.fiesta.parade.arrived.is_none()
            && self.look_wait <= 0.0
        {
            self.look_back = LOOK_BACK;
            self.look_wait = LOOK_WAIT;
        }
    }

    fn finale_step(&mut self, ctx: &mut Ctx) {
        if self.party.is_fiesta() {
            self.parade_step(ctx);
            return;
        }
        let dt = ctx.dt();
        self.read(ctx);
        if Creature::now() == Creature::Skeletons {
            // The procession walks round the kiosk, candles in hand.
            self.party.procession(town::BANDSTAND, self.clock);
        }
        self.party.idle(dt);
        let auto = self.auto(ctx);
        let lanes = self.slots.len().clamp(1, MAX_LANES);
        let mut lively = 0.0f32;
        let mut ups = 0;
        for lane in 0..lanes {
            let slot = self
                .slots
                .get(lane)
                .copied()
                .unwrap_or(0)
                .min(MAX_LANES - 1);
            if auto {
                // The bots dance, and every few seconds throw both arms up.
                let ph = (self.clock * 0.55 + lane as f32 * 0.3).fract();
                let hands = if ph < 0.45 {
                    Hands::Dance(gesture::Move::Hips)
                } else if ph < 0.75 {
                    Hands::Down
                } else {
                    Hands::Up
                };
                self.bot_reach(ctx, slot, hands);
                lively += 1.0;
                if ph >= 0.75 && ph - dt * 0.55 < 0.75 {
                    ups += 1;
                }
            } else {
                let r = &self.readers[slot];
                lively += r.lively;
                if r.launch {
                    ups += 1;
                }
            }
        }
        lively /= lanes as f32;
        self.finale = (self.finale + dt * (0.025 + 0.05 * lively) + ups as f32 * 0.12).min(1.0);
        self.finale_burst -= dt;
        if (ups > 0 || self.finale_burst <= 0.0) && self.finale_done == 0.0 {
            self.finale_burst = 1.6 - 0.8 * self.finale;
            let r = |k: f32| {
                ((self.clock * 12.9898 + k * 78.233).sin() * 43758.547)
                    .fract()
                    .abs()
            };
            let at = town::spot(self.spot).at(r(1.0) * 6.0 - 3.0, 1.6 + r(2.0), 4.0 + r(3.0) * 4.0);
            if let Some(w) = self.world.as_mut() {
                if Creature::now() == Creature::Ghosts {
                    w.lanterns(ctx, at - Vec3::Y * 1.0);
                } else {
                    w.confetti(ctx, at, ups > 0);
                }
            }
            if ups > 0 {
                ctx.sound(
                    if Creature::now() == Creature::Skeletons {
                        "together.wav"
                    } else {
                        "pop.wav"
                    },
                    0.5,
                );
            }
        }
        if self.finale >= 1.0 || self.clock > 32.0 {
            if self.finale_done == 0.0 {
                ctx.sound("core:cheer", 0.6);
                ctx.sound(Creature::now().fanfare(), 0.6);
            }
            self.finale_done += dt;
            if self.finale_done > 3.5 {
                self.go(ctx, State::End);
            }
        }
        let (pos, look, fov) = self.view(self.spot);
        self.place_camera(ctx, pos, look, fov, 0.9);
        self.place_players(ctx, self.spot, self.spot, 0.0);
    }

    fn enter_end(&mut self, ctx: &mut Ctx) {
        ctx.sound("core:fanfare", 0.45);
        let together = self.slots.len() > 1;
        let card = ctx.mesh(&hud::panel(Vec2::new(1060.0, 420.0), party_pink()), false);
        let c = ctx.spawn_mesh(card, None, Tf::at(0.0, 200.0, z::OVERLAY - 1.0));
        self.screen.push(c);
        let fiesta = self.party.is_fiesta();
        self.label(
            ctx,
            if fiesta {
                Creature::now().end_title()
            } else {
                "What a party!"
            },
            96.0,
            party_pink(),
            8.0,
            Vec2::new(0.0, 340.0),
            z::OVERLAY,
        );
        // The cheer leads; the count is a small, muted detail under it (and
        // not shown at zero). The fiesta's: one shared line, the round's.
        if fiesta {
            self.label(
                ctx,
                &fiesta_line(&self.party),
                46.0,
                creature_tone(),
                5.0,
                Vec2::new(0.0, 250.0),
                z::OVERLAY,
            );
        } else {
            self.label(
                ctx,
                "Everyone is dancing!",
                60.0,
                creature_tone(),
                6.0,
                Vec2::new(0.0, 250.0),
                z::OVERLAY,
            );
            let n = self.party.woken;
            if n > 0 {
                self.label(
                    ctx,
                    &woke_line(n, together),
                    30.0,
                    muted(),
                    3.0,
                    Vec2::new(0.0, 188.0),
                    z::OVERLAY,
                );
            }
        }
        // Each player's own moment, in their colour: never compared, and
        // never the same line twice.
        let lanes: Vec<usize> = self.slots.clone();
        let cheers = if fiesta {
            fiesta_cheers(&self.party, &lanes)
        } else {
            queue_cheers(&self.party, &lanes)
        };
        for (k, &slot) in lanes.iter().enumerate() {
            let cheer = cheers[k].clone();
            let y = 120.0 - k as f32 * 60.0;
            let mut s = Shape::new();
            hud::creature_icon(&mut s, Creature::now(), Vec2::ZERO, 26.0);
            let mesh = ctx.mesh(&s, false);
            let node = ctx.spawn_mesh(mesh, None, Tf::at(-300.0, y, z::OVERLAY));
            self.screen.push(node);
            self.label(
                ctx,
                &format!("{}: {cheer}", player_name(slot)),
                46.0,
                player_light(slot),
                4.0,
                Vec2::new(30.0, y),
                z::OVERLAY,
            );
        }
        // (No buttons of its own: the core's end band, KEEP PLAYING / GO
        // BACK, goes up under it once the moment has been seen.)
    }

    fn make_hud(&mut self, ctx: &mut Ctx) {
        let half = ctx.field() * 0.5;
        let mut nodes = Vec::new();
        let w = 640.0;
        let chip = ctx.mesh(&hud::panel(Vec2::new(w, 84.0), creature_tone()), false);
        nodes.push(ctx.spawn_mesh(
            chip,
            None,
            Tf::at(-half.x + 45.0 + w * 0.5, half.y - 62.0, z::HUD),
        ));
        let mut icon = Shape::new();
        hud::creature_icon(&mut icon, Creature::now(), Vec2::ZERO, 24.0);
        let im = ctx.mesh(&icon, false);
        nodes.push(ctx.spawn_mesh(
            im,
            None,
            Tf::at(-half.x + 95.0, half.y - 66.0, z::HUD + 0.5),
        ));
        let count = ctx.spawn_text(
            "",
            36.0,
            Color::WHITE,
            4.0,
            None,
            Tf::at(
                -half.x + 135.0 + (w - 95.0) * 0.5,
                half.y - 62.0,
                z::HUD + 0.5,
            ),
        );
        let prompt = ctx.spawn_text(
            "",
            50.0,
            cream(),
            6.0,
            None,
            Tf::at(0.0, copy::PROMPT_Y, z::HUD),
        );
        // One part over each player's share of the width (two: the halves;
        // one alone: the whole width).
        let n = self.slots.len().clamp(1, MAX_LANES);
        let halves: [Node; MAX_LANES] = std::array::from_fn(|k| {
            let slot = self.slots.get(k).copied().unwrap_or(k);
            let x = copy::part_x(k, n, half.x * 2.0);
            ctx.spawn_text(
                "",
                copy::PART_SIZE,
                player_light(slot),
                6.0,
                None,
                Tf::at(x, copy::PROMPT_Y, z::HUD),
            )
        });
        nodes.extend(halves);
        // The sleepers' chips (the fiesta), under the bubbles.
        if self.party.is_fiesta() && self.chip_meshes.is_empty() {
            self.chip_meshes = (0..hud::CHIP_ROLES * hud::CHIP_MOVES)
                .map(|k| ctx.mesh(&hud::chip(k / hud::CHIP_MOVES, k % hud::CHIP_MOVES), false))
                .collect();
        }
        let chips: Vec<(Node, usize)> = if self.party.is_fiesta() {
            (0..party::POOL)
                .map(|_| {
                    (
                        ctx.spawn_mesh(
                            self.chip_meshes[0],
                            None,
                            Tf::at(0.0, 3000.0, z::HUD - 3.0),
                        ),
                        usize::MAX,
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        nodes.extend(chips.iter().map(|c| c.0));
        // The night's stops along the top: square, street, park, rooftop.
        let (x0, x1) = (-180.0, 180.0);
        let y = half.y - 52.0;
        let mut track = Shape::new();
        track.rounded_rect(
            Vec2::new(0.0, y),
            Vec2::new(x1 - x0 + 70.0, 50.0),
            25.0,
            Color::srgba(0.08, 0.05, 0.12, 0.78),
            Color::srgba(0.04, 0.02, 0.07, 0.82),
        );
        track.line(
            Vec2::new(x0, y),
            Vec2::new(x1, y),
            4.0,
            Color::srgba(1.0, 0.9, 0.8, 0.35),
        );
        let tm = ctx.mesh(&track, false);
        nodes.push(ctx.spawn_mesh(tm, None, Tf::at(0.0, 0.0, z::HUD)));
        let mut stops = Vec::new();
        for k in 0..4 {
            let x = x0 + (x1 - x0) * k as f32 / 3.0;
            let mut s = Shape::new();
            s.circle(Vec2::ZERO, 14.0, Color::srgb(0.2, 0.15, 0.25));
            s.circle(
                Vec2::ZERO,
                10.0,
                if k == 3 { gold() } else { creature_tone() },
            );
            let m = ctx.mesh(&s, false);
            stops.push(ctx.spawn_mesh(m, None, Tf::at(x, y, z::HUD + 0.3)));
        }
        nodes.extend([count, prompt]);
        nodes.extend(stops.iter().copied());
        self.hud = Some(Hud {
            nodes,
            count,
            prompt,
            halves,
            chips,
            shown_halves: std::array::from_fn(|_| String::from("-")),
            stops,
            shown: (u32::MAX, String::from("-"), usize::MAX),
            born: true,
        });
    }

    // ---- the round ------------------------------------------------------

    /// Who plays: everyone seated (at most two), left to right.
    /// How many play: two at most.
    fn cap(&self) -> usize {
        MAX_LANES
    }

    fn seated(&self, ctx: &Ctx) -> Vec<usize> {
        if self.demo > 0 {
            return (0..self.demo.min(self.cap())).collect();
        }
        let mut s: Vec<usize> = ctx
            .players()
            .map(|b| b.slot)
            .filter(|&s| s < MAX_LANES)
            .collect();
        s.sort_unstable();
        s.truncate(self.cap());
        if s.is_empty() {
            s.push(0);
        }
        s
    }

    fn new_party(&mut self, ctx: &mut Ctx) {
        self.slots = self.seated(ctx);
        self.party = Party::new(self.round, &self.slots, town::spot(0).origin);
        self.readers = Default::default();
        self.pilots = std::array::from_fn(|k| Autopilot::new(self.round * 13 + k as u32 + 1));
        self.events.clear();
        self.remake_bubbles(ctx);
        ctx.player_card(
            None,
            &Card {
                mode: op::CARD_OFF,
                ..Card::default()
            },
        );
        // Opaque and lit by the scene, a subtle rim in the player's colour, a
        // thin outline: the players stand naturally among the creatures.
        ctx.avatar3d(
            None,
            &Avatar3d {
                style: op::AV3_PLAIN,
                view: op::AV3_BEHIND,
                alpha: 1.0,
                rim: 0.4,
                outline: 0.004,
                variant: 255,
                flags: op::AV3F_SHADOW | op::AV3F_CONTACT,
            },
        );
    }

    /// Someone sat down or left: the title starts afresh; mid-round their
    /// lane comes or goes at once.
    fn reseat(&mut self, ctx: &mut Ctx) {
        let now = self.seated(ctx);
        if now == self.slots {
            return;
        }
        for &s in &now {
            if !self.slots.contains(&s) {
                let k = s.min(MAX_LANES - 1);
                self.readers[k] = Reader::default();
                self.pilots[k] = Autopilot::new(s as u32 + 40);
                if let Some(b) = ctx.player(s) {
                    self.readers[k].calibrate(&b);
                }
            }
        }
        match self.state {
            State::Title => {
                self.new_party(ctx);
                self.party.title_sleepers(5);
            }
            State::Ready | State::Party | State::Glide => {
                let mut ev = std::mem::take(&mut self.events);
                self.party.set_players(&now, &mut ev);
                self.events = ev;
                self.slots = now;
                self.remake_bubbles(ctx);
            }
            State::Finale | State::End => {
                self.slots = now;
            }
            State::NoEngine => {}
        }
    }

    fn remake_bubbles(&mut self, ctx: &mut Ctx) {
        for b in self.bubbles.drain(..) {
            b.despawn(ctx);
        }
        if self.world.is_none() || self.card || self.closeup {
            return;
        }
        for &s in &self.slots {
            self.bubbles.push(Bubble::new(ctx, s, z::HUD - 2.0));
        }
    }

    /// Reads each lane's player.
    fn read(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        for &slot in &self.slots {
            if let Some(b) = ctx.player(slot) {
                self.readers[slot.min(MAX_LANES - 1)].update(&b, dt);
            }
        }
    }

    fn party_intents(&mut self, ctx: &mut Ctx) -> Vec<Intent> {
        let dt = ctx.dt();
        let auto = self.auto(ctx);
        (0..self.party.lanes.len())
            .map(|lane| {
                let slot = self.party.lanes[lane].slot.min(MAX_LANES - 1);
                if self.card {
                    // A picture: the bots reach for what's asked and hold it
                    // there, the zombies keep their hands up.
                    let hands = self
                        .party
                        .asked(lane)
                        .map_or(Hands::Rest, |(_, w)| party::hands_for(w));
                    self.bot_reach(ctx, slot, hands);
                    Intent::default()
                } else if auto {
                    let it = if self.party.is_fiesta() {
                        self.pilots[slot].fiesta_intent(&self.party, lane, dt)
                    } else {
                        self.pilots[slot].intent(&self.party, lane, dt)
                    };
                    let hands = self.pilots[slot].hands;
                    self.bot_reach(ctx, slot, hands);
                    it
                } else {
                    Intent::of(&self.readers[slot])
                }
            })
            .collect()
    }

    /// The desktop's simulated players reach for where `hands` go, so
    /// their 3D figures act the moves out.
    fn bot_reach(&mut self, ctx: &mut Ctx, slot: usize, hands: Hands) {
        use dadtainment_sdk::landmark as lm;
        let Some(b) = ctx.player(slot) else { return };
        let (Some(ls), Some(rs)) = (b.joint(lm::LEFT_SHOULDER), b.joint(lm::RIGHT_SHOULDER)) else {
            return;
        };
        let hip = b
            .joint(lm::LEFT_HIP)
            .zip(b.joint(lm::RIGHT_HIP))
            .map_or(ls - Vec2::new(0.0, 200.0), |(a, c)| (a + c) * 0.5);
        let t = ((ls.y + rs.y) * 0.5 - hip.y).abs().max(60.0);
        let sh = [ls, rs];
        let now = ctx.time();
        let wob = (now * 12.0).sin();
        let at = |k: usize, v: Vec2| {
            let s = if k == 0 { -1.0 } else { 1.0 };
            sh[k] + Vec2::new(s * v.x, v.y) * t
        };
        let one = |side: gesture::Side, v: Vec2| {
            let mut out = [None, None];
            out[side.index()] = Some(at(side.index(), v));
            out
        };
        let both = |v: Vec2| [Some(at(0, v)), Some(at(1, v))];
        let targets: [Option<Vec2>; 2] = match hands {
            Hands::Rest => [None, None],
            Hands::High(side) => one(side, Vec2::new(0.35, 0.2)),
            Hands::Low(side) => one(side, Vec2::new(0.75, -0.8)),
            Hands::Double => both(Vec2::new(0.0, 0.1)),
            Hands::Wide => both(Vec2::new(1.1, 0.0)),
            Hands::Closed => both(Vec2::new(-0.35, -0.3)),
            Hands::Dance(gesture::Move::Wiggle) => [
                Some(at(0, Vec2::new(0.1, -0.3 + 0.3 * wob))),
                Some(at(1, Vec2::new(0.1, -0.3 - 0.3 * wob))),
            ],
            Hands::Dance(gesture::Move::Hips) => [
                Some(at(0, Vec2::new(0.2 + 0.15 * wob, -0.9))),
                Some(at(1, Vec2::new(0.2 - 0.15 * wob, -0.9))),
            ],
            Hands::Dance(gesture::Move::Chicken) => both(Vec2::new(0.1 + 0.25 * wob.abs(), -0.25)),
            Hands::Down => both(Vec2::new(0.15, -1.05)),
            Hands::Up => both(Vec2::new(0.25, 0.95)),
            Hands::Cup => both(Vec2::new(-0.4, -0.36)),
        };
        for k in 0..2 {
            if let Some(p) = targets[k] {
                let n = self.bot_hands[slot.min(MAX_LANES - 1)][k];
                ctx.set_transform(n, Tf::at_v(p, 0.0));
                ctx.bot_reach(n, k == 1, now + 0.2);
            }
        }
    }

    /// The bots play: the desktop's autoplay, or `demo=1|2` (in-game bots,
    /// no bodies needed: a phone with nobody in front plays whole rounds).
    fn auto(&self, ctx: &Ctx) -> bool {
        ctx.autoplay() || self.demo > 0
    }

    fn sound_cooled(cool: &mut f32, ctx: &mut Ctx, gap: f32, asset: &str, vol: f32) {
        if *cool <= 0.0 {
            *cool = gap;
            ctx.sound(asset, vol);
        }
    }

    /// A line of praise (at most every PRAISE_EVERY s); an `urgent` one
    /// comes sooner, but never over one still on screen.
    fn praise(&mut self, ctx: &mut Ctx, line: &str, color: Color, urgent: bool) {
        if urgent && self.praise_cool < PRAISE_EVERY - 1.4 {
            self.praise_cool = 0.0;
        }
        if self.praise_cool > 0.0 {
            return;
        }
        self.praise_cool = PRAISE_EVERY;
        let _ = ctx;
        self.news(line, color, 62.0, 1.5, false);
    }

    fn on_event(&mut self, ctx: &mut Ctx, e: Event) {
        let playing = self.state == State::Party;
        match e {
            Event::Ask { .. } => {
                Self::sound_cooled(&mut self.groan_cool, ctx, 1.4, "groan.wav", 0.32)
            }
            Event::Slap { z, want, slot } => {
                match want {
                    Want::Hug => ctx.sound("hug.wav", 0.55),
                    Want::Dance(_) => ctx.sound("dance.wav", 0.5),
                    Want::Conga(_) => ctx.sound("conga.wav", 0.6),
                    _ => {
                        ctx.sound("thwap.wav", 0.7);
                        ctx.sound("pop.wav", 0.35);
                    }
                }
                // Confetti pops where the hands met.
                let at = match want {
                    Want::High(s) | Want::Low(s) => {
                        self.world.as_ref().map(|w| w.hands[z][s.index()])
                    }
                    _ => self
                        .world
                        .as_ref()
                        .map(|w| (w.hands[z][0] + w.hands[z][1]) * 0.5),
                };
                if let (Some(w), Some(at)) = (self.world.as_mut(), at) {
                    w.confetti(ctx, at, false);
                }
                if want == Want::Clap {
                    if let (Some(w), Some(lane)) = (
                        self.world.as_mut(),
                        self.party.lanes.iter().position(|l| l.slot == slot),
                    ) {
                        w.bats_burst(ctx, lane);
                    }
                }
                if want == Want::Together && self.party.lanes.len() > 1 {
                    self.praise(
                        ctx,
                        &format!("{}: double high five!", player_name(slot)),
                        player_light(slot),
                        true,
                    );
                }
            }
            Event::Wake { z, slot } => {
                ctx.sound("cheer.wav", 0.42);
                ctx.sound("wake.wav", 0.3);
                let head = self.world.as_ref().map(|w| w.heads[z]);
                if let (Some(w), Some(h)) = (self.world.as_mut(), head) {
                    w.confetti(ctx, h + Vec3::Y * 0.3, true);
                }
                if let (true, Some(s), false) = (playing, slot, self.party.is_fiesta()) {
                    let lines = [
                        "Wide awake!",
                        "Party time!",
                        "Hooray!",
                        "Look at that colour!",
                        "Let's dance!",
                        "Woo-hoo!",
                    ];
                    let line = lines[(self.party.woken as usize) % lines.len()];
                    self.praise(ctx, line, player_light(s), false);
                }
            }
            Event::Dancing { .. } => {}
            Event::Conga { slot, .. } => self.praise(ctx, "Conga line!", player_light(slot), true),
            Event::Wander { .. } => ctx.sound("wander.wav", 0.25),
            Event::LeaderIn { .. } if self.party.is_fiesta() => {
                ctx.sound("groan.wav", 0.45);
                self.news("The Big Sleeper is coming!", gold(), 76.0, 2.2, true);
            }
            Event::LeaderIn { .. } => {
                ctx.sound("groan.wav", 0.4);
                let line = if self.party.lanes.len() > 1 {
                    "The band leader! Double high five, together!"
                } else {
                    "The band leader! Give him a double high five!"
                };
                self.praise(ctx, line, gold(), true);
            }
            Event::LeaderHalf { slot } => {
                if let Some(o) = self
                    .party
                    .lanes
                    .iter()
                    .find(|l| l.slot != slot)
                    .map(|l| l.slot)
                {
                    self.praise(
                        ctx,
                        &format!("{}, your turn!", player_name(o)),
                        player_light(o),
                        true,
                    );
                }
            }
            Event::Chosen { .. } => {
                self.chose_once = true;
                Self::sound_cooled(&mut self.groan_cool, ctx, 1.4, "groan.wav", 0.28);
            }
            Event::Thump { slot } => {
                ctx.sound("thwap.wav", 0.32);
                if self.auto(ctx) {
                    self.hop[slot.min(MAX_LANES - 1)] = 0.07;
                }
            }
            Event::Gift { slot, role, .. } => {
                let two = self.party.lanes.len() > 1;
                let (who, color) = match slot {
                    Some(s) if two => (format!("{} ", player_name(s)), player_light(s)),
                    Some(s) => (String::new(), player_light(s)),
                    None => (String::new(), cream()),
                };
                let line = match role {
                    Role::Music(s) if two => format!("{who}woke {}!", s.name()),
                    Role::Music(s) => joins(s),
                    Role::Lights => {
                        ctx.sound("lights.wav", 0.3);
                        if two {
                            format!("{who}lit the lights!")
                        } else {
                            "The lights come on!".into()
                        }
                    }
                    Role::Candles => {
                        ctx.sound("lights.wav", 0.25);
                        let (lit, glow) = Creature::now().candle_words();
                        if two {
                            format!("{who}lit {lit}!")
                        } else {
                            glow.into()
                        }
                    }
                    Role::Big | Role::None => String::new(),
                };
                if !line.is_empty() {
                    self.news(&line, color, 60.0, 1.6, false);
                }
            }
            Event::BigStep { .. } => ctx.sound("pop.wav", 0.45),
            Event::Burst { .. } => {
                ctx.sound("together.wav", 0.5);
                self.start_look_back();
                let (head, dir) = self.party.parade_head();
                if let Some(w) = self.world.as_mut() {
                    let t = ctx.time();
                    let side = dir.cross(Vec3::Y).normalize_or_zero() * (t * 7.3).sin() * 2.0;
                    w.confetti(ctx, head + dir * 3.0 + side + Vec3::Y * 3.0, true);
                }
            }
            Event::Joined { slot, .. } => {
                self.start_look_back();
                let line = if self.party.lanes.len() > 1 {
                    format!("{} gathered a friend!", player_name(slot))
                } else {
                    "A friend joins the parade!".into()
                };
                self.news(&line, player_light(slot), 60.0, 1.6, false);
            }
            Event::Surprise { kind, slot } => {
                let who = match slot {
                    Some(s) if self.party.lanes.len() > 1 => format!("{} ", player_name(s)),
                    _ => String::new(),
                };
                let ball = Creature::now() == Creature::Monsters;
                let tomb = Creature::now() == Creature::Mummies;
                let garden = Creature::now() == Creature::Ghosts;
                let block = Creature::now() == Creature::Zombies;
                let line = match (kind, ball) {
                    (wake::Surprise::Trio, _) if block => {
                        format!("A surprise! {who}woke the barbershop trio!")
                    }
                    (wake::Surprise::Catrina, _) if block => {
                        "A surprise! The baker lights every window!".to_string()
                    }
                    (wake::Surprise::Bells, _) if block => {
                        "A surprise! The clock tower chimes!".to_string()
                    }
                    (wake::Surprise::Trio, _) if garden => {
                        format!("A surprise! {who}found three little ghosts!")
                    }
                    (wake::Surprise::Catrina, _) if garden => {
                        "A surprise! The lady of the manor lights every lantern!".to_string()
                    }
                    (wake::Surprise::Bells, _) if garden => {
                        "A surprise! The garden bells chime!".to_string()
                    }
                    (wake::Surprise::Trio, _) if tomb => {
                        format!("A surprise! {who}woke the three scribes!")
                    }
                    (wake::Surprise::Catrina, _) if tomb => {
                        "A surprise! The queen lights every torch!".to_string()
                    }
                    (wake::Surprise::Bells, _) if tomb => {
                        "A surprise! The great gong sounds!".to_string()
                    }
                    (wake::Surprise::Trio, false) => {
                        format!("A surprise! {who}woke the whole trio!")
                    }
                    (wake::Surprise::Trio, true) => {
                        format!("A surprise! {who}woke the string trio!")
                    }
                    (wake::Surprise::Catrina, false) => {
                        "A surprise! La Catrina lights every candle!".to_string()
                    }
                    (wake::Surprise::Catrina, true) => {
                        "A surprise! The Countess lights every candle!".to_string()
                    }
                    (wake::Surprise::Bells, false) => {
                        "A surprise! The church bells ring!".to_string()
                    }
                    (wake::Surprise::Bells, true) => {
                        "A surprise! The pipe organ plays!".to_string()
                    }
                };
                ctx.sound(
                    if kind == wake::Surprise::Bells {
                        "together.wav"
                    } else {
                        "lights.wav"
                    },
                    0.55,
                );
                if kind == wake::Surprise::Bells {
                    ctx.sound("core:cheer", 0.35);
                }
                self.news(line.trim(), gold(), 66.0, 2.2, true);
            }
            Event::Arrived => {
                ctx.sound(Creature::now().fanfare(), 0.6);
                ctx.sound("core:cheer", 0.5);
                let c = self.party.fiesta.parade.centre;
                if let Some(w) = self.world.as_mut() {
                    for d in [
                        Vec3::new(-2.5, 3.5, 2.0),
                        Vec3::new(2.5, 3.8, 2.0),
                        Vec3::new(0.0, 4.5, 0.0),
                    ] {
                        w.confetti(ctx, c + d, true);
                    }
                }
                self.news(Creature::now().arrival_cheer(), gold(), 92.0, 3.0, true);
            }
            Event::LeaderWake { z, .. } if self.party.is_fiesta() => {
                ctx.sound(Creature::now().fanfare(), 0.6);
                ctx.sound("lights.wav", 0.45);
                ctx.sound("core:cheer", 0.35);
                let head = self.world.as_ref().map(|w| w.heads[z]);
                if let (Some(w), Some(h)) = (self.world.as_mut(), head) {
                    for d in [
                        Vec3::new(-1.5, 0.5, 0.0),
                        Vec3::new(1.5, 0.5, 0.0),
                        Vec3::new(0.0, 0.8, -1.0),
                    ] {
                        w.confetti(ctx, h + d, true);
                    }
                }
                self.news("The Big Sleeper is awake!", gold(), 84.0, 2.4, true);
                if let Some(s) = wake::big_stem(self.party.spot) {
                    self.news(&joins(s), gold(), 60.0, 1.6, false);
                }
            }
            Event::LeaderWake { z, together } => {
                ctx.sound(Creature::now().fanfare(), 0.6);
                ctx.sound("lights.wav", 0.45);
                ctx.sound("core:cheer", 0.35);
                let head = self.world.as_ref().map(|w| w.heads[z]);
                if let (Some(w), Some(h)) = (self.world.as_mut(), head) {
                    for d in [
                        Vec3::new(-1.5, 0.5, 0.0),
                        Vec3::new(1.5, 0.5, 0.0),
                        Vec3::new(0.0, 0.8, -1.0),
                    ] {
                        w.confetti(ctx, h + d, true);
                    }
                }
                let line = if together {
                    "Together! Everybody's awake!"
                } else {
                    "Everybody's awake!"
                };
                self.news(line, gold(), 84.0, 2.6, true);
                self.praise_cool = PRAISE_EVERY;
            }
        }
    }

    /// Behind and above the players at a spot, looking down the street
    fn view(&self, spot: usize) -> (Vec3, Vec3, f32) {
        let s = town::spot(spot);
        let two = self.slots.len() > 1;
        if self.party.is_fiesta() && !self.card {
            // The fiesta (wake.rs): low and close, closing in on whom the
            // players wake.
            if self.state == State::Party && spot == self.party.spot {
                return wake::fiesta_view(&self.party);
            }
            let (up, back, look_y, ahead, fov) = wake::camera(self.slots.len());
            return (s.at(0.0, up, -back), s.at(0.0, look_y, ahead), fov);
        }
        // High enough to see each zombie's face and hands over its
        // player's head (two: each in the middle of their half).
        let (back, up) = if self.card {
            (3.8, 2.5)
        } else if two {
            (4.6, 3.7)
        } else {
            (5.0, 4.0)
        };
        let look = if self.card {
            s.at(0.0, 1.35, 4.0)
        } else {
            s.at(0.0, 0.6, 6.5)
        };
        (
            s.at(0.0, up, -back),
            look,
            if self.card { 48.0 } else { 50.0 },
        )
    }

    /// For pictures (`closeup=1`): close in front of the sleepy zombie
    /// nearest the players (another once it wakes), a little to one side.
    fn closeup_view(&mut self) -> Option<(Vec3, Vec3)> {
        let zs = &self.party.zombies;
        let near = town::spot(self.spot.min(SPOTS - 1)).at(0.0, 0.0, 0.0);
        let keep = self
            .close_on
            .filter(|&i| zs[i].shown() && zs[i].wake < 0.02);
        let asked = self
            .party
            .asked(0)
            .map(|(i, _)| i)
            .filter(|&i| zs[i].wake < 0.02);
        let i = asked.or(keep).or_else(|| {
            (0..zs.len())
                .filter(|&i| zs[i].shown() && zs[i].wake < 0.02 && zs[i].pos.y > -1.0)
                .min_by(|&a, &b| {
                    zs[a]
                        .pos
                        .distance(near)
                        .total_cmp(&zs[b].pos.distance(near))
                })
        })?;
        self.close_on = Some(i);
        let z = &zs[i];
        let fwd = Quat::from_rotation_y(z.yaw) * Vec3::Z;
        let side = fwd.cross(Vec3::Y);
        Some((
            z.pos + fwd * 2.5 + side * 0.4 + Vec3::Y * 1.85,
            z.pos + Vec3::Y * 1.3 + side * 0.03,
        ))
    }

    fn place_camera(&mut self, ctx: &mut Ctx, want: Vec3, look: Vec3, fov: f32, tau: f32) {
        let (want, look, fov, tau) = match self.closeup.then(|| self.closeup_view()).flatten() {
            Some((w, l)) => (w, l, 38.0, 0.12),
            None => (want, look, fov, tau),
        };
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
        self.cam.far = if world::probe(1024) { 45.0 } else { 700.0 };
        self.cam.layers = world::L_MAIN;
        ctx.camera3d(&self.cam);
    }

    /// The players' figures at a spot (or between two, gliding).
    fn place_players(&self, ctx: &mut Ctx, from: usize, to: usize, k: f32) {
        let n = self.slots.len().clamp(1, MAX_LANES);
        let (a, b) = (town::spot(from), town::spot(to));
        // The desktop's bots turn their figures with their lanterns (a
        // real player's figure turns with them already).
        let bots = self.auto(ctx)
            && self.party.is_fiesta()
            && matches!(self.state, State::Party | State::Glide);
        for (i, &slot) in self.slots.iter().enumerate().take(MAX_LANES) {
            let x = self
                .party
                .lanes
                .get(i)
                .filter(|_| self.party.lanes.len() == n)
                .map_or(lane_x(i, n), |l| l.x);
            let hop = self.hop[slot.min(MAX_LANES - 1)];
            let pos = a.at(x, 0.0, 0.0).lerp(b.at(x, 0.0, 0.0), k) + Vec3::Y * hop;
            let turn = if bots {
                -self.pilots[slot.min(MAX_LANES - 1)].turn * 0.75
            } else {
                0.0
            };
            let yaw = a.yaw + (b.yaw - a.yaw) * k + turn;
            ctx.avatar3d_place(slot, pos, Quat::from_rotation_y(yaw), 1.0, 0.0);
        }
    }

    // ---- per state ----------------------------------------------------

    fn title(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.read(ctx);
        self.party.idle(dt);
        // A slow drift over the square, the sleepy zombies about.
        let t = self.clock;
        let pos = Vec3::new(
            1.4 * (t * 0.11).sin(),
            3.0 + 0.2 * (t * 0.17).sin(),
            6.2 + 0.4 * (t * 0.07).cos(),
        );
        self.place_camera(ctx, pos, Vec3::new(0.0, 0.6, -8.0), 52.0, 1.4);
        self.place_players(ctx, 0, 0, 0.0);
        // (The creature is the card's middle card: `preview`.) The demo
        // has no card: its bots start by themselves.
        if self.demo > 0 && self.clock > 3.0 {
            self.begin(ctx);
        }
    }

    /// The first spot set out behind the core's count-in: the creatures
    /// already shuffling in.
    fn ready_step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.read(ctx);
        if self.spot < SPOTS && !self.party.is_fiesta() {
            let mut ev = std::mem::take(&mut self.events);
            self.party.step(&[], dt, &mut ev);
            ev.clear();
            self.events = ev;
        } else {
            self.party.idle(dt);
        }
        let (pos, look, fov) = self.view(self.spot);
        self.place_camera(ctx, pos, look, fov, 0.9);
        self.place_players(ctx, self.spot, self.spot, 0.0);
    }

    fn play(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.read(ctx);
        let intents = self.party_intents(ctx);
        let mut ev = std::mem::take(&mut self.events);
        self.party.step(&intents, dt, &mut ev);
        for e in ev.drain(..) {
            self.on_event(ctx, e);
        }
        self.events = ev;
        let (pos, look, fov) = self.view(self.spot);
        self.place_camera(ctx, pos, look, fov, 0.9);
        self.place_players(ctx, self.spot, self.spot, 0.0);
        if self.party.spot_done() {
            // On to the next spot, or after the last the finale there.
            let next = if self.spot + 1 < SPOTS {
                State::Glide
            } else {
                State::Finale
            };
            self.go(ctx, next);
        }
    }

    /// Gliding to the next spot (or up to the rooftop): the camera and the
    /// players' figures move together, calmly; the next spot's zombies
    /// begin once the last spot is behind the camera.
    fn glide(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let from = self.glide_from;
        let to = from + 1;
        let secs = GLIDE_SECS;
        let k = (self.clock / secs).min(1.0);
        let e = k * k * (3.0 - 2.0 * k);
        self.read(ctx);
        let intents = if self.began_next {
            self.party_intents(ctx)
        } else {
            Vec::new()
        };
        let mut ev = std::mem::take(&mut self.events);
        if self.party.is_fiesta() {
            // (The fiesta's lanterns wait for the spot: the band walks on.)
            self.party.idle(dt);
        } else {
            self.party.step(&intents, dt, &mut ev);
        }
        for e in ev.drain(..) {
            self.on_event(ctx, e);
        }
        self.events = ev;
        if !self.began_next && to < SPOTS && k > 0.55 {
            self.began_next = true;
            self.party.begin_spot(to, town::spot(to).origin);
        }
        let (pa, la, fa) = self.view(from);
        let (pb, lb, fb) = self.view(to);
        let lift = 1.2;
        let pos = pa.lerp(pb, e) + Vec3::Y * lift * (e * std::f32::consts::PI).sin();
        let look = la.lerp(lb, e);
        self.cam_init = false;
        self.place_camera(ctx, pos, look, fa + (fb - fa) * e, 0.3);
        self.place_players(ctx, from, to, e);
        if k >= 1.0 {
            self.spot = to;
            self.go(ctx, State::Party);
        }
    }
    fn end(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.read(ctx);
        self.party.idle(dt);
        let (pos, look, fov) = self.view(self.spot);
        self.place_camera(ctx, pos, look, fov, 0.9);
        self.place_players(ctx, self.spot, self.spot, 0.0);
        if self.demo > 0 {
            // (The demo has no card: it plays on, the same creatures again
            // after a moment.)
            if self.clock > 8.0 {
                self.next_round();
                self.go(ctx, State::Ready);
                self.begin(ctx);
            }
            return;
        }
        // The core's end band (KEEP PLAYING: the same creatures again; GO
        // BACK and its quiet time-out: home), once the party's end has had
        // its moment.
        if !self.ended && self.clock >= END_INPUT_DELAY {
            self.ended = true;
            self.setup.round_over(ctx);
        }
    }

    /// The next round starts at the first spot.
    fn next_round(&mut self) {
        self.round += 1;
        self.start_spot = 0;
    }

    // ---- the play screen ---------------------------------------------------

    fn hud(&mut self, ctx: &mut Ctx) {
        let field = ctx.field();
        let time = ctx.time();
        let show_bubbles = matches!(self.state, State::Party | State::Glide);
        let fiesta = self.party.is_fiesta();
        // The bubbles beside the askers' heads (copy.rs: only the picture,
        // in the play band, apart).
        let mut placed: Vec<Vec2> = Vec::new();
        for lane in 0..self.bubbles.len() {
            let what = if show_bubbles {
                self.party.asked(lane).and_then(|(zi, want)| {
                    let z = &self.party.zombies[zi];
                    let head = self.world.as_ref()?.heads[zi];
                    let h = self.cam.project(head + Vec3::Y * 0.1, field)?;
                    // Alone: on the far side from the player's figure; two:
                    // each on their own side.
                    let n = self.party.lanes.len();
                    let prefer = if n > 1 {
                        if lane * 2 < n { -1.0 } else { 1.0 }
                    } else {
                        let pl = self
                            .cam
                            .project(self.party.player_pos(lane) + Vec3::Y, field)
                            .map_or(0.0, |p| p.x);
                        if h.x >= pl { 1.0 } else { -1.0 }
                    };
                    let p = copy::place_bubble(h, prefer, field, &placed);
                    placed.push(p);
                    let (meter, t) = if fiesta {
                        (self.party.ask_meter(lane), self.party.ask_time(lane))
                    } else {
                        (z.meter, z.t)
                    };
                    let more = if fiesta {
                        wake::GUIDE_MORE
                            + (wake::GUIDE_HELPED - wake::GUIDE_MORE) * self.party.lanes[lane].help
                    } else {
                        party::GUIDE_MORE
                    };
                    let urge = if t > more { 1.0 } else { 0.0 };
                    Some((want, p, meter, urge))
                })
            } else {
                None
            };
            self.bubbles[lane].show(ctx, what, z::HUD - 2.0, time);
        }
        let prompts = self.prompts(ctx);
        let together = self.slots.len() > 1;
        let spot = if self.state == State::Finale && fiesta {
            3
        } else {
            self.spot
        };
        let count = if fiesta && self.state == State::Finale {
            100_000 + self.party.parade_walkers().len() as u32
        } else if fiesta {
            self.party.here[spot.min(SPOTS - 1)] * 100 + self.party.fiesta.band_needed
        } else {
            self.party.woken
        };
        let state = self.state;
        let need = self.party.fiesta.band_needed;
        // The dozing sleepers' chips: what each brings and the move it
        // wants, over its head while it waits to be chosen (bigger under a
        // lantern).
        let chip_at: Vec<Option<(Vec2, usize, bool)>> = (0..self.party.zombies.len())
            .map(|i| {
                let z = &self.party.zombies[i];
                let waiting = fiesta
                    && self.state == State::Party
                    && self.party.phase == Phase::Play
                    && z.shown()
                    && z.state == party::State::Sleeping
                    && !z.awake
                    && !z.big
                    && z.spot == self.party.spot;
                if !waiting || self.card || self.closeup {
                    return None;
                }
                let role = if z.surprise > 0 {
                    Some(hud::CHIP_STAR)
                } else {
                    hud::chip_role(z.role)
                };
                let key = hud::chip_index(role?, hud::chip_move(z.want?)?);
                let head = self.world.as_ref()?.heads.get(i).copied()?;
                let q = self.cam.project(head + Vec3::Y * 0.45, field)?;
                let half = field * 0.5;
                let p = Vec2::new(
                    q.x.clamp(-half.x + 80.0, half.x - 80.0),
                    q.y.min(copy::BUBBLE_BAND.1 - 40.0),
                );
                Some((p, key, z.lit_by.is_some()))
            })
            .collect();
        let Some(h) = self.hud.as_mut() else { return };
        for (i, c) in h.chips.iter_mut().enumerate() {
            match chip_at.get(i).copied().flatten() {
                Some((p, key, lit)) => {
                    if c.1 != key {
                        c.1 = key;
                        if let Some(&m) = self.chip_meshes.get(key) {
                            ctx.set_mesh(c.0, m);
                        }
                    }
                    ctx.set_transform(
                        c.0,
                        Tf::at(p.x, p.y, z::HUD - 3.0).scaled(if lit { 1.15 } else { 0.85 }),
                    );
                }
                None if c.1 != usize::MAX => {
                    c.1 = usize::MAX;
                    ctx.set_transform(c.0, Tf::at(0.0, 3000.0, z::HUD - 3.0));
                }
                None => {}
            }
        }
        // (A text set on the frame its node is made is lost: from the next.)
        if h.born {
            h.born = false;
            return;
        }
        if h.shown.0 != count {
            h.shown.0 = count;
            let text = if fiesta {
                let here = count / 100;
                if state == State::Finale {
                    format!("In the parade: {} friends", count - 100_000)
                } else if here >= need {
                    "The band is up!".to_string()
                } else {
                    format!("Wake the band: {here} of {need}")
                }
            } else {
                match (count, together) {
                    (0, _) if spot == 3 => "Fireworks for everyone!".to_string(),
                    (0, _) => format!("Wake up the sleepy {}!", Creature::now().many()),
                    (n, t) => woke_line(n, t),
                }
            };
            ctx.set_text(h.count, &text);
        }
        // The top line: one in the middle, or one over each half.
        let (one, halves): (String, [String; MAX_LANES]) = if prompts.len() > 1 {
            (
                String::new(),
                std::array::from_fn(|k| prompts.get(k).cloned().unwrap_or_default()),
            )
        } else {
            (
                prompts.first().cloned().unwrap_or_default(),
                std::array::from_fn(|_| String::new()),
            )
        };
        if h.shown.1 != one {
            ctx.set_text(h.prompt, &one);
            h.shown.1 = one;
        }
        for k in 0..MAX_LANES {
            if h.shown_halves[k] != halves[k] {
                ctx.set_text(h.halves[k], &halves[k]);
                h.shown_halves[k] = halves[k].clone();
            }
        }
        // The stop we're at grows; the ones done stay lit.
        if h.shown.2 != spot {
            h.shown.2 = spot;
            let half = field * 0.5;
            for (k, &n) in h.stops.iter().enumerate() {
                let x = -180.0 + 360.0 * k as f32 / 3.0;
                let s = if k == spot {
                    1.5
                } else if k < spot {
                    1.0
                } else {
                    0.7
                };
                ctx.set_transform(n, Tf::at(x, half.y - 52.0, z::HUD + 0.3).scaled(s));
            }
        }
    }

    /// The top line (copy.rs): what to do now, for everyone, or a line
    /// each.
    fn prompts(&self, ctx: &Ctx) -> Vec<String> {
        if !self.party.is_fiesta() {
            // Two players asked different moves: each move's short name over
            // its player's half (never one line for both).
            let asks: Vec<Option<Want>> = (0..self.party.lanes.len())
                .map(|l| self.party.asked(l).map(|a| a.1))
                .collect();
            let differ = self.state == State::Party
                && asks.len() == 2
                && asks.iter().all(|a| a.is_some())
                && std::mem::discriminant(&asks[0].unwrap())
                    != std::mem::discriminant(&asks[1].unwrap());
            if differ {
                return asks
                    .iter()
                    .map(|a| a.map_or(String::new(), |w| copy::move_name(w).to_string()))
                    .collect();
            }
            return vec![self.prompt(ctx)];
        }
        match self.state {
            State::Party => {
                let asks: Vec<Option<Want>> = (0..self.party.lanes.len())
                    .map(|l| self.party.asked(l).map(|a| a.1))
                    .collect();
                let big = self.party.phase != Phase::Play;
                // (Choosing while the other is asked: the lantern's line
                // only once a lantern has chosen; a move is named first.)
                copy::fiesta_prompt(&asks, !self.chose_once, big)
            }
            State::Finale => {
                let p = &self.party.fiesta.parade;
                // (Only a friend in the picture: never a cue for one out of
                // sight.)
                let field = ctx.field();
                let seen = |i: usize| {
                    self.cam
                        .project(self.party.zombies[i].pos + Vec3::Y * 0.6, field)
                        .is_some_and(|q| copy::on_screen(q, field))
                };
                let ahead = p
                    .friends
                    .iter()
                    .filter(|f| !self.party.zombies[f.0].awake && f.1 > p.s && f.1 - p.s < 9.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .filter(|f| seen(f.0))
                    .map(|f| f.2);
                vec![copy::parade_prompt(ahead, p.time, p.arrived.is_some())]
            }
            _ => vec![String::new()],
        }
    }

    /// What to do now (the guide leads): the move asked, named (the
    /// queue's creatures).
    fn prompt(&self, ctx: &Ctx) -> String {
        match self.state {
            State::Finale => match Creature::now() {
                Creature::Ghosts => {
                    "Dance... then arms down, and both UP together: lanterns!".into()
                }
                Creature::Mummies => "Dance... then arms down, and both UP together!".into(),
                _ => "Dance together... then arms down, and both UP!".into(),
            },
            State::Party => {
                let asks: Vec<Want> = (0..self.party.lanes.len())
                    .filter_map(|l| self.party.asked(l).map(|a| a.1))
                    .collect();
                if self.party.phase == Phase::Leader
                    && !asks.is_empty()
                    && asks.iter().all(|&w| w == Want::Together)
                {
                    return if self.slots.len() > 1 {
                        "Both hands forward, together!".into()
                    } else {
                        "Both hands forward: double high five!".into()
                    };
                }
                let all_same = asks
                    .windows(2)
                    .all(|w| std::mem::discriminant(&w[0]) == std::mem::discriminant(&w[1]));
                let tip = |w: Want| -> String {
                    match w {
                        Want::High(_) => {
                            format!("High five! Slap the {}'s hand", Creature::now().one())
                        }
                        Want::Double => "Double high five: both hands forward!".into(),
                        Want::Low(_) => "Low five: a hand out low to the side".into(),
                        Want::Hug => "Arms out wide... then a big hug!".into(),
                        Want::Dance(_) if Creature::now() == Creature::Ghosts => {
                            "Ghost mirror: move slowly, it copies you".into()
                        }
                        Want::Dance(Move::Hips) if Creature::now() == Creature::Skeletons => {
                            copy::move_name(Want::Dance(Move::Hips)).into()
                        }
                        Want::Dance(_) => {
                            format!("Dance-off! Copy the {}'s dance", Creature::now().one())
                        }
                        Want::Conga(_) if Creature::now() == Creature::Ghosts => {
                            "A ghost is hiding! Turn your body to find it".into()
                        }
                        Want::Conga(_) => "Conga line! Turn your body to face it".into(),
                        Want::Together => "Both hands forward, together!".into(),
                        Want::Stomp => "Stomp to the beat: lift a knee, stamp it down!".into(),
                        Want::Clap if Creature::now() == Creature::Monsters => {
                            "Bats! Clap your hands to pop them!".into()
                        }
                        Want::Clap => "Clap your hands!".into(),
                        Want::Freeze if self.party.music_stopped() => {
                            "The music stopped: FREEZE like a statue!".into()
                        }
                        Want::Freeze => "Dance... and when the music stops, freeze!".into(),
                        Want::Twist => "Twist: turn one way... then the other!".into(),
                        Want::Pull => "Both hands forward... then pull down!".into(),
                        Want::Wide => "Copy the glowing poses on the wall, one by one!".into(),
                        Want::Catch => "Catch the hat! Cup your hands in front".into(),
                    }
                };
                match asks.first().copied() {
                    Some(w) if all_same || self.slots.len() == 1 || asks.len() == 1 => tip(w),
                    Some(_) => String::new(),
                    None if self.party.woken == 0 && !ctx.autoplay() => {
                        format!("Here they come... the sleepy {}!", Creature::now().many())
                    }
                    None => String::new(),
                }
            }
            _ => String::new(),
        }
    }

    /// The guides: a spark where each player's hand should go (the
    /// zombie's waiting hand), or chevrons towards a conga line; the
    /// fireworks' aims.
    fn guides(&self) -> ([Option<Guide>; MAX_LANES], [Option<(Vec3, usize)>; 2]) {
        let mut g = [None; MAX_LANES];
        let a = [None, None];
        if self.state != State::Party || self.card || self.closeup {
            return (g, a);
        }
        let Some(w) = self.world.as_ref() else {
            return (g, a);
        };
        let two = self.party.lanes.len() > 1;
        let fiesta = self.party.is_fiesta();
        for lane in 0..self.party.lanes.len().min(MAX_LANES) {
            let slot = self.party.lanes[lane].slot;
            let l = &self.party.lanes[lane];
            if fiesta && l.asking.is_none() && self.party.phase == Phase::Play {
                // The lantern: from the player's feet to the one it lights
                // (or on along its aim).
                let from = self.party.player_pos(lane);
                let to = l.target.map_or(
                    from + Vec3::new(l.aim.sin(), 0.0, -l.aim.cos()) * 3.5,
                    |t| self.party.zombies[t].seat + Vec3::new(0.0, 0.0, 0.25),
                );
                let dir = (to - from).with_y(0.0).normalize_or_zero();
                g[lane] = Some(Guide::Lantern {
                    from: from + dir * 0.45,
                    to,
                    slot,
                });
                continue;
            }
            let Some((zi, want)) = self.party.asked(lane) else {
                continue;
            };
            let big = if fiesta {
                self.party.ask_time(lane)
                    > wake::GUIDE_MORE + (wake::GUIDE_HELPED - wake::GUIDE_MORE) * l.help
            } else {
                self.party.zombies[zi].t > party::GUIDE_MORE
            };
            let middle = (w.hands[zi][0] + w.hands[zi][1]) * 0.5;
            g[lane] = match want {
                Want::High(s) | Want::Low(s) => Some(Guide::Spark {
                    at: w.hands[zi][s.index()],
                    slot,
                    big,
                }),
                Want::Double => Some(Guide::Spark {
                    at: middle,
                    slot,
                    big,
                }),
                Want::Together => Some(Guide::Spark {
                    at: if two {
                        w.hands[zi][lane.min(1)]
                    } else {
                        middle
                    },
                    slot,
                    big,
                }),
                Want::Conga(s) => Some(Guide::Chevrons {
                    at: self.party.player_pos(lane) + Vec3::new(s.sign() * 1.2, 0.0, -0.4),
                    side: s.sign(),
                    slot,
                }),
                Want::Pull | Want::Clap => Some(Guide::Spark {
                    at: middle,
                    slot,
                    big,
                }),
                Want::Catch => w.hat_at[lane.min(MAX_LANES - 1)].map(|at| Guide::Spark {
                    at: at - Vec3::Y * 0.12,
                    slot,
                    big,
                }),
                Want::Hug
                | Want::Dance(_)
                | Want::Stomp
                | Want::Freeze
                | Want::Twist
                | Want::Wide => None,
            };
        }
        (g, a)
    }

    /// The dance crew's mirror: each lane's player's arms, while they're
    /// up and about (on after a moment, off after a longer rest, so it
    /// never flickers between copying and its own dance).
    fn crew(&mut self, ctx: &Ctx) {
        let dt = ctx.dt();
        let playing = matches!(self.state, State::Party | State::Glide | State::Ready);
        for lane in 0..MAX_LANES {
            let arms = self
                .party
                .lanes
                .get(lane)
                .and_then(|l| self.readers[l.slot.min(MAX_LANES - 1)].arms())
                .filter(|_| playing);
            let busy = arms.is_some_and(|a| a.iter().any(|w| w.y > -0.6 || w.x.abs() > 0.55));
            let k = &mut self.crew_on[lane];
            *k = if busy {
                (*k).max(0.0) + dt
            } else {
                (*k).min(0.0) - dt
            };
            let on = *k > 0.3 || (*k < 0.0 && *k > -1.5 && self.party.crew[lane].is_some());
            self.party.crew[lane] = if on { arms } else { None };
        }
    }

    fn frame3d(&mut self, ctx: &mut Ctx) {
        self.crew(ctx);
        let (g, _) = self.guides();
        let mood = match self.state {
            State::Finale | State::End => 1.0,
            _ if self.spot < SPOTS => self.party.lit[self.spot],
            _ => 1.0,
        };
        let spot = self.spot;
        let cam = self.cam;
        if let Some(w) = self.world.as_mut() {
            let progress = if self.party.is_fiesta() {
                self.party.parade_progress()
            } else {
                self.finale
            };
            let finale = if self.state == State::Finale {
                0.4 + 0.6 * progress
            } else if self.state == State::End {
                1.0
            } else {
                0.0
            };
            w.update(ctx, &self.party, finale, &cam, spot, mood, g);
        }
        let dt = ctx.dt();
        if !self.stems.is_empty() {
            // The fiesta's song: each part as loud as its musicians awake,
            // the whole band in the parade; the dusk fades as it builds.
            let all = matches!(self.state, State::Finale | State::End);
            // (The Monster Ball's freeze: the band stops while someone holds
            // still, then plays on.)
            let stopped = self.state == State::Party && self.party.music_stopped();
            let mut built = 0.0;
            for (k, s) in Stem::ALL.iter().enumerate() {
                let want = if all {
                    1.0
                } else {
                    Stem::level(self.party.fiesta.stems[s.index()])
                };
                built += want / STEMS as f32;
                let v = ema(
                    self.stem_vol[k],
                    if stopped { 0.0 } else { want * 0.62 },
                    dt,
                    if stopped { 0.12 } else { 0.8 },
                );
                if (v - self.stem_vol[k]).abs() > 0.002 {
                    if let Some(&m) = self.stems.get(k) {
                        ctx.music_control(m, op::MUSIC_VOLUME, v);
                    }
                    self.stem_vol[k] = v;
                }
            }
            let g = ema(self.volumes.1, 0.4 * (1.0 - built) + 0.05, dt, 1.0);
            if (g - self.volumes.1).abs() > 0.002 {
                if let Some(m) = self.gloom {
                    ctx.music_control(m, op::MUSIC_VOLUME, g);
                }
                self.volumes.1 = g;
            }
            self.stats_line(ctx, mood);
            return;
        }
        // The music warms up with the party; the gloomy night fades. It
        // stops (quickly, gently) while someone freezes.
        let stopped = self.state == State::Party && self.party.music_stopped();
        let target = if stopped {
            (0.0, 0.08)
        } else {
            (0.1 + 0.42 * mood, 0.42 * (1.0 - mood) + 0.08)
        };
        let tau = if stopped || self.volumes.0 < target.0 - 0.15 {
            0.12
        } else {
            1.0
        };
        let v = (
            ema(self.volumes.0, target.0, dt, tau),
            ema(self.volumes.1, target.1, dt, 1.0),
        );
        if (v.0 - self.volumes.0).abs() > 0.002 || (v.1 - self.volumes.1).abs() > 0.002 {
            if let Some(m) = self.music {
                ctx.music_control(m, op::MUSIC_VOLUME, v.0);
            }
            if let Some(m) = self.gloom {
                ctx.music_control(m, op::MUSIC_VOLUME, v.1);
            }
            self.volumes = v;
        }
        self.stats_line(ctx, mood);
    }

    fn stats_line(&mut self, ctx: &mut Ctx, mood: f32) {
        if self.stats {
            self.stats_clock += ctx.dt();
            if self.stats_clock > 2.0 {
                self.stats_clock = 0.0;
                let shown = self.party.zombies.iter().filter(|z| z.shown()).count();
                let f = &self.party.fiesta;
                ctx.log(&format!("zombie-party: tier {}, frame load {:.2}, spot {}, {:.0} s, {} woken, lit {mood:.2}, {shown} zombies, stems {:?}, phase {:?}, parade {:.0} m", self.quality.tier().name, ctx.frame_load(), self.spot, self.party.time, self.party.woken, f.stems, self.party.phase, f.parade.s));
            }
        }
    }
}

impl Game for ZombieParty {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let pinned = ctx.arg("quality").and_then(|q| q.parse().ok());
        let bot_hands = std::array::from_fn(|_| {
            std::array::from_fn(|_| ctx.spawn_empty(None, Tf::at(0.0, 3000.0, 0.0)))
        });
        let mut game = ZombieParty {
            state: State::Title,
            clock: 0.0,
            round: 0,
            party: Party::new(0, &[0], Vec3::ZERO),
            finale: 0.0,
            finale_burst: 0.0,
            finale_done: 0.0,
            look_back: 0.0,
            look_wait: 0.0,
            world: None,
            slots: vec![0],
            readers: Default::default(),
            pilots: std::array::from_fn(|k| Autopilot::new(k as u32 + 1)),
            quality: Governor::new(ctx.phone(), pinned),
            cam: Camera3::default(),
            cam_init: false,
            spot: 0,
            glide_from: 0,
            began_next: false,
            start_spot: ctx
                .arg("spot")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0usize)
                .min(3),
            awake_start: ctx.arg("awake") == Some("1") || ctx.arg("card") == Some("1"),
            card: ctx.arg("card") == Some("1"),
            setup: play_card(
                ctx.arg("creature")
                    .and_then(Creature::from_arg)
                    .unwrap_or(Creature::Zombies),
            ),
            ended: false,
            // (The party zombie only on a phone: phone builds always use it.)
            zlook: if ctx.phone() {
                zlooks::PARTY
            } else {
                ctx.arg("zlook")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(zlooks::PARTY)
            },
            closeup: ctx.arg("closeup") == Some("1"),
            close_on: None,
            stats: ctx.arg("stats") == Some("1"),
            stats_clock: 0.0,
            praise_cool: 0.0,
            groan_cool: 0.0,
            events: Vec::new(),
            zones_on: false,
            pause_on: true,
            bot_hands,
            screen: Vec::new(),
            bobs: Vec::new(),
            announcer: Announcer::default(),
            hud: None,
            bubbles: Vec::new(),
            music: None,
            gloom: None,
            volumes: (0.1, 0.45),
            crew_on: [0.0; MAX_LANES],
            banner: Banner::default(),
            banner_node: None,
            stems: Vec::new(),
            stem_vol: [0.0; STEMS],
            chose_once: false,
            hop: [0.0; MAX_LANES],
            chip_meshes: Vec::new(),
            demo: ctx
                .arg("demo")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0usize)
                .min(MAX_LANES),
        };
        if !ctx.has_3d() {
            game.go(ctx, State::NoEngine);
            return game;
        }
        ctx.seat_limit(MAX_LANES);
        // The card opens on the creature kept for this session (else the
        // `creature=` start option, else the zombies); its place is built
        // behind it. (The demo has no card: its bots play by themselves.)
        if game.demo == 0 {
            game.setup.open(ctx);
        }
        let first = game
            .setup
            .answer("creature")
            .and_then(Creature::from_arg)
            .unwrap_or(Creature::Zombies);
        game.pick(ctx, first);
        if game.stats {
            ctx.log(&format!(
                "zombie-party: quality {} at start",
                game.quality.tier().name
            ));
        }
        game.go(ctx, State::Title);
        game
    }

    fn update(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.clock += dt;
        self.praise_cool -= dt;
        self.groan_cool -= dt;
        for b in &self.bobs {
            b.update(ctx);
        }
        if self.state == State::NoEngine {
            return;
        }
        self.announcer.update(ctx);
        self.banner_frame(ctx);
        for h in &mut self.hop {
            *h = (*h - dt * 0.45).max(0.0);
        }
        // Seats change at once (a late joiner plays from this frame).
        if ctx.players_changed() || self.seated(ctx) != self.slots {
            self.reseat(ctx);
        }
        // The Play Card: the creature, the start (after the core's
        // count-in), KEEP PLAYING (the same creatures again), back to the
        // card. (Not in the demo, which has none.)
        if self.demo == 0 {
            match self.setup.update(ctx) {
                Some(CardEvent::Start) => self.begin(ctx),
                Some(CardEvent::Changed(_)) => self.preview(ctx),
                // KEEP PLAYING: the party's end goes (its panel, cheers and
                // banner) and the first spot is set out again while the
                // core counts in.
                Some(CardEvent::Replaying) => {
                    self.next_round();
                    self.go(ctx, State::Ready);
                }
                Some(CardEvent::ToCard) => {
                    self.next_round();
                    self.go(ctx, State::Title);
                }
                _ => {}
            }
        }
        match self.state {
            State::Title => self.title(ctx),
            State::Ready => self.ready_step(ctx),
            State::Party => self.play(ctx),
            State::Glide => self.glide(ctx),
            State::Finale => self.finale_step(ctx),
            State::End => self.end(ctx),
            State::NoEngine => {}
        }
        self.hud(ctx);
        self.frame3d(ctx);
        if self
            .quality
            .frame(dt, ctx.frame_load(), ctx.thermal_level())
        {
            let t = *self.quality.tier();
            if let Some(w) = self.world.as_mut() {
                w.apply_tier(ctx, &t);
            }
            if self.stats {
                ctx.log(&format!("zombie-party: quality -> {}", t.name));
            }
        }
        // While a round plays each player is held at the middle of their
        // own half (alone: of the screen). The pause pose (hands on the
        // head) is off in the finale, where both arms go up high.
        let playing = matches!(
            self.state,
            State::Ready | State::Party | State::Glide | State::Finale
        );
        if playing != self.zones_on {
            self.zones_on = playing;
            ctx.zone_centre(playing);
        }
        let pause = self.state != State::Finale;
        if pause != self.pause_on {
            self.pause_on = pause;
            ctx.pause_gesture(pause);
        }
    }
}

export_game!(ZombieParty);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_players_at_most_and_the_manifest_agrees() {
        let manifest = include_str!("../manifest.json");
        assert!(manifest.contains("\"max_players\": 2"), "{manifest}");
        assert!(manifest.contains("\"id\": \"zombie-party\""));
        assert_eq!(MAX_LANES, 2);
    }

    #[test]
    fn a_pair_stands_either_side_of_the_middle() {
        // A pair stands either side of the middle, a lone player in it.
        assert_eq!(lane_x(0, 1), 0.0);
        assert!(lane_x(0, 2) < 0.0 && lane_x(1, 2) > 0.0);
    }

    /// The name on screen and on the back button is Phantasma;
    /// nothing says Spooky Party or "skirt" any more.
    #[test]
    fn the_game_is_called_phantasma() {
        assert_eq!(GAME_NAME, "PHANTASMA");
        let src = [
            include_str!("lib.rs"),
            include_str!("copy.rs"),
            include_str!("creature.rs"),
            include_str!("../manifest.json"),
        ]
        .concat();
        let banned = ["SPOOKY", "skirt"];
        for b in banned {
            let hits = src
                .lines()
                .filter(|l| {
                    l.contains(b)
                        && !l.contains("banned")
                        && !l.trim_start().starts_with("//")
                        && !l.contains("contains(")
                })
                .count();
            assert_eq!(hits, 0, "{b}");
        }
        assert!(include_str!("../manifest.json").contains("\"title\": \"Phantasma\""));
    }

    #[test]
    fn the_play_card_asks_only_for_the_creature_on_a_carousel_of_five() {
        let card = play_card(Creature::Zombies);
        let rail = card.rail();
        // One group step, the creature: five cards on a carousel, the last
        // step (the middle card is the choice; the ready check starts). No
        // level, no grown-ups' setting.
        assert_eq!(rail.steps.len(), 1);
        assert_eq!(rail.live_steps(), vec![0]);
        let step = &rail.steps[0];
        assert_eq!(step.key, "creature");
        assert_eq!(step.kind, dadtainment_sdk::playcard::StepKind::Group);
        assert_eq!(step.options.len(), 5);
        assert!(step.options.iter().all(|o| {
            o.image.as_deref().is_some_and(|i| i.starts_with("cards/"))
                && Creature::from_arg(&o.id).is_some()
        }));
        assert_eq!(card.answer("creature"), Some("zombies"));
        assert_eq!(card.setting_value("lights"), None);
    }

    #[test]
    fn the_card_opens_on_the_start_option_creature() {
        for c in Creature::ALL {
            assert_eq!(play_card(c).answer("creature"), Some(c.arg()));
            assert_eq!(Creature::from_arg(c.arg()), Some(c));
        }
    }

    #[test]
    fn the_goal_line_fits_on_one_line() {
        // (About 40 characters, so it clears the title.)
        assert!(GOAL.len() <= 40);
    }

    /// Should-fix: each colour's own moment at the end, never the same line
    /// twice, never a number compared.
    #[test]
    fn two_players_get_different_end_cheers() {
        let mut p = Party::new_fiesta(0, &[0, 1], Vec3::ZERO);
        // Both did the very same things.
        for d in &mut p.fiesta.deeds {
            d.stems[Stem::Trumpets.index()] = true;
            d.wakes = 3;
            d.stomps = 4;
        }
        let c = fiesta_cheers(&p, &[0, 1]);
        assert_ne!(c[0], c[1]);
        assert!(
            c.iter().all(|l| !l.chars().any(|ch| ch.is_ascii_digit())),
            "{c:?}"
        );
        // Nothing done at all: still two different, warm lines.
        let p = Party::new_fiesta(0, &[0, 1], Vec3::ZERO);
        let c = fiesta_cheers(&p, &[0, 1]);
        assert_ne!(c[0], c[1]);
        let q = Party::new_queue(0, &[0, 1], Vec3::ZERO);
        let c = queue_cheers(&q, &[0, 1]);
        assert_ne!(c[0], c[1]);
        // (The parts' names are the place's: "The trumpets join the band!".)
        assert!(
            joins(Stem::Trumpets).starts_with("The ")
                && joins(Stem::Trumpets).ends_with(" the band!")
        );
        assert!(joins(Stem::Guitarron).ends_with(" the band!"));
    }
}
