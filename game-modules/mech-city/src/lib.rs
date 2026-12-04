//! Mech City: one or two players walk giant mechs through an old city and
//! make it over together.
//!
//! Each pilot's whole body drives a 16 m hard-surface mech seen from behind,
//! at dusk: march in place to walk, turn the body to steer, punch or swing
//! an arm to knock into what's in front, both arms up then down for a
//! ground slam, and the mech's arms and torso mirror the pilot. The old
//! grey blocks crack, hole and come down floor by floor in dust and debris;
//! the lot is cleared, and a bright new building rises in its place. Every
//! step knocks over lamp posts and trees and flattens the (empty, toy-like)
//! cars. The old mill and its grain silo in the middle (the long sawtooth
//! mill and a round concrete silo) need both mechs punching together. It's a
//! demolition-and-rebuild site: nobody is in the city, nothing is lost, and
//! the count is the family's: blocks knocked down and built new.
//!
//! The words follow what happens, in order: knock the old blocks down,
//! then a new building rises ("Knocked it down!", then "Up goes a new
//! one!" as it rises).
//!
//! Setup is the SDK's shared Play Card (docs/SETUP.md in DadTainment)
//! with nothing to choose: its title, its goal line and the core's ready
//! check (raise a hand), then the core's count-in with Mech City's start
//! line. Behind it the mechs stand at the crossing, the camera orbiting.
//!
//! Title (behind the card) -> the round (two and a half minutes; the mill
//! and its silo are the last half-minute's set piece) -> the Grand Rebuild
//! (every old block left comes down, then the new city rises) -> Results
//! (then the core's end band: KEEP PLAYING plays again, GO BACK goes home).
//! The core's back choice from a round (or its end) goes back to the card.
//!
//! The 3D scene is the engine's 3D tier (docs/SDK3D.md in DadTainment);
//! an older core gets a polite message. The quality governor (quality.rs)
//! starts the phone at Low and steps down on sustained frame load or heat.
//!
//! Two pilots play split screen (like the Game Room's table tennis): Red
//! (the first seat) on the left half, Blue on the right, each with their
//! own chase camera behind their own mech (`CAMERA3D_VIEW`), a divider
//! between, each half's prompt and cheers centred in it; in the old works'
//! half-minute each camera frames the one its pilot is near. Split screen
//! draws the city twice, so the tier is Medium at most meanwhile. One
//! pilot always has the whole screen and the shared camera.
//!
//! Start options (DAD_GAME_ARGS on the desktop): `quality=0..2` (pin a
//! tier), `stats=1` (log triangles and draws), `secs=<n>` (the round's
//! length), `skip=<n>` (start the round n seconds in: the old works).

mod art;
mod city;
mod debris;
mod gesture;
mod mech;
mod quality;
mod rig;
mod world;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{Avatar3d, Camera3, Quat, Vec3, look_rotation};
use dadtainment_sdk::ui::{
    Announcer, Bob, CardEvent, PlayCard, cream, gold, muted, player_light, player_name, z,
};

/// The card's goal line (one line, clear of the title).
const GOAL: &str = "Knock old blocks down, build new ones!";

/// The Play Card: no steps (nothing to choose), so it is the title, the
/// goal line and the ready check; the core's count-in shows the start
/// line. The pilots ride their mechs as their own figures, so no ghosts.
fn play_card() -> PlayCard {
    PlayCard::new(GOAL)
        .title(&[("MECH", gold()), ("CITY", Color::srgb(0.55, 0.85, 1.0))])
        .start_line("Get ready to march!", "Get ready to march together!")
        .ghosts(false)
}

/// What was done, in the order it happens: "3 knocked down, 2 built new"
/// (the corner), or "3 old blocks knocked down, 2 new buildings up" (the
/// results), leaving out a count of zero (blank when both are zero).
fn counts_line(cleared: u32, rebuilt: u32, long: bool) -> String {
    let mut parts = Vec::new();
    if cleared > 0 {
        parts.push(if long {
            format!(
                "{cleared} old {} knocked down",
                if cleared == 1 { "block" } else { "blocks" }
            )
        } else {
            format!("{cleared} knocked down")
        });
    }
    if rebuilt > 0 {
        parts.push(if long {
            format!(
                "{rebuilt} new {} up",
                if rebuilt == 1 {
                    "building"
                } else {
                    "buildings"
                }
            )
        } else {
            format!("{rebuilt} built new")
        });
    }
    parts.join(", ")
}

/// A pilot's results title, named for their own most-used move: Super
/// Puncher, Super Kicker or Super Slammer, or Mech Pilot when no one move
/// was used most (a tie, or no moves at all). Never compared with the
/// other pilot.
fn pilot_title(punches: u32, kicks: u32, slams: u32) -> &'static str {
    let moves = [
        (punches, "Super Puncher"),
        (kicks, "Super Kicker"),
        (slams, "Super Slammer"),
    ];
    let top = moves.iter().map(|m| m.0).max().unwrap_or(0);
    let mut most = moves.iter().filter(|m| m.0 == top);
    match (top, most.next(), most.next()) {
        (1.., Some(&(_, title)), None) => title,
        _ => "Mech Pilot",
    }
}

/// Split screen for two pilots apart: it splits when they're more than
/// SPLIT_AT apart (m), merges when they're within MERGE_AT again, and
/// either way only after SPLIT_HOLD s since the last change (hysteresis:
/// it never flickers). The divider slides over SPLIT_SECS, eased.
const SPLIT_AT: f32 = 42.0;
const MERGE_AT: f32 = 28.0;
const SPLIT_HOLD: f32 = 2.5;
const SPLIT_SECS: f32 = 1.0;

/// Whether a split is wanted, how long since that last changed, and how
/// far the divider has come (0: one camera, 1: two halves).
#[derive(Clone, Copy, Debug, Default)]
struct SplitView {
    want: bool,
    held: f32,
    k: f32,
}

impl SplitView {
    /// The eased share of the screen the right camera has (0..0.5).
    fn share(&self) -> f32 {
        let k = self.k.clamp(0.0, 1.0);
        0.5 * k * k * (3.0 - 2.0 * k)
    }

    /// The hysteresis: two pilots `gap` m apart; returns whether to split.
    fn decide(&mut self, two: bool, gap: f32, dt: f32) -> bool {
        self.held += dt;
        let want = two
            && if self.want {
                gap > MERGE_AT
            } else {
                gap > SPLIT_AT
            };
        if !two {
            self.want = false;
        } else if want != self.want && self.held >= SPLIT_HOLD {
            self.want = want;
            self.held = 0.0;
        }
        self.want
    }
}

/// A camera with the shake on it: trauma squared, a few smooth wobbles
/// (visual stability: never a jitter while nothing is happening).
fn shaken(mut cam: Camera3, shake: f32, clock: f32) -> Camera3 {
    let s = shake * shake;
    let t = clock * 23.0;
    let off = Vec3::new(
        t.sin() * 0.7 + (t * 1.7).sin() * 0.3,
        (t * 1.3).cos() * 0.6,
        0.0,
    ) * s
        * 0.9;
    cam.pos += cam.rot * off;
    cam.rot *= Quat::from_rotation_z((t * 0.9).sin() * 0.008 * s);
    cam
}

/// Raises one pilot's own camera at `want` while the other mech (at
/// `other.0`, when it isn't right beside this one at `other.1`) would hide
/// the chests. Buildings never make a camera rise: one in the way turns
/// see-through instead (world::in_the_way), so the chase height stays
/// steady. Returns how far it rose.
fn rise_clear(want: &mut Vec3, chests: &[Vec3], other: Option<(Vec2, Vec2)>) -> f32 {
    let mut rose = 0.0;
    for _ in 0..3 {
        let hidden = chests.iter().any(|&chest| {
            (1..12).any(|k| {
                let p = want.lerp(chest, k as f32 / 12.0);
                other.is_some_and(|(o, me)| {
                    Vec2::new(p.x, p.z).distance(o) < 5.0 && p.y < 17.0 && o.distance(me) > 4.0
                })
            })
        });
        if !hidden {
            break;
        }
        want.y += 9.0;
        rose += 9.0;
    }
    rose
}

/// Cheers, each in its moment: a block knocked down (its last floor
/// down), and a new building risen in its place. Each list goes round in
/// turn, so a line never comes twice running.
const KNOCKED: [&str; 3] = ["Knocked it down!", "Down it goes!", "What a knock-down!"];
const RISEN: [&str; 3] = [
    "Up goes a new one!",
    "A new building!",
    "Brand new and bright!",
];
use dadtainment_sdk::{Color, Ctx, Game, Music, Node, Shape, Tf, Vec2, export_game};

use city::{City, Event, Stage};
use gesture::{Intent, Reader, ema};
use mech::{Autopilot, Cue, Mech};
use quality::Governor;
use rig::{Rig, UpperPose};
use world::World;

const MAX_PILOTS: usize = 2;
/// The round, and when the old works become the set piece.
const ROUND_SECS: f32 = 150.0;
const OLD_WORKS_SECS: f32 = 32.0;
/// In the set piece's last seconds the old works give way at the next hit
/// (early enough to finish coming down, and be cheered, before the end).
const GIVE_WAY_SECS: f32 = 9.0;
/// ...and earlier: once a pilot has been at it this long (its first
/// damage notch showing meanwhile), it gives way at the next hit.
const GIVE_WAY_AFTER: f32 = 3.0;
/// A pilot within this of one of the old works has reached it.
const ARRIVED_WITHIN: f32 = 9.0;
const MAKEOVER_SECS: f32 = 8.0;
/// When the grand rebuild's new buildings start rising (the old blocks
/// down, their rubble cleared): its second line.
const MAKEOVER_RISE: f32 = 3.6;
/// The results' moment before the card's end band goes up over them.
const END_BAND_AFTER: f32 = 2.5;
/// Praise at most this often (a busy street is not a stream of words). A
/// knock-down's cheer may be followed by its own new building's, as that
/// rises (the pair tells what happened, in order); then the gap is longer.
const PRAISE_EVERY: f32 = 7.0;
const PAIR_GAP: f32 = 9.0;
/// A knock-down whose new building hasn't risen by then goes unpaired.
const PAIR_WAIT: f32 = 8.0;
/// Sounds: each kind at most this often (no rattle of per-event noise).
const THUD_GAP: f32 = 0.22;
const IMPACT_GAP: f32 = 0.12;
const CRUMBLE_GAP: f32 = 0.3;
const CHIME_GAP: f32 = 1.6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    NoEngine,
    Title,
    Play,
    Makeover,
    Results,
}

/// The tutorial's prompts over the first seconds of a round.
const TUTORIAL: [(f32, &str); 5] = [
    (0.0, "March in place to walk!"),
    (7.0, "Turn your body to steer"),
    (14.0, "Punch an old grey block to knock it down!"),
    (21.0, "Kick the old walls - and the lamp posts!"),
    (28.0, "Both arms up, then down - SLAM!"),
];

struct MechCity {
    state: State,
    clock: f32,
    round: u32,
    city: City,
    world: Option<World>,
    mechs: Vec<Mech>,
    slots: Vec<usize>,
    readers: [Reader; MAX_PILOTS],
    rigs: [Rig; MAX_PILOTS],
    poses: [UpperPose; MAX_PILOTS],
    pilots: [Autopilot; MAX_PILOTS],
    quality: Governor,
    cam: Camera3,
    cam_yaw: f32,
    cam_init: bool,
    /// Split screen (two pilots, the core able to): each pilot's own chase
    /// camera behind their own mech, the first seat (Red) on the left;
    /// their headings; the divider and each half's HUD (the prompt, the
    /// praise), made when it splits and gone when it doesn't.
    split: bool,
    split_cams: [Camera3; 2],
    split_yaw: [f32; 2],
    split_init: bool,
    /// Whether the two pilots are far enough apart to split, and the
    /// divider (sliding with it).
    split_view: SplitView,
    divider: Option<Node>,
    /// The end screens' crossing (street_view), picked once a round.
    end_spot: Option<Vec2>,
    /// Each camera this frame: its eye and the chests it must see (for the
    /// see-through fade of buildings in its way).
    views: Vec<(Vec3, Vec<Vec3>)>,
    /// Which of the old works a pilot has reached, and when (play secs).
    arrived: Vec<(usize, f32)>,
    split_nodes: Vec<Node>,
    split_prompts: Option<([Node; 2], String)>,
    split_praise: Option<([Node; 2], f32)>,
    /// Frame time (s, eased) for the stats line, split or not.
    frame_ms: f32,
    shake: f32,
    play_secs: f32,
    /// The round's length (secs=<n> to shorten it for testing).
    round_secs: f32,
    stats: bool,
    /// `watch=silo|mill`: a fixed camera on one of the old works (where
    /// it stands, where it looks), for desktop renders.
    watch: Option<(Vec3, Vec3)>,
    stats_clock: f32,
    events: Vec<Event>,
    cues: Vec<Cue>,
    /// Sound cool-downs: thud, impact, crumble, chime.
    gaps: [f32; 4],
    praise_cool: f32,
    /// The block whose knock-down was just cheered (its new building's
    /// cheer may follow), and for how long it waits.
    pair: Option<(usize, f32)>,
    /// Where each cheer list is up to.
    cheer_turn: [usize; 2],
    /// The old works whose first "Together!" has shown this round.
    together_shown: Vec<usize>,
    /// Each mech's rim flash after a landed punch (1 -> 0).
    flash: [f32; MAX_PILOTS],
    // 2D
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    announcer: Announcer,
    hud_count: Option<(Node, (u32, u32))>,
    hud_prompt: Option<(Node, String)>,
    hud_clock: Option<(Node, u32)>,
    /// The Play Card: the title, the ready check, the core's count-in and
    /// end band, and the back choice.
    card: PlayCard,
    _music: Option<Music>,
}

impl MechCity {
    fn label(
        &mut self,
        ctx: &mut Ctx,
        text: &str,
        size: f32,
        color: Color,
        outline: f32,
        pos: Vec2,
    ) -> Node {
        let n = ctx.spawn_text(text, size, color, outline, None, Tf::at_v(pos, z::HUD));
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
        self.unsplit_hud(ctx);
        self.split = false;
        self.bobs.clear();
        self.announcer.clear(ctx);
        self.hud_count = None;
        self.hud_prompt = None;
        self.hud_clock = None;
        self.state = next;
        self.clock = 0.0;
        match next {
            State::NoEngine => self.enter_no_engine(ctx),
            State::Title => self.enter_title(ctx),
            State::Play => self.enter_play(ctx),
            State::Makeover => self.enter_makeover(ctx),
            State::Results => self.enter_results(ctx),
        }
        if next != State::Play {
            // Every other screen has the one camera.
            self.split_view = SplitView::default();
            if let Some(d) = self.divider.take() {
                ctx.despawn(d);
            }
        }
    }

    // ---- screens ------------------------------------------------------

    fn enter_no_engine(&mut self, ctx: &mut Ctx) {
        ctx.seats(op::SEATS_HIDDEN);
        self.bob(ctx, "MECH CITY", 130.0, gold(), Vec2::new(0.0, 200.0), 0.0);
        self.label(
            ctx,
            "This game needs the newest DadTainment.",
            50.0,
            cream(),
            5.0,
            Vec2::new(0.0, 20.0),
        );
        self.label(
            ctx,
            "Please update the app, then come back and play!",
            40.0,
            Color::srgb(0.85, 0.95, 1.0),
            4.0,
            Vec2::new(0.0, -50.0),
        );
    }

    /// The mechs at the crossing behind the Play Card (it draws the title
    /// and the goal line, and runs the seats and the ready check).
    fn enter_title(&mut self, ctx: &mut Ctx) {
        self.new_round(ctx);
    }

    fn enter_play(&mut self, ctx: &mut Ctx) {
        // A fresh round. Everyone just raised a hand facing the TV: their
        // neutral facing.
        self.new_round(ctx);
        for &s in &self.slots {
            if let Some(b) = ctx.player(s) {
                self.readers[s].calibrate(&b);
            }
        }
        if let Some(skip) = ctx.arg("skip").and_then(|v| v.parse::<f32>().ok()) {
            self.play_secs = skip;
        }
        let half = ctx.field() * 0.5;
        // The counts: a small detail in the corner, shown once above zero.
        let c = self.label(
            ctx,
            "",
            36.0,
            cream(),
            4.0,
            Vec2::new(-half.x + 330.0, half.y - 60.0),
        );
        self.hud_count = Some((c, (u32::MAX, 0)));
        let p = self.label(
            ctx,
            "",
            56.0,
            Color::WHITE,
            6.0,
            Vec2::new(0.0, half.y - 140.0),
        );
        self.hud_prompt = Some((p, String::new()));
        let k = self.label(
            ctx,
            "",
            40.0,
            cream(),
            4.0,
            Vec2::new(half.x - 140.0, half.y - 60.0),
        );
        self.hud_clock = Some((k, u32::MAX));
        ctx.sound("core:go", 0.5);
    }

    fn enter_makeover(&mut self, ctx: &mut Ctx) {
        let mut ev = std::mem::take(&mut self.events);
        self.city.makeover(&mut ev);
        self.events = ev;
        // In order: the last old blocks come down, then the new city rises
        // (the second line when the first new floors go up).
        self.announcer.say(
            ctx,
            "Down come the last old blocks!",
            gold(),
            84.0,
            300.0,
            3.0,
        );
        ctx.sound("core:fanfare", 0.5);
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        // (The seats open again with the card's end band.)
        ctx.sound("core:cheer", 0.45);
        let built = self.city.rebuilt;
        self.bob(
            ctx,
            "A brand new city!",
            96.0,
            gold(),
            Vec2::new(0.0, 390.0),
            0.0,
        );
        // The cheer leads; the family's shared counts are a small, muted
        // detail under it (a count of zero is left out).
        let line = counts_line(self.city.cleared, built, true);
        if !line.is_empty() {
            let together = if self.mechs.len() > 1 {
                " together"
            } else {
                ""
            };
            self.label(
                ctx,
                &format!("{line}{together}"),
                32.0,
                muted(),
                3.0,
                Vec2::new(0.0, 300.0),
            );
        }
        // Each pilot's own title, named for the move they used most: about
        // that pilot alone, with no counts, so nothing to compare.
        let titles: Vec<(usize, &str)> = self
            .mechs
            .iter()
            .map(|m| (m.slot, pilot_title(m.punches, m.kicks, m.slams)))
            .collect();
        let n = titles.len() as f32;
        for (i, (slot, title)) in titles.into_iter().enumerate() {
            let x = (i as f32 - (n - 1.0) * 0.5) * 520.0;
            self.label(
                ctx,
                &format!("{}: {title}", player_name(slot)),
                44.0,
                player_light(slot),
                5.0,
                Vec2::new(x, 215.0),
            );
        }
        // (After a moment the card's end band goes up: KEEP PLAYING / GO
        // BACK, the core's.)
    }

    // ---- the round ------------------------------------------------------

    /// Who plays: everyone seated (at most two), a lone pilot in the middle.
    fn seated(ctx: &Ctx) -> Vec<usize> {
        let mut s: Vec<usize> = ctx
            .players()
            .map(|b| b.slot)
            .filter(|&s| s < MAX_PILOTS)
            .collect();
        s.sort_unstable();
        if s.is_empty() {
            s.push(0);
        }
        s
    }

    /// Someone sat down or left (the core seats them at once and says so
    /// with players_changed): the title starts afresh; mid-round, the
    /// newcomer's mech walks in beside the other one, a leaver's goes.
    fn reseat(&mut self, ctx: &mut Ctx) {
        let now = Self::seated(ctx);
        if now == self.slots {
            return;
        }
        if self.state == State::Title {
            self.new_round(ctx);
            return;
        }
        self.mechs.retain(|m| now.contains(&m.slot));
        for &s in &now {
            if self.mechs.iter().any(|m| m.slot == s) {
                continue;
            }
            let (pos, yaw) = self.mechs.first().map_or((Vec2::new(0.0, 70.0), 0.0), |m| {
                (City::clamp(m.pos + m.right() * 12.0), m.yaw)
            });
            self.mechs.push(Mech::new(s, pos, yaw));
            self.readers[s] = Reader::default();
            self.rigs[s].reset();
            self.pilots[s] = Autopilot::default();
            if let Some(b) = ctx.player(s) {
                self.readers[s].calibrate(&b);
            }
        }
        self.mechs.sort_by_key(|m| m.slot);
        self.slots = now;
        self.city.pilots = self.slots.len();
        if let Some(w) = self.world.as_ref() {
            for (i, nodes) in w.mech_nodes.iter().enumerate() {
                let on = self.slots.contains(&i);
                for &nd in nodes {
                    ctx.set_visible(nd, on);
                }
            }
        }
    }

    fn new_round(&mut self, ctx: &mut Ctx) {
        self.slots = Self::seated(ctx);
        let n = self.slots.len();
        self.city = City::new(self.round + 1, n);
        // The crossing south of the middle, facing north up the avenue.
        self.mechs = self
            .slots
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                Mech::new(
                    s,
                    Vec2::new((i as f32 - (n as f32 - 1.0) * 0.5) * 12.0, 70.0),
                    0.0,
                )
            })
            .collect();
        self.readers = Default::default();
        for r in &mut self.rigs {
            r.reset();
        }
        self.pilots = Default::default();
        self.events.clear();
        self.together_shown.clear();
        self.end_spot = None;
        self.arrived.clear();
        self.pair = None;
        self.cam_init = false;
        self.play_secs = 0.0;
        if let Some(w) = self.world.as_mut() {
            w.reset(ctx);
            w.show_mechs(ctx, 2);
            for (i, nodes) in w.mech_nodes.iter().enumerate() {
                let on = self.slots.contains(&i);
                for &nd in nodes {
                    ctx.set_visible(nd, on);
                }
            }
        }
        // The pilots ride on their mechs' shoulders (the engine's sculpted
        // avatar, mirroring them).
        ctx.avatar3d(
            None,
            &Avatar3d {
                style: op::AV3_PLAIN,
                view: op::AV3_BEHIND,
                alpha: 1.0,
                rim: 1.0,
                outline: 0.03,
                flags: op::AV3F_BLOCKY,
                ..Avatar3d::default()
            },
        );
    }

    /// This frame's intents, from the poses or the autopilot.
    fn intents(&mut self, ctx: &mut Ctx, old_works_only: bool) -> Vec<Intent> {
        let dt = ctx.dt();
        let auto = ctx.autoplay();
        let mut out = Vec::with_capacity(self.mechs.len());
        let group = self.mechs.iter().map(|m| m.pos).sum::<Vec2>() / self.mechs.len().max(1) as f32;
        for i in 0..self.mechs.len() {
            let slot = self.mechs[i].slot;
            let body = ctx.player(slot);
            if let Some(b) = &body {
                self.readers[slot].update(b, dt);
            }
            self.poses[slot] = self.rigs[slot].update(body.as_ref(), dt);
            if ctx.arg("apart") == Some("1") {
                // (Desktop test: the two bots go for different old works.)
                self.pilots[slot].prefer = Some(if slot == 0 {
                    city::Works::Silo
                } else {
                    city::Works::Mill
                });
            }
            out.push(if auto {
                self.pilots[slot].intent(&self.mechs[i], &self.city, group, old_works_only, dt)
            } else {
                self.readers[slot].intent()
            });
        }
        out
    }

    fn step_round(&mut self, ctx: &mut Ctx, playing: bool) {
        let dt = ctx.dt();
        let old_works = self.play_secs > self.play_len() - OLD_WORKS_SECS;
        let intents = self.intents(ctx, old_works);
        let mut events = std::mem::take(&mut self.events);
        let mut cues = std::mem::take(&mut self.cues);
        if playing {
            for i in 0..self.mechs.len() {
                let other = (self.mechs.len() > 1).then(|| self.mechs[1 - i].pos);
                let it = intents[i];
                self.mechs[i].step(&it, dt, &mut self.city, other, &mut events, &mut cues);
            }
        }
        self.city.occupied = self.mechs.iter().map(|m| m.pos).collect();
        self.city.step(dt, &mut events);
        for g in &mut self.gaps {
            *g -= dt;
        }
        self.praise_cool -= dt;
        if let Some((_, wait)) = self.pair.as_mut() {
            *wait -= dt;
            if *wait <= 0.0 {
                self.pair = None;
            }
        }
        for e in &events {
            self.on_event(ctx, e);
        }
        for c in &cues {
            self.on_cue(ctx, c);
        }
        events.clear();
        cues.clear();
        self.events = events;
        self.cues = cues;
    }

    fn sound(&mut self, ctx: &mut Ctx, which: usize, gap: f32, asset: &str, vol: f32) {
        if self.gaps[which] <= 0.0 {
            self.gaps[which] = gap;
            ctx.sound(asset, vol);
        }
    }

    /// The next cheer from a list (in turn, so never the same twice running).
    fn cheer(&mut self, list: usize) -> &'static str {
        let lines = if list == 0 { &KNOCKED } else { &RISEN };
        let line = lines[self.cheer_turn[list] % lines.len()];
        self.cheer_turn[list] += 1;
        line
    }

    /// A cheer, if it's been a while since the last (returns whether it
    /// showed).
    fn praise(&mut self, ctx: &mut Ctx, line: &str, color: Color) -> bool {
        if self.praise_cool > 0.0 {
            return false;
        }
        self.praise_cool = PRAISE_EVERY;
        self.show_praise(ctx, line, color);
        true
    }

    /// The divider is sliding (in or out): no words in the middle of the
    /// screen, where it passes.
    fn sliding(&self) -> bool {
        let s = self.split_view.share();
        s > 0.0005 && !self.split
    }

    fn show_praise(&mut self, ctx: &mut Ctx, line: &str, color: Color) {
        if self.sliding() {
            return;
        }
        if self.split {
            // Split: the same cheer centred in each half.
            if let Some((old, _)) = self.split_praise.take() {
                for n in old {
                    ctx.despawn(n);
                }
            }
            let q = ctx.field().x * 0.25;
            let nodes = [-q, q]
                .map(|x| ctx.spawn_text(line, 56.0, color, 6.0, None, Tf::at(x, 170.0, z::HUD)));
            self.split_praise = Some((nodes, 1.4));
        } else {
            self.announcer.say(ctx, line, color, 64.0, 170.0, 1.4);
        }
    }

    fn on_event(&mut self, ctx: &mut Ctx, e: &Event) {
        if let Some(w) = self.world.as_mut() {
            let t = self.quality.tier();
            self.shake = (self.shake + w.event(e, &self.city, t)).min(1.0);
        }
        match *e {
            Event::Hit { slot, .. } => {
                self.sound(ctx, 1, IMPACT_GAP, "impact.wav", 0.5);
                self.flash[slot.min(1)] = 1.0;
            }
            Event::Sturdy { .. } => self.sound(ctx, 1, IMPACT_GAP, "bonk.wav", 0.35),
            Event::Together { b, .. } => {
                // The sound carries every paired hit; the word shows the first
                // time on each of the old works, then only as any cheer does.
                self.sound(ctx, 3, 0.8, "together.wav", 0.5);
                if !self.together_shown.contains(&b) {
                    self.together_shown.push(b);
                    self.praise_cool = 0.0;
                }
                self.praise(ctx, "Together!", gold());
            }
            Event::CollapseStart { b } => {
                // (The mill or its silo starts to go with a low rumble, not a rush
                // of air.)
                if self.city.buildings[b].old_works().is_some() {
                    ctx.sound("crumble.wav", 0.45);
                } else {
                    ctx.sound("whoosh.wav", 0.45);
                }
            }
            Event::FloorFell { b, floor } => {
                let works = self.city.buildings[b].old_works();
                match (works, floor) {
                    // The old works' beats: a silo stage sliding home is a
                    // deep thud as well; the last (the silo sunk away, the
                    // chimney landed) a heavy crash and rumble: thuds and
                    // crumbles layered (no boom, nothing like a blast).
                    (Some(_), 0) => {
                        ctx.sound("thud.wav", 0.6);
                        ctx.sound("crumble.wav", 0.6);
                        self.sound(ctx, 2, CRUMBLE_GAP, "crumble.wav", 0.4);
                    }
                    (Some(crate::city::Works::Silo), 1) => {
                        // The whole silo starts down into its footing.
                        ctx.sound("thud.wav", 0.55);
                        ctx.sound("crumble.wav", 0.45);
                    }
                    (Some(crate::city::Works::Silo), _) => {
                        ctx.sound("thud.wav", 0.5);
                        self.sound(ctx, 2, CRUMBLE_GAP, "crumble.wav", 0.35);
                    }
                    _ => self.sound(ctx, 2, CRUMBLE_GAP, "crumble.wav", 0.55),
                }
                // Knocked all the way down: cheer that, now.
                // (The mill or its silo finishing in the first seconds of the
                // grand rebuild still gets its own cheer.)
                if floor == 0
                    && (self.state == State::Play
                        || (self.state == State::Makeover && works.is_some()))
                {
                    let line = match works {
                        Some(crate::city::Works::Silo) => Some("Down goes the grain silo!"),
                        Some(crate::city::Works::Mill) => Some("Down goes the old mill!"),
                        None => None,
                    };
                    let shown = match line {
                        // The set piece's moments always get their cheer.
                        Some(line) => {
                            self.praise_cool = 0.0;
                            self.praise(ctx, line, gold())
                        }
                        None => {
                            let line = self.cheer(0);
                            let shown = self.praise(ctx, line, cream());
                            if !shown {
                                self.cheer_turn[0] -= 1;
                            }
                            shown
                        }
                    };
                    if shown {
                        self.pair = Some((b, PAIR_WAIT));
                    }
                }
            }
            Event::Rebuilt { b } => {
                self.sound(ctx, 3, CHIME_GAP, "chime.wav", 0.4);
                if self.state == State::Play {
                    // Its new building is up: cheer that (the pair's second
                    // half may come within the usual gap; a longer one
                    // follows it).
                    let paired = self.pair.is_some_and(|(p, _)| p == b);
                    if paired || self.praise_cool <= 0.0 {
                        let line = self.cheer(1);
                        self.show_praise(ctx, line, Color::srgb(0.65, 0.95, 1.0));
                        self.praise_cool = if paired { PAIR_GAP } else { PRAISE_EVERY };
                        self.pair = None;
                    }
                }
            }
            _ => {}
        }
    }

    fn on_cue(&mut self, ctx: &mut Ctx, c: &Cue) {
        match *c {
            Cue::Stomp { at, weight, .. } => {
                self.sound(ctx, 0, THUD_GAP, "thud.wav", 0.18 + 0.2 * weight);
                self.shake = (self.shake + 0.06 * weight).min(1.0);
                if let Some(w) = self.world.as_mut() {
                    w.stomp(at, weight);
                }
            }
            Cue::Slam { at, .. } => {
                ctx.sound("slam.wav", 0.6);
                self.shake = (self.shake + 0.6).min(1.0);
                if let Some(w) = self.world.as_mut() {
                    w.slam(at);
                }
            }
            Cue::Whiff { .. } => ctx.sound("swing.wav", 0.25),
            Cue::Kick { at, hit, .. } => {
                if !hit {
                    ctx.sound("swing.wav", 0.3);
                }
                self.shake = (self.shake + 0.12).min(1.0);
                if let Some(w) = self.world.as_mut() {
                    w.stomp(at, 1.0);
                }
            }
        }
    }

    fn play_len(&self) -> f32 {
        self.round_secs
    }

    // ---- drawing ----------------------------------------------------------

    /// The mechs and their pilots on the shoulders.
    fn draw(&mut self, ctx: &mut Ctx) {
        let Some(w) = self.world.as_ref() else { return };
        for m in &self.mechs {
            let pose = world::mech_pose(m, &self.poses[m.slot]);
            for (k, tf) in pose.iter().enumerate() {
                ctx.set_transform3d(w.mech_nodes[m.slot][k], *tf);
            }
            let (pos, rot) = world::pilot_spot(m, &pose);
            ctx.avatar3d_place(m.slot, pos, rot, 1.4, 0.0);
        }
        // A landed punch flashes the mech's rim in its colour, easing back.
        let dt = ctx.dt();
        for s in 0..MAX_PILOTS {
            if self.flash[s] > 0.0 {
                self.flash[s] = (self.flash[s] - dt * 3.0).max(0.0);
                w.rim(ctx, s, self.flash[s] * 1.5);
            }
        }
        // The way to the next old block, for a pilot with none near.
        let ways: Vec<(usize, Option<(Vec2, Vec2)>)> = (0..MAX_PILOTS)
            .map(|s| {
                (
                    s,
                    self.mechs
                        .iter()
                        .find(|m| m.slot == s)
                        .and_then(|m| self.way(m).map(|d| (m.pos, d))),
                )
            })
            .collect();
        if let Some(w) = self.world.as_mut() {
            for (s, way) in ways {
                w.pointer(ctx, s, way, dt);
            }
        }
    }

    /// Where mech `m` should head when nothing to knock down is near it
    /// (a direction), during play: the nearest old block, or in the set
    /// piece the nearest of the old works still standing.
    fn way(&self, m: &Mech) -> Option<Vec2> {
        if self.state != State::Play {
            return None;
        }
        let finale = self.play_secs > self.play_len() - OLD_WORKS_SECS;
        let targets = self
            .city
            .buildings
            .iter()
            .filter(|b| b.breakable() && (!finale || b.old_works().is_some()));
        let near = if finale { 22.0 } else { 30.0 };
        let (d, b) = targets
            .map(|b| (b.distance(m.pos), b))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        (d > near).then(|| b.pos - m.pos)
    }

    /// The shared camera: behind and above the pilots, turning with them
    /// slowly, pulling back to keep both in view; a heavy crane, shaken
    /// a little by stomps, a lot by slams and collapses.
    fn chase(&mut self, dt: f32) -> Camera3 {
        let n = self.mechs.len().max(1) as f32;
        let focus2 = self.mechs.iter().map(|m| m.pos).sum::<Vec2>() / n;
        let spread = self
            .mechs
            .iter()
            .map(|m| m.pos.distance(focus2))
            .fold(0.0, f32::max);
        // Their mean heading (a circular mean).
        let (s, c) = self
            .mechs
            .iter()
            .fold((0.0, 0.0), |(s, c), m| (s + m.yaw.sin(), c + m.yaw.cos()));
        let mut heading = s.atan2(c);
        // How much they agree (1: same way; 0: opposite ways): the camera
        // only turns as far as they agree, so it never swings between them.
        let mut agree = (s * s + c * c).sqrt() / n;
        // Two mechs apart: look across the line between them (side by side
        // on screen), from the side the camera is already on.
        if self.mechs.len() == 2 && spread > 8.0 {
            let d = self.mechs[1].pos - self.mechs[0].pos;
            let cur = Vec2::new(self.cam_yaw.sin(), -self.cam_yaw.cos());
            let mut perp = Vec2::new(-d.y, d.x).normalize_or_zero();
            if perp.dot(cur) < 0.0 {
                perp = -perp;
            }
            let k = ((spread - 8.0) / 10.0).clamp(0.0, 1.0);
            let own = Vec2::new(heading.sin(), -heading.cos()) * agree;
            let blend = own.lerp(perp, k);
            if blend.length() > 0.05 {
                heading = blend.x.atan2(-blend.y);
                agree = agree.max(k);
            }
        }
        if !self.cam_init {
            self.cam_yaw = heading;
        }
        let mut err = heading - self.cam_yaw;
        while err > std::f32::consts::PI {
            err -= std::f32::consts::TAU;
        }
        while err < -std::f32::consts::PI {
            err += std::f32::consts::TAU;
        }
        self.cam_yaw += err * (1.0 - (-dt / 1.1).exp()) * agree * agree;
        let fwd = Vec3::new(self.cam_yaw.sin(), 0.0, -self.cam_yaw.cos());
        let focus = Vec3::new(focus2.x, 0.0, focus2.y);
        let back = 30.0 + spread * 0.8;
        // The crane keeps its height: a building in its way turns
        // see-through (world::in_the_way) rather than the camera climbing
        // over it, where its roof would fill the picture.
        let want = focus - fwd * back + Vec3::Y * (21.0 + spread * 0.65);
        let look = focus + fwd * 22.0 + Vec3::Y * 7.0;
        self.ease_camera(want, look, 56.0 + (spread * 0.5).min(12.0), dt)
    }

    fn place_camera(&mut self, ctx: &mut Ctx, want: Vec3, look: Vec3, fov: f32, dt: f32) {
        let cam = self.ease_camera(want, look, fov, dt);
        self.views = vec![(cam.pos, self.chests())];
        ctx.camera3d(&cam);
    }

    /// The mechs' chests (what a camera must keep in view).
    fn chests(&self) -> Vec<Vec3> {
        self.mechs
            .iter()
            .map(|m| Vec3::new(m.pos.x, 10.0, m.pos.y))
            .collect()
    }

    /// The shared camera eased toward `want` looking at `look`, as a heavy
    /// crane; returns it shaken (the shake itself eases off here, once a
    /// frame).
    fn ease_camera(&mut self, want: Vec3, look: Vec3, fov: f32, dt: f32) -> Camera3 {
        let k = 1.0 - (-dt * 2.4).exp();
        if !self.cam_init {
            self.cam_init = true;
            self.cam.pos = want;
            self.cam.rot = look_rotation(look - want, Vec3::Y);
            self.cam.fov_y_deg = fov;
        }
        self.cam.pos = self.cam.pos.lerp(want, k);
        let target = look_rotation(look - self.cam.pos, Vec3::Y);
        self.cam.rot = self.cam.rot.slerp(target, k.max(0.15));
        self.cam.fov_y_deg = ema(self.cam.fov_y_deg, fov, dt, 0.6);
        self.cam.far = 1600.0;
        self.cam.near = 0.5;
        // (It draws both pilots' way-pointers.)
        self.cam.layers = 1 | world::POINTER_LAYER | world::POINTER_LAYER << 1;
        // Shake: trauma squared, a few smooth wobbles (visual stability:
        // never a jitter while nothing is happening).
        self.shake = (self.shake - dt * 1.4).max(0.0);
        shaken(self.cam, self.shake, self.clock)
    }

    /// The play cameras. One pilot, or two side by side: the one shared
    /// camera, full screen. Two pilots who walk apart: the screen splits,
    /// each with their own chase camera (the first seat on the left), the
    /// divider sliding in from the right edge while each half eases from the
    /// shared view to its own; walking back together merges it again the
    /// same way. Hysteresis (split past SPLIT_AT, merge within MERGE_AT, and
    /// only SPLIT_HOLD s after the last change) keeps it from flickering.
    fn cameras(&mut self, ctx: &mut Ctx, dt: f32) {
        if let Some((pos, look)) = self.watch {
            // watch=silo|mill (desktop renders): a fixed camera on one of
            // the old works, to see it come down whole.
            self.place_camera(ctx, pos, look, 50.0, dt);
            return;
        }
        let two = self.mechs.len() == 2 && ctx.split3d_available();
        let gap = if two {
            self.mechs[0].pos.distance(self.mechs[1].pos)
        } else {
            0.0
        };
        let want = self.split_view.decide(two, gap, dt);
        let step = dt / SPLIT_SECS;
        if self.split_view.k == 0.0 && want {
            // The divider starts to slide in: a cheer in the middle goes now.
            self.announcer.clear(ctx);
        }
        self.split_view.k = if want {
            (self.split_view.k + step).min(1.0)
        } else {
            (self.split_view.k - step).max(0.0)
        };
        let shared = self.chase(dt);
        if !two {
            self.split_init = false;
            self.split_view.k = 0.0;
        }
        let share = self.split_view.share();
        // The HUD follows the divider: the halves' prompts and cheers only
        // once it has settled in the middle (they sit at the halves'
        // centres); one line again as soon as it starts back out.
        let split = share > 0.49;
        if split != self.split {
            self.split = split;
            if split {
                self.split_hud(ctx);
            } else {
                self.unsplit_hud(ctx);
                if let Some((n, shown)) = self.hud_prompt.as_mut() {
                    ctx.set_text(*n, "");
                    shown.clear();
                }
            }
        }
        if two {
            // Each pilot's own camera runs all along (warm when it's needed).
            let own = self.split_chase(dt);
            if share > 0.0005 {
                let e = share * 2.0;
                let mix = |o: &Camera3| Camera3 {
                    pos: shared.pos.lerp(o.pos, e),
                    rot: shared.rot.slerp(o.rot, e),
                    fov_y_deg: shared.fov_y_deg + (o.fov_y_deg - shared.fov_y_deg) * e,
                    ..*o
                };
                let w0 = 1.0 - share;
                let cams = [mix(&own[0]), mix(&own[1])];
                ctx.camera3d_view(0, &cams[0], [0.0, 0.0, w0, 1.0]);
                ctx.camera3d_view(1, &cams[1], [w0, 0.0, share, 1.0]);
                let chests = self.chests();
                self.views = (0..2).map(|i| (cams[i].pos, vec![chests[i]])).collect();
                // The divider rides the edge between the views.
                let field = ctx.field();
                let d = *self.divider.get_or_insert_with(|| {
                    let mut s = Shape::new();
                    s.rounded_rect(
                        Vec2::ZERO,
                        Vec2::new(16.0, field.y + 40.0),
                        0.0,
                        Color::srgb(0.06, 0.07, 0.1),
                        Color::srgb(0.06, 0.07, 0.1),
                    );
                    s.rounded_rect(
                        Vec2::ZERO,
                        Vec2::new(4.0, field.y + 40.0),
                        0.0,
                        Color::srgb(1.0, 0.8, 0.35),
                        Color::srgb(0.9, 0.62, 0.2),
                    );
                    let mesh = ctx.mesh(&s, false);
                    ctx.spawn_mesh(mesh, None, Tf::at(field.x * 0.5, 0.0, z::HUD - 2.0))
                });
                ctx.set_transform(d, Tf::at((w0 - 0.5) * field.x, 0.0, z::HUD - 2.0));
                return;
            }
        }
        if let Some(d) = self.divider.take() {
            ctx.despawn(d);
        }
        self.views = vec![(shared.pos, self.chests())];
        ctx.camera3d(&shared);
    }

    /// Each half's prompt line, centred in its half (the divider is the
    /// cameras' own).
    fn split_hud(&mut self, ctx: &mut Ctx) {
        self.unsplit_hud(ctx);
        let field = ctx.field();
        if self.state == State::Play {
            let q = field.x * 0.25;
            let y = field.y * 0.5 - 140.0;
            // (Spawned with their words: a text set in its node's first
            // frame doesn't take.)
            let text = self.prompt(ctx);
            let nodes = [-q, q].map(|x| {
                ctx.spawn_text(&text, 44.0, Color::WHITE, 6.0, None, Tf::at(x, y, z::HUD))
            });
            self.split_nodes.extend(nodes);
            self.split_prompts = Some((nodes, text));
            // The shared prompt line hides while each half has its own.
            if let Some((n, shown)) = self.hud_prompt.as_mut() {
                ctx.set_text(*n, "");
                shown.clear();
            }
        }
    }

    fn unsplit_hud(&mut self, ctx: &mut Ctx) {
        for n in self.split_nodes.drain(..) {
            ctx.despawn(n);
        }
        self.split_prompts = None;
        if let Some((nodes, _)) = self.split_praise.take() {
            for n in nodes {
                ctx.despawn(n);
            }
        }
    }

    /// Split screen: each pilot's own chase camera behind their own mech
    /// (the first seat on the left), turning with it slowly, a heavy crane
    /// like the shared one. In the old works' half-minute a pilot near one
    /// still standing has it framed too, so both halves show what they
    /// punch together.
    fn split_chase(&mut self, dt: f32) -> [Camera3; 2] {
        let old_works_on =
            self.state == State::Play && self.play_secs > self.play_len() - OLD_WORKS_SECS;
        let mut cams = [Camera3::default(); 2];
        for i in 0..2 {
            let m = &self.mechs[i];
            if !self.split_init {
                self.split_yaw[i] = m.yaw;
            }
            let mut err = m.yaw - self.split_yaw[i];
            while err > std::f32::consts::PI {
                err -= std::f32::consts::TAU;
            }
            while err < -std::f32::consts::PI {
                err += std::f32::consts::TAU;
            }
            self.split_yaw[i] += err * (1.0 - (-dt / 0.9).exp());
            let yaw = self.split_yaw[i];
            let fwd = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
            let focus = Vec3::new(m.pos.x, 0.0, m.pos.y);
            let mut want = focus - fwd * 26.0 + Vec3::Y * 18.0;
            // A building (or the other pilot's 16 m mech) hiding the mech
            // further off: the crane rises over it (near ones dissolve).
            let other = self.mechs[1 - i].pos;
            let rose = rise_clear(
                &mut want,
                &[Vec3::new(m.pos.x, 10.0, m.pos.y)],
                Some((other, m.pos)),
            );
            let mut look = focus + fwd * (18.0 * (1.0 - rose / 36.0)) + Vec3::Y * 7.0;
            // The old works: the nearest one still standing is framed too
            // (aimed low: the silo and the mill are both lower than the
            // old blocks they replaced).
            if old_works_on {
                let near = self
                    .city
                    .old_works()
                    .filter(|(_, b)| b.stage == Stage::Standing)
                    .map(|(_, b)| b.pos)
                    .min_by(|a, b| a.distance(m.pos).total_cmp(&b.distance(m.pos)));
                if let Some(t) = near {
                    let d = t.distance(m.pos);
                    let k = (1.0 - (d - 20.0) / 40.0).clamp(0.0, 1.0);
                    look = look.lerp(Vec3::new(t.x, 7.0, t.y), 0.55 * k);
                    want += Vec3::Y * 6.0 * k;
                }
            }
            let k = 1.0 - (-dt * 2.4).exp();
            let c = &mut self.split_cams[i];
            if !self.split_init {
                c.pos = want;
                c.rot = look_rotation(look - want, Vec3::Y);
            }
            c.pos = c.pos.lerp(want, k);
            c.rot = c
                .rot
                .slerp(look_rotation(look - c.pos, Vec3::Y), k.max(0.15));
            c.fov_y_deg = 62.0;
            c.layers = 1 | world::POINTER_LAYER << i;
            c.far = 1600.0;
            c.near = 0.5;
            // The same smooth shake as the shared camera.
            cams[i] = shaken(*c, self.shake, self.clock);
        }
        self.split_init = true;
        cams
    }

    fn frame3d(&mut self, ctx: &mut Ctx) {
        let focus = {
            let n = self.mechs.len().max(1) as f32;
            let f = self.mechs.iter().map(|m| m.pos).sum::<Vec2>() / n;
            Vec3::new(f.x, 0.0, f.y)
        };
        let tier = *self.quality.tier();
        let Some(w) = self.world.as_mut() else { return };
        w.update(ctx, &self.city, &self.cam, focus, &tier, &self.views);
        if self.stats {
            self.stats_clock += ctx.dt();
            self.frame_ms = ema(self.frame_ms, ctx.dt() * 1000.0, ctx.dt(), 1.0);
            if self.stats_clock > 2.0 {
                self.stats_clock = 0.0;
                ctx.log(&format!(
                    "mech-city: {} view{}, frame {:.1} ms, tier {}, ~{}k triangles, ~{} draws, debris {}/{}, dust {}/{}, frame load {:.2}, cleared {} rebuilt {}",
                    if self.split { 2 } else { 1 },
                    if self.split { "s (split)" } else { "" },
                    self.frame_ms,
                    tier.name,
                    w.tris / 1000,
                    w.draws,
                    w.debris.live.len(),
                    tier.debris,
                    w.dust.live.len(),
                    tier.dust,
                    ctx.frame_load(),
                    self.city.cleared,
                    self.city.rebuilt
                ));
                let at: Vec<String> = self
                    .mechs
                    .iter()
                    .map(|m| {
                        format!(
                            "{} ({:.0}, {:.0}) yaw {:.1}",
                            player_name(m.slot),
                            m.pos.x,
                            m.pos.y,
                            m.yaw
                        )
                    })
                    .collect();
                ctx.log(&format!(
                    "mech-city: {} camera ({:.0}, {:.0}, {:.0})",
                    at.join(", "),
                    self.cam.pos.x,
                    self.cam.pos.y,
                    self.cam.pos.z
                ));
            }
        }
    }

    fn hud(&mut self, ctx: &mut Ctx) {
        let counts = (self.city.cleared, self.city.rebuilt);
        if let Some((n, shown)) = self.hud_count.as_mut() {
            if *shown != counts {
                ctx.set_text(*n, &counts_line(counts.0, counts.1, false));
                *shown = counts;
            }
        }
        let left = (self.play_len() - self.play_secs).max(0.0).ceil() as u32;
        if let Some((n, shown)) = self.hud_clock.as_mut() {
            if *shown != left {
                ctx.set_text(*n, &format!("{}:{:02}", left / 60, left % 60));
                *shown = left;
            }
        }
        // (No prompt while the divider slides through the middle.)
        let prompt = if self.sliding() {
            String::new()
        } else {
            self.prompt(ctx)
        };
        if let Some((nodes, shown)) = self.split_prompts.as_mut() {
            // Split: the prompt in each half.
            if *shown != prompt {
                for n in *nodes {
                    ctx.set_text(n, &prompt);
                }
                *shown = prompt;
            }
        } else if let Some((n, shown)) = self.hud_prompt.as_mut() {
            if *shown != prompt {
                ctx.set_text(*n, &prompt);
                *shown = prompt;
            }
        }
        if let Some((nodes, life)) = self.split_praise.as_mut() {
            *life -= ctx.dt();
            if *life <= 0.0 {
                for n in *nodes {
                    ctx.despawn(n);
                }
                self.split_praise = None;
            }
        }
    }

    fn prompt(&self, ctx: &Ctx) -> String {
        let t = self.play_secs;
        if t > self.play_len() - OLD_WORKS_SECS {
            // (Still there while coming down: "down" only once it is.)
            // Named by what's still standing: the mill, its silo, or both.
            let up = |w| {
                self.city
                    .old_works()
                    .any(|(_, b)| b.floors > 0 && b.old_works() == Some(w))
            };
            let what = match (up(city::Works::Mill), up(city::Works::Silo)) {
                (true, true) => "the mill and silo",
                (true, false) => "the old mill",
                (false, true) => "the grain silo",
                (false, false) => {
                    // (With only seconds left, no new task: just the cheer.)
                    return if t > self.play_len() - 5.0 {
                        String::new()
                    } else {
                        "Mill and silo down! Find more old blocks!".into()
                    };
                }
            };
            return if self.mechs.len() > 1 {
                format!("Knock down {what} - together!")
            } else {
                format!("Knock down {what}!")
            };
        }
        if !ctx.autoplay()
            && t > 4.0
            && self.slots.iter().all(|&s| !self.readers[s].moving)
            && self.readers.iter().all(|r| r.turn.abs() < 0.1)
        {
            return "March in place to walk!".into();
        }
        if let Some((_, line)) = TUTORIAL.iter().rev().find(|(at, _)| t >= *at) {
            if t < 36.0 {
                return (*line).into();
            }
        }
        let near = self.mechs.iter().any(|m| {
            self.city
                .buildings
                .iter()
                .any(|b| b.breakable() && b.distance(m.pos) < 30.0)
        });
        if !near {
            "Find an old grey block to knock down!".into()
        } else {
            String::new()
        }
    }

    fn make_world(&mut self, ctx: &mut Ctx) {
        let w = World::new(ctx, &self.city, self.quality.tier());
        self.world = Some(w);
    }

    // ---- per state ----------------------------------------------------

    fn title(&mut self, ctx: &mut Ctx) {
        // The pilots warm up in their mechs (mirroring works already).
        self.step_round(ctx, false);
        self.draw(ctx);
        // A slow orbit round them.
        let t = self.clock;
        let focus = Vec3::new(0.0, 9.0, 70.0);
        let pos = focus
            + Vec3::new(
                (t * 0.12).sin() * 34.0,
                8.0 + (t * 0.2).sin() * 2.0,
                32.0 * (t * 0.12).cos().abs() + 6.0,
            );
        self.place_camera(ctx, pos, focus - Vec3::new(0.0, 1.0, 10.0), 52.0, ctx.dt());
        // (The card starts the round: its ready check, then the core's
        // count-in.)
    }

    fn play(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.play_secs += dt;
        self.step_round(ctx, true);
        self.draw(ctx);
        self.cameras(ctx, dt);
        self.hud(ctx);
        // Slam and push wind-ups want both arms up: the pause pose waits.
        // The core's pause pose (hands on the head) is only held off while a
        // slam is coming down; raised arms alone never block it.
        ctx.pause_gesture(mech::pause_allowed(&self.mechs));
        // The old works give way at the next hit once a pilot has been at
        // each one still standing for a few seconds (its damage stages show
        // meanwhile), or in the set piece's last seconds anyway: whoever
        // reached them sees them come down.
        let finale = self.play_secs > self.play_len() - OLD_WORKS_SECS;
        for (i, b) in self.city.old_works() {
            if finale
                && b.floors > 0
                && !self.arrived.iter().any(|&(j, _)| j == i)
                && self
                    .mechs
                    .iter()
                    .any(|m| b.distance(m.pos) < ARRIVED_WITHIN)
            {
                self.arrived.push((i, self.play_secs));
            }
        }
        let standing: Vec<usize> = self
            .city
            .old_works()
            .filter(|(_, b)| b.floors > 0)
            .map(|(i, _)| i)
            .collect();
        let waited = !standing.is_empty()
            && standing.iter().all(|i| {
                self.arrived
                    .iter()
                    .any(|&(j, t)| j == *i && self.play_secs - t > GIVE_WAY_AFTER)
            });
        self.city.give_way = finale && (waited || self.play_secs > self.play_len() - GIVE_WAY_SECS);
        let old_works_down = self.city.old_works().next().is_none();
        if self.play_secs >= self.play_len() || (old_works_down && self.city.left_to_clear() == 0) {
            ctx.pause_gesture(true);
            self.go(ctx, State::Makeover);
        }
        // Split screen draws the city twice: Medium at most meanwhile.
        let split_cap = self.split && self.quality.split();
        if self
            .quality
            .frame(dt, ctx.frame_load(), ctx.thermal_level())
            || split_cap
        {
            let t = *self.quality.tier();
            if let Some(w) = self.world.as_mut() {
                w.apply_tier(ctx, &t);
            }
            if self.stats {
                ctx.log(&format!("mech-city: quality -> {}", t.name));
            }
        }
    }

    /// The end screens' camera: high over a street crossing 35–80 m from
    /// the pilots (`focus`), picked once on the side the camera is already
    /// on, drifting a few metres along its street; and where it looks.
    fn street_view(&mut self, focus: Vec2) -> (Vec3, Vec3) {
        let cam = Vec2::new(self.cam.pos.x, self.cam.pos.z);
        let spot = *self.end_spot.get_or_insert_with(|| {
            let toward = (cam - focus).normalize_or(Vec2::Y);
            let mut best = (f32::MIN, Vec2::new(city::street(2), city::street(3)));
            for i in 0..=city::BLOCKS {
                for j in 0..=city::BLOCKS {
                    let c = Vec2::new(city::street(i), city::street(j));
                    let d = c.distance(focus);
                    if !(35.0..=80.0).contains(&d) {
                        continue;
                    }
                    let score =
                        (c - focus).normalize_or_zero().dot(toward) - (d - 55.0).abs() / 60.0;
                    if score > best.0 {
                        best = (score, c);
                    }
                }
            }
            best.1
        });
        // Drift along whichever street points more toward the pilots.
        let d = focus - spot;
        let along = if d.x.abs() > d.y.abs() {
            Vec2::new(d.x.signum(), 0.0)
        } else {
            Vec2::new(0.0, d.y.signum())
        };
        let p = spot + along * (6.0 * (self.clock * 0.12).sin());
        (Vec3::new(p.x, 44.0, p.y), Vec3::new(focus.x, 6.0, focus.y))
    }

    fn makeover(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        self.step_round(ctx, false);
        self.draw(ctx);
        // The crane rises over the district to show the made-over city.
        let k = (self.clock / MAKEOVER_SECS).min(1.0);
        let n = self.mechs.len().max(1) as f32;
        let f = self.mechs.iter().map(|m| m.pos).sum::<Vec2>() / n;
        let focus = Vec3::new(f.x, 0.0, f.y);
        let fwd = Vec3::new(self.cam_yaw.sin(), 0.0, -self.cam_yaw.cos());
        // From behind the pilots up to a crossing nearby, high over the
        // street (never right over a rooftop), looking at the new city.
        let (spot, look_at) = self.street_view(f);
        let e = k * k * (3.0 - 2.0 * k);
        let want = (focus - fwd * 30.0 + Vec3::Y * 21.0).lerp(spot, e);
        let look = (focus + fwd * 22.0 + Vec3::Y * 7.0).lerp(look_at, e);
        match self.watch {
            Some((pos, look)) => self.place_camera(ctx, pos, look, 50.0, dt),
            None => self.place_camera(ctx, want, look, 56.0 + 6.0 * k, dt),
        }
        // The old blocks are down and their lots cleared: the new city rises.
        if self.clock - dt < MAKEOVER_RISE && self.clock >= MAKEOVER_RISE {
            self.announcer
                .say(ctx, "Up goes the new city!", gold(), 96.0, 300.0, 3.4);
        }
        if self.clock > MAKEOVER_SECS {
            self.go(ctx, State::Results);
        }
    }

    fn results(&mut self, ctx: &mut Ctx) {
        self.step_round(ctx, false);
        self.draw(ctx);
        // Over the crossing the grand rebuild ended at, drifting slowly along
        // the street (so no rooftop ever passes under the camera).
        let n = self.mechs.len().max(1) as f32;
        let f = self.mechs.iter().map(|m| m.pos).sum::<Vec2>() / n;
        let (spot, look) = self.street_view(f);
        self.place_camera(ctx, spot, look, 58.0, ctx.dt());
        // A moment to celebrate, then the card's end band (the core's KEEP
        // PLAYING / GO BACK, with its quiet time-out home) over the new city.
        if self.clock - ctx.dt() < END_BAND_AFTER && self.clock >= END_BAND_AFTER {
            self.card.round_over(ctx);
        }
    }
}

impl Game for MechCity {
    fn new(ctx: &mut Ctx) -> Self {
        ctx.ambient(0.0);
        let pinned = ctx.arg("quality").and_then(|q| q.parse().ok());
        let mut game = MechCity {
            state: State::Title,
            clock: 0.0,
            round: 0,
            city: City::new(1, 1),
            world: None,
            mechs: vec![Mech::new(0, Vec2::new(0.0, 70.0), 0.0)],
            slots: vec![0],
            readers: Default::default(),
            rigs: Default::default(),
            poses: Default::default(),
            pilots: Default::default(),
            quality: Governor::new(ctx.phone(), pinned),
            cam: Camera3::default(),
            cam_yaw: 0.0,
            cam_init: false,
            split: false,
            split_cams: [Camera3::default(); 2],
            split_yaw: [0.0; 2],
            split_init: false,
            split_view: SplitView::default(),
            divider: None,
            end_spot: None,
            views: Vec::new(),
            arrived: Vec::new(),
            split_nodes: Vec::new(),
            split_prompts: None,
            split_praise: None,
            frame_ms: 0.0,
            shake: 0.0,
            play_secs: 0.0,
            round_secs: ctx
                .arg("secs")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(ROUND_SECS)
                .max(OLD_WORKS_SECS + 5.0),
            stats: ctx.arg("stats") == Some("1"),
            watch: match ctx.arg("watch") {
                Some("silo") => {
                    let c = Vec3::new(city::block_centre(1), 0.0, city::block_centre(1));
                    Some((
                        c + Vec3::new(-35.0, 20.0, 6.0),
                        c + Vec3::new(0.0, 8.0, 0.0),
                    ))
                }
                Some("mill") => {
                    let c = Vec3::new(city::block_centre(2), 0.0, city::block_centre(2));
                    Some((
                        c + Vec3::new(8.0, 18.0, 58.0),
                        c + Vec3::new(-2.0, 7.0, 0.0),
                    ))
                }
                _ => None,
            },
            stats_clock: 0.0,
            events: Vec::new(),
            cues: Vec::new(),
            gaps: [0.0; 4],
            praise_cool: 0.0,
            pair: None,
            cheer_turn: [0; 2],
            together_shown: Vec::new(),
            flash: [0.0; MAX_PILOTS],
            screen: Vec::new(),
            bobs: Vec::new(),
            announcer: Announcer::default(),
            hud_count: None,
            hud_prompt: None,
            hud_clock: None,
            card: play_card(),
            _music: None,
        };
        if !ctx.has_3d() {
            game.go(ctx, State::NoEngine);
            return game;
        }
        ctx.seat_limit(MAX_PILOTS);
        game._music = Some(ctx.music("music.wav", 0.28, true));
        game.make_world(ctx);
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
        // The Play Card: the start (after the core's count-in), KEEP
        // PLAYING (the mechs at the crossing again while the core counts
        // in, the results put away), and back to the card (the back choice,
        // GO BACK's time-out).
        // (The round's HUD is spawned on the start's frame and first set on
        // the next: a text set in its node's first frame doesn't take.)
        let mut fresh = false;
        match self.card.update(ctx) {
            Some(CardEvent::Start) => {
                self.go(ctx, State::Play);
                fresh = true;
            }
            Some(CardEvent::Replaying | CardEvent::ToCard) => {
                if self.state == State::Results {
                    self.round += 1;
                }
                if self.state != State::Title {
                    self.go(ctx, State::Title);
                }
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
            State::Play if fresh => {
                self.draw(ctx);
                self.cameras(ctx, ctx.dt());
            }
            State::Play => self.play(ctx),
            State::Makeover => self.makeover(ctx),
            State::Results => self.results(ctx),
            State::NoEngine => {}
        }
        self.frame3d(ctx);
    }
}

export_game!(MechCity);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_counts_say_what_was_done_in_order() {
        assert_eq!(counts_line(3, 2, false), "3 knocked down, 2 built new");
        assert_eq!(
            counts_line(48, 47, true),
            "48 old blocks knocked down, 47 new buildings up"
        );
        assert_eq!(
            counts_line(1, 1, true),
            "1 old block knocked down, 1 new building up"
        );
        assert_eq!(counts_line(1, 0, false), "1 knocked down");
        assert_eq!(counts_line(0, 0, true), "");
    }

    #[test]
    fn each_pilot_is_titled_for_their_own_most_used_move() {
        assert_eq!(pilot_title(12, 3, 1), "Super Puncher");
        assert_eq!(pilot_title(2, 9, 4), "Super Kicker");
        assert_eq!(pilot_title(1, 0, 5), "Super Slammer");
        // No one move used most (a tie, or no moves): Mech Pilot.
        assert_eq!(pilot_title(4, 4, 1), "Mech Pilot");
        assert_eq!(pilot_title(0, 0, 0), "Mech Pilot");
        // A title is a name only: no counts, and no comparing words.
        for t in [
            "Super Puncher",
            "Super Kicker",
            "Super Slammer",
            "Mech Pilot",
        ] {
            assert!(!t.chars().any(|c| c.is_ascii_digit()));
            assert!(!t.to_lowercase().contains("best") && !t.to_lowercase().contains("most"));
        }
    }

    #[test]
    fn the_split_follows_the_gap_with_hysteresis() {
        let mut v = SplitView::default();
        let dt = 1.0 / 30.0;
        let run = |v: &mut SplitView, two: bool, gap: f32, secs: f32| {
            let mut changes = 0;
            let mut last = v.want;
            for _ in 0..(secs / dt) as usize {
                let w = v.decide(two, gap, dt);
                if w != last {
                    changes += 1;
                    last = w;
                }
            }
            changes
        };
        // Side by side, or one pilot: one camera.
        assert_eq!(run(&mut v, true, 12.0, 5.0), 0);
        assert!(!v.want);
        assert_eq!(run(&mut v, false, 80.0, 5.0), 0);
        // Apart: it splits, once.
        assert_eq!(run(&mut v, true, SPLIT_AT + 5.0, 5.0), 1);
        assert!(v.want);
        // Hovering between the thresholds changes nothing.
        assert_eq!(run(&mut v, true, (SPLIT_AT + MERGE_AT) * 0.5, 10.0), 0);
        // Back together: one merge, and only after the hold.
        let mut w = v;
        w.held = 0.0;
        assert!(
            w.decide(true, MERGE_AT - 5.0, dt),
            "not straight after a change"
        );
        assert_eq!(run(&mut v, true, MERGE_AT - 5.0, 5.0), 1);
        assert!(!v.want);
        // Flickering distance across both thresholds every half second:
        // at most one change per hold.
        let mut changes = 0;
        for i in 0..20 {
            changes += run(
                &mut v,
                true,
                if i % 2 == 0 {
                    SPLIT_AT + 5.0
                } else {
                    MERGE_AT - 5.0
                },
                0.5,
            );
        }
        assert!(
            changes as f32 <= 10.0 / SPLIT_HOLD + 1.0,
            "{changes} changes in 10 s"
        );
        // The divider's share eases from none to half.
        let mut s = SplitView::default();
        assert_eq!(s.share(), 0.0);
        s.k = 1.0;
        assert!((s.share() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_play_card_has_no_steps_just_the_ready_check() {
        use dadtainment_sdk::playcard::{Phase, Rail};
        use dadtainment_sdk::protocol::READY_HANDS;
        let mut card = play_card();
        let rail = card.rail();
        // Nothing to choose: no steps, so no carousel, no level, no
        // grown-ups' chip; a raised hand starts the round.
        assert!(rail.steps.is_empty());
        assert!(rail.live_steps().is_empty());
        assert_eq!(rail.phase(), Phase::Ready);
        assert_eq!(rail.ready_mode(), READY_HANDS);
        assert!(rail.chips().is_empty());
        assert_eq!(card.setting_value("lights"), None);
        // A second visit (express) is the same ready check.
        let mut rail = Rail::new(Vec::new());
        rail.begin(true);
        assert_eq!(rail.phase(), Phase::Ready);
        assert_eq!(rail.ready_mode(), READY_HANDS);
        // No difficulty step: suggesting a level changes nothing.
        card.suggest("level", "wild");
        assert_eq!(card.answer("level"), None);
    }

    #[test]
    fn the_goal_line_is_short_enough_to_clear_the_title() {
        assert!(GOAL.chars().count() <= 40);
        // One goal line for one pilot or two: it never says "together".
        assert!(!GOAL.to_lowercase().contains("together"));
    }

    #[test]
    fn each_cheer_names_its_own_moment() {
        // Knock-down cheers say the knocking down (not what comes after);
        // the new building's cheers say what rose. All different, so going
        // round in turn never repeats one.
        for l in KNOCKED {
            assert!(l.to_lowercase().contains("down"), "{l}");
            assert!(!l.to_lowercase().contains("new"), "{l}");
        }
        for l in RISEN {
            assert!(
                l.to_lowercase().contains("new") && !l.to_lowercase().contains("down"),
                "{l}"
            );
        }
        let all: Vec<&str> = KNOCKED.iter().chain(RISEN.iter()).copied().collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| b != a));
        }
    }
}
