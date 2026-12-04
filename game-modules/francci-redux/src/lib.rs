//! Francci Redux: dance to the music on a 3D stage (1-2 players).
//!
//! The rewrite of Francci: two visual styles were explored and both kept
//! as the game's two stages, Prism Hall and Synthwave Drive (stage.rs).
//!
//! You face the TV like a performer; your dancer (the engine's Cartoon
//! avatar) mirrors you on the stage. Each move is the stage's own symbol
//! (a glass shard, a neon arrow tile) flying in from the set to a halo
//! round your dancer, landing on the beat; swing through it the way it
//! points (either hand). Three levels set the pace (levels.rs), one per
//! player. The stage answers the music; once a song comes "Strike a
//! pose!", and a cheerful finish. Positive only.
//!
//! Setup is the shared Play Card (docs/SETUP.md in DadTainment):
//! - **the song:** a carousel of eight, previewed quietly as it turns; the
//!   stage follows the song, so there's no stage choice;
//! - **each player's own pace:** GENTLE, LIVELY or WILD, held with their
//!   own hand in their own half; holding it is their ready;
//! - the core's one count-in with "Let's dance!";
//! - the core's end band after the finish (KEEP PLAYING: the same song and
//!   paces again; GO BACK: home).
//!
//! Seats: 1-2. Alone you get the whole stage (no free-seat spot while a
//! solo song plays); two dance side by side, each held in the middle of
//! their half.

#[allow(dead_code)]
mod kit;
mod levels;
mod motion;
mod play;
mod quality;
#[allow(dead_code)]
mod shaders;
mod stage;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::ui::{CardEvent, Opt, PlayCard, Step, cream, gold};
use dadtainment_sdk::{Color, Ctx, Game, Node, Shape, Tf, Vec2, export_game};
use levels::LEVELS;
use play::{LANE, PLAYERS, Round, Z_HUD};
use quality::Governor;
use stage::{Kind, Stage};

/// The title's colour (the stage's neon magenta).
fn magenta() -> Color {
    Color::srgb(1.0, 0.4, 0.85)
}

const Z_OVERLAY: f32 = 70.0;
/// A song turned to on the card rests this long (s) before its stage and
/// music follow.
const SONG_SETTLE: f32 = 0.5;

pub fn player_color(slot: usize) -> Color {
    [Color::srgb(1.0, 0.33, 0.38), Color::srgb(0.22, 0.62, 1.0)][slot % 2]
}

fn player_name(slot: usize) -> &'static str {
    ["Red", "Blue"][slot % 2]
}

pub struct Song {
    pub id: &'static str,
    pub title: &'static str,
    pub composer: &'static str,
}

pub const SONGS: &[Song] = &[
    Song {
        id: "can_can",
        title: "Can-Can",
        composer: "Offenbach",
    },
    Song {
        id: "mountain_king",
        title: "Mountain King",
        composer: "Grieg",
    },
    Song {
        id: "radetzky",
        title: "Radetzky March",
        composer: "Strauss",
    },
    Song {
        id: "gran_partita",
        title: "Gran Partita",
        composer: "Mozart",
    },
    Song {
        id: "hungarian_dance",
        title: "Hungarian Dance",
        composer: "Brahms",
    },
    Song {
        id: "stars_stripes",
        title: "Stars and Stripes",
        composer: "Sousa",
    },
    Song {
        id: "beethoven5",
        title: "Fifth Symphony",
        composer: "Beethoven",
    },
    Song {
        id: "william_tell",
        title: "William Tell",
        composer: "Rossini",
    },
];

/// The finish's headlines; the one shown is the one spoken (the clips are
/// pre-rendered from say-lines.txt).
pub const HEADLINES: [&str; 4] = [
    "What a show!",
    "Superstars!",
    "Encore! Encore!",
    "Dazzling!",
];

/// Plays a sound; with the test switch `sfxlog=1` it is also logged, so a
/// captured clip can be given the game's own sounds at the right moments.
pub fn sfx(ctx: &mut Ctx, name: &str, volume: f32) {
    ctx.sound(name, volume);
    if ctx.arg("sfxlog") == Some("1") {
        ctx.log(&format!("sfx {name} {volume}"));
    }
}

/// Speaks a line (pre-rendered clips, say-lines.txt); logged like `sfx`.
pub fn say(ctx: &mut Ctx, text: &str) {
    ctx.say(text, dadtainment_sdk::Voice::Guide);
    if ctx.arg("sfxlog") == Some("1") {
        ctx.log(&format!(
            "say {}",
            dadtainment_sdk::speech::clip_name(text, dadtainment_sdk::Voice::Guide)
        ));
    }
}

fn text_asset(ctx: &Ctx, name: &str) -> Option<String> {
    ctx.read_asset(name)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// The stage each song plays on (the stage follows the song).
pub fn stage_for(song: usize) -> Kind {
    if song % 2 == 0 {
        Kind::Prism
    } else {
        Kind::Synthwave
    }
}

/// The Play Card: the song (a carousel of eight), then each player's own
/// pace (three levels, per player).
fn play_card(song: usize) -> PlayCard {
    let mut songs = Step::group("song", "Which song?");
    for s in SONGS {
        songs = songs.option(Opt::new(s.id, s.title).blurb(s.composer));
    }
    let mut pace = Step::per_player("level", "How fast?").ordered();
    for l in &LEVELS {
        pace = pace.option(Opt::new(l.id, l.name).blurb(l.blurb));
    }
    PlayCard::new("Swing through each shape on the beat!")
        .title(&[("FRANCCI", magenta())])
        .start_line("Let's dance!", "Let's dance together!")
        // (The dancers are the players' own figures: no second, ghost one.)
        .ghosts(false)
        .step(songs.default_id(SONGS[song].id))
        .step(pace.default_id(LEVELS[0].id))
}

enum Screen {
    NoEngine,
    None,
    /// The Play Card is up (the song, the paces, the count-in).
    Card,
    Playing(Box<Round>),
    Results {
        nodes: Vec<Node>,
        since: f32,
        still: [f32; PLAYERS],
        last: [Option<Vec2>; PLAYERS],
        posing: [bool; PLAYERS],
    },
}

/// What the last song left for the finish.
#[derive(Clone, Default)]
struct Last {
    met: [u32; PLAYERS],
    best: [u32; PLAYERS],
    present: [bool; PLAYERS],
    posed: [bool; PLAYERS],
}

struct Francci {
    screen: Screen,
    song: usize,
    stage_kind: Kind,
    levels: [usize; PLAYERS],
    stages: [Option<Stage>; 2],
    quality: Governor,
    /// A tier change waiting for the song to end (never a pop mid-song).
    quality_pending: bool,
    cam: Camera3,
    cam_at: Option<(Vec3, Vec3, f32)>,
    card: PlayCard,
    /// The finish has handed over to the core's end band.
    ended: bool,
    count: usize,
    lanes_sent: Vec<(usize, f32)>,
    zones_on: bool,
    short: Option<f32>,
    last: Last,
    rounds: u32,
    errors_logged: bool,
    /// The song playing quietly while the songs and levels are chosen.
    preview: Option<(dadtainment_sdk::Music, usize)>,
    /// A song turned to on the card: its stage and music wait this long
    /// (s) for it to rest.
    song_settle: Option<f32>,
}

impl Francci {
    fn stage(&self) -> &Stage {
        self.stages[self.stage_kind as usize]
            .as_ref()
            .expect("stage built")
    }

    /// Builds (the first time) and shows the chosen stage, hides the other,
    /// and dresses the dancers in its finish.
    fn show_stage(&mut self, ctx: &mut Ctx, kind: Kind) {
        self.stage_kind = kind;
        let tier = *self.quality.tier();
        for k in Kind::ALL {
            if k == kind && self.stages[k as usize].is_none() {
                self.stages[k as usize] = Some(Stage::build(ctx, k));
            }
            if let Some(s) = self.stages[k as usize].as_mut() {
                s.show(ctx, k == kind, &tier);
            }
        }
        let look = &self.stage().look;
        ctx.avatar3d(
            None,
            &Avatar3d {
                style: op::AV3_PLAIN,
                view: op::AV3_FRONT,
                alpha: 1.0,
                rim: look.rim,
                outline: look.outline,
                variant: 255,
                flags: op::AV3F_SHADOW | op::AV3F_CONTACT | look.finish,
            },
        );
    }

    fn apply_quality(&mut self, ctx: &mut Ctx) {
        let tier = *self.quality.tier();
        if let Some(s) = self.stages[self.stage_kind as usize].as_mut() {
            s.show(ctx, true, &tier);
        }
        ctx.log(&format!(
            "francci-redux: quality {} (thermal level {})",
            tier.name,
            ctx.thermal_level()
        ));
    }

    /// The card's music: the chosen song, quietly, from its start (None:
    /// silence, as a round begins).
    fn preview(&mut self, ctx: &mut Ctx, song: Option<usize>) {
        if self.preview.map(|p| p.1) == song {
            return;
        }
        if let Some((m, _)) = self.preview.take() {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        if let Some(i) = song {
            let m = ctx.music(&format!("music_{}.ogg", SONGS[i].id), 0.4, true);
            self.preview = Some((m, i));
            if ctx.arg("sfxlog") == Some("1") {
                ctx.log(&format!("preview music_{}.ogg", SONGS[i].id));
            }
        }
    }

    /// The card's song (as answered, or turned to): its stage behind the
    /// card (the stage follows the song) and its music, quietly.
    fn on_song(&mut self, ctx: &mut Ctx) {
        if let Some(i) = self
            .card
            .answer("song")
            .and_then(|id| SONGS.iter().position(|s| s.id == id))
        {
            self.song = i;
        }
        let kind = stage_for(self.song);
        if kind != self.stage_kind {
            self.show_stage(ctx, kind);
            ctx.log(&format!(
                "francci-redux: stage {} for {}",
                kind.name(),
                SONGS[self.song].title
            ));
        }
        self.preview(ctx, Some(self.song));
    }

    /// Each seated player's pace, from the card (their own answer, or the
    /// gentlest).
    fn read_levels(&mut self) {
        for slot in 0..PLAYERS {
            self.levels[slot] = self
                .card
                .seat_answer("level", slot)
                .and_then(|id| LEVELS.iter().position(|l| l.id == id))
                .unwrap_or(0);
        }
    }

    fn start_round(&mut self, ctx: &mut Ctx) -> Screen {
        self.preview(ctx, None);
        // A solo song keeps the whole stage: no free-seat spot (joining
        // waits for the finish); two players keep the round's seats.
        ctx.seats(if ctx.player_count() <= 1 {
            op::SEATS_HIDDEN
        } else {
            op::SEATS_ROUND
        });
        let song = &SONGS[self.song];
        let fp_text =
            text_asset(ctx, &format!("music_{}_fingerprint.txt", song.id)).unwrap_or_default();
        let levels = self.levels;
        let moves = levels.map(|l| {
            let lvl = &LEVELS[l];
            let chart = text_asset(ctx, &format!("music_{}_v2_{}.chart", song.id, lvl.chart))
                .unwrap_or_default();
            levels::moves_for(lvl, &chart, &fp_text)
                .map(|m| m.0)
                .unwrap_or_default()
        });
        let fp = dadtainment_chart::v2::Fingerprint::parse(&fp_text).unwrap_or_else(|| {
            dadtainment_chart::v2::Fingerprint::parse(
                "francci-fingerprint 1\nbpm 120\nduration 60\n",
            )
            .expect("fallback")
        });
        let mut round = Round::new(
            ctx,
            self.stage(),
            self.song,
            song.title,
            levels,
            moves,
            &fp,
            &format!("music_{}.ogg", song.id),
            self.short,
        );
        round.offset = ctx.arg("from").and_then(|f| f.parse().ok()).unwrap_or(0.0);
        // (Not spoken: the core's count-in has just shown "Let's dance!".)
        Screen::Playing(Box::new(round))
    }

    fn results(&mut self, ctx: &mut Ctx) -> Screen {
        ctx.seats(op::SEATS_OPEN);
        crate::sfx(ctx, "core:fanfare", 0.45);
        crate::sfx(ctx, "core:cheer", 0.4);
        let headline = HEADLINES[self.rounds.saturating_sub(1) as usize % HEADLINES.len()];
        // The words on screen are the words spoken.
        crate::say(ctx, headline);
        let last = self.last.clone();
        let mut nodes = Vec::new();
        let mut veil = Shape::new();
        veil.rounded_rect(
            Vec2::ZERO,
            Vec2::new(4000.0, 2400.0),
            0.0,
            Color::srgba(0.03, 0.02, 0.08, 0.3),
            Color::srgba(0.02, 0.01, 0.05, 0.5),
        );
        let vm = ctx.mesh(&veil, false);
        nodes.push(ctx.spawn_mesh(vm, None, Tf::at(0.0, 0.0, Z_OVERLAY - 1.0)));
        // All of it in the top half: the core's end choice sits below.
        nodes.push(ctx.spawn_text(
            headline,
            110.0,
            gold(),
            8.0,
            None,
            Tf::at(0.0, 430.0, Z_OVERLAY),
        ));
        let total: u32 = last.met.iter().sum();
        let present: Vec<usize> = (0..PLAYERS).filter(|&s| last.present[s]).collect();
        let line = match (total, present.len() > 1) {
            (0, _) => format!("{} - ready for an encore!", SONGS[self.song].title),
            (1, _) => format!("{} - 1 move", SONGS[self.song].title),
            (n, true) => format!("{} - {n} moves together!", SONGS[self.song].title),
            (n, false) => format!("{} - {n} moves!", SONGS[self.song].title),
        };
        nodes.push(ctx.spawn_text(
            &line,
            44.0,
            cream(),
            4.0,
            None,
            Tf::at(0.0, 335.0, Z_OVERLAY),
        ));
        for (i, &slot) in present.iter().enumerate() {
            let x = (i as f32 - (present.len() as f32 - 1.0) * 0.5) * 620.0;
            let c = player_color(slot);
            let duo = present.len() > 1;
            let cheer = cheer_for(last.posed[slot], last.best[slot], duo, i);
            let mut glow = Shape::new();
            glow.glow(
                Vec2::ZERO,
                Vec2::new(240.0, 120.0),
                c.with_alpha(0.22),
                c.with_alpha(0.0),
            );
            let gm = ctx.mesh(&glow, false);
            nodes.push(ctx.spawn_mesh(gm, None, Tf::at(x, 205.0, Z_OVERLAY - 0.5)));
            // Told apart by colour, never by a number.
            nodes.push(ctx.spawn_text(
                player_name(slot),
                44.0,
                c,
                4.0,
                None,
                Tf::at(x, 255.0, Z_OVERLAY),
            ));
            nodes.push(ctx.spawn_text(
                cheer,
                54.0,
                Color::WHITE,
                5.0,
                None,
                Tf::at(x, 195.0, Z_OVERLAY),
            ));
            // A run is shown alone only: side by side, a child on EASY and
            // a grown-up on HARD would read it as a comparison.
            if !duo && last.best[slot] >= 5 {
                nodes.push(ctx.spawn_text(
                    &format!("{} in a row!", last.best[slot]),
                    34.0,
                    gold(),
                    3.0,
                    None,
                    Tf::at(x, 140.0, Z_OVERLAY),
                ));
            }
            ctx.log(&format!(
                "francci-redux: {} met {} moves (best run {}, posed {})",
                player_name(slot),
                last.met[slot],
                last.best[slot],
                last.posed[slot]
            ));
        }
        for slot in 0..PLAYERS {
            ctx.avatar_mood(slot, Mood::Joy, 0.3);
        }
        Screen::Results {
            nodes,
            since: 0.0,
            still: [0.0; PLAYERS],
            last: [None; PLAYERS],
            posing: [false; PLAYERS],
        }
    }

    fn leave(&mut self, ctx: &mut Ctx) {
        match std::mem::replace(&mut self.screen, Screen::None) {
            // (The card draws and clears itself.)
            Screen::NoEngine | Screen::None | Screen::Card => {}
            Screen::Playing(r) => {
                self.last = Last {
                    met: r.met,
                    best: r.best_streak,
                    present: r.present,
                    posed: r.posed,
                };
                r.despawn(ctx);
                // A quality step that came during the song lands now.
                if std::mem::take(&mut self.quality_pending) {
                    self.apply_quality(ctx);
                }
            }
            // (The core's end band is the card's: it clears it.)
            Screen::Results { nodes, posing, .. } => {
                for (slot, on) in posing.iter().enumerate() {
                    if *on {
                        ctx.avatar3d_pose(Some(slot), None);
                    }
                    ctx.avatar_mood(slot, Mood::Auto, 0.4);
                }
                for n in nodes {
                    ctx.despawn(n);
                }
            }
        }
    }

    /// Every frame: lanes, placement and the camera.
    fn players(&mut self, ctx: &mut Ctx) {
        if ctx.players_changed() || ctx.player_count() != self.count {
            self.count = ctx.player_count();
            self.lanes_sent.clear();
        }
        let present: Vec<usize> = (0..PLAYERS).filter(|&s| ctx.player(s).is_some()).collect();
        let n = present.len().max(1);
        let lanes: Vec<(usize, f32)> = present
            .iter()
            .enumerate()
            .map(|(i, &slot)| (slot, (i as f32 - (n as f32 - 1.0) * 0.5) * LANE))
            .collect();
        if lanes != self.lanes_sent {
            for &(slot, x) in &lanes {
                ctx.avatar3d_place(slot, Vec3::new(x, 0.0, 0.0), Quat::IDENTITY, 1.0, 0.0);
            }
            self.lanes_sent = lanes;
        }
        let look = &self.stage().look;
        let playing = matches!(self.screen, Screen::Playing(_));
        let (punch, chorus) = match &self.screen {
            Screen::Playing(r) => (r.cam_punch, r.cam_chorus),
            _ => (0.0, 0.0),
        };
        let (mut pos, tgt, fov) = match (n <= 1, playing) {
            (true, true) => (
                Vec3::new(0.0, 1.2 + look.cam_dy, 4.5 - 0.3 * chorus),
                Vec3::new(0.0, 1.15, 0.0),
                38.0,
            ),
            (true, false) => (Vec3::new(0.0, 1.3, 5.6), Vec3::new(0.0, 1.2, 0.0), 40.0),
            (false, true) => (
                Vec3::new(0.0, 1.32, 6.0 - 0.25 * chorus),
                Vec3::new(0.0, 1.12, 0.0),
                40.0,
            ),
            (false, false) => (Vec3::new(0.0, 1.4, 6.6), Vec3::new(0.0, 1.2, 0.0), 42.0),
        };
        if n <= 1 {
            pos += Vec3::new(0.0, 0.08, -1.0) * punch;
        } else {
            pos += Vec3::new(0.0, 0.05, -0.8) * punch;
        }
        let k = 1.0 - (-ctx.dt() / if punch > 0.01 { 0.06 } else { 0.45 }).exp();
        let (p, t, f) = match self.cam_at {
            Some((p0, t0, f0)) => (p0.lerp(pos, k), t0.lerp(tgt, k), f0 + (fov - f0) * k),
            None => (pos, tgt, fov),
        };
        self.cam_at = Some((p, t, f));
        let sway = (ctx.time() * 0.35).sin() * 0.08;
        self.cam = Camera3 {
            fov_y_deg: f,
            far: 600.0,
            layers: 0xFF,
            ..Camera3::looking_at(p + Vec3::new(sway, 0.0, 0.0), t)
        };
        ctx.camera3d(&self.cam);
    }
}

impl Game for Francci {
    fn new(ctx: &mut Ctx) -> Self {
        let song = ctx
            .arg("song")
            .and_then(|s| SONGS.iter().position(|x| x.id == s))
            .unwrap_or(0);
        let mut g = Francci {
            screen: Screen::None,
            song,
            stage_kind: stage_for(song),
            levels: [0; PLAYERS],
            stages: [None, None],
            quality: Governor::new(ctx.phone(), ctx.arg("quality").and_then(|q| q.parse().ok())),
            quality_pending: false,
            cam: Camera3::default(),
            cam_at: None,
            card: play_card(song),
            ended: false,
            count: 0,
            lanes_sent: Vec::new(),
            zones_on: false,
            short: ctx.arg("short").and_then(|s| s.parse().ok()),
            last: Last::default(),
            rounds: 0,
            errors_logged: false,
            preview: None,
            song_settle: None,
        };
        if !ctx.has_3d() {
            ctx.spawn_text(
                "Francci needs the newest DadTainment.",
                54.0,
                Color::WHITE,
                5.0,
                None,
                Tf::at(0.0, 60.0, Z_HUD),
            );
            ctx.spawn_text(
                "Please update the app, then come back to dance!",
                40.0,
                cream(),
                4.0,
                None,
                Tf::at(0.0, -20.0, Z_HUD),
            );
            g.screen = Screen::NoEngine;
            return g;
        }
        let kind = g.stage_kind;
        g.show_stage(ctx, kind);
        ctx.log(&format!(
            "francci-redux: quality {} at start",
            g.quality.tier().name
        ));
        // The card opens on the song kept for this session (else the
        // `song=` start option, else the first); its stage behind it.
        g.card.open(ctx);
        g.screen = Screen::Card;
        g.on_song(ctx);
        g
    }

    fn update(&mut self, ctx: &mut Ctx) {
        if matches!(self.screen, Screen::NoEngine) {
            return;
        }
        if !self.errors_logged {
            let bad: Vec<u32> = ctx.material_errors().map(|m| m.0).collect();
            if !bad.is_empty() {
                ctx.log(&format!("francci-redux: shader materials failed: {bad:?}"));
                self.errors_logged = true;
            }
        }
        let playing_now = matches!(self.screen, Screen::Playing(_));
        if self
            .quality
            .frame(ctx.dt(), ctx.frame_load(), ctx.thermal_level())
        {
            // Never a visible step mid-song: it waits for the song's end.
            if playing_now {
                self.quality_pending = true;
                ctx.log(&format!(
                    "francci-redux: quality {} after this song",
                    self.quality.tier().name
                ));
            } else {
                self.apply_quality(ctx);
            }
        }
        self.players(ctx);
        let dt = ctx.dt();
        // The Play Card: the song (its stage and music live behind the
        // card), the paces, the start after the core's count-in, KEEP
        // PLAYING, and back to the card.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => {
                self.on_song(ctx);
                self.read_levels();
                self.leave(ctx);
                self.screen = self.start_round(ctx);
            }
            // (The stage and music follow once the song has rested a moment:
            // turning quickly through the songs doesn't flash the room.)
            Some(CardEvent::Changed(key)) if key == "song" => {
                crate::sfx(ctx, "core:tick", 0.5);
                self.song_settle = Some(SONG_SETTLE);
            }
            // KEEP PLAYING: the finish goes while the core counts in.
            Some(CardEvent::Replaying) => {
                self.leave(ctx);
                self.screen = Screen::Card;
            }
            Some(CardEvent::ToCard) => {
                self.leave(ctx);
                self.screen = Screen::Card;
                self.on_song(ctx);
            }
            _ => {}
        }
        if let Some(t) = self.song_settle.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.song_settle = None;
                self.on_song(ctx);
            }
        }
        let mut finished = false;
        match &mut self.screen {
            Screen::NoEngine | Screen::None | Screen::Card => {}
            Screen::Playing(r) => {
                let stage = self.stages[self.stage_kind as usize]
                    .as_ref()
                    .expect("stage");
                if r.update(ctx, stage, &self.cam) {
                    self.rounds += 1;
                    finished = true;
                }
            }
            Screen::Results {
                since,
                still,
                last,
                posing,
                ..
            } => {
                *since += dt;
                // A dancer standing still at the finish cheers by itself;
                // moving gives the body back to the player at once.
                for slot in 0..PLAYERS {
                    let Some(body) = ctx.player(slot) else {
                        continue;
                    };
                    let (o, torso) = play::body_frame(&body);
                    let w = body
                        .joint(dadtainment_sdk::landmark::RIGHT_WRIST)
                        .map(|w| (w - o) / torso);
                    let moved = match (w, last[slot]) {
                        (Some(a), Some(b)) => a.distance(b) / dt.max(1e-3) > 1.2,
                        _ => false,
                    };
                    last[slot] = w;
                    still[slot] = if moved { 0.0 } else { still[slot] + dt };
                    let want = still[slot] > 0.6 && ctx.avatar_pose_available();
                    if want {
                        ctx.avatar3d_pose(Some(slot), Some(&cheer_pose(ctx.time())));
                    } else if posing[slot] {
                        ctx.avatar3d_pose(Some(slot), None);
                    }
                    posing[slot] = want;
                }
                // The one end choice, once the cheer has had its moment: the
                // core's band (KEEP PLAYING: the same song and paces again;
                // GO BACK: home).
                if *since > 2.5 && !self.ended {
                    self.ended = true;
                    self.card.round_over(ctx);
                }
            }
        }
        if finished {
            self.leave(ctx);
            self.ended = false;
            self.screen = self.results(ctx);
        }
        // (Not for the desktop's autoplay bots: the zone hold shifts each
        // body into its seat's half for the game, while the simulator aims a
        // bot's hand where the bot really stands; two bots standing on the
        // opposite sides from their seats then each followed the other's
        // moves and met almost nothing. Real players never use the guides.)
        let zones =
            !matches!(self.screen, Screen::Results { .. } | Screen::None) && !ctx.autoplay();
        if zones != self.zones_on {
            self.zones_on = zones;
            ctx.zone_centre(zones);
        }
    }
}

/// Each player's cheer at the finish. Two players get different lines of
/// equal warmth (never ranked by streak: their levels may differ); a real
/// pose is "Picture perfect!" for anyone. Alone, the cheer grows with the
/// player's own best run.
pub fn cheer_for(posed: bool, best: u32, duo: bool, index: usize) -> &'static str {
    if posed {
        return "Picture perfect!";
    }
    if duo {
        return ["Smooth moves!", "Great rhythm!"][index % 2];
    }
    match best {
        b if b >= 20 => "On fire!",
        b if b >= 8 => "Smooth moves!",
        _ => "Great dancing!",
    }
}

/// The finish's cheer pose (for a player standing still): both arms
/// bent up, bouncing on the beat, swaying side to side (never the V over
/// the head, the core's take-over gesture; never one straight arm).
fn cheer_pose(t: f32) -> dadtainment_sdk::poses::Pose {
    use dadtainment_sdk::poses::{Limb, Limbs};
    let b = 0.5 + 0.5 * (t * 4.4).sin();
    let arm = Limb {
        upper: Vec3::new(0.95, 0.35 + 0.25 * b, 0.1),
        lower: Vec3::new(0.2, 1.0, 0.0),
    };
    let leg = Limb {
        upper: Vec3::new(0.12, -1.0, 0.25 * b),
        lower: Vec3::new(0.0, -1.0, -0.25 * b),
    };
    Limbs {
        left_arm: arm,
        right_arm: arm,
        left_leg: leg,
        right_leg: leg,
        lean: 0.0,
        tilt: 0.12 * (t * 2.2).sin(),
        twist: 0.0,
    }
    .pose()
}

export_game!(Francci);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_most_two_players() {
        let manifest = include_str!("../manifest.json");
        assert!(manifest.contains("\"max_players\": 2"), "{manifest}");
        assert_eq!(PLAYERS, 2);
    }

    #[test]
    fn the_card_asks_the_song_then_each_players_own_pace() {
        use dadtainment_sdk::playcard::StepKind;
        let card = play_card(2);
        let steps = &card.rail().steps;
        assert_eq!(steps.len(), 2);
        // The song: a carousel of all eight, opening on the given one.
        assert_eq!(
            (steps[0].kind, steps[0].options.len()),
            (StepKind::Group, SONGS.len())
        );
        assert_eq!(card.answer("song"), Some(SONGS[2].id));
        // The pace: three levels, each player their own, the
        // card-wide words, gentlest first.
        assert_eq!(steps[1].kind, StepKind::PerPlayer);
        let names: Vec<&str> = steps[1].options.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(names, ["GENTLE", "LIVELY", "WILD"]);
        assert_eq!(card.seat_answer("level", 0), Some("gentle"));
    }

    #[test]
    fn the_stage_follows_the_song_and_both_stages_play() {
        // No stage choice; every song has its stage, both are used.
        let kinds: Vec<Kind> = (0..SONGS.len()).map(stage_for).collect();
        assert!(kinds.contains(&Kind::Prism) && kinds.contains(&Kind::Synthwave));
        assert_eq!(stage_for(0), stage_for(0));
    }

    #[test]
    fn two_players_cheers_never_rank_them() {
        // A child on EASY with a run of 4 beside a grown-up on HARD with 30:
        // equally warm, different lines, no run shown side by side.
        for (a, b) in [(4u32, 30u32), (30, 4), (0, 0)] {
            let (x, y) = (cheer_for(false, a, true, 0), cheer_for(false, b, true, 1));
            assert_ne!(x, y);
            assert!(
                ["Smooth moves!", "Great rhythm!"].contains(&x)
                    && ["Smooth moves!", "Great rhythm!"].contains(&y)
            );
        }
        assert_eq!(cheer_for(true, 0, true, 1), "Picture perfect!");
    }

    #[test]
    fn every_song_has_its_files() {
        for s in SONGS {
            for f in [
                format!("music_{}.ogg", s.id),
                format!("music_{}_fingerprint.txt", s.id),
                format!("music_{}_v2_normal.chart", s.id),
                format!("music_{}_v2_hard.chart", s.id),
            ] {
                assert!(
                    std::path::Path::new(&format!("{}/assets/{f}", env!("CARGO_MANIFEST_DIR")))
                        .exists(),
                    "{f}"
                );
            }
        }
    }

    #[test]
    fn every_song_has_moves_at_every_level() {
        for s in SONGS {
            let dir = format!("{}/assets", env!("CARGO_MANIFEST_DIR"));
            let fp =
                std::fs::read_to_string(format!("{dir}/music_{}_fingerprint.txt", s.id)).unwrap();
            let mut counts = Vec::new();
            for l in &LEVELS {
                let chart =
                    std::fs::read_to_string(format!("{dir}/music_{}_v2_{}.chart", s.id, l.chart))
                        .unwrap();
                counts.push(levels::moves_for(l, &chart, &fp).unwrap().0.len());
            }
            assert!(
                counts[0] >= 15 && counts[0] < counts[1] && counts[1] <= counts[2],
                "{}: {counts:?}",
                s.id
            );
        }
    }

    #[test]
    fn every_spoken_line_is_prerendered() {
        let lines = include_str!("../say-lines.txt");
        for line in HEADLINES
            .iter()
            .chain(["Let's dance!", "Strike a pose!"].iter())
        {
            assert!(
                lines.lines().any(|l| l.trim() == *line),
                "{line} not in say-lines.txt"
            );
            let clip = dadtainment_sdk::speech::clip_name(line, dadtainment_sdk::Voice::Guide);
            assert!(
                std::path::Path::new(&format!("{}/assets/{clip}", env!("CARGO_MANIFEST_DIR")))
                    .exists(),
                "{line}: {clip}"
            );
        }
    }

    #[test]
    fn halo_spots_stay_near_reach_off_the_head_and_in_the_dancers_half() {
        for dir in 0..8u8 {
            for side in [levels::Side::Left, levels::Side::Right] {
                let (end, _) = play::halo_spot(dir, side);
                let s = if side == levels::Side::Right {
                    0.19
                } else {
                    -0.19
                };
                let sh = Vec3::new(s, 1.43, 0.0);
                assert!(end.with_z(0.0).distance(sh) <= 0.62, "{dir} {side:?}");
                assert!(
                    end.with_z(0.0).distance(Vec3::new(0.0, 1.63, 0.0)) >= 0.469,
                    "{dir} {side:?}: on the head"
                );
                assert!(end.x.abs() + 0.3 < LANE * 0.5, "{dir}");
            }
        }
    }
}
