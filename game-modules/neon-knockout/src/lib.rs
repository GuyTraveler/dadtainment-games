//! Beat Dojo (package id neon-knockout): be the band in a concert. Pick a
//! song, pick your instrument by touching it, and play the pads round your
//! body while the song builds, drops and ends in a big finish
//! (docs/NEON-KNOCKOUT.md).
//!
//! - **Songs** (music.rs): funk, dance and a marching band, each a full
//!   production in stems. The core always plays; the players' hits power
//!   the band up, so the band layer joins, then the hook, then the crowd
//!   goes wild. Builds rise into drops, the band calls and the players
//!   answer, the finale is the biggest, and it all ends on a final hit.
//! - **Instruments:** each player's six instruments float round their own
//!   body as big cards. Rest a hand on one to hear it over the groove, keep
//!   it there to pick it: everyone at once, each in their own half. Late
//!   joiners pick theirs while the song plays on.
//! - **Pads:** round ones to punch, square ones by the knees to knee or
//!   kick. Every pad plays a chord tone in your instrument, snapped to the
//!   beat, so every hit lands in time and in key.
//! - **Two modes:** Showtime (pads light to the song, call
//!   and response, big hits on the drops) and Free Jam (strike anything,
//!   any time; the card opens on it first, the gentlest).
//! - **The show** (show.rs, stage.rs): light beams, pyro, sparks, confetti
//!   and a crowd that bobs, jumps and cheers.
//!
//! Positive only: no scores, no misses, no comparisons. A pad nobody
//! strikes just fades; a streak's cheer is never taken back on screen.
//!
//! Setup is the SDK's Play Card (docs/SETUP.md in dadtainment): the
//! mode (Free Jam or Showtime, side by side), the song (a carousel of
//! three), then each player's own instrument (per player, held with their
//! own body; the hold is their ready). The core counts in, the round plays
//! (~2 min), the results cheer, then the core's end band (KEEP PLAYING /
//! GO BACK). A late joiner mid-song still picks their instrument from the
//! cards round their own body while the song plays on.
//! Start options (DAD_GAME_ARGS): mode=show|free and song=funk|dance|parade
//! (the card's first answers), you=1 (YOU mode), short=<secs> (end rounds
//! early), quality=0|1|2, from=<bar> (start the song's clock at that bar:
//! for screenshots, the sound doesn't follow), pyro=1 (the pyro on every
//! beat, for screenshots).

mod atlas;
mod follow;
mod fx;
mod music;
mod quality;
mod shaders;
mod show;
mod stage;
mod strike;
mod ui;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::ui::{
    CardEvent, Opt, PLAYER_COLORS, PlayCard, Step, gold, muted, player_light, player_name,
};
use dadtainment_sdk::{Color, Ctx, Game, Music, Node, Shape, Tf, Vec2, export_game};
use follow::{Cue, Echo, Role};
use fx::{Cards, Pads, Ripples};
use music::{Chart, Joined, Kind, Mixer, Power, SONGS, Sample, VOICES};
use quality::Governor;
use show::Show;
use stage::{Stage, amber, beat_pulse, teal};
use strike::{CARD_RADIUS, CARD_SPOTS, Edges, Limb, Pad, PickEvent, Picker, Tracker};
use ui::cream;

const Z_HUD: f32 = 60.0;
const Z_OVERLAY: f32 = 70.0;
/// Showtime: a pad counts struck from this long before its beat to this
/// long after.
const EARLY: f32 = 0.3;
const LATE: f32 = 0.35;
/// Showtime: pads charge up over this many beats before theirs.
const CHARGE_BEATS: f32 = 2.0;
/// Players stand this far apart on the stage (m): wide enough that each
/// player's pads and cards stay in their own half (tested). With the round's
/// camera 4.8 m back, each of a pair stands near the middle of their half of
/// the screen (at 2.3 m apart and 5.6 m back they stood well inside them,
/// crowding the middle).
const LANE: f32 = 3.0;
/// A 3D torso's length (m), as the pads are scaled: a small child to a
/// tall grown-up.
const MIN_TORSO: f32 = 0.3;
const MAX_TORSO: f32 = 0.65;
/// The song's stems: the core always full, the band and hook as powered.
const CORE_VOLUME: f32 = 0.85;
const LAYER_VOLUME: f32 = 0.85;
const LOOP_VOLUME: f32 = 0.6;
const NOTE_VOLUME: f32 = 0.95;
/// The results cheer this long before the core's end band comes up.
const CHEER_SECS: f32 = 2.5;
/// One or two players (the house rule: at most two). Alone, centred with the
/// whole screen; a pair, Red on the left and Blue on the right, each in
/// the middle of their own half.
pub const PLAYERS: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    /// Pads light to the song.
    Show,
    /// Strike anything, any time.
    Free,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Show => "SHOWTIME",
            Mode::Free => "FREE JAM",
        }
    }

    /// The card's option id.
    fn id(self) -> &'static str {
        match self {
            Mode::Show => "show",
            Mode::Free => "free",
        }
    }

    fn from_id(id: Option<&str>) -> Mode {
        if id == Some("free") {
            Mode::Free
        } else {
            Mode::Show
        }
    }

    /// The card's first answer: the `mode=` start option, else Free Jam
    /// (the gentlest: SETUP.md, a first visit opens on the gentlest).
    fn first(arg: Option<&str>) -> Mode {
        if arg == Some("show") {
            Mode::Show
        } else {
            Mode::Free
        }
    }
}

/// The instrument cards' words: plain words a child tells apart (the
/// voices' own names stay for the round and the cheer).
fn card_label(id: &str) -> &'static str {
    match id {
        "drums" => "DRUMS",
        "marimba" => "MARIMBA",
        "trumpet" => "TRUMPET",
        "bass" => "BIG BASS",
        "lead" => "SYNTH",
        "laser" => "LASER ZAP",
        _ => "MUSIC",
    }
}

/// The Play Card: the mode (two side by side; it plays the role of a
/// level: Free Jam the gentle one, Showtime the lively one), the song
/// (a carousel of three), then each player's own instrument (per player,
/// six; the hold is that player's ready). It opens on `mode` and `song`.
fn play_card(mode: Mode, song: usize) -> PlayCard {
    let modes = Step::group("mode", "How do we play?")
        .option(Opt::new(Mode::Free.id(), Mode::Free.name()).blurb("play your way"))
        .option(Opt::new(Mode::Show.id(), Mode::Show.name()).blurb("follow the lights"))
        .default_id(mode.id());
    let mut songs = Step::group("song", "Which song?");
    for s in &SONGS {
        songs = songs.option(Opt::new(s.id, s.name).blurb(s.style));
    }
    let mut voices = Step::per_player("voice", "Which instrument?");
    for v in &VOICES {
        voices = voices.option(Opt::new(v.id, card_label(v.id)));
    }
    PlayCard::new("Be the band: play the pads round you to the music!")
        .title(&[("BEAT", amber()), ("DOJO", teal())])
        .start_line("Be the band!", "Be the band together!")
        // (The players are their own neon figures; the cards test hands
        // against the body, not a ghost.)
        .ghosts(false)
        .step(modes)
        .step(songs.default_id(SONGS[song.min(SONGS.len() - 1)].id))
        .step(voices.default_id(VOICES[0].id))
}

/// How late camera poses show the body; the simulator has none.
fn pose_lag(ctx: &Ctx) -> f32 {
    if ctx.camera() { 0.11 } else { 0.03 }
}

fn srgb(c: [f32; 3]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}

/// The lights' colour for a moment of the song.
fn section_color(song: usize, chart: &Chart, t: f32) -> Color {
    let s = &SONGS[song];
    let (a, b) = (srgb(s.colors[0]), srgb(s.colors[1]));
    let bar = chart.bar_at(t);
    let beat = (t.max(0.0) / chart.beat()) as usize;
    match bar.kind {
        Kind::Intro => amber(),
        Kind::Verse => dadtainment_sdk::mix(a, teal(), 0.3),
        Kind::Call => Color::srgb(0.7, 0.45, 1.0),
        Kind::Build => dadtainment_sdk::mix(
            a,
            Color::WHITE,
            (bar.index as f32 + 1.0) / bar.len as f32 * 0.6,
        ),
        Kind::Drop => {
            if bar.index % 2 == 0 {
                a
            } else {
                b
            }
        }
        Kind::Break => Color::srgb(0.3, 0.4, 1.0),
        Kind::Finale => [
            Color::srgb(1.0, 0.35, 0.6),
            Color::srgb(1.0, 0.8, 0.25),
            Color::srgb(0.3, 0.9, 1.0),
            Color::srgb(0.7, 0.45, 1.0),
        ][beat % 4],
        Kind::End => gold(),
    }
}

// ---- players --------------------------------------------------------------

/// One seat's player: their limbs, their instrument, what they played.
struct Seat {
    tracker: Tracker,
    edges: Edges,
    lane: f32,
    voice: usize,
    /// They've picked their instrument (this visit to the Instruments
    /// screen, or since joining mid-song).
    picked: bool,
    picked_at: Option<f32>,
    picker: Picker,
    notes: u32,
    /// Hits in a row (Showtime) or without a long pause (Free Jam): only
    /// ever cheered, never shown going down.
    streak: u32,
    last_hit: f32,
}

/// Where a seat's body is in 3D: the shoulders' middle and the torso's
/// length (m), from the engine's avatar, else its lane.
fn body3d(ctx: &Ctx, slot: usize, lane: f32) -> (Vec3, f32) {
    let l = ctx.avatar_joint(slot, op::JOINT_LEFT_SHOULDER);
    let r = ctx.avatar_joint(slot, op::JOINT_RIGHT_SHOULDER);
    let hips = ctx.avatar_joint(slot, op::JOINT_HIPS);
    match (l, r) {
        (Some(l), Some(r)) => {
            let c = (l + r) * 0.5;
            (
                c,
                hips.map_or(0.5, |h| h.distance(c))
                    .clamp(MIN_TORSO, MAX_TORSO),
            )
        }
        _ => (Vec3::new(lane, 1.45, 0.0), 0.5),
    }
}

/// A note's height for the equaliser (0 low .. 1 high).
fn pitch_of(s: Sample) -> f32 {
    if VOICES[s.voice as usize].drums() {
        s.note as f32 / 5.0
    } else {
        (s.note as f32 - 36.0) / 50.0
    }
}

/// A streak's cheer (in the player's colour over their head).
fn cheer_for(streak: u32) -> Option<&'static str> {
    Some(match streak {
        4 => "Nice!",
        8 => "Groovy!",
        16 => "On fire!",
        24 => "Superstar!",
        n if n >= 32 && n % 16 == 0 => "Unstoppable!",
        _ => return None,
    })
}

// ---- screens --------------------------------------------------------------

/// A pad lit in Showtime, for everyone playing: who struck it, and the
/// autoplay bots' targets.
struct Lit {
    cue: Cue,
    struck: [bool; PLAYERS],
    shown: [bool; PLAYERS],
    bots: Vec<Node>,
}

/// Per seat, while choosing: the cards' names and a line over their half.
#[derive(Clone, Copy)]
struct PickLabels {
    names: [Node; 6],
    head: Node,
}

struct Round {
    mode: Mode,
    song: usize,
    chart: Chart,
    cues: Vec<Cue>,
    echoes: Vec<Echo>,
    next: usize,
    next_echo: usize,
    lit: Vec<Lit>,
    /// The stems: core, band, hook (and the layers' volumes last sent).
    stems: [Option<Music>; 3],
    sent: [f32; 2],
    start: f32,
    /// The song clock starts here (from=<bar>, screenshots).
    offset: f32,
    started: bool,
    notes: u32,
    power: Power,
    hud: Vec<Node>,
    bar: Node,
    count: Node,
    banner: Node,
    banner_at: f32,
    /// The band's layers, lit as they join: beat, band, hook, crowd.
    meter: [Node; 4],
    meter_on: [bool; 4],
    tags: [Node; PLAYERS],
    callouts: [(Node, f32); PLAYERS],
    picking: [PickLabels; PLAYERS],
    last_bar: Option<usize>,
    finished: bool,
}

enum Screen {
    /// An engine without the 3D tier: a polite note, nothing else.
    NoEngine,
    None,
    /// The Play Card is up (or the core's count-in for KEEP PLAYING): the
    /// stage idles on the chosen song's groove behind it.
    Card,
    Playing(Box<Round>),
    /// The cheer; then (once) the core's end band.
    Results {
        nodes: Vec<Node>,
        since: f32,
        ended: bool,
    },
}

/// How the last round went (for the results).
#[derive(Clone, Default)]
struct Last {
    notes: u32,
    present: [bool; PLAYERS],
    voice: [usize; PLAYERS],
    played: [u32; PLAYERS],
}

struct BeatDojo {
    screen: Screen,
    mode: Mode,
    song: usize,
    you: bool,
    /// The chosen song's chart (the lobby loop and previews follow it).
    chart: Chart,
    stage: Option<Stage>,
    show: Option<Show>,
    pads: Option<Pads>,
    ripples: Option<Ripples>,
    mixer: Mixer,
    seats: Vec<Seat>,
    cam: Camera3,
    /// The camera eases between framings (choosing is closer).
    cam_at: Option<(Vec3, Vec3)>,
    /// Setup: the mode, the song, each player's instrument.
    card: PlayCard,
    last: Option<Last>,
    rounds: u32,
    short: Option<f32>,
    from_bar: usize,
    /// The lobby's groove (a loop of the chosen song) behind the card: its
    /// track and which song.
    lobby: Option<(Music, usize)>,
    /// Players are held at their sections' middles.
    zones_on: bool,
    /// How many play, and the lanes last sent.
    count: usize,
    lanes_sent: Vec<(usize, f32)>,
    /// The simulator's bots' targets (autoplay): a hand per seat.
    bots: [Node; 2 * PLAYERS],
    bot_next: f32,
    bot_seed: u32,
    errors_logged: bool,
    /// The quality tier, stepped down if the phone falls behind or warms up.
    quality: Governor,
}

/// The notes due now go out, and lift the equaliser.
fn sound_notes(ctx: &mut Ctx, mixer: &mut Mixer, stage: Option<&mut Stage>, t: f32, dt: f32) {
    let mut out = [None; music::MAX_PER_STEP];
    for (i, f) in mixer.due(t, dt).iter().enumerate() {
        out[i] = Some(*f);
    }
    let mut stage = stage;
    for f in out.into_iter().flatten() {
        ctx.sound(&f.sample.asset(), (f.volume * NOTE_VOLUME).min(1.0));
        if let Some(s) = stage.as_deref_mut() {
            s.note(pitch_of(f.sample), f.volume);
        }
    }
}

fn spawn_pick_labels(ctx: &mut Ctx, slot: usize) -> PickLabels {
    let names = std::array::from_fn(|k| {
        ctx.spawn_text(
            VOICES[k].name,
            27.0,
            cream(),
            5.0,
            None,
            Tf::at(0.0, 2000.0, Z_HUD),
        )
    });
    let head = ctx.spawn_text(
        &format!("{}: touch an instrument!", player_name(slot)),
        40.0,
        player_light(slot),
        5.0,
        None,
        Tf::at(0.0, 2000.0, Z_HUD),
    );
    PickLabels { names, head }
}

fn despawn_pick_labels(ctx: &mut Ctx, l: PickLabels) {
    for n in l.names.into_iter().chain([l.head]) {
        ctx.despawn(n);
    }
}

impl BeatDojo {
    /// The players as the engine's sculpted avatars in the neon finish, or
    /// their cut-outs.
    fn show_players(&self, ctx: &mut Ctx) {
        if self.you {
            ctx.avatar3d_off(None);
            ctx.player_card(
                None,
                &Card {
                    mode: op::CARD_CUTOUT,
                    outline: 3.0,
                    shadow: 0.8,
                    rim: 1.0,
                    ..Card::default()
                },
            );
            // Lit by the stage: a warm key, an amber and teal fill.
            ctx.player_card_light(&CardLight {
                from_sun: false,
                key_dir: Vec3::new(0.15, 0.55, -1.0).normalize(),
                key: Color::srgb(1.0, 0.8, 0.62),
                sky: Color::srgb(0.6, 0.85, 0.85),
                ground: Color::srgb(0.45, 0.3, 0.22),
                wrap: 0.4,
            });
        } else {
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
                    view: op::AV3_FRONT,
                    alpha: 1.0,
                    rim: 1.0,
                    outline: 0.012,
                    variant: 255,
                    flags: op::AV3F_SHADOW | op::AV3F_CONTACT | op::AV3F_NEON,
                },
            );
        }
    }

    fn apply_quality(&mut self, ctx: &mut Ctx) {
        let t = self.quality.tier();
        if let Some(s) = self.stage.as_mut() {
            s.set_quality(ctx, t);
        }
        if let Some(s) = self.show.as_mut() {
            s.set_quality(t.beams, t.crowd);
        }
        ctx.log(&format!(
            "beat-dojo: quality {} (thermal level {})",
            t.name,
            ctx.thermal_level()
        ));
    }

    /// The lobby's groove on (the chosen song's loop; a new song swaps it)
    /// or off.
    fn lobby(&mut self, ctx: &mut Ctx, on: bool) {
        if let Some((m, song)) = self.lobby {
            if on && song == self.song {
                return;
            }
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
            self.lobby = None;
        }
        if on {
            let m = ctx.music(&SONGS[self.song].stem("loop"), LOOP_VOLUME, true);
            self.lobby = Some((m, self.song));
        }
    }

    /// The lobby loop's clock (s), for previews on its beat.
    fn lobby_time(&self, ctx: &Ctx) -> Option<f32> {
        self.lobby
            .and_then(|(m, _)| ctx.music_position(m))
            .map(|p| p.0)
    }

    fn set_song(&mut self, song: usize) {
        self.song = song.min(SONGS.len() - 1);
        self.chart = SONGS[self.song].chart();
    }

    /// The card's song (as answered, or turned to): its groove behind the
    /// card.
    fn on_song(&mut self, ctx: &mut Ctx) {
        if let Some(i) = self
            .card
            .answer("song")
            .and_then(|id| SONGS.iter().position(|s| s.id == id))
        {
            if i != self.song {
                self.set_song(i);
            }
        }
        self.lobby(ctx, true);
    }

    /// Each player's instrument as the card has it. A player who has just
    /// chosen a new one hears a flourish of it on the groove's beat.
    fn on_voices(&mut self, ctx: &mut Ctx, flourish: bool) {
        let clock = self.lobby_time(ctx).unwrap_or(ctx.time());
        let step = self.chart.beat() / 4.0;
        for slot in 0..PLAYERS {
            let Some(k) = self
                .card
                .seat_answer("voice", slot)
                .and_then(|id| VOICES.iter().position(|v| v.id == id))
            else {
                continue;
            };
            if k == self.seats[slot].voice {
                continue;
            }
            self.seats[slot].voice = k;
            if flourish && self.card.rail().picked(slot) {
                let c = self.chart.loop_chord(clock);
                for (j, pad) in [Pad::MidL, Pad::HighL, Pad::HighR].into_iter().enumerate() {
                    let s = Sample::on_chord(&self.chart, k, pad, c);
                    self.mixer.at(clock + 0.02 + j as f32 * step, step, s, 0.9);
                }
                ctx.log(&format!(
                    "beat-dojo: {} picked {}",
                    player_name(slot),
                    VOICES[k].name
                ));
            }
        }
    }

    /// Play: the card's answers (the mode, the song, each player's
    /// instrument), then the round.
    fn start_from_card(&mut self, ctx: &mut Ctx) -> Screen {
        self.mode = Mode::from_id(self.card.answer("mode"));
        self.on_song(ctx);
        self.on_voices(ctx, false);
        self.start_round(ctx)
    }

    fn start_round(&mut self, ctx: &mut Ctx) -> Screen {
        // The round's players are the seated ones (the card has the seats
        // in the round); a free seat can still be taken mid-round (they
        // pick their instrument, then play).
        self.lobby(ctx, false);
        self.mixer.clear();
        if let Some(p) = self.pads.as_mut() {
            p.rest();
        }
        for (slot, s) in self.seats.iter_mut().enumerate() {
            s.notes = 0;
            s.streak = 0;
            s.edges.reset();
            // Everyone seated has their instrument from the card (KEEP
            // PLAYING: the same one again).
            if ctx.player(slot).is_some() {
                s.picked = true;
            }
        }
        let song = &SONGS[self.song];
        let chart = song.chart();
        // The three stems start together, the layers silent until powered.
        let core = ctx.music(&song.stem("core"), CORE_VOLUME, false);
        let band = ctx.music(&song.stem("band"), 0.0, false);
        let hook = ctx.music(&song.stem("hook"), 0.0, false);
        let (cues, echoes) = follow::build(&chart);
        let cues = if self.mode == Mode::Show {
            cues
        } else {
            Vec::new()
        };
        // The HUD: the song and mode, progress, the band's layers, the
        // notes played together (small), each player's voice at their feet.
        let mut hud = vec![ctx.spawn_text(
            &format!("{}  -  {}", song.name, self.mode.name()),
            30.0,
            amber(),
            3.0,
            None,
            Tf::at(0.0, 500.0, Z_HUD),
        )];
        let mut line = Shape::new();
        line.rounded_rect(
            Vec2::ZERO,
            Vec2::new(900.0, 6.0),
            3.0,
            Color::srgba(1.0, 0.9, 0.8, 0.22),
            Color::srgba(1.0, 0.9, 0.8, 0.14),
        );
        let lm = ctx.mesh(&line, false);
        hud.push(ctx.spawn_mesh(lm, None, Tf::at(0.0, 470.0, Z_HUD)));
        let mut fill = Shape::new();
        fill.rounded_rect(
            Vec2::new(0.5, 0.0),
            Vec2::new(1.0, 6.0),
            0.0,
            amber(),
            teal(),
        );
        let fm = ctx.mesh(&fill, false);
        let bar = ctx.spawn_mesh(
            fm,
            None,
            Tf::at(-450.0, 470.0, Z_HUD + 0.1).scaled_xy(Vec2::new(0.0, 1.0)),
        );
        hud.push(bar);
        let meter: [Node; 4] = std::array::from_fn(|i| {
            let n = ctx.spawn_text(
                ["BEAT", "BAND", "HOOK", "CROWD"][i],
                26.0,
                cream().with_alpha(0.3),
                3.0,
                None,
                Tf::at(-225.0 + 150.0 * i as f32, 438.0, Z_HUD),
            );
            hud.push(n);
            n
        });
        let count = ctx.spawn_text(
            "",
            26.0,
            cream().with_alpha(0.7),
            3.0,
            None,
            Tf::at(-760.0, 500.0, Z_HUD),
        );
        hud.push(count);
        let banner = ctx.spawn_text(
            "",
            72.0,
            gold(),
            7.0,
            None,
            Tf::at(0.0, 2000.0, Z_HUD + 1.0),
        );
        hud.push(banner);
        let tags: [Node; PLAYERS] = std::array::from_fn(|slot| {
            let n = ctx.spawn_text(
                VOICES[self.seats[slot].voice].name,
                32.0,
                player_light(slot),
                4.0,
                None,
                Tf::at(0.0, 2000.0, Z_HUD),
            );
            hud.push(n);
            n
        });
        let callouts: [(Node, f32); PLAYERS] = std::array::from_fn(|slot| {
            let n = ctx.spawn_text(
                "",
                54.0,
                player_light(slot),
                6.0,
                None,
                Tf::at(0.0, 2000.0, Z_HUD + 0.5),
            );
            hud.push(n);
            (n, -100.0)
        });
        let picking = std::array::from_fn(|slot| spawn_pick_labels(ctx, slot));
        let offset = chart.bar_time(self.from_bar.min(chart.bars.len() - 1));
        ctx.log(&format!(
            "beat-dojo: {} round of {} ({} cues, {:.0} s)",
            self.mode.name(),
            song.name,
            cues.len(),
            chart.duration()
        ));
        let start = ctx.time() + 0.03;
        self.chart = chart.clone();
        Screen::Playing(Box::new(Round {
            mode: self.mode,
            song: self.song,
            chart,
            cues,
            echoes,
            next: 0,
            next_echo: 0,
            lit: Vec::new(),
            stems: [Some(core), Some(band), Some(hook)],
            sent: [0.0; 2],
            start,
            offset,
            started: false,
            notes: 0,
            power: Power::default(),
            hud,
            bar,
            count,
            banner,
            banner_at: -100.0,
            meter,
            meter_on: [false; 4],
            tags,
            callouts,
            picking,
            last_bar: None,
            finished: false,
        }))
    }

    fn results(&mut self, ctx: &mut Ctx) -> Screen {
        ctx.sound("fx_applause.ogg", 0.6);
        ctx.sound("core:fanfare", 0.3);
        let now = ctx.time();
        if let Some(s) = self.show.as_mut() {
            s.confetti(now);
        }
        // Celebrate what everyone made together; nothing here grades,
        // counts misses or compares players.
        let last = self.last.clone().unwrap_or_default();
        let mut nodes = Vec::new();
        let mut veil = Shape::new();
        veil.rounded_rect(
            Vec2::ZERO,
            Vec2::new(4000.0, 2400.0),
            0.0,
            Color::srgba(0.05, 0.03, 0.03, 0.5),
            Color::srgba(0.04, 0.02, 0.03, 0.65),
        );
        let vm = ctx.mesh(&veil, false);
        nodes.push(ctx.spawn_mesh(vm, None, Tf::at(0.0, 0.0, Z_OVERLAY - 1.0)));
        let headlines = [
            "What a show!",
            "Encore! Encore!",
            "The crowd loves you!",
            "Rock stars!",
        ];
        nodes.push(ctx.spawn_text(
            headlines[self.rounds as usize % headlines.len()],
            100.0,
            amber(),
            8.0,
            None,
            Tf::at(0.0, 400.0, Z_OVERLAY),
        ));
        // The count is a small, muted detail under the cheer (and never
        // "0 notes").
        let together = match last.notes {
            0 => format!("{} - ready for an encore!", SONGS[self.song].name),
            1 => format!("{} - 1 note played together", SONGS[self.song].name),
            n => format!("{} - {n} notes played together", SONGS[self.song].name),
        };
        nodes.push(ctx.spawn_text(
            &together,
            34.0,
            muted(),
            3.0,
            None,
            Tf::at(0.0, 310.0, Z_OVERLAY),
        ));
        // Each player: their colour, their instrument, a cheer for it.
        let present: Vec<usize> = (0..PLAYERS).filter(|&s| last.present[s]).collect();
        for (i, &slot) in present.iter().enumerate() {
            let x = (i as f32 - (present.len() as f32 - 1.0) * 0.5) * 520.0;
            let c = player_light(slot);
            let v = &VOICES[last.voice[slot]];
            let cheer = match v.id {
                "drums" => "What a groove!",
                "bass" => "Deep and funky!",
                "trumpet" => "Big brass sound!",
                "laser" => "Out of this world!",
                "lead" => "Total rock star!",
                _ => "Lovely melody!",
            };
            let mut glow = Shape::new();
            glow.glow(
                Vec2::ZERO,
                Vec2::new(230.0, 160.0),
                c.with_alpha(0.22),
                c.with_alpha(0.0),
            );
            let gm = ctx.mesh(&glow, false);
            nodes.push(ctx.spawn_mesh(gm, None, Tf::at(x, 60.0, Z_OVERLAY - 0.5)));
            // Told apart by colour, never by a number.
            nodes.push(ctx.spawn_text(
                player_name(slot),
                44.0,
                c,
                4.0,
                None,
                Tf::at(x, 150.0, Z_OVERLAY),
            ));
            nodes.push(ctx.spawn_text(v.name, 60.0, c, 5.0, None, Tf::at(x, 75.0, Z_OVERLAY)));
            nodes.push(ctx.spawn_text(cheer, 36.0, cream(), 4.0, None, Tf::at(x, 5.0, Z_OVERLAY)));
            ctx.log(&format!(
                "beat-dojo: {} played {} notes on {}",
                player_name(slot),
                last.played[slot],
                v.name
            ));
        }
        // (The end choice is the core's band, after the cheer.)
        Screen::Results {
            nodes,
            since: 0.0,
            ended: false,
        }
    }

    fn leave(&mut self, ctx: &mut Ctx) {
        match std::mem::replace(&mut self.screen, Screen::None) {
            Screen::NoEngine | Screen::None | Screen::Card => {}
            Screen::Playing(r) => {
                let r = *r;
                for m in r.stems.into_iter().flatten() {
                    ctx.music_control(m, op::MUSIC_STOP, 0.0);
                }
                for l in r.lit {
                    for b in l.bots {
                        ctx.despawn(b);
                    }
                }
                for n in r.hud {
                    ctx.despawn(n);
                }
                for l in r.picking {
                    despawn_pick_labels(ctx, l);
                }
            }
            Screen::Results { nodes, .. } => {
                for n in nodes {
                    ctx.despawn(n);
                }
            }
        }
        if let Some(p) = self.pads.as_mut() {
            p.rest();
            for slot in 0..PLAYERS {
                p.cards(slot, None);
            }
        }
        self.mixer.clear();
    }

    /// Every frame, in every screen: the camera framing everyone, their
    /// lanes (re-laid out the moment someone joins or leaves), their limbs
    /// and pads or cards.
    fn players(&mut self, ctx: &mut Ctx, t: f32, charge: f32) {
        if ctx.players_changed() || ctx.player_count() != self.count {
            self.count = ctx.player_count();
            self.lanes_sent.clear();
        }
        let present: Vec<usize> = (0..PLAYERS).filter(|&s| ctx.player(s).is_some()).collect();
        let n = present.len().max(1);
        // A lone player in the middle; a pair Red left and Blue right, the
        // same distance from the middle, at the same depth (as the core's
        // zones hold them).
        let lanes: Vec<(usize, f32)> = present
            .iter()
            .enumerate()
            .map(|(i, &slot)| (slot, (i as f32 - (n as f32 - 1.0) * 0.5) * LANE))
            .collect();
        if lanes != self.lanes_sent {
            let mut pools = [None; PLAYERS];
            for &(slot, x) in &lanes {
                ctx.avatar3d_place(slot, Vec3::new(x, 0.0, 0.0), Quat::IDENTITY, 1.0, 0.0);
                self.seats[slot].lane = x;
                pools[slot] = Some(x);
            }
            if let Some(s) = self.stage.as_mut() {
                s.pools(ctx, pools);
            }
            self.lanes_sent = lanes;
        }
        // Alone a little closer than a pair (the card and the round frame
        // the same: nothing moves as play starts). The camera eases.
        let (pos, target) = if n <= 1 {
            (Vec3::new(0.0, 1.5, 4.4), Vec3::new(0.0, 1.2, 0.0))
        } else {
            (Vec3::new(0.0, 1.6, 4.8), Vec3::new(0.0, 1.2, 0.0))
        };
        let dt = ctx.dt();
        let k = 1.0 - (-dt / 0.45).exp();
        let (p, tg) = match self.cam_at {
            Some((p, tg)) => (p.lerp(pos, k), tg.lerp(target, k)),
            None => (pos, target),
        };
        self.cam_at = Some((p, tg));
        self.cam = Camera3 {
            fov_y_deg: 42.0,
            ..Camera3::looking_at(p, tg)
        };
        ctx.camera3d(&self.cam);
        let now = ctx.time();
        let mut bodies = [None; PLAYERS];
        for slot in 0..PLAYERS {
            match ctx.player(slot) {
                Some(b) => {
                    self.seats[slot].tracker.update(&b, now, dt);
                    bodies[slot] = Some(body3d(ctx, slot, self.seats[slot].lane));
                }
                None => {
                    if self.seats[slot].tracker.frame.is_some() {
                        // Gone: whoever takes the seat next picks afresh.
                        let s = &mut self.seats[slot];
                        s.tracker = Tracker::default();
                        s.edges.reset();
                        s.picker.reset();
                        s.picked = false;
                        s.streak = 0;
                    }
                }
            }
        }
        // The pads (or cards) only in a round (the Play Card's own cards
        // are the choice before it).
        let playing = matches!(self.screen, Screen::Playing(_));
        if !playing {
            bodies = [None; PLAYERS];
        }
        if let Some(p) = self.pads.as_mut() {
            for slot in 0..PLAYERS {
                let s = &self.seats[slot];
                p.voice(slot, s.voice);
                // Cards round a late joiner in a round until they pick.
                let cards = (playing && !s.picked && ctx.player(slot).is_some()).then(|| Cards {
                    chosen: s.picked.then_some(s.voice),
                    picked_at: s.picked_at,
                    hold: s.picker.progress(),
                });
                p.cards(slot, cards);
            }
            p.update(ctx, bodies, t, now, charge, LATE, dt);
        }
        if let Some(r) = self.ripples.as_mut() {
            r.update(ctx, now);
        }
    }

    /// Where a seat's label goes on screen: at their feet, or by a point
    /// of their body's frame (torso lengths).
    fn over(&self, ctx: &Ctx, slot: usize, spot: Option<Vec2>) -> Option<Vec2> {
        let body = self.pads.as_ref()?.placement(slot)?;
        let p = match spot {
            Some(s) => Pads::world_at(body, s),
            None => Vec3::new(body.0.x, 0.0, body.0.z + 0.4),
        };
        // Feet labels stay above the core's seat spots.
        let low = if spot.is_none() { -330.0 } else { f32::MIN };
        self.cam
            .project(p, ctx.field())
            .map(|s| Vec2::new(s.x, s.y.clamp(low, 400.0)))
    }

    /// A late joiner choosing mid-song (every seat that hasn't picked):
    /// hands on cards preview them, a hold picks. `clock` is the song's
    /// time, and `chord` the chord playing at a time.
    fn choose(&mut self, ctx: &mut Ctx, clock: f32, beat: f32, chord: impl Fn(f32) -> usize) {
        let now = ctx.time();
        let dt = ctx.dt();
        let step = beat / 4.0;
        for slot in 0..PLAYERS {
            if ctx.player(slot).is_none() || self.seats[slot].picked {
                continue;
            }
            // Autoplay: the bot rests a hand on a card of its own.
            if ctx.autoplay() {
                let want = (slot * 3 + 2 + self.rounds as usize) % 6;
                let s = &self.seats[slot];
                if !s.picked {
                    if let Some(f) = s.tracker.frame {
                        let right = CARD_SPOTS[want].x > 0.0;
                        let node = self.bots[slot * 2 + right as usize];
                        ctx.set_transform(node, Tf::at_v(f.world(CARD_SPOTS[want]), 0.0));
                        ctx.bot_reach(node, right, now + 0.1);
                    }
                }
            }
            let mut card = self.seats[slot].tracker.card();
            // The desktop: Left/Right pick Red's previous / next.
            if slot == 0 && (ctx.key_left() || ctx.key_right()) {
                let n = VOICES.len();
                let v = self.seats[0].voice;
                card = None;
                self.seats[0].voice = if ctx.key_left() {
                    (v + n - 1) % n
                } else {
                    (v + 1) % n
                };
                self.picked(ctx, 0, now);
                let v = self.seats[0].voice;
                self.preview(v, clock, beat, step, &chord);
            }
            match self.seats[slot].picker.update(card, dt) {
                Some(PickEvent::Touched(k)) => self.preview(k, clock, beat, step, &chord),
                Some(PickEvent::Picked(k)) => {
                    self.seats[slot].voice = k;
                    self.picked(ctx, slot, now);
                    // A flourish up the instrument, right away.
                    let c = chord(clock);
                    for (j, pad) in [Pad::MidL, Pad::HighL, Pad::HighR].into_iter().enumerate() {
                        let s = Sample::on_chord(&self.chart, k, pad, c);
                        self.mixer.at(clock + 0.02 + j as f32 * step, step, s, 0.9);
                    }
                }
                None => {}
            }
        }
    }

    /// `slot` picked their instrument: the pick's chime, a ring in their
    /// colour from the card, the card's pop.
    fn picked(&mut self, ctx: &mut Ctx, slot: usize, now: f32) {
        let s = &mut self.seats[slot];
        s.picked = true;
        s.picked_at = Some(now);
        ctx.sound("fx_pick.ogg", 0.7);
        if let (Some(r), Some(body)) = (
            self.ripples.as_mut(),
            self.pads.as_ref().and_then(|p| p.placement(slot)),
        ) {
            r.send(
                ctx,
                Pads::world_at(body, CARD_SPOTS[s.voice]),
                CARD_RADIUS * body.1,
                PLAYER_COLORS[slot],
                now,
                true,
            );
        }
        ctx.log(&format!(
            "beat-dojo: {} picked {}",
            player_name(slot),
            VOICES[s.voice].name
        ));
    }

    /// A short phrase in `voice` on the next eighth notes: what it sounds
    /// like, in time with the music.
    fn preview(
        &mut self,
        voice: usize,
        clock: f32,
        beat: f32,
        step: f32,
        chord: &impl Fn(f32) -> usize,
    ) {
        let half = beat / 2.0;
        let first = (clock / half).floor() * half + half;
        let pads = if VOICES[voice].drums() {
            [Pad::LowL, Pad::MidL, Pad::LowL, Pad::HighR]
        } else {
            [Pad::MidL, Pad::MidR, Pad::HighL, Pad::HighR]
        };
        for (j, pad) in pads.into_iter().enumerate() {
            let at = first + j as f32 * half;
            let s = Sample::on_chord(&self.chart, voice, pad, chord(at));
            self.mixer.at(at, step, s, 0.8);
        }
    }

    /// The card names under each card, and the line over each player's
    /// half, following their bodies (hidden for seats not choosing).
    fn place_pick_labels(&self, ctx: &mut Ctx, labels: &[PickLabels; PLAYERS]) {
        for (slot, l) in labels.iter().enumerate() {
            let s = &self.seats[slot];
            let shown = ctx.player(slot).is_some() && !s.picked;
            for (k, &n) in l.names.iter().enumerate() {
                // Inside the card, along its bottom (below it would sit on
                // the next card).
                let at = if shown {
                    self.over(
                        ctx,
                        slot,
                        Some(CARD_SPOTS[k] - Vec2::new(0.0, CARD_RADIUS * 0.62)),
                    )
                } else {
                    None
                };
                ctx.set_transform(n, Tf::at_v(at.unwrap_or(Vec2::new(0.0, 2000.0)), Z_HUD));
                if shown {
                    let chosen = s.picked && s.voice == k;
                    let held = s.picker.progress().is_some_and(|p| p.0 == k);
                    ctx.set_text_color(
                        n,
                        if chosen {
                            player_light(slot)
                        } else if held {
                            Color::WHITE
                        } else {
                            cream().with_alpha(0.85)
                        },
                    );
                }
            }
            let head = if shown {
                self.over(ctx, slot, Some(Vec2::new(0.0, 1.5)))
            } else {
                None
            };
            ctx.set_transform(
                l.head,
                Tf::at_v(
                    head.map(|h| Vec2::new(h.x, h.y.min(370.0)))
                        .unwrap_or(Vec2::new(0.0, 2000.0)),
                    Z_HUD,
                ),
            );
            if shown {
                ctx.set_text(
                    l.head,
                    &if s.picked {
                        format!("{}: {}!", player_name(slot), VOICES[s.voice].name)
                    } else {
                        format!("{}: touch an instrument!", player_name(slot))
                    },
                );
            }
        }
    }

    /// The round's clock (the core stem's own position once it plays).
    fn song_time(ctx: &Ctx, r: &mut Round) -> f32 {
        let t = match r.stems[0].and_then(|m| ctx.music_position(m)) {
            Some((p, true)) => {
                r.started = true;
                p
            }
            _ => ctx.time() - r.start,
        };
        t + r.offset
    }

    /// A banner over the stage for a moment.
    fn banner(ctx: &mut Ctx, r: &mut Round, text: &str, now: f32) {
        ctx.set_text(r.banner, text);
        r.banner_at = now;
    }

    /// One frame of the round. Returns true when it is over.
    fn play(&mut self, ctx: &mut Ctx, t: f32) -> bool {
        let now = ctx.time();
        let dt = ctx.dt();
        let judged_t = t - pose_lag(ctx);
        let here: [bool; PLAYERS] = std::array::from_fn(|s| ctx.player(s).is_some());
        // Late joiners pick while the song plays on (previews on its beat).
        if (0..PLAYERS).any(|s| here[s] && !self.seats[s].picked) {
            let Screen::Playing(r) = &self.screen else {
                return true;
            };
            let chart = r.chart.clone();
            self.choose(ctx, t, chart.beat(), |at| chart.bar_at(at).chord);
            for slot in 0..PLAYERS {
                if here[slot] && self.seats[slot].picked && self.seats[slot].picked_at == Some(now)
                {
                    let text = format!(
                        "{} joins on {}!",
                        player_name(slot),
                        VOICES[self.seats[slot].voice].name
                    );
                    if let Screen::Playing(r) = &mut self.screen {
                        Self::banner(ctx, r, &text, now);
                        ctx.set_text(r.tags[slot], VOICES[self.seats[slot].voice].name);
                    }
                }
            }
        }
        let playing: [bool; PLAYERS] = std::array::from_fn(|s| here[s] && self.seats[s].picked);
        let players = playing.iter().filter(|&&p| p).count();
        let Screen::Playing(r) = &mut self.screen else {
            return false;
        };
        let (Some(pads), Some(stage), Some(ripples), Some(show)) = (
            self.pads.as_mut(),
            self.stage.as_mut(),
            self.ripples.as_mut(),
            self.show.as_mut(),
        ) else {
            return true;
        };
        // (The round's chart, kept on self as well since the round began.)
        let chart = &self.chart;
        let beat = chart.beat();
        let step = chart.step();
        let bar_i = chart.bar_index(t);
        let bar = chart.bars[bar_i];
        let pulse = beat_pulse(t, beat);

        // ---- the song's moments: sections, drops, the finale ------------
        // (pyro=1: on every beat, for screenshots.)
        if ctx.arg("pyro") == Some("1") && (t / beat).floor() != ((t - dt) / beat).floor() {
            show.pyro(now, true);
        }
        if r.last_bar != Some(bar_i) {
            r.last_bar = Some(bar_i);
            match (bar.kind, bar.index) {
                (Kind::Verse, 0) if bar.nth == 0 => Self::banner(ctx, r, "Let's play!", now),
                (Kind::Build, 0) => Self::banner(ctx, r, "Here it comes...", now),
                (Kind::Build, 3) => Self::banner(ctx, r, "Get ready to hit it!", now),
                (Kind::Drop, 0) => {
                    Self::banner(ctx, r, "EVERYBODY!", now);
                    show.pyro(now, true);
                    show.jump(now);
                    ctx.sound("fx_roar.ogg", 0.45);
                }
                (Kind::Break, 0) => Self::banner(ctx, r, "Catch your breath...", now),
                (Kind::Finale, 0) => {
                    Self::banner(ctx, r, "THE BIG FINISH!", now);
                    show.pyro(now, true);
                    show.jump(now);
                    ctx.sound("fx_roar.ogg", 0.5);
                }
                (Kind::Finale, i) if i % 2 == 0 => {
                    show.pyro(now, r.power.level >= music::WILD_AT);
                    show.jump(now);
                }
                (Kind::End, 0) => {
                    Self::banner(ctx, r, "WHAT A SHOW!", now);
                    show.pyro(now, true);
                    show.confetti(now);
                    show.jump(now);
                    ctx.sound("fx_roar.ogg", 0.6);
                    r.finished = true;
                }
                _ => {}
            }
            if let Some((call, _)) = chart.call_at(bar_i) {
                Self::banner(
                    ctx,
                    r,
                    if call {
                        "Listen to the band..."
                    } else {
                        "Your turn!"
                    },
                    now,
                );
            }
        }
        // ---- the band's power: the layers follow the players' hits -------
        if let Some(j) = r.power.update(dt, bar.kind) {
            let s = &SONGS[r.song];
            match j {
                Joined::Band => Self::banner(ctx, r, s.band, now),
                Joined::Hook => Self::banner(ctx, r, s.hook, now),
                Joined::Wild => {
                    Self::banner(ctx, r, "The crowd goes wild!", now);
                    ctx.sound("fx_cheer.ogg", 0.5);
                    show.pyro(now, false);
                }
            }
        }
        for i in 0..2 {
            let v = [r.power.band, r.power.hook][i] * LAYER_VOLUME;
            if let Some(m) = r.stems[i + 1] {
                if (v - r.sent[i]).abs() > 0.01 || (v < 0.01 && r.sent[i] > 0.0) {
                    let v = if v < 0.01 { 0.0 } else { v };
                    ctx.music_control(m, op::MUSIC_VOLUME, v);
                    r.sent[i] = v;
                }
            }
        }
        // ---- the show ---------------------------------------------------
        let color = section_color(r.song, chart, t);
        let energy = bar.kind.energy() * (0.7 + 0.3 * r.power.level);
        stage.update(ctx, t, pulse, energy, dt);
        let c = color.to_linear_array();
        stage.wash(
            ctx,
            Vec3::new(c[0], c[1], c[2]) * (0.04 + 0.22 * energy * (0.5 + 0.5 * r.power.level)),
        );
        let cue = show::Cue {
            t,
            pulse,
            beat,
            energy,
            power: r.power.level,
            color,
            cheer: bar.kind.big() || bar.kind == Kind::End || r.power.level >= music::WILD_AT,
        };
        show.set_on(ctx, true);
        show.update(ctx, &self.cam, now, cue, dt);

        let charge = beat * CHARGE_BEATS;
        // Showtime: pads start charging two beats before theirs, for
        // everyone playing.
        while r.next < r.cues.len() && t >= r.cues[r.next].t - charge {
            let cue = r.cues[r.next];
            r.next += 1;
            // The simulator's bots set off 0.45 s before `due`: a little
            // after the beat, so their fists arrive just as the pad lights.
            let due = now + (cue.t - t) + 0.2;
            let mut bots = Vec::new();
            let mut shown = [false; PLAYERS];
            for s in (0..PLAYERS).filter(|&s| playing[s]) {
                pads.light(s, cue.pad, cue.t);
                shown[s] = true;
                // Autoplay: the bots reach for hand pads on time (they
                // don't kick: knee pads simply fade again).
                if let Some(f) = self.seats[s].tracker.frame {
                    if cue.pad.limb() == Limb::Hand {
                        let right = cue.pad.spot().x > 0.0;
                        let node = ctx.spawn_empty(None, Tf::at_v(f.world(cue.pad.spot()), 0.0));
                        ctx.bot_reach(node, right, due);
                        bots.push(node);
                    }
                }
            }
            r.lit.push(Lit {
                cue,
                struck: [false; PLAYERS],
                shown,
                bots,
            });
        }
        // The band's call: its notes blink on everyone's pads.
        while r.next_echo < r.echoes.len() && t >= r.echoes[r.next_echo].t {
            let e = r.echoes[r.next_echo];
            r.next_echo += 1;
            for s in (0..PLAYERS).filter(|&s| playing[s]) {
                pads.echo(s, e.pad, e.t);
            }
        }

        // Free Jam's autoplay: every other beat each bot reaches for a pad.
        if r.mode == Mode::Free && ctx.autoplay() && t >= self.bot_next && t > 2.0 * chart.bar_len()
        {
            self.bot_next = t + 2.0 * beat;
            for s in (0..PLAYERS).filter(|&s| playing[s]) {
                self.bot_seed = self
                    .bot_seed
                    .wrapping_mul(1_103_515_245)
                    .wrapping_add(12_345);
                let pad = [Pad::HighL, Pad::HighR, Pad::MidL, Pad::MidR]
                    [(self.bot_seed >> 16) as usize % 4];
                let right = pad.spot().x > 0.0;
                if let Some(f) = self.seats[s].tracker.frame {
                    let node = self.bots[s * 2 + right as usize];
                    ctx.set_transform(node, Tf::at_v(f.world(pad.spot()), 0.0));
                    ctx.bot_reach(node, right, now + 0.5);
                }
            }
        }

        // ---- strikes: each player's own limbs on their own pads ----------
        for s in (0..PLAYERS).filter(|&s| playing[s]) {
            for pad in Pad::ALL {
                let seat = &mut self.seats[s];
                let on = seat.tracker.strikes(pad);
                let rising = seat.edges.rising(pad, on);
                let mut role = Role::Beat;
                let sounds = match r.mode {
                    Mode::Free => rising,
                    Mode::Show => {
                        on && r.lit.iter_mut().any(|l| {
                            let hit = l.cue.pad == pad
                                && !l.struck[s]
                                && (-EARLY..LATE).contains(&(judged_t - l.cue.t));
                            if hit {
                                l.struck[s] = true;
                                role = l.cue.role;
                            }
                            hit
                        })
                    }
                };
                if !sounds {
                    continue;
                }
                let vel = music::velocity(seat.tracker.strike_speed(pad));
                let at = music::quantise(t, step);
                let sample = Sample::of(chart, seat.voice, pad, at);
                self.mixer.strike(t, step, sample, vel);
                seat.notes += 1;
                r.notes += 1;
                r.power.hit(players);
                // The streak: only ever cheered.
                if r.mode == Mode::Free && now - seat.last_hit > 2.5 {
                    seat.streak = 0;
                }
                seat.last_hit = now;
                seat.streak += 1;
                if let Some(text) = cheer_for(seat.streak) {
                    ctx.set_text(r.callouts[s].0, text);
                    r.callouts[s].1 = now;
                    if seat.streak >= 16 {
                        ctx.sound("fx_cheer.ogg", 0.3);
                    }
                }
                pads.struck(s, pad, t);
                let lane = seat.lane;
                let body = pads.placement(s).unwrap_or_else(|| body3d(ctx, s, lane));
                let big = matches!(role, Role::Big | Role::Final);
                // The crowd cheers it: a wave from the player's side.
                show.hit(
                    now,
                    Pads::world(body, pad),
                    if big || seat.streak >= 8 { 1.0 } else { 0.6 },
                );
                ripples.send(
                    ctx,
                    Pads::world(body, pad),
                    strike::PAD_RADIUS * body.1,
                    PLAYER_COLORS[s],
                    now,
                    big,
                );
            }
        }
        sound_notes(ctx, &mut self.mixer, Some(stage), t, dt);
        // Lit pads past their window go; a pad nobody struck has simply
        // faded (the streak quietly starts again).
        let mut i = 0;
        while i < r.lit.len() {
            if judged_t - r.lit[i].cue.t >= LATE {
                let l = r.lit.swap_remove(i);
                for s in 0..PLAYERS {
                    if l.shown[s] && !l.struck[s] {
                        self.seats[s].streak = 0;
                    }
                }
                for b in l.bots {
                    ctx.despawn(b);
                }
                continue;
            }
            i += 1;
        }

        // ---- HUD ---------------------------------------------------------
        let end = chart.duration();
        ctx.set_transform(
            r.bar,
            Tf::at(-450.0, 470.0, Z_HUD + 0.1)
                .scaled_xy(Vec2::new(900.0 * (t / end).clamp(0.0, 1.0), 1.0)),
        );
        ctx.set_text(
            r.count,
            &match r.notes {
                0 => String::new(),
                1 => "1 note together".to_string(),
                n => format!("{n} notes together"),
            },
        );
        let on = [
            true,
            r.power.band > 0.5,
            r.power.hook > 0.5,
            r.power.level >= music::WILD_AT || bar.kind.big(),
        ];
        for k in 0..4 {
            if on[k] != r.meter_on[k] {
                r.meter_on[k] = on[k];
                ctx.set_text_color(
                    r.meter[k],
                    if on[k] {
                        gold()
                    } else {
                        cream().with_alpha(0.3)
                    },
                );
            }
        }
        // The banner pops in and fades after two seconds.
        let age = now - r.banner_at;
        if (0.0..2.2).contains(&age) {
            let pop = 1.0 + 0.25 * (1.0 - (age / 0.25).min(1.0)).powi(2);
            ctx.set_transform(r.banner, Tf::at(0.0, 330.0, Z_HUD + 1.0).scaled(pop));
            ctx.set_text_color(r.banner, gold().with_alpha(((2.2 - age) * 2.0).min(1.0)));
        } else {
            ctx.set_transform(r.banner, Tf::at(0.0, 2000.0, Z_HUD + 1.0));
        }
        let (tags, callouts, labels, finished, notes) =
            (r.tags, r.callouts, r.picking, r.finished, r.notes);
        for slot in 0..PLAYERS {
            let p = if playing[slot] {
                self.over(ctx, slot, None)
            } else {
                None
            };
            ctx.set_transform(
                tags[slot],
                Tf::at_v(p.unwrap_or(Vec2::new(0.0, 2000.0)), Z_HUD),
            );
            let (n, at) = callouts[slot];
            let age = now - at;
            let c = if playing[slot] && (0.0..1.4).contains(&age) {
                self.over(ctx, slot, Some(Vec2::new(0.0, 1.2 + 0.3 * age)))
            } else {
                None
            };
            ctx.set_transform(
                n,
                Tf::at_v(c.unwrap_or(Vec2::new(0.0, 2000.0)), Z_HUD + 0.5)
                    .scaled(1.0 + 0.3 * (1.0 - (age / 0.2).min(1.0))),
            );
        }
        self.place_pick_labels(ctx, &labels);

        let cut = self.short.is_some_and(|s| t > s);
        let over = t >= end + 2.5 || (finished && t >= end + 1.0);
        if cut || over {
            let mut last = Last {
                notes,
                ..Last::default()
            };
            for slot in 0..PLAYERS {
                let s = &self.seats[slot];
                last.present[slot] = ctx.player(slot).is_some() || s.notes > 0;
                last.voice[slot] = s.voice;
                last.played[slot] = s.notes;
            }
            ctx.log(&format!(
                "beat-dojo over: {} players, {notes} notes",
                ctx.player_count()
            ));
            self.last = Some(last);
            return true;
        }
        false
    }

    /// Outside a round: the stage idles on the lobby groove's beat (the
    /// results keep the lights up for the cheer).
    fn idle(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        let dt = ctx.dt();
        let clock = self.lobby_time(ctx).unwrap_or(now);
        let beat = self.chart.beat();
        let pulse = beat_pulse(clock, beat) * 0.6;
        let results = matches!(self.screen, Screen::Results { .. });
        let color = srgb(SONGS[self.song].colors[0]);
        if let Some(s) = self.stage.as_mut() {
            s.update(ctx, clock * 0.5, pulse, 0.35, dt);
            let c = color.to_linear_array();
            s.wash(
                ctx,
                if results {
                    Vec3::new(c[0], c[1], c[2]) * 0.12
                } else {
                    Vec3::ZERO
                },
            );
        }
        if let Some(s) = self.show.as_mut() {
            s.set_on(ctx, results);
            let cue = show::Cue {
                t: clock,
                pulse,
                beat,
                energy: if results { 0.8 } else { 0.3 },
                power: if results { 1.0 } else { 0.0 },
                color,
                cheer: results,
            };
            s.update(ctx, &self.cam, now, cue, dt);
        }
        sound_notes(ctx, &mut self.mixer, self.stage.as_mut(), clock, dt);
    }
}

impl Game for BeatDojo {
    fn new(ctx: &mut Ctx) -> Self {
        let song = ctx
            .arg("song")
            .and_then(|s| SONGS.iter().position(|x| x.id == s))
            .unwrap_or(1);
        let mode = Mode::first(ctx.arg("mode"));
        let bots = std::array::from_fn(|_| ctx.spawn_empty(None, Tf::at(0.0, 2000.0, 0.0)));
        let mut g = BeatDojo {
            screen: Screen::None,
            mode,
            song,
            // YOU mode (camera cut-outs) is kept in the code but off in the
            // game until the phone's segmenter is proven (dadtainment
            // rustpipe/segment.rs); `you=1` still turns it on for testing.
            you: ctx.arg("you") == Some("1"),
            chart: SONGS[song].chart(),
            stage: None,
            show: None,
            pads: None,
            ripples: None,
            mixer: Mixer::default(),
            // (Each seat's instrument comes from the card.)
            seats: (0..PLAYERS)
                .map(|_| Seat {
                    tracker: Tracker::default(),
                    edges: Edges::default(),
                    lane: 0.0,
                    voice: 0,
                    picked: false,
                    picked_at: None,
                    picker: Picker::default(),
                    notes: 0,
                    streak: 0,
                    last_hit: -100.0,
                })
                .collect(),
            cam: Camera3::default(),
            cam_at: None,
            card: play_card(mode, song),
            last: None,
            rounds: 0,
            short: ctx.arg("short").and_then(|s| s.parse().ok()),
            from_bar: ctx.arg("from").and_then(|s| s.parse().ok()).unwrap_or(0),
            lobby: None,
            zones_on: false,
            count: 0,
            lanes_sent: Vec::new(),
            bots,
            bot_next: 0.0,
            bot_seed: 0x9e37,
            errors_logged: false,
            quality: Governor::new(ctx.phone(), ctx.arg("quality").and_then(|q| q.parse().ok())),
        };
        if !ctx.has_3d() {
            // An older DadTainment: say so kindly (3D ops would stop its
            // frame).
            ctx.spawn_text(
                "Beat Dojo needs the newest DadTainment.",
                54.0,
                Color::WHITE,
                5.0,
                None,
                Tf::at(0.0, 60.0, Z_HUD),
            );
            ctx.spawn_text(
                "Please update the app, then come back to play!",
                40.0,
                cream(),
                4.0,
                None,
                Tf::at(0.0, -20.0, Z_HUD),
            );
            g.screen = Screen::NoEngine;
            return g;
        }
        // Everything is built now, so a round creates nothing as it goes.
        g.stage = Some(Stage::spawn(ctx, g.quality.tier()));
        let mut show = Show::spawn(ctx);
        show.set_quality(g.quality.tier().beams, g.quality.tier().crowd);
        g.show = Some(show);
        g.pads = Some(Pads::new(ctx, [PLAYER_COLORS[0], PLAYER_COLORS[1]]));
        g.ripples = Some(Ripples::new(ctx));
        g.show_players(ctx);
        ctx.log(&format!(
            "beat-dojo: quality {} at start",
            g.quality.tier().name
        ));
        // The card opens on the answers kept for this session (else the
        // start options, else the defaults); the song's groove behind it.
        g.card.open(ctx);
        g.screen = Screen::Card;
        g.on_song(ctx);
        g.on_voices(ctx, false);
        g
    }

    fn update(&mut self, ctx: &mut Ctx) {
        if matches!(self.screen, Screen::NoEngine) {
            return;
        }
        if !self.errors_logged {
            let bad: Vec<u32> = ctx.material_errors().map(|m| m.0).collect();
            if !bad.is_empty() {
                ctx.log(&format!("beat-dojo: shader materials failed: {bad:?}"));
                self.errors_logged = true;
            }
        }
        if self
            .quality
            .frame(ctx.dt(), ctx.frame_load(), ctx.thermal_level())
        {
            self.apply_quality(ctx);
        }
        // The round's clock, or the game's own between rounds.
        let (t, charge) = match &mut self.screen {
            Screen::Playing(r) => (Self::song_time(ctx, r), r.chart.beat() * CHARGE_BEATS),
            _ => (ctx.time(), 1.0),
        };
        self.players(ctx, t, charge);
        let dt = ctx.dt();
        if !matches!(self.screen, Screen::Playing(_)) {
            self.idle(ctx);
        }
        // The Play Card: the mode, the song (its groove live behind the
        // card), each player's instrument; the start after the core's
        // count-in, KEEP PLAYING, and back to the card.
        // (`t` above is the clock from before the round: a round just
        // begun plays its first frame next frame, on its own clock.)
        let mut begun = false;
        match self.card.update(ctx) {
            Some(CardEvent::Start) => {
                self.leave(ctx);
                self.screen = self.start_from_card(ctx);
                begun = true;
            }
            Some(CardEvent::Changed(key)) if key == "song" => self.on_song(ctx),
            Some(CardEvent::Changed(key)) if key == "voice" => self.on_voices(ctx, true),
            // KEEP PLAYING: the cheer goes while the core counts in.
            Some(CardEvent::Replaying) => {
                self.leave(ctx);
                self.screen = Screen::Card;
                self.lobby(ctx, true);
            }
            Some(CardEvent::ToCard) => {
                self.leave(ctx);
                self.screen = Screen::Card;
                self.on_song(ctx);
            }
            _ => {}
        }
        let mut finished = false;
        match &mut self.screen {
            Screen::NoEngine | Screen::None | Screen::Card => {}
            Screen::Playing(_) if begun => {}
            Screen::Playing(_) => {
                if self.play(ctx, t) {
                    self.rounds += 1;
                    finished = true;
                }
            }
            Screen::Results { since, ended, .. } => {
                *since += dt;
                // The one end choice, once the cheer has had its moment:
                // the core's band (KEEP PLAYING: the same setup again;
                // GO BACK: home).
                if *since > CHEER_SECS && !*ended {
                    *ended = true;
                    self.card.round_over(ctx);
                }
            }
        }
        if finished {
            self.leave(ctx);
            self.screen = self.results(ctx);
        }
        // While playing, each player is held at the middle of their own
        // section (alone: of the screen), whatever their real x. Sent last
        // in the frame, and only on a change.
        let zones = matches!(self.screen, Screen::Playing(_));
        if zones != self.zones_on {
            self.zones_on = zones;
            ctx.zone_centre(zones);
        }
    }
}

export_game!(BeatDojo);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_players_pads_and_cards_stay_in_their_own_half() {
        // The widest a player's pads or cards reach from their middle, for
        // the biggest body: under half a lane, so two players never overlap.
        let pads = Pad::ALL
            .iter()
            .map(|p| p.spot().x.abs() + p.half().x)
            .fold(0.0, f32::max);
        let cards = CARD_SPOTS
            .iter()
            .map(|c| c.x.abs() + CARD_RADIUS)
            .fold(0.0, f32::max);
        let reach = pads.max(cards) * MAX_TORSO;
        assert!(reach < LANE * 0.5, "{reach} m");
        // And a pair's outer pads are well on screen (the camera for two in
        // a round and choosing: 4.8 m back; 42 degrees, 16:9).
        for d in [4.8f32] {
            let half_view = d * (21.0f32).to_radians().tan() * 16.0 / 9.0;
            assert!(
                0.5 * LANE + reach < half_view * 0.85,
                "{d}: {} > {half_view}",
                0.5 * LANE + reach
            );
        }
    }

    #[test]
    fn at_most_two_players() {
        let manifest = include_str!("../manifest.json");
        assert!(manifest.contains("\"max_players\": 2"), "{manifest}");
        assert_eq!(PLAYERS, 2);
    }

    #[test]
    fn the_card_asks_the_mode_then_the_song_then_each_players_instrument() {
        use dadtainment_sdk::playcard::StepKind;
        let card = play_card(Mode::first(None), 1);
        let steps = &card.rail().steps;
        let shape: Vec<(&str, StepKind, usize)> = steps
            .iter()
            .map(|s| (s.key.as_str(), s.kind, s.options.len()))
            .collect();
        assert_eq!(
            shape,
            [
                ("mode", StepKind::Group, 2),
                ("song", StepKind::Group, 3),
                ("voice", StepKind::PerPlayer, 6)
            ]
        );
        // The mode: two side by side, gentle first, and a first visit
        // opens on the gentlest (Free Jam); `mode=show` opens on Showtime.
        let modes: Vec<&str> = steps[0].options.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(modes, ["FREE JAM", "SHOWTIME"]);
        assert_eq!(card.answer("mode"), Some("free"));
        assert_eq!(Mode::from_id(card.answer("mode")), Mode::Free);
        assert_eq!(
            play_card(Mode::first(Some("show")), 0).answer("mode"),
            Some("show")
        );
        assert_eq!(Mode::from_id(Some("show")), Mode::Show);
        // The song: a carousel of three, opening on the given one.
        assert_eq!(card.answer("song"), Some(SONGS[1].id));
        assert_eq!(play_card(Mode::Show, 9).answer("song"), Some(SONGS[2].id));
        // The instrument: each player's own, the six voices, the
        // drum kit until they choose. No level step: the mode is it.
        let ids: Vec<&str> = steps[2].options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, VOICES.iter().map(|v| v.id).collect::<Vec<_>>());
        // Plain words a child tells apart, all different.
        let labels: Vec<&str> = steps[2].options.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "DRUMS",
                "MARIMBA",
                "TRUMPET",
                "BIG BASS",
                "SYNTH",
                "LASER ZAP"
            ]
        );
        assert_eq!(
            (card.seat_answer("voice", 0), card.seat_answer("voice", 1)),
            (Some("drums"), Some("drums"))
        );
        assert!(steps.iter().all(|s| {
            !s.options
                .iter()
                .any(|o| ["GENTLE", "LIVELY", "WILD"].contains(&o.label.as_str()))
        }));
    }

    #[test]
    fn the_cards_words_are_positive_and_name_no_player_numbers() {
        let card = play_card(Mode::Show, 0);
        for s in &card.rail().steps {
            for text in std::iter::once(s.question.as_str()).chain(
                s.options
                    .iter()
                    .flat_map(|o| [o.label.as_str(), o.blurb.as_str()]),
            ) {
                let low = text.to_lowercase();
                assert!(
                    !low.contains("miss")
                        && !low.contains("p1")
                        && !low.contains("p2")
                        && !low.contains("score"),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn streak_cheers_are_words_and_only_go_up() {
        let said: Vec<u32> = (1..80).filter(|&n| cheer_for(n).is_some()).collect();
        assert_eq!(&said[..4], &[4, 8, 16, 24]);
        for n in 1..80 {
            if let Some(t) = cheer_for(n) {
                assert!(!t.chars().any(|c| c.is_ascii_digit()), "{t}");
                assert!(!t.to_lowercase().contains("miss"));
            }
        }
    }
}
