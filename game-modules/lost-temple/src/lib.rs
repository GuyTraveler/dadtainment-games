//! Lost Temple: an at-your-pace adventure in three regions. Explore a
//! trail of short scenes to a temple, then its dark halls, to find its
//! hidden treasure, together (or for a while apart).
//!
//! - **At your pace:** march or jog on the spot to move; stand still and
//!   the world waits. No clock, nothing to fail.
//! - **The trail** (trail.rs, course.rs): dangers that show themselves
//!   first and wait for you (duck the wind faces' gusts and the swinging
//!   log, jump the crumbling floor, step aside from a falling rock), a
//!   fork with two ways (the river raft, or the region's set piece on
//!   foot), the Pot Tumble (giant clay pots hopping after you; a giant
//!   snowball in the snow), the pump trolley, and the temple's seal (copy
//!   the carved poses).
//! - **The temple** (temple.rs): dark halls; raise a hand to lift your
//!   torch, turn your body to choose a way, find the switch in the dark,
//!   turn the mirror to send the sunbeam to the treasure's door.
//! - **One or two players.** Two may go different ways: the screen splits, each half
//!   following its own player, and joins again when they meet (split.rs).
//! - **The treasure:** the family celebrating at the open chest (their 3D
//!   avatars), relics counted together.
//!
//! Positive only: a danger that touches you is a close call (a stumble,
//! that moment again, then more time for every danger after); puzzles hint
//! after 15 s and solve themselves after 30 s; nobody is ranked.
//!
//! Flow: the Play Card (the SDK's shared setup, docs/SETUP.md in
//! DadTainment: take a seat, the region is the middle card of its
//! carousel, shown live behind the card; a raised hand starts, after the
//! core's one count-in) -> the Trail -> Inside (the walk in) -> Explore ->
//! Celebrate, then the core's end band (KEEP PLAYING: the same region
//! again; GO BACK: home). The core's back choice goes from play back to
//! the card.
//!
//! Start options (DAD_GAME_ARGS on the desktop): `level=jungle|desert|snow`
//! (the card's first-visit region),
//! `look=midday` (the jungle at midday), `start=<metres>` (start further
//! along the trail), `temple=1` (start inside the temple), `quality=0..3`
//! (pin a tier), `stats=1` (log the triangles drawn and the tier),
//! `trace=1` (log every pose and its reading: trace.rs), `apart=1` (the
//! desktop's bots take different ways at the fork and in the temple, to
//! see the split screen), `react=<secs>` (the bots wait this long at a
//! danger or a puzzle, so it shows itself in screenshots).

mod art;
mod course;
mod gesture;
mod pops;
mod props;
mod puzzle;
mod quality;
mod region;
mod reveal;
mod split;
mod steer;
mod temple;
mod temple3d;
mod trace;
mod trail;
mod world;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Camera3, Card, Quat, Vec3, look_rotation};
use dadtainment_sdk::ui::{
    Bob, CardEvent, Opt, PLAYER_COLORS, PlayCard, Step as CardStep, cream, gold, muted,
    player_light, player_name, z,
};
use dadtainment_sdk::{
    Color, Ctx, Game, MeshId, Music, Node, Shape, Tf, Turning, Vec2, Voice, export_game, shade,
};

use course::{Course, Kind};
use gesture::{Pose, Reader, ema};
use pops::Pops;
use quality::{Governor, TIERS, Tier};
use region::Region;
use split::{Apart, Split};
use temple::{At, Explore, Maze};
use temple3d::{Temple3d, TorchState, Torches, world as plan3, yaw_of};
use trail::{Act, Intent, Party, SEAL_STOP, Trail};
use world::{LookKind, World};

/// One or two players (the manifest's max_players). Apart, the scene is
/// drawn once per half. Seats beyond these are ignored (an older core that
/// still offers four).
const MAX_PLAYERS: usize = 2;
/// The walk in: the cut from the door to the temple's entrance hall.
const ENTER_SECS: f32 = 2.0;
/// The chase's framing holds this long after it, for the pots' bursts.
const CHASE_HOLD: f32 = 2.6;
/// The air clears this far before the seal's door (metres).
const SEAL_AIR_FROM: f32 = 26.0;
/// The chase's camera and its aim, from the family's feet.
const CHASE_CAM: Vec3 = Vec3::new(2.3, 2.7, -3.2);
const CHASE_LOOK: Vec3 = Vec3::new(-0.5, 1.1, 3.2);
/// The walk in's fade up from dark: how long, in how many shades.
const FADE_SECS: f32 = 0.7;
const FADE_STEPS: usize = 12;
/// The celebration has its moment alone this long, then the core's end
/// band goes up over it.
const END_INPUT_DELAY: f32 = 2.5;
/// Praise is spoken now and then, not for every danger.
const PRAISE_EVERY: f32 = 5.0;
/// Prebuilding behind the card: pieces of work a frame.
const PREBUILD: usize = 6;
/// Behind the card, a new region comes in under a soft dip, never a cut:
/// out (s), the rebuild at its darkest (held dark while the level builds,
/// at most `DIP_HOLD`), back in (s). The first load fades in the same way.
const DIP_OUT: f32 = 0.28;
const DIP_IN: f32 = 0.3;
const DIP_HOLD: f32 = 1.0;
/// The dip's veil steps, faint to solid.
const VEIL_STEPS: usize = 9;

/// The region swap's dip behind the card.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Dip {
    /// Dimming (s in).
    Out(f32),
    /// At its darkest: the level is rebuilt, then built on (s held).
    Dark(f32),
    /// Fading back (s in).
    In(f32),
}

impl Dip {
    /// The veil's alpha now (0: none, 1: solid).
    fn alpha(self) -> f32 {
        match self {
            Dip::Out(t) => (t / DIP_OUT).clamp(0.0, 1.0),
            Dip::Dark(_) => 1.0,
            Dip::In(t) => (1.0 - t / DIP_IN).clamp(0.0, 1.0),
        }
    }

    /// Fading back in from wherever the veil is (a start mid-dip: play
    /// fades in from there, never a jump).
    fn fade_in_from(a: f32) -> Dip {
        Dip::In((1.0 - a.clamp(0.0, 1.0)) * DIP_IN)
    }

    /// A fade back, `dt` on (None once it's done).
    fn fade(self, dt: f32) -> Option<Dip> {
        match self {
            Dip::In(t) if t + dt < DIP_IN => Some(Dip::In(t + dt)),
            Dip::In(_) => None,
            other => Some(other),
        }
    }
}

/// The veil for the region swap: over the 3D view, under the card and
/// every word. Hidden until a dip.
fn veil(ctx: &mut Ctx) -> (Node, Vec<MeshId>) {
    let f = ctx.field() * 1.2;
    let meshes: Vec<MeshId> = (0..VEIL_STEPS)
        .map(|k| {
            let col = Color::srgba(0.04, 0.035, 0.03, k as f32 / (VEIL_STEPS - 1) as f32);
            let mut s = Shape::new();
            s.rounded_rect(Vec2::ZERO, f, 0.0, col, col);
            ctx.mesh(&s, false)
        })
        .collect();
    let node = ctx.spawn_mesh(
        meshes[VEIL_STEPS - 1],
        None,
        Tf::at(0.0, 0.0, z::EFFECT + 4.0),
    );
    ctx.set_visible(node, false);
    (node, meshes)
}
/// The carousel's cards (the regions' key art).
const CARD: Vec2 = Vec2::new(440.0, 250.0);
/// The card's goal line (one line, clear of the title) and its "how" line.
const GOAL: &str = "Find the temple's hidden treasure!";
const HOW: &str = "March on the spot to walk - turn to choose a way";

/// The region's id on the card (its start option's word).
fn region_id(r: Region) -> &'static str {
    match r {
        Region::Jungle => "jungle",
        Region::Desert => "desert",
        Region::Snow => "snow",
    }
}

/// The Play Card: one step, the region (three cards on a carousel; the
/// middle card is the choice, and a raised hand starts). No level, no
/// grown-ups' setting.
fn play_card(region: Region) -> PlayCard {
    let mut regions = CardStep::group("region", "Which adventure?");
    for r in Region::ALL {
        // (The count-in names the region's temple, as the old one did.)
        let solo = format!("Explore the way to {}!", r.temple());
        let together = format!("Explore the way to {} together!", r.temple());
        // (No blurb: too small to read from the floor; the picture shows
        // the region.)
        regions = regions.option(
            Opt::new(region_id(r), r.name())
                .image(r.card_image())
                .how(HOW)
                .start_line(&solo, &together),
        );
    }
    PlayCard::new(GOAL)
        .title(&[("LOST", gold()), ("TEMPLE", Color::srgb(0.55, 0.95, 0.75))])
        .start_line(
            "Explore the way to the temple!",
            "Explore the way together!",
        )
        .card_size(CARD)
        // (The players are their own figures on the trail: no ghosts.)
        .ghosts(false)
        .step(regions.default_id(region_id(region)))
}
/// "March on the spot" shows after standing this long.
const IDLE_PROMPT: f32 = 2.5;
/// Once a player has marched this long in all, the temple's prompt waits
/// this long of standing still to come back.
const MARCH_KNOWN: f32 = 20.0;
const STILL_AGAIN: f32 = 8.0;

/// A moment in a discovery's reveal, played after a delay: a sound, words
/// on screen (they fade in and out softly), or the guide's voice.
#[derive(Clone, Debug)]
enum Beat {
    Sound(&'static str, f32),
    Words(String, Color, f32, f32),
    Say(String),
}

/// The words of a reveal: fade in, hold, fade out (never a pop).
struct Whisper {
    /// One in the middle, or one in each half while split (across: x).
    nodes: Vec<(Node, f32)>,
    fit: f32,
    age: f32,
    life: f32,
    color: Color,
    /// Its height on screen (pops.rs: clear of any other words).
    y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// The core has no 3D tier: a message only.
    NoEngine,
    /// Behind the Play Card: the region, live, the camera drifting round
    /// the trail's start.
    Title,
    /// KEEP PLAYING: the trail's start behind the core's count-in.
    Ready,
    Trail,
    /// Through the door: the cut to the temple's entrance hall.
    Inside,
    Explore,
    /// The family at the open chest.
    Celebrate,
}

struct LostTemple {
    state: State,
    clock: f32,
    round: u32,
    region: Region,
    midday: bool,
    world: Option<World>,
    temple3d: Option<Temple3d>,
    torches: Option<Torches>,
    maze: Maze,
    trail: Trail,
    explore: Explore,
    readers: [Reader; MAX_PLAYERS],
    /// Each seat's seconds standing still, and of marching in all (the
    /// temple's "March on the spot" prompt, `temple_prompt`).
    still: [f32; MAX_PLAYERS],
    marched: [f32; MAX_PLAYERS],
    turning: [Turning; MAX_PLAYERS],
    /// The seated slots playing this round, and how many the core said
    /// were playing (to notice a change at once).
    slots: Vec<usize>,
    count: usize,
    prebuilt: bool,
    /// Each party's camera, by its first slot; the shared one is the
    /// first party's.
    cams: [Camera3; MAX_PLAYERS],
    cam_ready: [bool; MAX_PLAYERS],
    /// Inside: each party's place and facing on the plan, smoothed (by
    /// first slot).
    gpos: [Vec2; MAX_PLAYERS],
    gdir: [Vec2; MAX_PLAYERS],
    split: Split,
    /// The split's tier is applied (one lower than the governor's).
    split_tier: bool,
    quality: Governor,
    start_s: f32,
    start_inside: bool,
    apart_bots: bool,
    /// react=<secs>: the bots wait this long at a danger or a puzzle.
    react: f32,
    stats: bool,
    trace: bool,
    traced: [Option<[f32; 3]>; MAX_PLAYERS],
    stats_clock: f32,
    /// The danger's heartbeat, the chase's rumble, the trolley's rattle,
    /// the Pot Tumble's clonks (their loops' volumes, smoothed).
    beat: f32,
    rumble: f32,
    rattle: f32,
    /// Each party's chase framing held on a moment after the chase (its
    /// key slot): the pots' bursts behind the family stay in view.
    chase_hold: [f32; MAX_PLAYERS],
    /// The seal's clear air, eased (0..1).
    seal_k: f32,
    tumble: f32,
    // 2D
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    announcer: Pops,
    /// The Play Card (the region, the ready check, the core's count-in and
    /// end band).
    card: PlayCard,
    /// The core's end band asked for (once per celebration).
    ended: bool,
    /// The region swap's dip behind the card, if one is running.
    dip: Option<Dip>,
    /// The dip's veil (node, meshes faint to solid) and the step shown.
    veil: Option<(Node, Vec<MeshId>)>,
    veil_step: usize,
    hud_relics: Option<(Node, u32)>,
    hud_prompt: Option<(Node, String)>,
    /// Each half's prompt while split.
    hud_halves: Vec<(Node, String)>,
    hud_note: Option<(Node, String)>,
    divider: Option<Node>,
    /// The seal's carved poses, drawn for the hint.
    pose_cards: Vec<(Pose, Node)>,
    /// The vote's three ways (left, ahead, right): dim and lit.
    arrows: Vec<(Node, Node)>,
    rings: Vec<(Node, Node)>,
    disc_dim: Vec<MeshId>,
    disc_lit: Vec<MeshId>,
    flash: Option<Node>,
    /// The walk in's fade up from dark: its shades, darkest first.
    flash_steps: Vec<MeshId>,
    praise_cool: f32,
    music: Option<Music>,
    ambience: [Option<Music>; 3],
    loops: [Option<Music>; 4],
    /// A reveal's moments still to come (seconds to wait, what).
    beats: Vec<(f32, Beat)>,
    whispers: Vec<Whisper>,
    /// The music steps back for a reveal (0..1, smoothed), for this long.
    hush: f32,
    hush_for: f32,
    /// curious=1: the desktop's bots explore every dead end first.
    curious: bool,
    /// goto=<find>: start inside, just before that discovery
    /// (screenshots).
    goto: Option<String>,
}

impl LostTemple {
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
        for (a, b) in self.rings.drain(..).chain(self.arrows.drain(..)) {
            ctx.despawn(a);
            ctx.despawn(b);
        }
        self.bobs.clear();
        self.announcer.clear(ctx);
        self.beats.clear();
        for w in self.whispers.drain(..) {
            for (n, _) in w.nodes {
                ctx.despawn(n);
            }
        }
        self.hud_relics = None;
        self.hud_prompt = None;
        self.hud_halves.clear();
        self.hud_note = None;
        self.divider = None;
        self.pose_cards.clear();
        self.flash = None;
        self.ended = false;
        // (A swap's dip in progress carries on: `begin` turns it into a
        // fade back, and `swap_step` runs it in every state.)
        let was = self.state;
        self.state = next;
        self.clock = 0.0;
        self.split = Split::default();
        // From the walk in to exploring, the camera carries on from where
        // the walk in left it (starting it afresh put it behind the
        // entrance room's back wall for a moment: a black frame).
        if !(was == State::Inside && next == State::Explore) {
            self.cam_ready = [false; MAX_PLAYERS];
        }
        // (The card runs the seats, the back choice, the ready check, the
        // count-in and the end band.)
        let inside = matches!(next, State::Inside | State::Explore | State::Celebrate);
        let was_inside = matches!(was, State::Inside | State::Explore | State::Celebrate);
        if was_inside && !inside {
            self.outdoors(ctx, true);
        }
        match next {
            State::NoEngine => self.enter_no_engine(ctx),
            State::Title => self.enter_title(ctx),
            State::Ready => self.enter_ready(ctx),
            State::Trail => self.enter_trail(ctx),
            State::Inside => self.enter_inside(ctx),
            State::Explore => self.enter_explore(ctx),
            State::Celebrate => self.enter_celebrate(ctx),
        }
        self.ambience(ctx);
    }

    /// The trail's world out here, or the temple's inside.
    fn outdoors(&mut self, ctx: &mut Ctx, on: bool) {
        let tier = self.tier();
        if let Some(t) = self.temple3d.as_mut() {
            t.set_shown(ctx, !on);
            if on {
                t.reset(ctx);
            } else {
                t.apply_air(ctx, &tier);
            }
        }
        if let Some(w) = self.world.as_mut() {
            w.set_outdoors(ctx, on);
        }
        self.quality.settle();
    }

    /// The region's wind or birds outside, the temple's echo inside.
    fn ambience(&mut self, ctx: &mut Ctx) {
        let inside = matches!(
            self.state,
            State::Inside | State::Explore | State::Celebrate
        );
        let want = [
            !inside && self.region == Region::Jungle,
            !inside && self.region != Region::Jungle,
            inside,
        ];
        let vols = [0.35, 0.3, 0.4];
        for (i, a) in self.ambience.iter().enumerate() {
            if let Some(m) = a {
                ctx.music_control(*m, op::MUSIC_VOLUME, if want[i] { vols[i] } else { 0.0 });
            }
        }
    }

    /// The tier in use: one lower while the screen is split (the scene is
    /// drawn twice).
    fn tier(&self) -> Tier {
        if self.split_tier {
            TIERS[(self.quality.tier + 1).min(TIERS.len() - 1)]
        } else {
            self.quality.tier()
        }
    }

    fn apply_tier(&mut self, ctx: &mut Ctx) {
        let tier = self.tier();
        if let Some(w) = self.world.as_mut() {
            w.set_tier(ctx, tier);
        }
        if matches!(
            self.state,
            State::Inside | State::Explore | State::Celebrate
        ) {
            if let Some(t) = self.temple3d.as_ref() {
                t.apply_air(ctx, &tier);
            }
        }
    }

    // ---- screens ------------------------------------------------------

    fn enter_no_engine(&mut self, ctx: &mut Ctx) {
        ctx.seats(op::SEATS_HIDDEN);
        self.bob(
            ctx,
            "LOST TEMPLE",
            130.0,
            gold(),
            Vec2::new(0.0, 200.0),
            0.0,
        );
        self.label(
            ctx,
            "This adventure needs the newest DadTainment.",
            50.0,
            cream(),
            5.0,
            Vec2::new(0.0, 20.0),
            z::HUD,
        );
        self.label(
            ctx,
            "Please update the app, then come back and explore the temple!",
            40.0,
            Color::srgb(0.85, 0.95, 1.0),
            4.0,
            Vec2::new(0.0, -50.0),
            z::HUD,
        );
    }

    /// Behind the Play Card (it draws the title, the goal, the regions and
    /// runs the seats and the ready check): the region, live.
    fn enter_title(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(false);
        self.avatars(ctx, false);
        self.new_round(ctx);
    }

    /// KEEP PLAYING: the celebration's words are gone; the trail's start
    /// shows behind the core's count-in.
    fn enter_ready(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(false);
        self.avatars(ctx, false);
        self.new_round(ctx);
    }

    /// The region turned to, built now (behind the dip's veil, or at the
    /// start). No sound: the card's own turn is heard already.
    fn set_region(&mut self, ctx: &mut Ctx, r: Region) {
        if r == self.region {
            return;
        }
        self.region = r;
        self.make_level(ctx);
        self.new_round(ctx);
        self.ambience(ctx);
    }

    /// Behind the card: the region turned to comes in under a soft dip
    /// (dim, rebuild at the darkest and build on, fade back), never a cut.
    /// The first load fades in from the dark the same way. Run every frame,
    /// in every state: a dip only starts behind the card, but a start mid-dip
    /// fades play in (`begin`); in play with no dip it does nothing.
    fn swap_step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let Some(dip) = self.dip else {
            if self.state == State::Title
                && self
                    .card
                    .answer("region")
                    .and_then(Region::from_arg)
                    .is_some_and(|r| r != self.region)
            {
                self.dip = Some(Dip::Out(0.0));
            }
            return;
        };
        let want = self.card.answer("region").and_then(Region::from_arg);
        match dip {
            Dip::Out(t) => {
                let t = t + dt;
                self.set_veil(ctx, t / DIP_OUT);
                if t >= DIP_OUT {
                    if let Some(r) = want {
                        self.set_region(ctx, r);
                    }
                    self.dip = Some(Dip::Dark(0.0));
                } else {
                    self.dip = Some(Dip::Out(t));
                }
            }
            Dip::Dark(h) => {
                let h = h + dt;
                self.set_veil(ctx, 1.0);
                if self.prebuilt || h >= DIP_HOLD {
                    // (Still building after the hold: finished now, in the
                    // dark.)
                    if let Some(w) = self.world.as_mut() {
                        while !w.prebuild(ctx, &self.trail, usize::MAX) {}
                    }
                    self.prebuilt = true;
                    self.dip = Some(Dip::In(0.0));
                } else {
                    self.dip = Some(Dip::Dark(h));
                }
            }
            Dip::In(_) => {
                self.dip = dip.fade(dt);
                self.set_veil(ctx, self.dip.map_or(0.0, Dip::alpha));
            }
        }
    }

    /// The veil over the 3D view at `a` (0: none, 1: solid).
    fn set_veil(&mut self, ctx: &mut Ctx, a: f32) {
        let Some((node, meshes)) = self.veil.as_ref() else {
            return;
        };
        let step = (a.clamp(0.0, 1.0) * (meshes.len() - 1) as f32).round() as usize;
        if step != self.veil_step {
            self.veil_step = step;
            if step > 0 {
                ctx.set_mesh(*node, meshes[step]);
            }
            ctx.set_visible(*node, step > 0);
        }
    }

    /// The card's start (after the core's count-in, which carried the
    /// start line): the trail, at once.
    fn begin(&mut self, ctx: &mut Ctx) {
        if let Some(r) = self.card.answer("region").and_then(Region::from_arg) {
            self.set_region(ctx, r);
        }
        // The level is finished building before anyone walks it (it
        // builds behind the card; a quick raise finishes it here).
        if let Some(w) = self.world.as_mut() {
            while !w.prebuild(ctx, &self.trail, usize::MAX) {}
        }
        self.prebuilt = true;
        // A swap's dip still running (a quick start): everything is built
        // now, and play fades in from where the veil is (never a jump from
        // dark to the world).
        if let Some(d) = self.dip {
            self.dip = Some(Dip::fade_in_from(d.alpha()));
        }
        self.new_round(ctx);
        // Everyone just raised a hand facing the TV: their turn's neutral.
        for &s in &self.slots {
            if let Some(b) = ctx.player(s) {
                self.turning[s].calibrate(&b);
            }
        }
        self.go(
            ctx,
            if self.start_inside {
                State::Inside
            } else {
                State::Trail
            },
        );
    }

    fn hud_common(&mut self, ctx: &mut Ctx) {
        let half = ctx.field() * 0.5;
        // The relics: a small, quiet detail (never a big score).
        let r = self.label(
            ctx,
            "",
            30.0,
            muted(),
            3.0,
            Vec2::new(-half.x + 170.0, half.y - 52.0),
            z::HUD,
        );
        self.hud_relics = Some((r, u32::MAX));
        let p = self.label(
            ctx,
            "",
            54.0,
            Color::WHITE,
            6.0,
            Vec2::new(0.0, half.y - 64.0),
            z::HUD,
        );
        self.hud_prompt = Some((p, String::new()));
        for side in [-1.0f32, 1.0] {
            let n = self.label(
                ctx,
                "",
                40.0,
                Color::WHITE,
                5.0,
                Vec2::new(side * half.x * 0.5, half.y - 120.0),
                z::HUD,
            );
            self.hud_halves.push((n, String::new()));
        }
        let note = self.label(
            ctx,
            "",
            26.0,
            muted(),
            3.0,
            Vec2::new(-half.x + 170.0, half.y - 88.0),
            z::HUD,
        );
        self.hud_note = Some((note, String::new()));
        // The divider between the halves (it slides in with the split).
        let mut s = Shape::new();
        s.rounded_rect(
            Vec2::ZERO,
            Vec2::new(10.0, ctx.field().y + 40.0),
            0.0,
            Color::srgba(0.05, 0.04, 0.03, 0.95),
            Color::srgba(0.05, 0.04, 0.03, 0.95),
        );
        s.rounded_rect(
            Vec2::ZERO,
            Vec2::new(3.0, ctx.field().y + 40.0),
            0.0,
            gold(),
            gold(),
        );
        let m = ctx.mesh(&s, false);
        let d = ctx.spawn_mesh(m, None, Tf::at(half.x, 0.0, z::HUD - 0.5));
        ctx.set_visible(d, false);
        self.screen.push(d);
        self.divider = Some(d);
    }

    fn enter_trail(&mut self, ctx: &mut Ctx) {
        // The pause pose is the core's hands on the head, which no action
        // here asks for: it is never turned off.
        ctx.pause_gesture(true);
        self.hud_common(ctx);
        self.make_rings(ctx);
        // The seal's carvings, for its hint.
        let half = ctx.field() * 0.5;
        if let Some(Kind::Seal(poses)) = self
            .trail
            .course
            .find(|k| matches!(k, Kind::Seal(_)))
            .map(|e| e.kind)
        {
            for (i, p) in poses.into_iter().enumerate() {
                let m = ctx.mesh(&pose_card(p), false);
                let n = ctx.spawn_mesh(
                    m,
                    None,
                    Tf::at((i as f32 - 0.5) * 190.0, half.y - 230.0, z::HUD),
                );
                ctx.set_visible(n, false);
                self.screen.push(n);
                self.pose_cards.push((p, n));
            }
        }
        ctx.sound("core:go", 0.5);
    }

    /// One ring per player, in their colour: lit while their hands are up
    /// (the vine, the zip-line).
    fn make_rings(&mut self, ctx: &mut Ctx) {
        for (a, b) in self.rings.drain(..) {
            ctx.despawn(a);
            ctx.despawn(b);
        }
        let half = ctx.field() * 0.5;
        let n = self.slots.len();
        for (i, &slot) in self.slots.iter().enumerate() {
            let x = (i as f32 - (n as f32 - 1.0) * 0.5) * 70.0;
            let dim = ctx.spawn_mesh(
                self.disc_dim[slot % 4],
                None,
                Tf::at(x, half.y - 170.0, z::HUD),
            );
            let lit = ctx.spawn_mesh(
                self.disc_lit[slot % 4],
                None,
                Tf::at(x, half.y - 170.0, z::HUD + 0.1),
            );
            ctx.set_visible(dim, false);
            ctx.set_visible(lit, false);
            self.rings.push((dim, lit));
        }
    }

    fn enter_inside(&mut self, ctx: &mut Ctx) {
        self.outdoors(ctx, false);
        self.explore = Explore::new(self.maze.clone(), &self.slots);
        let (p, f) = self.explore.place(&self.explore.parties[0]);
        self.gpos = [walk_in(p, f, 0.0).0; MAX_PLAYERS];
        self.gdir = [f; MAX_PLAYERS];
        // A dip to dark as they step through, fading up into the hall (in
        // steps of a pre-built shade: never a hard cut to black and back).
        if self.flash_steps.is_empty() {
            self.flash_steps = (0..FADE_STEPS)
                .map(|i| {
                    let a = 1.0 - i as f32 / FADE_STEPS as f32;
                    let c = Color::srgba(0.0, 0.0, 0.0, a * a);
                    let mut s = Shape::new();
                    s.rounded_rect(Vec2::ZERO, ctx.field() * 1.1, 0.0, c, c);
                    ctx.mesh(&s, false)
                })
                .collect();
        }
        let n = ctx.spawn_mesh(self.flash_steps[0], None, Tf::at(0.0, 0.0, z::OVERLAY));
        self.screen.push(n);
        self.flash = Some(n);
        self.announcer.say(
            ctx,
            &format!("Inside {}!", self.region.temple()),
            gold(),
            80.0,
            150.0,
            1.8,
        );
    }

    fn enter_explore(&mut self, ctx: &mut Ctx) {
        // (The pause pose, also when starting inside: temple=1.)
        ctx.pause_gesture(true);
        self.hud_common(ctx);
        self.make_rings(ctx);
        let half = ctx.field() * 0.5;
        for (i, t) in ["<", "^", ">"].into_iter().enumerate() {
            let pos = Vec2::new((i as f32 - 1.0) * 110.0, half.y - 170.0);
            let dim = ctx.spawn_text(
                t,
                70.0,
                Color::srgba(1.0, 1.0, 1.0, 0.45),
                5.0,
                None,
                Tf::at_v(pos, z::HUD),
            );
            let lit = ctx.spawn_text(t, 90.0, gold(), 8.0, None, Tf::at_v(pos, z::HUD + 0.1));
            ctx.set_visible(dim, false);
            ctx.set_visible(lit, false);
            self.arrows.push((dim, lit));
        }
        self.announcer.say(
            ctx,
            &format!("Find {}!", self.region.treasure()),
            gold(),
            70.0,
            150.0,
            2.0,
        );
        if let Some(g) = self.goto.clone() {
            self.go_to(&g);
        }
    }

    /// goto=<find> (with temple=1, for screenshots): the party a few steps
    /// before that discovery: idol, mural, map, cache, passage, switch,
    /// mirror, treasure.
    fn go_to(&mut self, what: &str) {
        let e = &mut self.explore;
        let m = e.maze.clone();
        let dead = |f: temple::Find| {
            m.rooms
                .iter()
                .position(|r| r.kind == temple::RoomKind::DeadEnd(f))
                .and_then(|r| m.rooms[r].parent)
        };
        let gate = |g: temple::Gate| m.halls.iter().position(|h| h.gate == g);
        let p = &mut e.parties[0];
        match what {
            "idol" | "mural" | "map" | "cache" => {
                let f = match what {
                    "idol" => temple::Find::Idol,
                    "mural" => temple::Find::Mural,
                    "map" => temple::Find::Map,
                    _ => temple::Find::Cache,
                };
                if let Some(h) = dead(f) {
                    e.revealed[h] = true;
                    p.at = At::Hall {
                        hall: h,
                        d: m.hall_len(h) - 3.0,
                        back: false,
                    };
                }
            }
            "passage" => {
                if let Some(h) = gate(temple::Gate::Hidden) {
                    p.at = At::Room {
                        room: m.halls[h].from,
                        t: 0.0,
                        choice: None,
                        held: 0.0,
                        apart: 0.0,
                    };
                }
            }
            "switch" | "mirror" => {
                if let Some(h) = gate(if what == "switch" {
                    temple::Gate::Torch
                } else {
                    temple::Gate::Mirror
                }) {
                    p.at = At::Hall {
                        hall: h,
                        d: m.hall_len(h) * temple::DOOR_AT - 4.5,
                        back: false,
                    };
                }
            }
            "treasure" => {
                if let Some(h) = gate(temple::Gate::Mirror) {
                    e.opened[h] = true;
                    p.at = At::Hall {
                        hall: h,
                        d: m.hall_len(h) - 2.5,
                        back: false,
                    };
                }
            }
            _ => {}
        }
    }

    fn enter_celebrate(&mut self, ctx: &mut Ctx) {
        // Everyone at the open chest, turned to the camera.
        self.avatars(ctx, true);
        if let Some(t) = self.temple3d.as_mut() {
            t.open_chest(ctx);
        }
        ctx.sound("core:cheer", 0.45);
        self.bob(
            ctx,
            &format!("You found {}!", self.region.treasure()),
            84.0,
            gold(),
            Vec2::new(0.0, 390.0),
            0.0,
        );
        // The cheer leads; the counts are a small detail under it, and a
        // count of zero is left out. Nobody's own score: it's the family's.
        let relics = self.trail.relics + self.explore.relics;
        let secrets = self.secrets();
        let mut details = Vec::new();
        if relics > 0 {
            details.push(format!(
                "{relics} {} together",
                if relics == 1 { "relic" } else { "relics" }
            ));
        }
        if secrets > 0 {
            details.push(format!(
                "{secrets} secret{} discovered",
                if secrets == 1 { "" } else { "s" }
            ));
        }
        if !details.is_empty() {
            self.label(
                ctx,
                &details.join("  -  "),
                32.0,
                muted(),
                3.0,
                Vec2::new(0.0, 310.0),
                z::HUD,
            );
        }
    }

    // ---- players --------------------------------------------------------

    /// Who plays: everyone seated now.
    fn seated(ctx: &Ctx) -> Vec<usize> {
        let mut s: Vec<usize> = ctx
            .players()
            .map(|b| b.slot)
            .filter(|&s| s < MAX_PLAYERS)
            .collect();
        s.sort_unstable();
        if s.is_empty() {
            s.push(0);
        }
        s
    }

    /// Someone joined or left: at once, the same frame, in every state.
    fn players(&mut self, ctx: &mut Ctx) {
        let count = ctx.player_count();
        if !(ctx.players_changed() || count != self.count) {
            return;
        }
        self.count = count;
        let seated = Self::seated(ctx);
        if seated == self.slots {
            return;
        }
        for s in 0..MAX_PLAYERS {
            if seated.contains(&s) != self.slots.contains(&s) {
                self.turning[s].reset();
                self.readers[s] = Reader::default();
            }
        }
        match self.state {
            State::Title | State::Ready => self.new_round(ctx),
            State::NoEngine => {}
            _ => {
                self.slots = seated.clone();
                self.trail.set_slots(&seated);
                self.explore.set_slots(&seated);
                if let Some(w) = self.world.as_mut() {
                    w.set_runners(ctx, seated.len());
                }
                if matches!(self.state, State::Trail | State::Explore) {
                    self.make_rings(ctx);
                }
            }
        }
    }

    /// Reads everyone seated: the reader and the turn.
    fn read(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        for i in 0..self.slots.len() {
            let slot = self.slots[i];
            let Some(b) = ctx.player(slot) else { continue };
            self.readers[slot].update(&b, dt);
            if self.readers[slot].moving {
                self.still[slot] = 0.0;
                self.marched[slot] += dt;
            } else {
                self.still[slot] += dt;
            }
            self.turning[slot].update(&b, dt);
            if self.trace {
                let key = [
                    b.joint_raw(dadtainment_sdk::landmark::NOSE).0.x,
                    b.joint_raw(dadtainment_sdk::landmark::LEFT_HIP).0.y,
                    b.joint_raw(dadtainment_sdk::landmark::LEFT_WRIST).0.y,
                ];
                if self.traced[slot] != Some(key) {
                    self.traced[slot] = Some(key);
                    ctx.log(&format!(
                        "{} turn {:.2}",
                        trace::line(ctx.time(), slot, &b, &self.readers[slot]),
                        self.turning[slot].value()
                    ));
                }
            }
        }
    }

    // ---- the round ----------------------------------------------------

    fn new_round(&mut self, ctx: &mut Ctx) {
        self.slots = Self::seated(ctx);
        self.count = ctx.player_count();
        self.trail = Trail::new(Course::new(self.region, self.round), &self.slots);
        if self.start_s > 0.0 {
            self.trail.start_at(self.start_s);
        }
        self.explore = Explore::new(self.maze.clone(), &self.slots);
        for &s in &self.slots {
            self.readers[s] = Reader::default();
        }
        if let Some(w) = self.world.as_mut() {
            w.reset(ctx);
            w.set_runners(ctx, self.slots.len());
        }
        self.cam_ready = [false; MAX_PLAYERS];
    }

    /// The level's world and temple, built afresh (a new region).
    fn make_level(&mut self, ctx: &mut Ctx) {
        if let Some(w) = self.world.take() {
            w.destroy(ctx);
        }
        if let Some(t) = self.temple3d.take() {
            t.destroy(ctx);
        }
        if let Some(t) = self.torches.take() {
            t.destroy(ctx);
        }
        let tier = self.tier();
        let mut w = World::new(
            ctx,
            LookKind::for_region(self.region, self.midday),
            Course::new(self.region, self.round),
            tier,
        );
        w.set_runners(ctx, self.slots.len().max(1));
        self.maze = Maze::new(self.region);
        self.temple3d = Some(Temple3d::new(ctx, &self.maze, &w.mats, &w.look.pal));
        self.torches = Some(Torches::new(ctx, w.mats.glow, self.region));
        self.world = Some(w);
        self.explore = Explore::new(self.maze.clone(), &self.slots);
        self.prebuilt = false;
        self.quality.settle();
    }

    /// The avatars: plain low-poly bodies (no hat or pack: that would be a
    /// costume, and one that echoed a famous film explorer), seen from
    /// behind, slightly see-through; at the celebration, turned to the
    /// camera.
    fn avatars(&self, ctx: &mut Ctx, front: bool) {
        ctx.player_card(
            None,
            &Card {
                mode: op::CARD_OFF,
                ..Card::default()
            },
        );
        if front {
            ctx.avatar3d(
                None,
                &Avatar3d {
                    style: op::AV3_PLAIN,
                    view: op::AV3_FRONT,
                    alpha: 1.0,
                    rim: 0.6,
                    flags: op::AV3F_SHADOW | op::AV3F_CONTACT | op::AV3F_LOWPOLY,
                    ..Avatar3d::default()
                },
            );
        } else {
            ctx.avatar3d(
                None,
                &Avatar3d {
                    style: op::AV3_PLAIN,
                    view: op::AV3_BEHIND,
                    alpha: 0.86,
                    rim: 0.85,
                    outline: 0.012,
                    flags: op::AV3F_SHADOW | op::AV3F_CONTACT | op::AV3F_LOWPOLY,
                    ..Avatar3d::default()
                },
            );
        }
    }

    /// This frame's intents by slot: from the readings, or the autopilot.
    fn intents(&self, ctx: &Ctx) -> Vec<Intent> {
        let mut out = vec![Intent::default(); MAX_PLAYERS];
        let auto = ctx.autoplay();
        for &s in &self.slots {
            out[s] = Intent::read(&self.readers[s], self.turning[s].value());
        }
        if !auto {
            return out;
        }
        match self.state {
            State::Trail | State::Ready => {
                for (pi, p) in self.trail.parties.iter().enumerate() {
                    for (wi, w) in p.walkers.iter().enumerate() {
                        let mut i = trail::autopilot(&self.trail, pi, wi);
                        // react=<secs>: the bots take their time (a danger
                        // and the seal show themselves for screenshots).
                        let slow = match &p.act {
                            Act::Hazard { t, .. } => *t < self.react,
                            Act::Seal { puzzle, .. } => puzzle.t < self.react,
                            _ => false,
                        };
                        if slow {
                            (i.jump, i.duck, i.side, i.pose) = (false, false, 0.0, None);
                        }
                        // apart=1: the bots take different ways at the fork.
                        if self.apart_bots && matches!(p.act, Act::Choose { .. }) {
                            i.turn = if w.slot % 2 == 0 { -0.7 } else { 0.7 };
                        }
                        out[w.slot] = i;
                    }
                }
            }
            _ => {
                for (pi, p) in self.explore.parties.iter().enumerate() {
                    for &s in &p.slots {
                        let mut i = temple::autopilot(&self.explore, pi);
                        if let At::Gate { puzzle, .. } = &p.at {
                            if puzzle.t < self.react {
                                (i.torch, i.turn) = (false, 0.0);
                            }
                        }
                        // curious=1: every dead end first, torch up in
                        // every room (every discovery, for screenshots).
                        if self.curious {
                            if let At::Room { room, t, .. } = p.at {
                                let way = self.explore.maze.way_on(room);
                                i.torch = t < 1.5;
                                i.turn = self
                                    .explore
                                    .options(room)
                                    .into_iter()
                                    .find(|&h| Some(h) != way)
                                    .or(way)
                                    .map_or(0.0, |h| self.explore.maze.side_of(room, h) * 0.8);
                            }
                        }
                        if self.apart_bots && s % 2 == 1 {
                            if let At::Room { room, .. } = p.at {
                                let way = self.explore.maze.way_on(room);
                                if let Some(h) = self.explore.options(room).into_iter().find(|&h| {
                                    Some(h) != way && self.explore.maze.side_of(room, h) != 0.0
                                }) {
                                    i.turn = self.explore.maze.side_of(room, h) * 0.8;
                                }
                            }
                        }
                        out[s] = i;
                    }
                }
            }
        }
        out
    }

    fn praise(&mut self, ctx: &mut Ctx, slot: usize, line: &str) {
        if self.praise_cool > 0.0 {
            return;
        }
        self.praise_cool = PRAISE_EVERY;
        if self.slots.len() > 1 {
            self.announcer.say(
                ctx,
                &format!("{} - {line}", player_name(slot)),
                player_light(slot),
                44.0,
                170.0,
                1.1,
            );
        } else {
            self.announcer.say(ctx, line, cream(), 48.0, 170.0, 1.1);
        }
    }

    // ---- discoveries ----------------------------------------------------

    /// A reveal's sounds, words and voice, each at its moment (seconds
    /// from now): the first words as it stirs, the payoff as it wakes (in
    /// the region's colour), spoken by the guide for the bigger ones. The
    /// music steps back for `secs`.
    fn reveal(
        &mut self,
        kind: reveal::Kind,
        payoff_at: f32,
        secs: f32,
        sounds: &[(f32, &'static str, f32)],
    ) {
        let (first, payoff) = reveal::words(kind, self.region);
        if let Some(w) = first {
            self.beats.push((
                0.1,
                Beat::Words(w.to_string(), cream(), 48.0, (payoff_at - 0.1).max(1.4)),
            ));
        }
        self.beats.push((
            payoff_at,
            Beat::Words(payoff.clone(), reveal::word_colour(self.region), 60.0, 2.6),
        ));
        if reveal::spoken(kind) {
            self.beats.push((payoff_at, Beat::Say(payoff)));
        }
        for &(at, name, vol) in sounds {
            self.beats.push((at, Beat::Sound(name, vol)));
        }
        self.hush_for = self.hush_for.max(secs);
    }

    /// The reveals' moments as they come, and their words fading.
    fn beats(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let mut due = Vec::new();
        self.beats.retain_mut(|(at, b)| {
            *at -= dt;
            if *at <= 0.0 {
                due.push(b.clone());
                false
            } else {
                true
            }
        });
        for b in due {
            match b {
                Beat::Sound(name, vol) => ctx.sound(name, vol),
                Beat::Say(text) => ctx.say(&text, Voice::Guide),
                Beat::Words(text, color, size, life) => {
                    // The words before give way (a quick fade), and these
                    // wait for them, clear of any announcement (pops.rs).
                    let wait = if self.whispers.is_empty() {
                        0.0
                    } else {
                        pops::GIVE_WAY
                    };
                    for w in &mut self.whispers {
                        w.life = w.life.min(w.age + pops::GIVE_WAY);
                    }
                    let y = self.announcer.whisper(150.0, size, life + wait);
                    let fit = self.announcer.fit(&text, size);
                    let nodes = self
                        .announcer
                        .columns()
                        .into_iter()
                        .map(|x| {
                            (
                                ctx.spawn_text(
                                    &text,
                                    size,
                                    Color::srgba(0.0, 0.0, 0.0, 0.0),
                                    6.0,
                                    None,
                                    Tf::at(x, y, z::OVERLAY).scaled(fit),
                                ),
                                x,
                            )
                        })
                        .collect();
                    self.whispers.push(Whisper {
                        nodes,
                        fit,
                        age: -wait,
                        life,
                        color,
                        y,
                    });
                }
            }
        }
        self.whispers.retain_mut(|w| {
            w.age += dt;
            if w.age > w.life {
                for (n, _) in &w.nodes {
                    ctx.despawn(*n);
                }
                return false;
            }
            let k = (w.age / 0.5).min(1.0).min((w.life - w.age) / 0.45).max(0.0);
            let a = k * k * (3.0 - 2.0 * k);
            let c = w.color.to_linear_array();
            // A slow drift, never a bounce.
            let age = w.age.max(0.0);
            for &(n, x) in &w.nodes {
                ctx.set_text_color(n, Color::linear_rgba(c[0], c[1], c[2], a));
                ctx.set_transform(
                    n,
                    Tf::at(x, w.y + age * 4.0, z::OVERLAY).scaled((1.0 + age * 0.01) * w.fit),
                );
            }
            true
        });
        self.hush_for = (self.hush_for - dt).max(0.0);
        self.hush = ema(
            self.hush,
            if self.hush_for > 0.0 { 1.0 } else { 0.0 },
            dt,
            0.5,
        );
    }

    fn trail_cue(&mut self, ctx: &mut Ctx, c: trail::Cue) {
        use trail::Cue as C;
        let kind = |k: usize| self.trail.course.events[k].kind;
        match c {
            C::Warn(k) => ctx.sound(
                match kind(k) {
                    Kind::Pit => "crack.wav",
                    Kind::Gust => "hum.wav",
                    Kind::Swing => "creak.wav",
                    _ => "rumble_short.wav",
                },
                0.5,
            ),
            C::Fired(k) => ctx.sound(
                match kind(k) {
                    Kind::Pit => "crumble.wav",
                    Kind::Gust => "puff.wav",
                    Kind::Swing => "swing.wav",
                    _ => "rock.wav",
                },
                0.5,
            ),
            C::Passed(slot, k) => {
                if kind(k) == Kind::Pit {
                    ctx.sound("jump.wav", 0.35);
                }
                let line = match kind(k) {
                    Kind::Pit => "great jump!",
                    Kind::Rock { .. } => "nice step!",
                    _ => "nice duck!",
                };
                self.praise(ctx, slot, line);
            }
            C::CloseCall(slot, _) => {
                ctx.sound("bump.wav", 0.4);
                let who = if self.slots.len() > 1 {
                    format!("{} - close call!", player_name(slot))
                } else {
                    "Close call! Again...".to_string()
                };
                self.announcer.say(ctx, &who, cream(), 46.0, 170.0, 1.2);
            }
            C::Phew(_) => self.announcer.say(
                ctx,
                "Phew - made it!",
                Color::srgb(0.75, 1.0, 0.8),
                52.0,
                170.0,
                1.3,
            ),
            C::Relic(_, k, j) => {
                ctx.sound(
                    if j % 2 == 0 {
                        "relic.wav"
                    } else {
                        "relic2.wav"
                    },
                    0.45,
                );
                if let Some(w) = self.world.as_mut() {
                    w.relic_taken(ctx, k, j);
                }
            }
            // (Its cracks glow, it sinks, the alcove glows: props.rs.)
            C::SecretFound(_) => self.reveal(
                reveal::Kind::Alcove,
                1.3,
                3.4,
                &[
                    (0.0, "shimmer.wav", 0.4),
                    (0.6, "grind.wav", 0.4),
                    (1.2, "whoosh.wav", 0.35),
                ],
            ),
            C::ForkReached => self.announcer.say(
                ctx,
                "Two ways! Turn to look down each",
                gold(),
                56.0,
                150.0,
                1.8,
            ),
            C::Chose(_) => ctx.sound("core:join", 0.4),
            C::GuideLeads => self
                .announcer
                .say(ctx, "Follow the light!", gold(), 64.0, 150.0, 1.6),
            C::Split => {
                ctx.sound("core:join", 0.4);
                self.announcer.say(
                    ctx,
                    "Your own ways - see you soon!",
                    cream(),
                    50.0,
                    150.0,
                    1.6,
                );
            }
            C::Merged => {
                ctx.sound("core:combo", 0.45);
                self.announcer
                    .say(ctx, "Together again!", gold(), 64.0, 150.0, 1.6);
            }
            C::CaughtUp(slot) => self.announcer.say(
                ctx,
                &format!("{} catches up!", player_name(slot)),
                player_light(slot),
                50.0,
                150.0,
                1.5,
            ),
            C::Waiting => {}
            C::Grabbed => {
                ctx.sound("swing.wav", 0.55);
                self.announcer
                    .say(ctx, "Swiiing!", gold(), 80.0, 150.0, 1.3);
            }
            C::Helped => ctx.sound("swing.wav", 0.55),
            C::Landed | C::ZipEnd => ctx.sound("core:golden", 0.45),
            C::ZipStart => {
                ctx.sound("zip.wav", 0.55);
                self.announcer.say(ctx, "Zoom!", gold(), 80.0, 150.0, 1.2);
            }
            C::ClimbTop => {
                ctx.sound("core:combo", 0.5);
                self.announcer
                    .say(ctx, "Up and over!", gold(), 70.0, 150.0, 1.3);
            }
            C::BridgeOn => {
                self.announcer
                    .say(ctx, "The old bridge creaks...", cream(), 54.0, 150.0, 1.4)
            }
            C::Crack => ctx.sound("crack.wav", 0.3),
            C::RaftOn => {
                ctx.sound("splash.wav", 0.5);
                self.announcer
                    .say(ctx, "All aboard the raft!", gold(), 64.0, 150.0, 1.4);
            }
            C::RaftOff => ctx.sound("splash.wav", 0.4),
            C::TrolleyOn => {
                ctx.sound("click.wav", 0.5);
                self.announcer
                    .say(ctx, self.region.ride_on(), gold(), 64.0, 150.0, 1.4);
            }
            C::TrolleyOff => ctx.sound("core:golden", 0.4),
            C::TrackPicked(_) => ctx.sound("click.wav", 0.5),
            C::Rumble => {
                self.announcer
                    .say(ctx, "What's that rumble...?", cream(), 54.0, 150.0, 1.6)
            }
            C::TumbleStarts => {
                ctx.sound("rock.wav", 0.6);
                self.announcer.say(
                    ctx,
                    &format!("{} Keep going!", self.region.chaser()),
                    gold(),
                    70.0,
                    150.0,
                    1.8,
                );
            }
            C::TumbleEnds => {
                // Off the path one after another, each bursting into
                // petals (or snow), glints and a relic (props.rs).
                ctx.sound("pop.wav", 0.6);
                self.announcer
                    .say(ctx, self.region.chaser_gone(), gold(), 64.0, 150.0, 1.6);
            }
            C::Puzzle(puzzle::Cue::PoseDone(_)) => ctx.sound("chime.wav", 0.55),
            C::Puzzle(_) => {}
            // The carvings wake and light runs up the gate, then the door
            // grinds up (props.rs).
            C::SealOpen => {
                let lead = trail::SEAL_LEAD;
                self.reveal(
                    reveal::Kind::Seal,
                    lead + 0.3,
                    lead + trail::DOOR_SECS + 1.2,
                    &[
                        (0.0, "drone.wav", 0.5),
                        (0.5, "shimmer.wav", 0.45),
                        (lead + 1.2, "whoosh.wav", 0.35),
                        (lead + 1.6, "open.wav", 0.35),
                    ],
                );
            }
            C::SealRising => {
                ctx.sound("door.wav", 0.6);
                ctx.sound("grind.wav", 0.35);
            }
        }
    }

    // ---- per frame: the trail ------------------------------------------

    fn trailing(&mut self, ctx: &mut Ctx) {
        let intents = self.intents(ctx);
        let mut cues = Vec::new();
        self.trail.step(&intents, ctx.dt(), &mut cues);
        self.praise_cool -= ctx.dt();
        for c in cues {
            self.trail_cue(ctx, c);
        }
        self.place_trail(ctx);
        // Clear air at the seal (world.rs seal_air): eased in as the
        // family nears the gate, out again only once inside.
        let door = self.trail.course.door_at;
        let near = self
            .trail
            .parties
            .iter()
            .any(|p| p.s > door - SEAL_AIR_FROM);
        self.seal_k = ema(self.seal_k, if near { 1.0 } else { 0.0 }, ctx.dt(), 0.8);
        if let Some(w) = self.world.as_mut() {
            w.seal_air(ctx, self.seal_k);
        }
        self.trail_cameras(ctx);
        self.trail_hud(ctx);
        self.tension(ctx);
        if self.trail.done() {
            self.go(ctx, State::Inside);
        }
    }

    /// The avatars at the walkers' feet, facing down the path (a little
    /// dip for a stumble).
    fn place_trail(&self, ctx: &mut Ctx) {
        let t = ctx.time();
        let parties = &self.trail.parties;
        for (pi, p) in parties.iter().enumerate() {
            // Two parties on the same spot (just parted at the fork, each
            // turned to its own way): each stands to its own side, never
            // inside the other.
            let near = parties.iter().enumerate().find(|(qi, q)| {
                *qi != pi
                    && (q.s - p.s).abs() < 1.2
                    && (self.trail.course.lane_x(q.lane, q.s)
                        - self.trail.course.lane_x(p.lane, p.s))
                    .abs()
                        < 0.7
            });
            let apart = near.map_or(0.0, |(qi, q)| {
                let mine = if p.turn.abs() > 0.15 && (p.turn - q.turn).abs() > 0.2 {
                    p.turn.signum()
                } else if pi < qi {
                    -1.0
                } else {
                    1.0
                };
                mine * 0.4
            });
            for w in &p.walkers {
                let mut f = Vec3::from(self.trail.feet(p, w));
                f.x += apart;
                if w.stumble > 0.0 {
                    f.y -= 0.12 * (w.stumble * 6.0).sin().abs();
                    f.x += 0.05 * (t * 20.0).sin() * w.stumble;
                }
                ctx.avatar3d_place(
                    w.slot,
                    f,
                    Quat::from_rotation_y(trail_yaw(&self.trail.course, p)),
                    1.0,
                    0.0,
                );
            }
        }
    }

    /// A party's chase camera on the trail: behind and above, peeking the
    /// way they're turned at the fork, its own framing for set pieces, the
    /// danger in view at a hold point, the door at the seal.
    fn trail_cam(&self, p: &Party) -> (Vec3, Vec3, f32) {
        let tr = &self.trail;
        let n = p.walkers.len().max(1) as f32;
        let focus = p
            .walkers
            .iter()
            .map(|w| Vec3::from(tr.feet(p, w)))
            .sum::<Vec3>()
            / n;
        let spread = p.walkers.iter().map(|w| w.off.abs()).fold(0.0, f32::max);
        let back = 3.6 + spread * 0.9;
        let ground = tr.path_y(p.lane, p.s);
        let door_at = tr.course.door_at;
        // Behind (dz > 0) or ahead along the party's own way: how far its
        // path bends across there. Where the fork's ways bend back
        // together, a camera straight behind the family sat in the rock
        // between them; following the bend it stays over the path.
        // (Only ever outwards, away from the rock between the ways: where
        // they part, straight behind would be the rock's nose; there the
        // camera keeps a little out to the party's own side instead.)
        let near_swing = !matches!(p.act, Act::Choose { .. })
            && tr.course.events.iter().any(|e| {
                e.kind == Kind::Swing
                    && e.lane.meets(p.lane)
                    && p.s - e.s > -6.0
                    && p.s - e.s < back + 3.5
            });
        let side = p.lane.side();
        let bend = |dz: f32| {
            let d = tr.course.lane_x(p.lane, p.s - dz) - tr.course.lane_x(p.lane, p.s);
            if dz < 0.0 {
                return d;
            }
            (d * side).max(0.0) * side
                + side * 1.0 * tr.course.fork_open(p.s + 8.0).max(tr.course.fork_open(p.s))
        };
        match &p.act {
            Act::Open { t } if p.s > door_at - 20.0 => {
                // The seal's reveal: a slow push-in, tilting up to the
                // waking carvings, then easing back as the door rises.
                let w = reveal::ease(*t, 0.0, 1.2)
                    * (1.0
                        - reveal::ease(
                            *t,
                            trail::SEAL_LEAD + trail::DOOR_SECS - 1.4,
                            trail::SEAL_LEAD + trail::DOOR_SECS,
                        ));
                let pos = Vec3::new(focus.x * 0.5, 3.0, -(door_at - SEAL_STOP) + 10.0).lerp(
                    Vec3::new(focus.x * 0.3, 3.4, -(door_at - SEAL_STOP) + 7.5),
                    w,
                );
                (
                    pos,
                    Vec3::new(0.0, 5.5, -door_at).lerp(Vec3::new(0.0, 6.4, -door_at), w),
                    60.0,
                )
            }
            Act::Seal { .. } | Act::Open { .. } | Act::Gather { .. } if p.s > door_at - 20.0 => (
                Vec3::new(focus.x * 0.5, 3.0, -(door_at - SEAL_STOP) + 10.0),
                Vec3::new(0.0, 5.5, -door_at),
                60.0,
            ),
            // Choosing: the camera leans out the way they look (looking
            // across from the other side put the rock between the ways
            // over half the picture).
            Act::Choose { .. } => (
                focus + Vec3::new(p.turn * 0.9, 2.6, back + 0.3),
                focus + Vec3::new(p.turn * 7.0, 1.3, -10.0),
                60.0,
            ),
            Act::Vine { .. } => (
                Vec3::new(focus.x + 3.0, ground + 4.5, focus.z + back + 4.0),
                focus + Vec3::new(0.0, 1.5, -12.0),
                64.0,
            ),
            Act::Zip { .. } => (
                Vec3::new(focus.x + 4.0, focus.y + 1.6, focus.z + back + 3.0),
                focus + Vec3::new(-2.0, -1.0, -12.0),
                64.0,
            ),
            Act::Climb { .. } => (
                Vec3::new(focus.x, ground + 2.4 + focus.y * 0.5, focus.z + back + 3.0),
                focus + Vec3::new(0.0, 2.2, -3.0),
                58.0,
            ),
            // A danger during the chase keeps the chase's framing: from
            // ahead the danger (the cracking floor, the rock's shadow) is
            // in view between the camera and the family, and the camera
            // never swings round over the pots (a cut-away to behind put
            // them across the view for a moment).
            Act::Hazard { .. } | Act::Through { .. } if p.tumble.is_some() => {
                (focus + CHASE_CAM, focus + CHASE_LOOK, 60.0)
            }
            // Near a swinging log (from just before it until the camera
            // is well past it): from above its whole arc (it swings
            // through over their heads and is tied back high), looking
            // down the way: never under it as they glide through.
            _ if near_swing => (
                focus + Vec3::new(bend(back * 0.9), 5.0, back * 0.9),
                focus + Vec3::new(bend(-8.0), 0.6, -8.0),
                58.0,
            ),
            Act::Hazard { .. } | Act::Through { .. } => (
                focus + Vec3::new(bend(back * 0.95), 2.0, back * 0.95),
                focus + Vec3::new(bend(-8.0), 1.2, -8.0),
                56.0,
            ),
            // On the trolley (the sled): a little higher and to one side,
            // so its deck and the rocking lever show past the riders.
            _ if matches!(tr.riding(p), Some(Kind::Trolley { .. })) => (
                focus + Vec3::new(1.1, 2.9, back + 0.4),
                focus + Vec3::new(-0.2, 0.9, -8.0),
                58.0,
            ),
            // The chase (and a moment after it, while the pots burst): a
            // raised three-quarter view from over the path's right edge, a
            // little ahead, looking down and back across the family at
            // what tumbles after them (a crane shot, not a low head-on
            // one).
            _ if p.tumble.is_some()
                || self.chase_hold[p.walkers.first().map_or(0, |w| w.slot)] > 0.0 =>
            {
                (focus + CHASE_CAM, focus + CHASE_LOOK, 60.0)
            }
            _ => (
                focus
                    + Vec3::new(
                        bend(back),
                        2.1 + (focus.y - ground) * 0.2 + spread * 0.3,
                        back,
                    ),
                focus + Vec3::new(bend(-10.0), 1.5, -10.0),
                56.0,
            ),
        }
    }

    fn trail_cameras(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let k = 1.0 - (-dt * 5.0).exp();
        let shake = self.rumble * 0.006;
        let mut views = Vec::new();
        for p in &self.trail.parties {
            let key = p.walkers.first().map_or(0, |w| w.slot);
            self.chase_hold[key] = if p.tumble.is_some() {
                CHASE_HOLD
            } else {
                (self.chase_hold[key] - dt).max(0.0)
            };
        }
        for p in &self.trail.parties {
            let key = p.walkers.first().map_or(0, |w| w.slot);
            let (want, look, fov) = self.trail_cam(p);
            let lead = self.lead_key();
            let main_cam = self.cams[lead];
            let lead_ready = self.cam_ready[lead];
            let cam = &mut self.cams[key];
            if !self.cam_ready[key] {
                // A new party starts where the shared camera is.
                *cam = if key != lead && lead_ready {
                    main_cam
                } else {
                    Camera3 {
                        pos: want,
                        rot: look_rotation(look - want, Vec3::Y),
                        fov_y_deg: fov,
                        ..Camera3::default()
                    }
                };
                self.cam_ready[key] = true;
            }
            cam.pos = cam.pos.lerp(want, k);
            let jig = Quat::from_rotation_z((ctx.time() * 23.0).sin() * shake)
                * Quat::from_rotation_x((ctx.time() * 17.0).sin() * shake);
            let target = look_rotation(look - cam.pos, Vec3::Y) * jig;
            cam.rot = cam.rot.slerp(target, k.max(0.15));
            cam.fov_y_deg = ema(cam.fov_y_deg, fov, dt, 0.4);
            cam.far = 1500.0;
            views.push((key, *cam, focus_x(&self.trail, p), p.lane));
        }
        // Split when apart (two parties on different ways, or far apart).
        let apart = if views.len() == 2 {
            let (a, b) = (&self.trail.parties[0], &self.trail.parties[1]);
            let fa = Vec3::from(self.trail.feet(a, &a.walkers[0]));
            let fb = Vec3::from(self.trail.feet(b, &b.walkers[0]));
            let left = if views[0].2 <= views[1].2 {
                views[0].0
            } else {
                views[1].0
            };
            Some(Apart {
                dist: fa.distance(fb),
                other_path: a.lane != b.lane,
                left_slot: left,
            })
        } else {
            None
        };
        self.split.update(apart, dt);
        let cams: Vec<Camera3> = views.iter().map(|v| v.1).collect();
        self.send_cameras(ctx, &views.iter().map(|v| (v.0, v.1)).collect::<Vec<_>>());
        let used: Vec<Camera3> = if self.split.active() {
            cams
        } else {
            vec![self.cams[self.lead_key()]]
        };
        if let Some(w) = self.world.as_mut() {
            w.update(ctx, &self.trail, &used);
        }
    }

    /// The first party's key (its first slot): the shared camera's.
    fn lead_key(&self) -> usize {
        match self.state {
            State::Explore | State::Inside | State::Celebrate => self
                .explore
                .parties
                .first()
                .and_then(|p| p.slots.first().copied())
                .unwrap_or(0),
            _ => self
                .trail
                .parties
                .first()
                .and_then(|p| p.walkers.first())
                .map_or(0, |w| w.slot),
        }
    }

    /// The camera(s): one full screen, or a half each while split (the
    /// divider sliding in and out).
    fn send_cameras(&mut self, ctx: &mut Ctx, views: &[(usize, Camera3)]) {
        let split_now = self.split.active() && views.len() == 2 && ctx.split3d_available();
        if split_now {
            let left = self.split.left.unwrap_or(views[0].0);
            let (l, r) = if views[0].0 == left || !views.iter().any(|v| v.0 == left) {
                (views[0].1, views[1].1)
            } else {
                (views[1].1, views[0].1)
            };
            let (rl, rr) = self.split.rects();
            ctx.camera3d_view(0, &l, rl);
            ctx.camera3d_view(1, &r, rr);
        } else {
            let key = self.lead_key();
            let cam = views
                .iter()
                .find(|v| v.0 == key)
                .map_or(self.cams[key], |v| v.1);
            ctx.camera3d(&cam);
        }
        // The divider over the seam.
        if let Some(d) = self.divider {
            let field = ctx.field();
            ctx.set_visible(d, split_now);
            ctx.set_transform(
                d,
                Tf::at((self.split.seam() - 0.5) * field.x, 0.0, z::HUD - 0.5),
            );
        }
        // A tier lower while split.
        if split_now != self.split_tier {
            self.split_tier = split_now;
            if let Some(w) = self.world.as_mut() {
                w.set_split(split_now);
            }
            self.apply_tier(ctx);
        }
    }

    /// The heartbeat and the rumble: louder as a danger shows itself, as
    /// the chase nears; the trolley's rattle while it rolls.
    fn tension(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let warn = self
            .trail
            .fx
            .iter()
            .map(|f| if f.fired < 0.0 { f.warn } else { 0.0 })
            .fold(0.0, f32::max);
        let chase = self.trail.parties.iter().any(|p| p.tumble.is_some());
        let near_tumble = self.trail.parties.iter().any(|p| {
            self.trail.course.events.iter().any(|e| {
                matches!(e.kind, Kind::Tumble { .. })
                    && p.s > e.s - trail::RUMBLE
                    && p.s < e.s + e.len()
            })
        });
        let rolling =
            self.trail.parties.iter().any(|p| {
                matches!(self.trail.riding(p), Some(Kind::Trolley { .. })) && p.speed > 0.5
            });
        self.beat = ema(
            self.beat,
            (warn * 1.2).max(if chase { 0.8 } else { 0.0 }).min(1.0),
            dt,
            0.4,
        );
        // The rumble builds as the chase nears; in the chase the snowball
        // rumbles on, while the pots' clonking takes over from it.
        let pots = self.region != Region::Snow;
        self.rumble = ema(
            self.rumble,
            if chase {
                if pots { 0.3 } else { 1.0 }
            } else if near_tumble {
                0.6
            } else {
                0.0
            },
            dt,
            0.6,
        );
        self.tumble = ema(self.tumble, if chase && pots { 1.0 } else { 0.0 }, dt, 0.35);
        self.rattle = ema(self.rattle, if rolling { 1.0 } else { 0.0 }, dt, 0.3);
        self.set_loops(ctx);
    }

    fn set_loops(&self, ctx: &mut Ctx) {
        let vols = [
            self.beat * 0.55,
            self.rumble * 0.6,
            self.rattle * 0.45,
            self.tumble * 0.55,
        ];
        for (m, v) in self.loops.iter().zip(vols) {
            if let Some(m) = m {
                ctx.music_control(*m, op::MUSIC_VOLUME, v);
            }
        }
        if let Some(m) = self.music {
            // The adventure music steps back while the heartbeat plays,
            // and for a discovery's reveal (its hum and chimes lead).
            ctx.music_control(
                m,
                op::MUSIC_VOLUME,
                0.3 * (1.0
                    - 0.6
                        * self
                            .beat
                            .max(self.rumble)
                            .max(self.tumble * 0.8)
                            .max(self.hush * 0.9)),
            );
        }
    }

    /// The prompt for a party on the trail.
    fn trail_prompt(&self, p: &Party) -> String {
        let tr = &self.trail;
        let others: Vec<usize> = tr
            .parties
            .iter()
            .filter(|q| !std::ptr::eq(*q, p))
            .flat_map(|q| q.slots())
            .collect();
        let name = |s: &[usize]| {
            s.iter()
                .map(|&x| player_name(x))
                .collect::<Vec<_>>()
                .join(" and ")
        };
        match &p.act {
            Act::Hazard { k, t, tries, .. } => {
                let (warn, act) = self.region.danger_words(tr.course.events[*k].kind);
                if *t < trail::OPEN {
                    warn.into()
                } else if *tries > 0 {
                    format!("{act} You've got this!")
                } else {
                    act.into()
                }
            }
            Act::Through { .. } => String::new(),
            Act::Choose { t, pick, .. } => {
                if tr.hint(p).is_some() {
                    "Follow the footprints - or turn to choose!".into()
                } else if pick.is_some() && *t > 1.0 {
                    "March on the spot to go that way!".into()
                } else {
                    "Two ways! Turn your body to look - march to choose".into()
                }
            }
            Act::Vine { swing: None, .. } => "Both arms up - grab the vine!".into(),
            Act::Zip { ride: false, .. } => "Both arms up - hold the zip-line!".into(),
            Act::Zip { .. } => "Hold on!".into(),
            Act::Climb { over: None, .. } => "Climb! Hand over hand!".into(),
            Act::Gather { .. } => format!(
                "{} {} on the way!",
                name(&others),
                if others.len() == 1 { "is" } else { "are" }
            ),
            Act::Seal { puzzle, .. } => {
                let pose = puzzle.pose().map_or("", |p| p.words());
                if puzzle.hint() {
                    format!("Copy the carving: {pose}!")
                } else {
                    "Copy the poses carved on the seal!".into()
                }
            }
            Act::Open { .. } | Act::Vine { .. } | Act::Climb { .. } => String::new(),
            Act::Walk => {
                let riding = tr.riding(p);
                let idle = p.idle > IDLE_PROMPT;
                let switch =
                    tr.course.events.iter().any(|e| {
                        matches!(e.kind, Kind::Switch { .. }) && p.s > e.s - 9.0 && p.s < e.s
                    });
                match riding {
                    Some(Kind::Raft { .. }) if idle => "Paddle with your arms!".into(),
                    Some(Kind::Trolley { .. }) if switch => {
                        "Turn your body to pick a track!".into()
                    }
                    Some(Kind::Trolley { .. }) if idle => self.region.ride_prompt().into(),
                    _ if p.tumble.is_some() && idle => "Keep marching - it can't catch you!".into(),
                    _ if idle => "March on the spot to walk on!".into(),
                    _ => String::new(),
                }
            }
        }
    }

    fn trail_hud(&mut self, ctx: &mut Ctx) {
        let prompts: Vec<(usize, String)> = self
            .trail
            .parties
            .iter()
            .map(|p| {
                (
                    p.walkers.first().map_or(0, |w| w.slot),
                    self.trail_prompt(p),
                )
            })
            .collect();
        let note = if self.trail.finds > 0 {
            format!(
                "{} secret{} found",
                self.trail.finds,
                if self.trail.finds == 1 { "" } else { "s" }
            )
        } else {
            String::new()
        };
        self.show_prompts(ctx, &prompts, self.trail.relics, note);
        // Hands for the vine and the zip-line.
        let wanted = self.trail.parties.iter().any(|p| {
            matches!(
                p.act,
                Act::Vine { swing: None, .. } | Act::Zip { ride: false, .. }
            )
        });
        self.show_rings(ctx, wanted);
        // The seal's carvings when the hint shows (the current one lit).
        let seal = self.trail.parties.iter().find_map(|p| {
            if let Act::Seal { puzzle, .. } = &p.act {
                Some((puzzle.stage, puzzle.t))
            } else {
                None
            }
        });
        for (i, &(_, n)) in self.pose_cards.iter().enumerate() {
            let on = seal.is_some_and(|(stage, _)| stage <= i);
            ctx.set_visible(n, on);
            if on {
                let half = ctx.field() * 0.5;
                let s = if seal.is_some_and(|(stage, _)| stage == i) {
                    1.0 + 0.05 * (ctx.time() * 4.0).sin()
                } else {
                    0.75
                };
                ctx.set_transform(
                    n,
                    Tf::at((i as f32 - 0.5) * 190.0, half.y - 260.0, z::HUD).scaled(s),
                );
            }
        }
    }

    /// The prompts: one at the top, or one per half while split.
    fn show_prompts(
        &mut self,
        ctx: &mut Ctx,
        prompts: &[(usize, String)],
        relics: u32,
        note: String,
    ) {
        let split = self.split.active() && prompts.len() == 2;
        let main = if split {
            String::new()
        } else {
            prompts.first().map(|p| p.1.clone()).unwrap_or_default()
        };
        let left = self
            .split
            .left
            .unwrap_or(prompts.first().map_or(0, |p| p.0));
        let halves: [String; 2] = if split {
            let (a, b) = if prompts[0].0 == left {
                (&prompts[0], &prompts[1])
            } else {
                (&prompts[1], &prompts[0])
            };
            [a.1.clone(), b.1.clone()]
        } else {
            [String::new(), String::new()]
        };
        if let Some((n, shown)) = self.hud_relics.as_mut() {
            if *shown != relics {
                // (Blank until the first relic: never a zero.)
                ctx.set_text(
                    *n,
                    &match relics {
                        0 => String::new(),
                        1 => "1 relic".into(),
                        k => format!("{k} relics"),
                    },
                );
                *shown = relics;
            }
        }
        for (slot, text) in [(&mut self.hud_prompt, main), (&mut self.hud_note, note)] {
            if let Some((n, shown)) = slot.as_mut() {
                if *shown != text {
                    ctx.set_text(*n, &text);
                    *shown = text;
                }
            }
        }
        for (h, text) in self.hud_halves.iter_mut().zip(halves) {
            if h.1 != text {
                ctx.set_text(h.0, &text);
                h.1 = text;
            }
        }
    }

    /// The rings: shown while hands are wanted, lit while they're up.
    fn show_rings(&self, ctx: &mut Ctx, wanted: bool) {
        for (i, (dim, lit)) in self.rings.iter().enumerate() {
            let up = self
                .slots
                .get(i)
                .is_some_and(|&s| self.readers[s].arms_up || ctx.autoplay());
            ctx.set_visible(*dim, wanted && !up);
            ctx.set_visible(*lit, wanted && up);
        }
    }

    // ---- per frame: the temple -------------------------------------

    fn exploring(&mut self, ctx: &mut Ctx) {
        let intents = self.intents(ctx);
        let mut cues = Vec::new();
        self.explore.step(&intents, ctx.dt(), &mut cues);
        for c in cues {
            self.temple_cue(ctx, c);
        }
        self.inside_cameras(ctx);
        self.explore_hud(ctx);
        self.beat = ema(self.beat, 0.0, ctx.dt(), 0.5);
        self.rumble = ema(self.rumble, 0.0, ctx.dt(), 0.5);
        self.rattle = 0.0;
        self.tumble = 0.0;
        self.set_loops(ctx);
        if self.explore.finished() {
            self.go(ctx, State::Celebrate);
        }
    }

    fn temple_cue(&mut self, ctx: &mut Ctx, c: temple::Cue) {
        use temple::Cue as T;
        match c {
            T::Arrived(_) => {}
            T::Voted(_) => ctx.sound("core:tick", 0.4),
            T::Chose(_) => ctx.sound("core:join", 0.4),
            T::Relic(h, j) => {
                ctx.sound(
                    if j % 2 == 0 {
                        "relic.wav"
                    } else {
                        "relic2.wav"
                    },
                    0.45,
                );
                if let Some(t) = self.temple3d.as_mut() {
                    t.relic_taken(ctx, h, j);
                }
            }
            T::Found(room, f) => {
                let secret = self.explore.maze.rooms[room]
                    .parent
                    .is_some_and(|h| self.explore.maze.halls[h].gate == temple::Gate::Hidden);
                let secs = f.reveal_secs(secret);
                self.reveal(
                    reveal::Kind::Find(f),
                    1.9,
                    secs,
                    &[
                        (0.0, "drone.wav", 0.5),
                        (1.8, "shimmer.wav", 0.5),
                        (2.3, "whoosh.wav", 0.3),
                    ],
                );
                if let Some(t) = self.temple3d.as_mut() {
                    t.reveal_find(ctx, &self.explore.maze, room);
                }
            }
            T::TurnBack => self.announcer.say(
                ctx,
                "Turn round to go back - turn your body!",
                cream(),
                58.0,
                170.0,
                2.0,
            ),
            T::TurnedRound => self.announcer.say(
                ctx,
                "Back to the junction - march on!",
                cream(),
                46.0,
                170.0,
                1.6,
            ),
            T::GateReached(h) => {
                let words = match self.explore.maze.halls[h].gate {
                    temple::Gate::Torch => "A sealed door... its switch is hidden in the dark",
                    _ => "A door with a gem - and a mirror statue!",
                };
                self.announcer.say(ctx, words, cream(), 50.0, 150.0, 2.0);
            }
            T::Puzzle(_, puzzle::Cue::SwitchFound) => ctx.sound("click.wav", 0.6),
            T::Puzzle(_, puzzle::Cue::BeamOn) => ctx.sound("beam.wav", 0.55),
            // Solved: light runs to the door before it rises.
            T::Puzzle(h, puzzle::Cue::Solved) => {
                let kind = if self.explore.maze.halls[h].gate == temple::Gate::Torch {
                    reveal::Kind::Switch
                } else {
                    reveal::Kind::Mirror
                };
                self.reveal(
                    kind,
                    temple::GATE_LEAD + 0.3,
                    temple::GATE_LEAD + temple::DOOR_SECS,
                    &[(0.0, "drone.wav", 0.4), (0.3, "shimmer.wav", 0.45)],
                );
                if let Some(t) = self.temple3d.as_mut() {
                    t.reveal_gate(ctx, &self.explore.maze, h);
                }
            }
            T::Puzzle(..) => {}
            T::DoorRising(_) => {
                ctx.sound("door.wav", 0.6);
                ctx.sound("grind.wav", 0.3);
            }
            T::DoorOpen(_) => ctx.sound("whoosh.wav", 0.35),
            T::GuideLeads => self
                .announcer
                .say(ctx, "Follow the light!", gold(), 64.0, 150.0, 1.6),
            T::Lit(room) => {
                // The torch wakes a junction's hidden carvings.
                if self.explore.maze.rooms[room].kind == temple::RoomKind::Junction {
                    // (Its words give way to a cracked wall's, found by the
                    // same torchlight.)
                    let m = &self.explore.maze;
                    let passage = self.explore.parties.iter().any(|p| {
                        p.reveal
                            .is_some_and(|(h, s)| s < 0.2 && m.halls[h].from == room)
                    });
                    if passage {
                        ctx.sound("shimmer.wav", 0.3);
                    } else {
                        self.reveal(
                            reveal::Kind::Carvings,
                            0.5,
                            2.5,
                            &[(0.05, "shimmer.wav", 0.35)],
                        );
                    }
                    if let Some(t) = self.temple3d.as_mut() {
                        t.reveal_carvings(ctx, &self.explore.maze, room);
                    }
                } else {
                    ctx.sound("relic2.wav", 0.35);
                }
            }
            T::Bats(_) => {
                ctx.sound("bats.wav", 0.6);
                let cam = self.cams[self.lead_key()];
                if let Some(t) = self.temple3d.as_mut() {
                    t.bats(ctx, &cam);
                }
                // (Higher than the other words: a cracked wall may give way
                // in the same moment.)
                self.announcer.say(
                    ctx,
                    "Bats! They're just saying hello",
                    cream(),
                    50.0,
                    240.0,
                    1.8,
                );
            }
            T::Revealed(h) => {
                self.reveal(
                    reveal::Kind::Passage,
                    1.8,
                    temple::PASSAGE_SECS,
                    &[
                        (0.0, "shimmer.wav", 0.4),
                        (0.0, "drone.wav", 0.35),
                        (0.9, "grind.wav", 0.55),
                        (2.0, "whoosh.wav", 0.4),
                    ],
                );
                if let Some(t) = self.temple3d.as_mut() {
                    t.reveal_passage(ctx, &self.explore.maze, h);
                }
            }
            T::Split => {
                ctx.sound("core:join", 0.4);
                self.announcer.say(
                    ctx,
                    "Your own ways - see you soon!",
                    cream(),
                    50.0,
                    150.0,
                    1.6,
                );
            }
            T::Merged => {
                ctx.sound("core:combo", 0.45);
                self.announcer
                    .say(ctx, "Together again!", gold(), 64.0, 150.0, 1.6);
            }
            T::Waiting => {}
            T::CaughtUp(slot) => self.announcer.say(
                ctx,
                &format!("{} catches up!", player_name(slot)),
                player_light(slot),
                50.0,
                150.0,
                1.5,
            ),
            T::Treasure => {
                self.reveal(
                    reveal::Kind::Treasure,
                    3.4,
                    temple::TREASURE_SECS,
                    &[
                        (0.0, "awaken.wav", 0.6),
                        (1.6, "grind.wav", 0.3),
                        (2.6, "whoosh.wav", 0.4),
                    ],
                );
                if let Some(t) = self.temple3d.as_mut() {
                    t.reveal_treasure(ctx, &self.explore.maze);
                }
            }
        }
    }

    fn temple_prompt(&self, p: &temple::Party, first: bool) -> String {
        let e = &self.explore;
        // "March on the spot" shows only after standing a moment, and once
        // they know it (20 s marched), only after a longer stand (shown all
        // the time, it covered the top of the screen through the whole
        // temple).
        let marching = p.slots.iter().any(|&s| {
            self.still[s]
                < if self.marched[s] > MARCH_KNOWN {
                    STILL_AGAIN
                } else {
                    IDLE_PROMPT
                }
        });
        let others: Vec<usize> = e
            .parties
            .iter()
            .filter(|q| !std::ptr::eq(*q, p))
            .flat_map(|q| q.slots.clone())
            .collect();
        match &p.at {
            At::Room {
                room, t, choice, ..
            } => {
                let opts = e.options(*room);
                if *room == 0 && *t < 4.0 && first {
                    "It's dark! Raise a hand to lift your torch".into()
                } else if opts.len() > 1 && choice.is_none() {
                    let ahead = opts.iter().any(|&h| e.maze.side_of(*room, h) == 0.0);
                    if ahead {
                        "Turn your body to choose a way - or march straight on!"
                    } else {
                        "Turn your body left or right to choose a way!"
                    }
                    .into()
                } else if !marching {
                    "March on the spot to go!".into()
                } else {
                    String::new()
                }
            }
            At::Turn { t, .. } if *t > 3.0 => "Turn your body left or right to turn round!".into(),
            At::Turn { .. } => String::new(),
            At::Hall { back: true, .. } if !marching => "March on the spot to walk back!".into(),
            At::Hall { .. } if !marching => "March on the spot to walk!".into(),
            At::Hall { .. } | At::Find { .. } | At::Treasure { .. } => String::new(),
            At::Gate { puzzle, .. } => match puzzle.kind {
                puzzle::Kind::Torch if puzzle.hint() => {
                    "Raise a hand - lift your torch up high!".into()
                }
                puzzle::Kind::Torch => "Find the switch in the dark!".into(),
                puzzle::Kind::Mirror { target } if puzzle.hint() => format!(
                    "Turn your body to your {} - slowly!",
                    if target > 0.0 { "right" } else { "left" }
                ),
                puzzle::Kind::Mirror { .. } => "Turn your body to aim the mirror's beam!".into(),
                puzzle::Kind::Seal(_) => String::new(),
            },
            At::Wait { .. } => format!(
                "{} {} on the way!",
                others
                    .iter()
                    .map(|&x| player_name(x))
                    .collect::<Vec<_>>()
                    .join(" and "),
                if others.len() == 1 { "is" } else { "are" }
            ),
        }
    }

    fn explore_hud(&mut self, ctx: &mut Ctx) {
        let prompts: Vec<(usize, String)> = self
            .explore
            .parties
            .iter()
            .enumerate()
            .map(|(i, p)| {
                (
                    p.slots.first().copied().unwrap_or(0),
                    self.temple_prompt(p, i == 0),
                )
            })
            .collect();
        let secrets = self.secrets();
        let note = if secrets > 0 {
            format!(
                "{secrets} secret{} found",
                if secrets == 1 { "" } else { "s" }
            )
        } else {
            String::new()
        };
        self.show_prompts(ctx, &prompts, self.trail.relics + self.explore.relics, note);
        // The vote's ways (one party: the arrows; apart: none).
        let e = &self.explore;
        let (open, chosen) = match e.parties.first().map(|p| &p.at) {
            Some(At::Room { room, choice, .. })
                if e.parties.len() == 1 && e.options(*room).len() > 1 =>
            {
                let mut open = [false; 3];
                for h in e.options(*room) {
                    open[(e.maze.side_of(*room, h) + 1.0) as usize] = true;
                }
                (
                    open,
                    choice.map(|h| (e.maze.side_of(*room, h) + 1.0) as usize),
                )
            }
            // Turning round: both side arrows, the one they turn towards
            // lit.
            Some(At::Turn { yaw, .. }) if e.parties.len() == 1 => (
                [true, false, true],
                if yaw.abs() < 0.1 {
                    None
                } else if *yaw > 0.0 {
                    Some(2)
                } else {
                    Some(0)
                },
            ),
            _ => ([false; 3], None),
        };
        for (i, (dim, lit)) in self.arrows.iter().enumerate() {
            ctx.set_visible(*dim, open[i] && chosen != Some(i));
            ctx.set_visible(*lit, open[i] && chosen == Some(i));
        }
        self.show_rings(ctx, false);
    }

    /// Inside: each party's camera behind it as it walks and turns (and
    /// peeks), the avatars side by side facing the way.
    fn inside_cameras(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let mut views = Vec::new();
        let mut groups = Vec::new();
        for pi in 0..self.explore.parties.len() {
            let p = &self.explore.parties[pi];
            let key = p.slots.first().copied().unwrap_or(0);
            let (pos, f) = self.explore.place(p);
            if !self.cam_ready[key] {
                let lead = self.lead_key();
                self.gpos[key] = if key != lead {
                    self.gpos[lead]
                } else {
                    pos - f * 2.0
                };
                self.gdir[key] = if key != lead { self.gdir[lead] } else { f };
            }
            self.gpos[key] = self.gpos[key].lerp(pos, 1.0 - (-dt * 4.0).exp());
            self.gdir[key] = self.gdir[key]
                .lerp(f, 1.0 - (-dt * 3.0).exp())
                .normalize_or(f);
            let (gp, gd) = (self.gpos[key], self.gdir[key]);
            let close = matches!(
                p.at,
                At::Find { .. } | At::Treasure { .. } | At::Gate { .. }
            );
            // (Under the room's half-width: from a room's middle the camera
            // stays inside its back wall.)
            // Turning round in a dead end (a small room): the camera
            // stays inside it whichever way they face, behind and above.
            let back = match p.at {
                At::Turn { room, .. } => (self.explore.maze.rooms[room].half() - 0.7).min(3.2),
                _ if close => 4.2,
                _ => 3.2,
            };
            let mut want = plan3(gp - gd * back, if close { 2.8 } else { 2.4 });
            let mut look = plan3(gp + gd * 4.0, 1.2);
            // A reveal: a slow push-in, a little to one side, framing the
            // find (eased in and back out: never a cut, never a shake).
            let focus = self
                .temple3d
                .as_ref()
                .and_then(|t| t.focus(&self.explore, p));
            let mut fov = if matches!(p.at, At::Treasure { .. }) {
                60.0
            } else {
                62.0
            };
            if let Some((fp, w)) = focus {
                // The small finds (an animal stone, a map, a cache) come in
                // close: beside the explorers, a little above the find, and
                // a little narrower.
                let small = matches!(p.at, At::Find { room, .. } if !matches!(self.explore.maze.rooms[room].kind, temple::RoomKind::DeadEnd(temple::Find::Mural)));
                want = want.lerp(reveal_cam(gp, gd, fp, small), w);
                look = look.lerp(fp, w);
                if small {
                    fov -= 8.0 * w;
                }
            }
            // The treasure: down and in, ending where the celebration's
            // camera begins (so there is no cut), looking up as it rises.
            if let (At::Treasure { t }, Some(chest)) =
                (&p.at, self.temple3d.as_ref().and_then(|t| t.chest()))
            {
                let m = &self.explore.maze;
                let tr = m.treasure();
                let (c, f) = (m.rooms[tr].pos(), temple::dir_vec(m.room_dir(tr)));
                // Over the shoulder and a little higher while it wakes (the
                // explorers never hide it), then settling behind them.
                let right = Vec2::new(-f.y, f.x);
                let shoulder = plan3(c - f * (temple::TREASURE_HALF - 0.9) + right * 1.4, 2.5);
                want = want.lerp(shoulder, reveal::ease(*t, 0.0, 3.0)).lerp(
                    plan3(c - f * (temple::TREASURE_HALF - 0.6), 1.7),
                    reveal::ease(*t, 5.4, temple::TREASURE_SECS),
                );
                let early = chest + Vec3::Y * (1.0 + 0.8 * reveal::ease(*t, 2.6, 5.2));
                look = plan3(gp + gd * 4.0, 1.2)
                    .lerp(early, reveal::ease(*t, 0.0, 1.5))
                    .lerp(
                        plan3(c + f * 2.0, 1.4),
                        reveal::ease(*t, 5.0, temple::TREASURE_SECS),
                    );
            }
            let lead = self.lead_key();
            let main_cam = self.cams[lead];
            let lead_ready = self.cam_ready[lead];
            let cam = &mut self.cams[key];
            if !self.cam_ready[key] {
                *cam = if key != lead && lead_ready {
                    main_cam
                } else {
                    Camera3 {
                        pos: want,
                        rot: look_rotation(look - want, Vec3::Y),
                        fov_y_deg: 62.0,
                        ..Camera3::default()
                    }
                };
                self.cam_ready[key] = true;
            }
            cam.pos = cam.pos.lerp(want, 1.0 - (-dt * 6.0).exp());
            cam.rot = cam.rot.slerp(
                look_rotation(look - cam.pos, Vec3::Y),
                1.0 - (-dt * 6.0).exp(),
            );
            cam.fov_y_deg = ema(cam.fov_y_deg, fov, dt, 0.4);
            cam.far = 120.0;
            views.push((key, *cam));
            groups.push(plan3(gp, 0.0));
            let right = Vec2::new(-gd.y, gd.x);
            let rot = Quat::from_rotation_y(yaw_of(gd));
            for (i, lane) in trail::lanes(p.slots.len()).into_iter().enumerate() {
                ctx.avatar3d_place(
                    p.slots[i],
                    plan3(gp + right * lane * 0.4, 0.0),
                    rot,
                    1.0,
                    0.0,
                );
            }
        }
        let apart = if self.explore.parties.len() == 2 {
            let (a, b) = (&self.explore.parties[0], &self.explore.parties[1]);
            let (pa, pb) = (self.explore.place(a).0, self.explore.place(b).0);
            let same = match (&a.at, &b.at) {
                (At::Room { room: x, .. }, At::Room { room: y, .. }) => x == y,
                (At::Hall { hall: x, .. }, At::Hall { hall: y, .. }) => x == y,
                _ => false,
            };
            Some(Apart {
                dist: pa.distance(pb),
                other_path: !same,
                left_slot: a.slots[0].min(b.slots[0]),
            })
        } else {
            None
        };
        self.split.update(apart, dt);
        self.send_cameras(ctx, &views);
        let used: Vec<Vec3> = if self.split.active() {
            groups
        } else {
            groups.into_iter().take(1).collect()
        };
        let tier = self.tier();
        let cam_at: Vec<Vec3> = views.iter().map(|v| v.1.pos).collect();
        if let Some(t) = self.temple3d.as_mut() {
            t.set_cameras(&cam_at);
            t.update(ctx, &self.explore, &used, &tier);
        }
    }

    /// The celebration's camera: the family before the open chest, the
    /// treasure glowing over it.
    fn celebrate_camera(&mut self, ctx: &mut Ctx) {
        let m = &self.explore.maze;
        let tr = m.treasure();
        let c = m.rooms[tr].pos();
        let f = temple::dir_vec(m.room_dir(tr));
        let right = Vec2::new(-f.y, f.x);
        let rot = Quat::from_rotation_y(yaw_of(f));
        for (i, lane) in trail::lanes(self.slots.len()).into_iter().enumerate() {
            ctx.avatar3d_place(
                self.slots[i],
                plan3(c + f * 0.6 + right * lane * 0.6, 0.0),
                rot,
                1.0,
                0.0,
            );
        }
        let sway = right * (self.clock * 0.2).sin() * 0.4;
        let pos = plan3(c - f * (temple::TREASURE_HALF - 0.6) + sway, 1.7);
        let cam = Camera3 {
            pos,
            rot: look_rotation(plan3(c + f * 2.0, 1.4) - pos, Vec3::Y),
            fov_y_deg: 60.0,
            far: 120.0,
            ..Camera3::default()
        };
        ctx.camera3d(&cam);
        let tier = self.tier();
        if let Some(t) = self.temple3d.as_mut() {
            t.set_cameras(&[pos]);
            t.update(ctx, &self.explore, &[plan3(c, 0.0)], &tier);
        }
    }

    // ---- per frame --------------------------------------------------

    fn title(&mut self, ctx: &mut Ctx) {
        self.place_trail(ctx);
        if !self.prebuilt {
            if let Some(w) = self.world.as_mut() {
                self.prebuilt = w.prebuild(ctx, &self.trail, PREBUILD);
            }
        }
        // A slow drift round the start, the path leading away.
        let t = self.clock;
        let s0 = self.start_s;
        let pos = Vec3::new(3.5 * (t * 0.12).sin(), 2.6, -s0 + 7.0 + (t * 0.09).cos());
        let cam = Camera3 {
            pos,
            rot: look_rotation(Vec3::new(0.0, 2.2, -s0 - 30.0) - pos, Vec3::Y),
            fov_y_deg: 58.0,
            far: 1500.0,
            ..Camera3::default()
        };
        ctx.camera3d(&cam);
        if let Some(w) = self.world.as_mut() {
            w.update(ctx, &self.trail, &[cam]);
        }
    }

    /// KEEP PLAYING: the trail's start, the family's camera behind them,
    /// while the core counts in.
    fn ready(&mut self, ctx: &mut Ctx) {
        self.place_trail(ctx);
        self.trail_cameras(ctx);
    }

    fn inside(&mut self, ctx: &mut Ctx) {
        // They walk in from the doorway to the entrance hall's middle.
        let (p, f) = self.explore.place(&self.explore.parties[0]);
        let (gp, pos, look) = walk_in(p, f, self.clock / ENTER_SECS);
        let key = self.lead_key();
        self.gpos = [gp; MAX_PLAYERS];
        self.gdir = [f; MAX_PLAYERS];
        let cam = Camera3 {
            pos,
            rot: look_rotation(look - pos, Vec3::Y),
            fov_y_deg: 62.0,
            far: 120.0,
            ..Camera3::default()
        };
        self.cams[key] = cam;
        self.cam_ready = [false; MAX_PLAYERS];
        self.cam_ready[key] = true;
        ctx.camera3d(&cam);
        let right = Vec2::new(-f.y, f.x);
        let rot = Quat::from_rotation_y(yaw_of(f));
        for (i, lane) in trail::lanes(self.slots.len()).into_iter().enumerate() {
            ctx.avatar3d_place(
                self.slots[i],
                plan3(gp + right * lane * 0.4, 0.0),
                rot,
                1.0,
                0.0,
            );
        }
        let tier = self.tier();
        if let Some(t) = self.temple3d.as_mut() {
            t.set_cameras(&[pos]);
            t.update(ctx, &self.explore, &[plan3(gp, 0.0)], &tier);
        }
        if let Some(n) = self.flash {
            let step = (self.clock / FADE_SECS * FADE_STEPS as f32) as usize;
            if let Some(&m) = self.flash_steps.get(step) {
                ctx.set_mesh(n, m);
            }
            ctx.set_visible(n, step < FADE_STEPS);
        }
        if self.clock >= ENTER_SECS {
            self.go(ctx, State::Explore);
        }
    }

    fn celebrate(&mut self, ctx: &mut Ctx) {
        self.celebrate_camera(ctx);
        // The celebration has had its moment: the core's end band (KEEP
        // PLAYING: the same region again; GO BACK and its quiet time-out:
        // home) goes up over it.
        if !self.ended && self.clock >= END_INPUT_DELAY {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }

    /// Everyone's torch in hand while playing; lit inside.
    fn torches(&mut self, ctx: &mut Ctx) {
        let playing = matches!(self.state, State::Trail | State::Inside | State::Explore);
        let inside = matches!(self.state, State::Inside | State::Explore);
        let auto = ctx.autoplay();
        let who: Vec<TorchState> = if playing {
            self.slots
                .iter()
                .map(|&s| {
                    let r = &self.readers[s];
                    let up = if auto { self.auto_torch(s) } else { r.torch };
                    TorchState {
                        slot: s,
                        up,
                        right: if auto {
                            true
                        } else {
                            r.torch_right || !r.torch
                        },
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        if let Some(t) = self.torches.as_mut() {
            t.update(ctx, &who, inside);
        }
    }

    /// Secrets found: the trail's cracked wall, the temple's discoveries,
    /// and a secret passage found but not yet walked (counted once).
    fn secrets(&self) -> usize {
        let e = &self.explore;
        self.trail.finds as usize
            + e.finds.len()
            + e.revealed
                .iter()
                .zip(&e.done)
                .filter(|(r, d)| **r && !**d)
                .count()
    }

    /// The autopilot's torch (what its intent says).
    fn auto_torch(&self, slot: usize) -> bool {
        match self.state {
            State::Trail => self.trail.parties.iter().enumerate().any(|(pi, p)| {
                p.walkers
                    .iter()
                    .enumerate()
                    .any(|(wi, w)| w.slot == slot && trail::autopilot(&self.trail, pi, wi).torch)
            }),
            State::Explore => self.explore.parties.iter().enumerate().any(|(pi, p)| {
                p.slots.contains(&slot) && temple::autopilot(&self.explore, pi).torch
            }),
            _ => false,
        }
    }

    /// The quality governor: the core's frame load and the phone's heat.
    fn govern(&mut self, ctx: &mut Ctx) {
        if self
            .quality
            .frame(ctx.dt(), ctx.frame_load(), ctx.thermal_level())
        {
            self.apply_tier(ctx);
            ctx.log(&format!("lost-temple: quality {}", self.tier().name));
        }
    }

    fn stats_log(&mut self, ctx: &mut Ctx) {
        if !self.stats {
            return;
        }
        self.stats_clock += ctx.dt();
        if self.stats_clock > 2.0 {
            // Where everyone is (for timing screenshots).
            let at: Vec<String> = match self.state {
                State::Trail => self
                    .trail
                    .parties
                    .iter()
                    .map(|p| format!("{:.0} m {:?}", p.s, p.lane))
                    .collect(),
                State::Explore => self
                    .explore
                    .parties
                    .iter()
                    .map(|p| match &p.at {
                        At::Room { room, .. } => format!("room {room}"),
                        At::Hall { hall, .. } => format!("hall {hall}"),
                        At::Gate { hall, .. } => format!("gate {hall}"),
                        other => format!("{:?}", std::mem::discriminant(other)),
                    })
                    .collect(),
                _ => Vec::new(),
            };
            if !at.is_empty() {
                ctx.log(&format!(
                    "lost-temple: at {:.1} s: {}",
                    ctx.time(),
                    at.join(" / ")
                ));
            }
            self.stats_clock = 0.0;
            let outdoors = matches!(self.state, State::Title | State::Ready | State::Trail);
            let tris = if outdoors {
                self.world.as_ref().map_or(0, |w| w.tris)
            } else {
                self.temple3d.as_ref().map_or(0, |t| t.tris)
            };
            ctx.log(&format!(
                "lost-temple: {:?} {:?}, ~{}k scenery triangles drawn, quality {}, split {}",
                self.region,
                self.state,
                tris / 1000,
                self.tier().name,
                self.split.active()
            ));
        }
    }
}

/// How far left a party is on the trail (for which half it gets).
/// The reveal camera's place inside the temple: over the explorers'
/// shoulder (they never hide the find), for a small find just behind
/// and beside the explorers, a little above it, looking down at it. `gp`, `gd`: the party's place and heading on the
/// plan; `fp`: the find (world).
///
/// (Before 2026-11-28 the small finds' height was the find's world height
/// given to `plan3` again, which adds the temple's depth a second time:
/// the camera went 200 m under the floor and the whole reveal was black.
/// `tests::the_reveal_camera_stays_in_the_room` keeps it in the room.)
fn reveal_cam(gp: Vec2, gd: Vec2, fp: Vec3, small: bool) -> Vec3 {
    let off = Vec2::new(fp.x - plan3(gp, 0.0).x, fp.z - plan3(gp, 0.0).z);
    let to = off.normalize_or(gd);
    let side = Vec2::new(-to.y, to.x);
    if small {
        plan3(
            gp + off - to * 3.0 + side * 1.9,
            fp.y - temple3d::ORIGIN.y + 1.0,
        )
    } else {
        plan3(gp - to * 2.3 + side * 1.25, 2.0)
    }
}

/// The walk in, `u` (0..1) of the way: where the family is on the plan,
/// and the camera's place and aim (world). They walk in from the doorway
/// at the entrance room's back to its middle; the camera stays just
/// inside the room, by its back wall, and turns from them to the way on.
///
/// (Before 2026-11-28 they started 6 m behind the room's middle with the
/// camera 3.6 m behind them, in the rock outside the room: the whole walk
/// in was black. `tests::the_walk_in_camera_stays_in_the_entrance_room`.)
fn walk_in(p: Vec2, f: Vec2, u: f32) -> (Vec2, Vec3, Vec3) {
    let u = u.clamp(0.0, 1.0);
    let e = u * u * (3.0 - 2.0 * u);
    let gp = (p - f * 1.6).lerp(p, e);
    let pos = plan3(p - f * (temple::ROOM_HALF - 0.35), 2.4 + 0.2 * (1.0 - e));
    (gp, pos, plan3(gp + f * 4.0, 1.4))
}

/// Which way a party's explorers face on the trail (a yaw about +Y; 0:
/// straight on, -Z): always the way their path runs where they are (so
/// on a bend they turn with it, never sliding sideways), and at the fork
/// turned with the family's own body turn (smoothed: `Party::turn`) as
/// they look down each way.
pub fn trail_yaw(c: &Course, p: &Party) -> f32 {
    // (The way across: the fork's lane, and the trolley's track at a
    // switch.)
    let x = |s: f32| {
        c.lane_x(p.lane, s)
            + c.switch_at(s)
                .map_or(0.0, |(k, open)| p.picks[k] * open * course::TRACK_X)
    };
    let slope = x(p.s + 0.5) - x(p.s - 0.5);
    let look = if matches!(p.act, trail::Act::Choose { .. }) {
        p.turn.clamp(-1.0, 1.0) * 0.6
    } else {
        0.0
    };
    -slope.atan() - look
}

fn focus_x(tr: &Trail, p: &Party) -> f32 {
    p.walkers.iter().map(|w| tr.feet(p, w)[0]).sum::<f32>() / p.walkers.len().max(1) as f32
}

/// A disc for the hands-up rings: dim (dark inside) or lit (filled).
fn disc(slot: usize, lit: bool) -> Shape {
    let c = PLAYER_COLORS[slot % 4];
    let mut s = Shape::new();
    s.circle(Vec2::ZERO, 30.0, shade(c, 0.35));
    s.circle(
        Vec2::ZERO,
        24.0,
        if lit {
            c
        } else {
            Color::srgba(0.05, 0.05, 0.08, 0.8)
        },
    );
    if lit {
        s.circle(Vec2::new(-7.0, 7.0), 8.0, Color::srgba(1.0, 1.0, 1.0, 0.5));
    }
    s
}

/// A carving of a pose, as on the seal: a stone tablet with the figure
/// (both arms always, never one arm alone).
fn pose_card(pose: Pose) -> Shape {
    let mut s = Shape::new();
    s.rounded_rect(
        Vec2::ZERO,
        Vec2::new(170.0, 200.0),
        18.0,
        Color::srgba(0.32, 0.27, 0.2, 0.92),
        Color::srgba(0.22, 0.18, 0.13, 0.92),
    );
    let ink = Color::srgb(1.0, 0.82, 0.4);
    let w = 9.0;
    let (hip, neck, head) = match pose {
        Pose::Crouch => (
            Vec2::new(0.0, -35.0),
            Vec2::new(0.0, 15.0),
            Vec2::new(0.0, 38.0),
        ),
        _ => (
            Vec2::new(0.0, -10.0),
            Vec2::new(0.0, 45.0),
            Vec2::new(0.0, 68.0),
        ),
    };
    s.capsule(hip, neck, w, ink);
    s.circle(head, 15.0, ink);
    for side in [-1.0f32, 1.0] {
        let (elbow, hand) = match pose {
            Pose::ArmsUp => (
                neck + Vec2::new(side * 24.0, 24.0),
                neck + Vec2::new(side * 42.0, 50.0),
            ),
            Pose::Wide => (
                neck + Vec2::new(side * 32.0, 0.0),
                neck + Vec2::new(side * 64.0, 2.0),
            ),
            Pose::Crouch => (
                neck + Vec2::new(side * 22.0, -18.0),
                neck + Vec2::new(side * 30.0, -40.0),
            ),
        };
        s.capsule(neck, elbow, w, ink);
        s.capsule(elbow, hand, w, ink);
        let (knee, foot) = match pose {
            Pose::Crouch => (
                hip + Vec2::new(side * 30.0, 2.0),
                Vec2::new(side * 26.0, -82.0),
            ),
            _ => (
                hip + Vec2::new(side * 9.0, -38.0),
                Vec2::new(side * 14.0, -82.0),
            ),
        };
        s.capsule(hip, knee, w, ink);
        s.capsule(knee, foot, w, ink);
    }
    s
}

impl Game for LostTemple {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let region = ctx
            .arg("level")
            .and_then(Region::from_arg)
            .unwrap_or(Region::Jungle);
        let start_s = ctx
            .arg("start")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0)
            .clamp(0.0, 240.0);
        let disc_dim = (0..4).map(|s| ctx.mesh(&disc(s, false), false)).collect();
        let disc_lit = (0..4).map(|s| ctx.mesh(&disc(s, true), false)).collect();
        let maze = Maze::new(region);
        let mut game = LostTemple {
            state: State::Title,
            clock: 0.0,
            round: 0,
            region,
            midday: ctx.arg("look") == Some("midday"),
            world: None,
            temple3d: None,
            torches: None,
            explore: Explore::new(maze.clone(), &[0]),
            maze,
            trail: Trail::new(Course::new(region, 0), &[0]),
            readers: Default::default(),
            still: [0.0; MAX_PLAYERS],
            marched: [0.0; MAX_PLAYERS],
            turning: [Turning::new(); MAX_PLAYERS],
            slots: vec![0],
            count: 0,
            prebuilt: false,
            cams: [Camera3::default(); MAX_PLAYERS],
            cam_ready: [false; MAX_PLAYERS],
            gpos: [Vec2::ZERO; MAX_PLAYERS],
            gdir: [Vec2::new(0.0, -1.0); MAX_PLAYERS],
            split: Split::default(),
            split_tier: false,
            quality: Governor::new(ctx.phone(), ctx.arg("quality").and_then(|q| q.parse().ok())),
            start_s,
            start_inside: ctx.arg("temple") == Some("1"),
            apart_bots: ctx.arg("apart") == Some("1"),
            react: ctx.arg("react").and_then(|v| v.parse().ok()).unwrap_or(0.0),
            stats: ctx.arg("stats") == Some("1"),
            trace: ctx.arg("trace") == Some("1"),
            traced: [None; MAX_PLAYERS],
            stats_clock: 0.0,
            beat: 0.0,
            rumble: 0.0,
            rattle: 0.0,
            tumble: 0.0,
            chase_hold: [0.0; MAX_PLAYERS],
            seal_k: 0.0,
            screen: Vec::new(),
            bobs: Vec::new(),
            announcer: Pops::default(),
            card: play_card(region),
            ended: false,
            dip: None,
            veil: None,
            veil_step: 0,
            hud_relics: None,
            hud_prompt: None,
            hud_halves: Vec::new(),
            hud_note: None,
            divider: None,
            pose_cards: Vec::new(),
            arrows: Vec::new(),
            rings: Vec::new(),
            disc_dim,
            disc_lit,
            flash: None,
            flash_steps: Vec::new(),
            praise_cool: 0.0,
            music: None,
            ambience: [None; 3],
            loops: [None; 4],
            beats: Vec::new(),
            whispers: Vec::new(),
            hush: 0.0,
            hush_for: 0.0,
            curious: ctx.arg("curious") == Some("1"),
            goto: ctx.arg("goto").map(str::to_string),
        };
        if !ctx.has_3d() {
            game.go(ctx, State::NoEngine);
            return game;
        }
        game.music = Some(ctx.music("music.wav", 0.3, true));
        game.ambience = [
            Some(ctx.music("jungle.wav", 0.0, true)),
            Some(ctx.music("wind.wav", 0.0, true)),
            Some(ctx.music("cave.wav", 0.0, true)),
        ];
        game.loops = [
            Some(ctx.music("heartbeat.wav", 0.0, true)),
            Some(ctx.music("rumble.wav", 0.0, true)),
            Some(ctx.music("cart.wav", 0.0, true)),
            Some(ctx.music("tumble.wav", 0.0, true)),
        ];
        // The card opens on the region kept for this session (else the
        // `level=` start option, else the jungle); the level is built there.
        game.card.open(ctx);
        if let Some(r) = game.card.answer("region").and_then(Region::from_arg) {
            game.region = r;
        }
        game.veil = Some(veil(ctx));
        game.make_level(ctx);
        game.go(ctx, State::Title);
        // The first load fades in from the dark (once the level is built),
        // never a pop from an empty backdrop.
        game.dip = Some(Dip::Dark(0.0));
        game.set_veil(ctx, 1.0);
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
        self.players(ctx);
        // The Play Card: the region, the start (after the core's count-in),
        // KEEP PLAYING (the same region again), back to the card.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => self.begin(ctx),
            // (The new region comes in under a dip: `swap_step`.)
            Some(CardEvent::Changed(_)) => {}
            // KEEP PLAYING: the celebration goes while the core counts in.
            Some(CardEvent::Replaying) => {
                self.round += 1;
                self.go(ctx, State::Ready);
            }
            Some(CardEvent::ToCard) => {
                if self.state == State::Celebrate {
                    self.round += 1;
                }
                self.go(ctx, State::Title);
            }
            _ => {}
        }
        self.read(ctx);
        self.govern(ctx);
        // Split, words go in each half, never across the divider.
        let field = ctx.field();
        self.announcer.set_halves(
            self.split
                .active()
                .then_some((field.x * 0.25, field.x * 0.5)),
        );
        self.announcer.update(ctx);
        self.beats(ctx);
        match self.state {
            State::Title => self.title(ctx),
            State::Ready => self.ready(ctx),
            State::Trail => self.trailing(ctx),
            State::Inside => self.inside(ctx),
            State::Explore => self.exploring(ctx),
            State::Celebrate => self.celebrate(ctx),
            State::NoEngine => {}
        }
        // The region turned to on the card comes in under a dip (and a
        // start mid-dip fades play in).
        self.swap_step(ctx);
        self.torches(ctx);
        self.stats_log(ctx);
    }
}

export_game!(LostTemple);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temple::tests::explore;
    use crate::trail::{autopilot, tests::play};

    /// On the trail the explorers only ever go forward, only while
    /// someone marches (or paddles, or rides), and always face the way
    /// they go: on the fork's bends too (no sliding sideways, no walking
    /// backwards), solo and two apart.
    #[test]
    fn on_the_trail_they_go_the_way_they_face_and_never_back() {
        let at = |tr: &Trail, slot: usize| -> Option<(Vec2, f32)> {
            let p = tr
                .parties
                .iter()
                .find(|p| p.walkers.iter().any(|w| w.slot == slot))?;
            let w = p.walkers.iter().find(|w| w.slot == slot)?;
            Some((
                Vec2::new(
                    tr.course.lane_x(p.lane, p.s) + p.track * course::TRACK_X + w.x,
                    -p.s,
                ),
                trail_yaw(&tr.course, p),
            ))
        };
        for region in Region::ALL {
            for slots in [vec![0], vec![0, 1]] {
                let apart = slots.len() == 2;
                let mut trail = Trail::new(Course::new(region, 0), &slots);
                let mut t = 0.0;
                let mut moved = 0;
                while t < 140.0 && !trail.done() {
                    let mut intents = vec![Intent::default(); 4];
                    for (pi, p) in trail.parties.iter().enumerate() {
                        for (wi, w) in p.walkers.iter().enumerate() {
                            let mut i = autopilot(&trail, pi, wi);
                            // Apart: Blue chooses the other way at the fork.
                            if apart && w.slot == 1 && matches!(p.act, Act::Choose { .. }) {
                                i.turn = -0.8 * if i.turn >= 0.0 { 1.0 } else { -1.0 };
                            }
                            intents[w.slot] = i;
                        }
                    }
                    let before: Vec<(usize, Vec2, f32)> = slots
                        .iter()
                        .filter_map(|&s| at(&trail, s).map(|(p, y)| (s, p, y)))
                        .collect();
                    let xs: Vec<f32> = slots
                        .iter()
                        .map(|&s| {
                            trail
                                .parties
                                .iter()
                                .flat_map(|p| p.walkers.iter())
                                .find(|w| w.slot == s)
                                .map_or(0.0, |w| w.x)
                        })
                        .collect();
                    let mut cues = Vec::new();
                    trail.step(&intents, 1.0 / 30.0, &mut cues);
                    t += 1.0 / 30.0;
                    for (k, &(slot, p0, _)) in before.iter().enumerate() {
                        let Some((p1, yaw)) = at(&trail, slot) else {
                            continue;
                        };
                        // (A step aside, the player's own sideways step,
                        // and a party meeting the other are not walking.)
                        let x_now = trail
                            .parties
                            .iter()
                            .flat_map(|p| p.walkers.iter())
                            .find(|w| w.slot == slot)
                            .map_or(0.0, |w| w.x);
                        if (x_now - xs[k]).abs() > 1e-4
                            || cues.iter().any(|c| {
                                matches!(
                                    c,
                                    trail::Cue::Merged
                                        | trail::Cue::CaughtUp(_)
                                        | trail::Cue::Split
                                )
                            })
                        {
                            continue;
                        }
                        let d = p1 - p0;
                        assert!(
                            d.y <= 1e-4,
                            "{region:?} {slots:?}: slot {slot} went back {:.3} m",
                            d.y
                        );
                        if d.length() > 0.02 {
                            moved += 1;
                            let facing = Vec2::new(-yaw.sin(), -yaw.cos());
                            assert!(
                                d.normalize().dot(facing) > 0.96,
                                "{region:?} {slots:?}: slot {slot} slides at {:.1} s: moving {d:?}, facing {facing:?}",
                                t
                            );
                        }
                    }
                }
                assert!(
                    moved > 1000,
                    "{region:?} {slots:?}: they walked ({moved} steps)"
                );
            }
        }
    }

    /// In the temple, after a find, the way back is behind them: nothing
    /// turns them or moves them until they turn their own bodies (or a
    /// long while later the soft assist, a slow turn), they turn the way
    /// the body turns, and they walk back only facing back, while they
    /// march.
    #[test]
    fn after_a_find_they_turn_themselves_and_walk_the_way_they_face() {
        let m = temple::Maze::new(Region::Jungle);
        let room = m
            .rooms
            .iter()
            .position(|r| matches!(r.kind, temple::RoomKind::DeadEnd(_)))
            .unwrap();
        let mut e = Explore::new(m.clone(), &[0]);
        e.parties[0].at = At::Turn {
            room,
            yaw: 0.0,
            t: 0.0,
            spin: 0.0,
        };
        let dt = 1.0 / 30.0;
        let still = Intent::default();
        let mut cues = Vec::new();
        // Standing, not turning: nothing moves or turns.
        let start = e.place(&e.parties[0]);
        for _ in 0..(4.0 / dt) as usize {
            e.step(&[still; 4], dt, &mut cues);
        }
        assert_eq!(
            e.place(&e.parties[0]),
            start,
            "nothing turns them by itself"
        );
        // Turning right: they turn right, steadily, until round.
        let right = Intent {
            turn: 0.8,
            ..Intent::default()
        };
        let mut yaws = Vec::new();
        for _ in 0..(3.0 / dt) as usize {
            e.step(&[right; 4], dt, &mut cues);
            if let At::Turn { yaw, .. } = e.parties[0].at {
                yaws.push(yaw);
            }
        }
        assert!(
            yaws.windows(2).all(|w| w[1] >= w[0] - 1e-5) && yaws.last().is_some_and(|&y| y > 0.5),
            "they turn the way the body turns: {:?}",
            yaws.last()
        );
        assert!(
            cues.contains(&temple::Cue::TurnedRound),
            "round within 3 s of turning"
        );
        // Round: facing back; marching walks them that way, standing
        // stops them.
        let (p0, f0) = e.place(&e.parties[0]);
        for _ in 0..30 {
            e.step(
                &[Intent {
                    moving: true,
                    drive: gesture::COMFORT,
                    ..Intent::default()
                }; 4],
                dt,
                &mut cues,
            );
        }
        let (p1, _) = e.place(&e.parties[0]);
        assert!((p1 - p0).dot(f0) > 0.5, "they walk the way they face");
        for _ in 0..30 {
            e.step(&[still; 4], dt, &mut cues);
        }
        let (q0, _) = e.place(&e.parties[0]);
        for _ in 0..30 {
            e.step(&[still; 4], dt, &mut cues);
        }
        let (q1, _) = e.place(&e.parties[0]);
        assert!((q1 - q0).length() < 0.05, "standing, they stop");
    }

    /// The walk in's camera stays inside the entrance room from the first
    /// frame to the last (it used to start in the rock behind it).
    #[test]
    fn the_walk_in_camera_stays_in_the_entrance_room() {
        for region in Region::ALL {
            let m = temple::Maze::new(region);
            let e = Explore::new(m.clone(), &[0, 1]);
            let (p, f) = e.place(&e.parties[0]);
            let At::Room { room, .. } = e.parties[0].at else {
                panic!("{region:?}: they start in a room")
            };
            let (c, h) = (m.rooms[room].pos(), m.rooms[room].half());
            for k in 0..=20 {
                let (gp, cam, _) = walk_in(p, f, k as f32 / 20.0);
                let local = cam - plan3(c, 0.0);
                assert!(
                    local.x.abs() < h - 0.2
                        && local.z.abs() < h - 0.2
                        && local.y > 0.5
                        && local.y < 4.5,
                    "{region:?}: the walk-in camera {local:?} is outside the entrance room (half {h})"
                );
                assert!(
                    (gp - c).length() < h - 0.5,
                    "{region:?}: the family starts inside the room"
                );
                assert!(
                    (cam - plan3(gp, 0.0)).length() > 1.4,
                    "{region:?}: the camera keeps its distance"
                );
            }
        }
    }

    /// Every dead end's reveal camera, at its closest, is inside that room
    /// (between its walls, over its floor, under its ceiling), in every
    /// region: never in the rock round it (a black screen).
    #[test]
    fn the_reveal_camera_stays_in_the_room() {
        for region in Region::ALL {
            let m = temple::Maze::new(region);
            for room in m
                .rooms
                .iter()
                .enumerate()
                .filter(|(_, r)| matches!(r.kind, temple::RoomKind::DeadEnd(_)))
                .map(|(i, _)| i)
            {
                let temple::RoomKind::DeadEnd(f) = m.rooms[room].kind else {
                    unreachable!()
                };
                let (c, h) = (m.rooms[room].pos(), m.rooms[room].half());
                let ahead = temple::dir_vec(m.room_dir(room));
                let fp = plan3(
                    c + ahead * (h - 0.9),
                    if f == temple::Find::Idol { 1.2 } else { 1.4 },
                );
                for small in [true, false] {
                    let cam = reveal_cam(c, ahead, fp, small);
                    let local = cam - plan3(c, 0.0);
                    assert!(
                        local.x.abs() < h - 0.3 && local.z.abs() < h - 0.3,
                        "{region:?} room {room} {f:?}: the camera {local:?} is outside the room (half {h})"
                    );
                    assert!(
                        local.y > 0.5 && local.y < 4.5,
                        "{region:?} room {room} {f:?}: the camera is {:.1} m over the floor",
                        local.y
                    );
                }
            }
        }
    }

    /// A whole level following the hints: the trail, the walk in, the
    /// temple. Active levels should last 2 to 3 minutes.
    #[test]
    fn a_level_takes_two_to_three_minutes() {
        for region in Region::ALL {
            for slots in [vec![0], vec![0, 1]] {
                let (t, _, _) = play(region, &slots, 400.0, autopilot);
                let (inside, _, _) =
                    explore(region, &slots, 400.0, |e, pi, _| temple::autopilot(e, pi));
                // (The core's count-in, "Starting in 3", comes first.)
                let total = 3.0 + t.unwrap() + ENTER_SECS + inside.unwrap();
                assert!(
                    (120.0..180.0).contains(&total),
                    "{region:?} {slots:?}: {total} s following the hints"
                );
                println!(
                    "{region:?} {} players: trail {:.0} s, temple {:.0} s, level {:.0} s",
                    slots.len(),
                    t.unwrap(),
                    inside.unwrap(),
                    total
                );
            }
        }
    }

    /// The Play Card asks one thing: the region, three cards on a carousel
    /// (the last step: the middle card is the choice, a raised hand
    /// starts). No level, no grown-ups' setting, no per-player
    /// step, and no ghosts (the players are their own figures).
    #[test]
    fn the_play_card_asks_only_for_the_region_on_a_carousel_of_three() {
        let card = play_card(Region::Jungle);
        let rail = card.rail();
        assert_eq!(rail.steps.len(), 1);
        assert_eq!(rail.live_steps(), vec![0]);
        let step = &rail.steps[0];
        assert_eq!(step.key, "region");
        assert_eq!(step.kind, dadtainment_sdk::playcard::StepKind::Group);
        assert_eq!(step.options.len(), 3);
        assert!(
            step.options
                .iter()
                .all(|o| o.image.is_some() && Region::from_arg(&o.id).is_some())
        );
        // (The pictures tell the regions: no tiny blurbs.)
        assert!(step.options.iter().all(|o| o.blurb.is_empty()));
        assert_eq!(card.answer("region"), Some("jungle"));
        assert_eq!(card.setting_value("lights"), None);
    }

    /// A start in the middle of a region swap's dip: play fades in from
    /// wherever the veil was, a little each frame, over about 0.3 s; never
    /// from dark to the world in one frame.
    #[test]
    fn a_start_mid_dip_fades_play_in_smoothly() {
        let dt = 1.0 / 60.0;
        for at in [
            Dip::Out(0.05),
            Dip::Out(0.2),
            Dip::Dark(0.0),
            Dip::Dark(0.7),
            Dip::In(0.1),
        ] {
            let mut a = at.alpha();
            let mut d = Some(Dip::fade_in_from(a));
            assert!(
                (d.unwrap().alpha() - a).abs() < 1e-4,
                "{at:?}: the fade starts where the veil is"
            );
            let mut frames = 0;
            while let Some(now) = d {
                d = now.fade(dt);
                let next = d.map_or(0.0, Dip::alpha);
                // Down a little each frame (a 60 Hz frame of a 0.3 s fade,
                // with room for rounding), never up, never a jump to clear.
                assert!(
                    next <= a + 1e-4 && a - next <= dt / DIP_IN + 1e-3,
                    "{at:?}: {a} -> {next}"
                );
                a = next;
                frames += 1;
            }
            assert_eq!(a, 0.0);
            assert!(frames as f32 * dt <= DIP_IN + dt, "{at:?}: {frames} frames");
        }
        // From fully dark it takes the whole fade (about 0.3 s).
        let (mut d, mut frames) = (Some(Dip::fade_in_from(1.0)), 0);
        while let Some(now) = d {
            d = now.fade(dt);
            frames += 1;
        }
        assert!(
            (frames as f32 * dt - DIP_IN).abs() <= 2.0 * dt,
            "{frames} frames"
        );
    }

    #[test]
    fn the_card_opens_on_the_start_option_region() {
        for r in Region::ALL {
            assert_eq!(play_card(r).answer("region"), Some(region_id(r)));
            assert_eq!(Region::from_arg(region_id(r)), Some(r));
        }
    }

    #[test]
    fn the_goal_and_how_lines_fit_on_one_line() {
        // (About 40 characters, so the goal clears the title.)
        assert!(GOAL.len() <= 40, "{}", GOAL.len());
        assert!(HOW.len() <= 48, "{}", HOW.len());
        for r in Region::ALL {
            assert!(r.name().len() <= 16, "{r:?}");
        }
    }
}
