//! A song being danced: the moves flying in from the stage to a halo round
//! each dancer, judged on the players' real hand strokes (motion.rs, the
//! old Francci's slash judging), the effects of a met move in the player's
//! colour, the stage answering the music, the "Strike a pose!" moment,
//! and the HUD.
//!
//! Positive only: a move nobody met fades away quietly; the HUD counts the
//! moves met (it only goes up); no misses, grades or comparisons.

use crate::kit::*;
use crate::levels::{LEVELS, Move, Side};
use crate::motion::{self, HandMotion, Verdict};
use crate::stage::Stage;
use dadtainment_chart::v2;
use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::ui::{cream, gold};
use dadtainment_sdk::{Body, Color, Ctx, MeshId, Music, Node, Shape, Tf, Vec2, landmark};

pub const Z_HUD: f32 = 60.0;
pub const PLAYERS: usize = 2;
/// Metres between two dancers' middles.
pub const LANE: f32 = 2.5;

/// How late camera poses show the body (the old Francci's calibration):
/// ~0.09 s to the game plus ~0.02 s of the camera's exposure. The
/// simulator has almost none.
pub fn pose_lag(ctx: &Ctx) -> f32 {
    if ctx.camera() { 0.11 } else { 0.03 }
}

/// Where a player's body is in the 2D play field: the shoulders' centre
/// and the torso length (the old Francci's body_frame).
pub fn body_frame(p: &Body) -> (Vec2, f32) {
    let avg = |js: &[usize]| {
        let seen: Vec<Vec2> = js.iter().filter_map(|&i| p.joint(i)).collect();
        (!seen.is_empty()).then(|| seen.iter().copied().sum::<Vec2>() / seen.len() as f32)
    };
    let shoulders = avg(&[landmark::LEFT_SHOULDER, landmark::RIGHT_SHOULDER]);
    let hips = avg(&[landmark::LEFT_HIP, landmark::RIGHT_HIP]);
    let torso = match (shoulders, hips) {
        (Some(s), Some(h)) => s.distance(h),
        _ => 200.0,
    }
    .clamp(60.0, 400.0);
    (shoulders.or(hips).unwrap_or(Vec2::ZERO), torso)
}

/// Where a move's note waits, in the dancer's own pose space (metres from
/// the feet, a 1.75 m adult; x on screen): the end of the swing, at arm's
/// reach round the chest, a little in front of the body.
pub fn halo_spot(dir: u8, side: Side) -> (Vec3, Vec3) {
    let d = motion::arrow_dir(dir);
    let s = if side == Side::Right { 1.0 } else { -1.0 };
    let sh = Vec3::new(0.19 * s, 1.43, 0.0);
    let mut end = if d.x.abs() < 0.3 {
        Vec3::new(s * 0.46, 1.28 + d.y * 0.5, 0.0)
    } else {
        Vec3::new(d.x * 0.55, 1.28 + d.y * 0.5, 0.0)
    };
    let v = end - sh;
    if v.length() > 0.5 {
        end = sh + v.normalize() * 0.5;
    }
    // Never on the head: at least this far from its middle, out to the side.
    let head = Vec3::new(0.0, 1.63, 0.0);
    let near = (end - head).length();
    if near < 0.47 {
        let dy = end.y - head.y;
        end.x = s * (0.47f32 * 0.47 - dy * dy).max(0.0).sqrt().max(end.x.abs());
    }
    end.z = 0.25;
    let from = end - Vec3::new(d.x, d.y, 0.0) * 0.42;
    (end, from)
}

const CHEST_Y: f32 = 1.28;

struct Live {
    mv: Move,
    slot: usize,
    node: Node,
    timing: Node,
    /// The faint frame waiting where it will land, from launch.
    ghost: Node,
    /// The comet tail along its flight.
    tail: (MeshId, Node),
    met: Option<f32>,
    /// Spent by a swing the wrong way on the beat, or left unmet.
    gone: Option<f32>,
}

struct Fx {
    sparks: Node,
    flash: Option<Node>,
    ring: Node,
    trail: [MeshId; 2],
    hist: [Vec<(f32, Vec3)>; 2],
    last_hit: Option<(f32, Vec3, f32)>,
    ripple: Option<(Node, MaterialId)>,
    /// The halo spots round the dancer, breathing on the beat.
    dots: Node,
}

pub struct Round {
    pub song: usize,
    pub levels: [usize; PLAYERS],
    moves: [Vec<Move>; PLAYERS],
    cursor: [usize; PLAYERS],
    live: Vec<Live>,
    hands: [[HandMotion; 2]; PLAYERS],
    pub met: [u32; PLAYERS],
    pub best_streak: [u32; PLAYERS],
    streak: [u32; PLAYERS],
    pub duration: f32,
    beats: Vec<f32>,
    choruses: Vec<(f32, f32)>,
    pose_t: Option<f32>,
    pose_seen: bool,
    music: Option<Music>,
    start: f32,
    fx: Vec<Fx>,
    bots: [[Node; 2]; PLAYERS],
    mood: [Option<Mood>; PLAYERS],
    joy_until: [f32; PLAYERS],
    flash: (Node, MaterialId),
    pose_rings: [Node; PLAYERS],
    spark_items: Vec<Tf3>,
    hud: Vec<Node>,
    title: Node,
    count: Node,
    cue: Node,
    bar: Node,
    sent: [String; 3],
    chorus_shown: Option<bool>,
    chorus_cued: bool,
    chorus_shown_at: Option<f32>,
    pub lanes: [f32; PLAYERS],
    pub present: [bool; PLAYERS],
    said: f32,
    pub cam_punch: f32,
    pub cam_chorus: f32,
    /// The pose: how open and still each player's body was round the beat,
    /// and the verdict (shown from pose + 0.35 s).
    pose_open: [f32; PLAYERS],
    pose_still: [f32; PLAYERS],
    last_wrists: [[Option<Vec2>; 2]; PLAYERS],
    pub posed: [bool; PLAYERS],
    pose_judged: bool,
    /// Test switch `from=<secs>`: the round's clock starts this far into
    /// the song (the music still plays from its start).
    pub offset: f32,
    /// The last song time and the game time it was read at.
    clock: Option<(f32, f32)>,
    /// Each player's sway (hip speed sideways, torso lengths a second).
    sway: [f32; PLAYERS],
    last_hip: [Option<Vec2>; PLAYERS],
    sway_cued: bool,
    /// The song's poses (one before each later chorus), and the one now.
    poses: Vec<f32>,
    posed_now: [bool; PLAYERS],
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

impl Round {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        ctx: &mut Ctx,
        stage: &Stage,
        song: usize,
        title: &str,
        levels: [usize; PLAYERS],
        moves: [Vec<Move>; PLAYERS],
        fp: &v2::Fingerprint,
        music_file: &str,
        short: Option<f32>,
    ) -> Round {
        let look = &stage.look;
        let choruses: Vec<(f32, f32)> = fp
            .sections
            .iter()
            .filter(|s| s.chorus)
            .map(|s| (s.start, s.end))
            .collect();
        let duration = short.unwrap_or(fp.duration).min(fp.duration);
        // The pose: on the beat just before the second chorus (or two
        // thirds through a song with one), never in the last 15 s.
        let pose_at = choruses.get(1).map(|c| c.0).unwrap_or(duration * 0.66);
        let beat_before = |t: f32| fp.beats.iter().rev().find(|&&b| b < t - 0.05).copied();
        let mut poses: Vec<f32> = beat_before(pose_at)
            .into_iter()
            .filter(|&p| p > 12.0 && p < duration - 15.0)
            .collect();
        // A second pose before the final chorus, when it is well apart.
        if let Some(last) = choruses.last().map(|c| c.0) {
            if let Some(p2) = beat_before(last).filter(|&p| p < duration - 15.0) {
                if poses.first().is_some_and(|&p1| p2 - p1 > 25.0) {
                    poses.push(p2);
                }
            }
        }
        let pose_t = None;
        // No moves round a pose (its cue, the pose, the flash).
        let moves = moves.map(|m| {
            m.into_iter()
                .filter(|x| {
                    poses.iter().all(|&p| x.time < p - 2.4 || x.time > p + 1.6)
                        && x.time < duration - 0.8
                })
                .collect::<Vec<_>>()
        });
        let mut fx = Vec::new();
        let ring_mesh = look.notes.ring_mesh;
        for slot in 0..PLAYERS {
            let b = &look.burst;
            let items: Vec<Tf3> = (0..b.count * 2)
                .map(|_| Tf3 {
                    scale: Vec3::ZERO,
                    ..Tf3::IDENTITY
                })
                .collect();
            let sparks = ctx.instances3d(
                b.mesh,
                b.mats[slot],
                None,
                &items,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            );
            let flash = b.flash.map(|f| {
                let q = ctx.mesh3d(&Mesh3::quad(1.0, 1.0));
                ctx.spawn3d_with(
                    Some(q),
                    Some(f[slot]),
                    None,
                    Tf3 {
                        scale: Vec3::ZERO,
                        ..Tf3::IDENTITY
                    },
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    1,
                )
            });
            let ring = ctx.spawn3d_with(
                Some(ring_mesh),
                Some(look.notes.ring[slot]),
                None,
                Tf3 {
                    scale: Vec3::ZERO,
                    ..Tf3::IDENTITY
                },
                op::NODEF_VISIBLE,
                1,
            );
            let trail = [
                ctx.mesh3d(&Mesh3::quad(0.001, 0.001)),
                ctx.mesh3d(&Mesh3::quad(0.001, 0.001)),
            ];
            for m in trail {
                ctx.spawn3d_with(
                    Some(m),
                    Some(stage.trail_mats[slot]),
                    None,
                    Tf3::IDENTITY,
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    1,
                );
            }
            let ripple = look.react.ripple.map(|(m, _, _)| {
                let mat = ctx.material3d(&Pbr {
                    fog: false,
                    ..Pbr::glow(crate::player_color(slot), 3.0)
                });
                (
                    ctx.spawn3d_with(
                        Some(m),
                        Some(mat),
                        None,
                        Tf3 {
                            scale: Vec3::ZERO,
                            ..Tf3::IDENTITY
                        },
                        op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                        1,
                    ),
                    mat,
                )
            });
            let dot = ctx.mesh3d(&disc(1.0, 20));
            let dots = ctx.instances3d(
                dot,
                look.notes.ghost_mats[slot],
                None,
                &[Tf3 {
                    scale: Vec3::ZERO,
                    ..Tf3::IDENTITY
                }; 8],
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            );
            fx.push(Fx {
                sparks,
                flash,
                ring,
                trail,
                hist: [Vec::new(), Vec::new()],
                last_hit: None,
                ripple,
                dots,
            });
        }
        let fm = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            depth_write: false,
            depth_test: false,
            fog: false,
            double_sided: true,
            params: &[[0.0, 0.0, 0.0, 1.0]],
            ..ShaderMat::new(ShaderSrc::Inline(crate::shaders::FLAT_ADD))
        });
        let q = ctx.mesh3d(&Mesh3::quad(4.0, 4.0));
        let fnode = ctx.spawn3d_with(
            Some(q),
            Some(fm),
            Some(CAMERA),
            Tf3::at(0.0, 0.0, -0.5),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let thin = ctx.mesh3d(&torus(1.0, 0.012, 96, 6));
        let pr = ctx.material3d(&Pbr {
            fog: false,
            ..Pbr::glow(Color::WHITE, 4.0)
        });
        let pose_rings = std::array::from_fn(|_| {
            ctx.spawn3d_with(
                Some(thin),
                Some(pr),
                None,
                Tf3 {
                    scale: Vec3::ZERO,
                    ..Tf3::IDENTITY
                },
                op::NODEF_VISIBLE,
                1,
            )
        });
        let bots = std::array::from_fn(|_| {
            std::array::from_fn(|_| ctx.spawn_empty(None, Tf::at(0.0, 3000.0, 0.0)))
        });
        // HUD: the song and level, the moves met (only goes up), progress.
        let field = ctx.field();
        let (hw, hh) = (field.x * 0.5, field.y * 0.5);
        let mut hud = Vec::new();
        let title_n = ctx.spawn_text(
            title,
            40.0,
            Color::WHITE,
            4.0,
            None,
            Tf::at(-hw + 250.0, hh - 52.0, Z_HUD),
        );
        let count = ctx.spawn_text(
            "",
            34.0,
            gold(),
            3.0,
            None,
            Tf::at(-hw + 250.0, hh - 100.0, Z_HUD),
        );
        // The cue words sit in the top band, above any move.
        let cue = ctx.spawn_text(
            "",
            62.0,
            Color::WHITE,
            5.0,
            None,
            Tf::at(0.0, hh - 112.0, Z_HUD + 1.0),
        );
        let mut track = Shape::new();
        track.rounded_rect(
            Vec2::ZERO,
            Vec2::new(760.0, 8.0),
            4.0,
            Color::srgba(1.0, 1.0, 1.0, 0.22),
            Color::srgba(1.0, 1.0, 1.0, 0.12),
        );
        let tm = ctx.mesh(&track, false);
        hud.push(ctx.spawn_mesh(tm, None, Tf::at(0.0, hh - 40.0, Z_HUD)));
        let mut fill = Shape::new();
        fill.rounded_rect(
            Vec2::new(0.5, 0.0),
            Vec2::new(1.0, 8.0),
            0.0,
            Color::srgb(0.55, 0.85, 1.0),
            Color::srgb(1.0, 0.55, 0.85),
        );
        let fmh = ctx.mesh(&fill, false);
        let bar = ctx.spawn_mesh(
            fmh,
            None,
            Tf::at(-380.0, hh - 40.0, Z_HUD + 0.1).scaled_xy(Vec2::new(0.0, 1.0)),
        );
        hud.push(bar);
        let music = Some(ctx.music(music_file, 0.85, false));
        let start = ctx.time() + if ctx.phone() { 0.06 } else { 0.03 };
        ctx.log(&format!(
            "francci-redux: {} on {} at {} ({} moves)",
            title,
            stage.kind.name(),
            levels.map(|l| LEVELS[l].name).join("/"),
            moves[0].len()
        ));
        Round {
            song,
            levels,
            moves,
            cursor: [0; PLAYERS],
            live: Vec::new(),
            hands: Default::default(),
            met: [0; PLAYERS],
            best_streak: [0; PLAYERS],
            streak: [0; PLAYERS],
            duration,
            beats: fp.beats.clone(),
            choruses,
            pose_t,
            pose_seen: false,
            music,
            start,
            fx,
            bots,
            mood: [None; PLAYERS],
            joy_until: [0.0; PLAYERS],
            flash: (fnode, fm),
            pose_rings,
            spark_items: Vec::new(),
            hud,
            title: title_n,
            count,
            cue,
            bar,
            sent: Default::default(),
            chorus_shown: None,
            chorus_cued: false,
            chorus_shown_at: None,
            lanes: [0.0; PLAYERS],
            present: [false; PLAYERS],
            said: -100.0,
            cam_punch: 0.0,
            cam_chorus: 0.0,
            offset: 0.0,
            clock: None,
            sway: [0.0; PLAYERS],
            last_hip: [None; PLAYERS],
            sway_cued: false,
            poses,
            posed_now: [false; PLAYERS],
            pose_open: [0.0; PLAYERS],
            pose_still: [0.0; PLAYERS],
            last_wrists: [[None; 2]; PLAYERS],
            posed: [false; PLAYERS],
            pose_judged: false,
        }
    }

    /// Song seconds (the music's own position once it plays).
    /// Song seconds: the game's own clock, steady and never going back,
    /// gently pulled onto the music's position (which an audio device
    /// reports in coarse steps). Judging, notes and bots all read this, so
    /// a frame rate of 30 or 150 judges the same.
    pub fn song_time(&mut self, ctx: &Ctx) -> f32 {
        let now = ctx.time();
        let raw = self.offset
            + match self.music.and_then(|m| ctx.music_position(m)) {
                Some((p, true)) => p,
                _ => now - self.start,
            };
        let s = match self.clock {
            Some((prev, at)) => {
                let ahead = prev + (now - at).max(0.0);
                let err = raw - ahead;
                // A big jump (a pause, a slow start): take it; else ease in.
                let t = if err.abs() > 0.25 {
                    raw
                } else {
                    ahead + err * 0.1
                };
                t.max(prev)
            }
            None => raw,
        };
        self.clock = Some((s, now));
        s
    }

    pub fn total(&self) -> u32 {
        self.met.iter().sum()
    }

    pub fn despawn(self, ctx: &mut Ctx) {
        if let Some(m) = self.music {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        for l in self.live {
            ctx.despawn(l.node);
            ctx.despawn(l.ghost);
            ctx.despawn(l.tail.1);
        }
        for f in self.fx {
            ctx.despawn(f.sparks);
            if let Some(n) = f.flash {
                ctx.despawn(n);
            }
            ctx.despawn(f.ring);
            if let Some((n, _)) = f.ripple {
                ctx.despawn(n);
            }
            ctx.despawn(f.dots);
            for m in f.trail {
                ctx.replace_mesh3d(m, &Mesh3::quad(0.001, 0.001));
            }
        }
        ctx.despawn(self.flash.0);
        for n in self.pose_rings {
            ctx.despawn(n);
        }
        for b in self.bots.iter().flatten() {
            ctx.despawn(*b);
        }
        for n in self
            .hud
            .into_iter()
            .chain([self.title, self.count, self.cue])
        {
            ctx.despawn(n);
        }
        for slot in 0..PLAYERS {
            ctx.avatar_mood(slot, Mood::Auto, 0.4);
        }
    }

    fn text(&mut self, ctx: &mut Ctx, i: usize, t: &str) {
        if self.sent[i] != t {
            let n = [self.count, self.cue, self.title][i];
            ctx.set_text(n, t);
            self.sent[i] = t.to_string();
        }
    }

    /// The dancer's chest and size in the scene (from where the core drew
    /// the avatar; the lane and an adult's proportions until then).
    fn body3d(ctx: &Ctx, slot: usize, lane: f32) -> (Vec3, f32) {
        match (
            ctx.avatar_joint(slot, op::JOINT_CHEST),
            ctx.avatar_joint(slot, op::JOINT_LEFT_SHOULDER),
            ctx.avatar_joint(slot, op::JOINT_RIGHT_SHOULDER),
        ) {
            (Some(c), Some(l), Some(r)) => {
                let k = (l.distance(r) / 0.38).clamp(0.55, 1.3);
                (Vec3::new(c.x, c.y.max(0.6), 0.0), k)
            }
            _ => (Vec3::new(lane, CHEST_Y, 0.0), 1.0),
        }
    }

    /// One frame. Returns true when the song is over.
    pub fn update(&mut self, ctx: &mut Ctx, stage: &Stage, cam: &Camera3) -> bool {
        let s = self.song_time(ctx);
        let seen = s - pose_lag(ctx);
        let now = ctx.time();
        let look = &stage.look;
        let cpos = cam.pos;
        // Who dances, where.
        let present: Vec<usize> = (0..PLAYERS).filter(|&p| ctx.player(p).is_some()).collect();
        self.present = [false; PLAYERS];
        for &p in &present {
            self.present[p] = true;
        }
        let n = present.len().max(1);
        for (i, &slot) in present.iter().enumerate() {
            self.lanes[slot] = (i as f32 - (n as f32 - 1.0) * 0.5) * LANE;
        }

        // Launch the moves that come into view (each player's own list).
        for slot in 0..PLAYERS {
            let approach = LEVELS[self.levels[slot]].approach;
            while self.cursor[slot] < self.moves[slot].len()
                && self.moves[slot][self.cursor[slot]].time - approach <= s
            {
                let mv = self.moves[slot][self.cursor[slot]];
                self.cursor[slot] += 1;
                if !self.present[slot] || mv.time < s - 0.2 {
                    continue;
                }
                let nl = &look.notes;
                let hidden = Tf3 {
                    scale: Vec3::ZERO,
                    ..Tf3::IDENTITY
                };
                let g = ctx.spawn3d(None, None, None, hidden);
                let arrow = 90.0 - mv.dir as f32 * 45.0;
                let fam = crate::stage::family_of(arrow);
                ctx.spawn3d_with(
                    Some(nl.glyph),
                    Some(nl.glyph_mats[fam]),
                    Some(g),
                    Tf3::at(0.0, -0.02, 0.02),
                    op::NODEF_VISIBLE,
                    1,
                );
                ctx.spawn3d_with(
                    Some(nl.frame),
                    Some(nl.frame_mats[slot]),
                    Some(g),
                    Tf3::IDENTITY,
                    op::NODEF_VISIBLE,
                    1,
                );
                if let Some(st) = nl.streak {
                    ctx.spawn3d_with(
                        Some(st),
                        Some(nl.tail_mats[fam]),
                        Some(g),
                        Tf3::IDENTITY,
                        op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                        1,
                    );
                }
                let tm = nl.timing.unwrap_or(nl.ring[slot]);
                let timing = ctx.spawn3d_with(
                    Some(nl.ring_mesh),
                    Some(tm),
                    Some(g),
                    hidden,
                    op::NODEF_VISIBLE,
                    1,
                );
                let ghost = ctx.spawn3d_with(
                    Some(nl.frame),
                    Some(nl.ghost_mats[slot]),
                    None,
                    hidden,
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    1,
                );
                let tail_mesh = ctx.mesh3d(&Mesh3::quad(0.001, 0.001));
                let tail = ctx.spawn3d_with(
                    Some(tail_mesh),
                    Some(nl.tail_mats[fam]),
                    None,
                    Tf3::IDENTITY,
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    1,
                );
                self.live.push(Live {
                    mv,
                    slot,
                    node: g,
                    timing,
                    ghost,
                    tail: (tail_mesh, tail),
                    met: None,
                    gone: None,
                });
            }
        }

        // Judge the hands' strokes against the waiting moves.
        let mut hits: Vec<(usize, usize, f32)> = Vec::new();
        for &slot in &present {
            let Some(body) = ctx.player(slot) else {
                continue;
            };
            let (origin, torso) = body_frame(&body);
            let window = LEVELS[self.levels[slot]].window;
            for (i, j) in [landmark::LEFT_WRIST, landmark::RIGHT_WRIST]
                .into_iter()
                .enumerate()
            {
                let h = body.joint(j);
                let Some(stroke) = self.hands[slot][i].push(seen, h.map(|h| (h - origin) / torso))
                else {
                    continue;
                };
                if self.hands[slot][i].flailing(stroke.t1) {
                    self.hands[slot][i].record(&stroke, false);
                    continue;
                }
                let mut best: Option<(usize, f32)> = None;
                let mut spoil: Option<usize> = None;
                for (k, l) in self.live.iter().enumerate() {
                    if l.slot != slot
                        || l.met.is_some()
                        || l.gone.is_some()
                        || hits.iter().any(|h| h.1 == k)
                    {
                        continue;
                    }
                    match motion::swing_verdict_within(
                        &stroke,
                        motion::arrow_dir(l.mv.dir),
                        l.mv.time,
                        window,
                    ) {
                        Verdict::Hit(dt) if best.is_none_or(|b| dt.abs() < b.1.abs()) => {
                            best = Some((k, dt))
                        }
                        Verdict::Spoil => spoil = spoil.or(Some(k)),
                        _ => {}
                    }
                }
                self.hands[slot][i].record(&stroke, best.is_some());
                if ctx.arg("judgelog") == Some("1") {
                    let near = self
                        .live
                        .iter()
                        .filter(|l| l.slot == slot)
                        .map(|l| stroke.t_peak - l.mv.time)
                        .min_by(|a, b| a.abs().total_cmp(&b.abs()));
                    let msg = format!(
                        "francci-redux: stroke {} hand {i} peak {:.2} len {:.2} dir ({:.2},{:.2}) speed {:.1} nearest {:?} met {}",
                        ["Red", "Blue"][slot],
                        stroke.t_peak,
                        stroke.len(),
                        stroke.dir().x,
                        stroke.dir().y,
                        stroke.peak,
                        near.map(|d| (d * 100.0).round() / 100.0),
                        best.is_some()
                    );
                    ctx.log(&msg);
                }
                if let Some((k, dt)) = best {
                    hits.push((slot, k, dt));
                } else if let Some(k) = spoil {
                    self.live[k].gone = Some(s);
                }
            }
        }
        for (slot, k, _dt) in hits {
            let l = &mut self.live[k];
            l.met = Some(s.max(l.mv.time - 0.1));
            self.met[slot] += 1;
            self.streak[slot] += 1;
            self.best_streak[slot] = self.best_streak[slot].max(self.streak[slot]);
            self.joy_until[slot] = s + 0.7;
            let (chest, kk) = Self::body3d(ctx, slot, self.lanes[slot]);
            let (end, _) = halo_spot(l.mv.dir, l.mv.side);
            let at = chest + (end - Vec3::new(0.0, CHEST_Y, 0.0)) * kk;
            self.fx[slot].last_hit = Some((s, at, 1.0));
            let fam = crate::stage::family_of(90.0 - l.mv.dir as f32 * 45.0);
            crate::sfx(
                ctx,
                &format!("fr_hit{fam}.wav"),
                if l.mv.pair { 0.32 } else { 0.42 },
            );
        }

        // Place the moves: fly in, rest on the beat, pop when met, fade when not.
        let mut world_hit = 0.0f32;
        let mut done = Vec::new();
        for (k, l) in self.live.iter_mut().enumerate() {
            let lvl = &LEVELS[self.levels[l.slot]];
            let (chest, kk) = Self::body3d(ctx, l.slot, self.lanes[l.slot]);
            let (end, from_rel) = halo_spot(l.mv.dir, l.mv.side);
            let spot = chest + (end - Vec3::new(0.0, CHEST_Y, 0.0)) * kk;
            // Each player's notes come from their own side of the set.
            let src = look.source + Vec3::new(self.lanes[l.slot] * 3.0, 0.0, 0.0);
            let duo = self.present.iter().filter(|p| **p).count() > 1;
            let u = ((s - (l.mv.time - lvl.approach)) / lvl.approach).clamp(0.0, 1.0);
            let tt = u * u * (1.6 - 0.6 * u);
            let ctrl = (src + spot) * 0.5 + Vec3::new(0.0, 1.2, 0.0);
            let q = 1.0 - tt;
            let bez = |tt: f32| {
                let q = 1.0 - tt;
                src * q * q + ctrl * 2.0 * q * tt + spot * tt * tt
            };
            let p = src * q * q + ctrl * 2.0 * q * tt + spot * tt * tt;
            // Readable from launch: half size at the far end, full on landing.
            let mut scale = (0.55 + 0.45 * tt.powf(1.2))
                * look.notes.size
                * lvl.size
                * 0.95
                * kk.max(0.8)
                * if duo { 1.15 } else { 1.0 };
            let flying = u < 1.0 && l.met.is_none() && l.gone.is_none();
            let tail = if flying && u > 0.02 {
                let pts: Vec<Vec3> = (0..10)
                    .map(|i| {
                        let uu = (u - i as f32 * 0.02).max(0.0);
                        bez(uu * uu * (1.6 - 0.6 * uu))
                    })
                    .collect();
                ribbon(&pts, 0.07 * scale / 0.5, cpos)
            } else {
                Mesh3::quad(0.001, 0.001)
            };
            ctx.replace_mesh3d(l.tail.0, &tail);
            // The ghost: small, from halfway in, and never over the body
            // (spots beside the hips or the chest show none).
            let on_body = end.x.abs() < 0.47 && end.y < 1.75;
            let ghost_on =
                l.met.is_none() && l.gone.is_none() && s < l.mv.time && u >= 0.5 && !on_body;
            let gs = if ghost_on {
                look.notes.size * lvl.size * 0.42 * kk.max(0.8) * smooth((u - 0.5) / 0.15)
            } else {
                0.0
            };
            ctx.set_transform3d(
                l.ghost,
                Tf3 {
                    pos: spot - Vec3::Z * 0.02,
                    rot: face_to(spot, cpos)
                        * Quat::from_rotation_z(
                            (90.0 - l.mv.dir as f32 * 45.0 - 90.0).to_radians(),
                        ),
                    scale: Vec3::splat(gs),
                },
            );
            let arrow = 90.0 - l.mv.dir as f32 * 45.0;
            let rot = face_to(p, cpos) * Quat::from_rotation_z((arrow - 90.0).to_radians());
            let late = l.mv.time + lvl.window + 0.45;
            if let Some(m) = l.met {
                let age = s - m;
                scale *= 1.0 + age * 3.0;
                if age > 0.14 {
                    done.push(k);
                }
                world_hit = world_hit.max(1.0 - age);
            } else if l.gone.is_none() && s > late {
                l.gone = Some(s);
                // A miss ends nobody's streak on screen; it just resets quietly.
            }
            if let Some(g) = l.gone {
                let age = s - g;
                scale *= (1.0 - age / 0.35).max(0.0);
                if age > 0.35 {
                    done.push(k);
                }
            }
            ctx.set_transform3d(
                l.node,
                Tf3 {
                    pos: p,
                    rot,
                    scale: Vec3::splat(scale),
                },
            );
            let close = ((s - (l.mv.time - 0.85)) / 0.85).clamp(0.0, 1.0);
            let r = if l.met.is_some() || l.gone.is_some() || s < l.mv.time - 0.85 {
                0.0
            } else if s < l.mv.time {
                0.3 + 0.32 * (1.0 - close)
            } else {
                0.3
            };
            ctx.set_transform3d(l.timing, Tf3::at(0.0, 0.0, 0.02).scaled(r));
            let _ = from_rel;
        }
        done.sort_unstable();
        done.dedup();
        for k in done.into_iter().rev() {
            let l = self.live.remove(k);
            if l.met.is_none() {
                self.streak[l.slot] = 0;
            }
            ctx.despawn(l.node);
            ctx.despawn(l.ghost);
            ctx.despawn(l.tail.1);
        }

        // Desktop bots: a hand at the swing's start, then along it on the beat.
        for &slot in &present {
            let Some(body) = ctx.player(slot) else {
                continue;
            };
            let (o, torso) = body_frame(&body);
            let mut used = [false; 2];
            for l in self
                .live
                .iter()
                .filter(|l| l.slot == slot && l.met.is_none() && l.gone.is_none())
            {
                let left = l.mv.time - s;
                if !(-0.12..0.45).contains(&left) {
                    continue;
                }
                let h = if l.mv.side == Side::Right { 1 } else { 0 };
                if used[h] {
                    continue;
                }
                used[h] = true;
                let want = motion::arrow_dir(l.mv.dir);
                let zone = o + Vec2::new(if h == 1 { 0.9 } else { -0.9 }, 0.0) * torso;
                let at = if left > 0.04 {
                    zone - want * 0.5 * torso
                } else {
                    zone + want * 0.5 * torso
                };
                ctx.set_transform(self.bots[slot][h], Tf::at_v(at, 0.0));
                ctx.bot_reach(self.bots[slot][h], h == 1, now + 0.05);
            }
        }

        // Effects per player: burst, flash, ring, ripple, trails.
        for slot in 0..PLAYERS {
            let b = &look.burst;
            let wrists = [
                ctx.avatar_joint(slot, op::JOINT_LEFT_WRIST),
                ctx.avatar_joint(slot, op::JOINT_RIGHT_WRIST),
            ];
            let fx = &mut self.fx[slot];
            if let Some((h, w, big)) = fx.last_hit {
                let age = s - h;
                let facing = face_to(w, cpos);
                let alive = age < 0.55;
                self.spark_items.clear();
                let mut rng = Rng(7 + slot as u32 * 31 + (h * 100.0) as u32);
                for i in 0..b.count * 2 {
                    let a =
                        i as f32 / (b.count * 2) as f32 * std::f32::consts::TAU + rng.r(-0.2, 0.2);
                    let r = b.radius * big * (0.35 + 1.1 * ease_out(age / 0.5)) * rng.r(0.6, 1.0);
                    let off = facing * Vec3::new(a.cos() * r, a.sin() * r, rng.r(-0.05, 0.1));
                    let sz = if alive && i < if big > 1.5 { b.count * 2 } else { b.count } {
                        b.size * rng.r(0.5, 1.2) * (1.0 - age / 0.55).max(0.0) * big.sqrt()
                    } else {
                        0.0
                    };
                    self.spark_items.push(Tf3 {
                        pos: w + off,
                        rot: facing * Quat::from_rotation_z(rng.r(0.0, 1.5) + age * 3.0),
                        scale: Vec3::splat(sz),
                    });
                }
                ctx.set_instances3d(fx.sparks, 0, &self.spark_items);
                if let Some(f) = fx.flash {
                    let k = (1.0 - age / 0.3).max(0.0);
                    ctx.set_transform3d(
                        f,
                        Tf3 {
                            pos: w + (cpos - w).normalize() * 0.05,
                            rot: facing,
                            scale: Vec3::splat(b.radius * big.min(1.2) * 2.2 * k.sqrt()),
                        },
                    );
                }
                let rk = if age < 0.4 { 0.4 + age * 1.6 } else { 0.0 };
                ctx.set_transform3d(
                    fx.ring,
                    Tf3 {
                        pos: w,
                        rot: facing,
                        scale: Vec3::splat(b.radius * big.min(1.5) * rk),
                    },
                );
                if let Some((rn, rm)) = fx.ripple {
                    let ra = age / 0.9;
                    // Alone: across the stage; two: inside your own half.
                    let reach = if present.len() > 1 { 0.8 } else { 4.0 };
                    let sc = if ra < 1.0 {
                        (0.6 + 3.4 * ease_out(ra)).min(reach)
                    } else {
                        0.0
                    };
                    ctx.set_transform3d(
                        rn,
                        Tf3 {
                            pos: Vec3::new(self.lanes[slot], 0.012, 0.0),
                            rot: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
                            scale: Vec3::new(sc * 1.4, sc, 1.0),
                        },
                    );
                    let k = (1.0 - ra).clamp(0.0, 1.0) * 3.0;
                    let c = crate::player_color(slot).to_linear_array();
                    ctx.set_params(rm, 1, &[[c[0] * k, c[1] * k, c[2] * k, 1.0]]);
                }
            }
            // Ribbons from the hands' recent path (where the core drew them).
            for hand in 0..2 {
                let hist = &mut fx.hist[hand];
                if let Some(w) = wrists[hand].filter(|_| self.present[slot]) {
                    hist.insert(0, (s, w));
                }
                hist.retain(|(ht, _)| s - ht < 0.28 && s >= *ht);
                let pts: Vec<Vec3> = hist.iter().map(|(_, p)| *p).collect();
                let len: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
                let mesh = if pts.len() >= 3 && len > 0.25 {
                    ribbon(&pts, look.trail_w * 1.5, cpos)
                } else {
                    Mesh3::quad(0.001, 0.001)
                };
                ctx.replace_mesh3d(fx.trail[hand], &mesh);
            }
        }

        // The pose: a cue, a closing ring, the pose on the beat, a photo
        // flash. The body decides the praise: open (hands wide or up, a wide
        // stance) and held still round the beat is a real pose.
        let mut flare = 0.0;
        let mut cue_text = String::new();
        self.cam_punch = 0.0;
        let current = self
            .poses
            .iter()
            .copied()
            .find(|&p| s >= p - 2.2 && s < p + 2.0);
        if current != self.pose_t {
            self.pose_t = current;
            self.pose_seen = false;
            self.pose_judged = false;
            self.pose_open = [0.0; PLAYERS];
            self.pose_still = [0.0; PLAYERS];
            self.posed_now = [false; PLAYERS];
        }
        if let Some(pt) = self.pose_t {
            let cue = s >= pt - 2.0 && s < pt;
            flare = if s >= pt {
                (1.0 - (s - pt) / 0.6).clamp(0.0, 1.0)
            } else {
                0.0
            };
            self.cam_punch = smooth((s - pt) / 0.15) * (1.0 - smooth((s - pt - 1.3) / 0.5));
            if cue {
                cue_text = "Strike a pose!".into();
                if now - self.said > 20.0 && !self.pose_seen {
                    crate::say(ctx, "Strike a pose!");
                    self.said = now;
                }
            }
            // Watch the bodies round the beat.
            if s >= pt - 0.45 && s < pt + 0.35 {
                for &slot in &present {
                    let Some(body) = ctx.player(slot) else {
                        continue;
                    };
                    let (o, torso) = body_frame(&body);
                    let lw = body.joint(landmark::LEFT_WRIST);
                    let rw = body.joint(landmark::RIGHT_WRIST);
                    let spread = match (lw, rw) {
                        (Some(a), Some(b)) => (a.x - b.x).abs() / torso,
                        _ => 0.0,
                    };
                    let raised = [lw, rw]
                        .iter()
                        .flatten()
                        .filter(|w| w.y > o.y + 0.15 * torso)
                        .count() as f32;
                    let stance = match (
                        body.joint(landmark::LEFT_ANKLE),
                        body.joint(landmark::RIGHT_ANKLE),
                    ) {
                        (Some(a), Some(b)) => (a.x - b.x).abs() / torso,
                        _ => 0.0,
                    };
                    let open = ((spread - 0.9) / 1.0).clamp(0.0, 1.0).max(raised * 0.5)
                        + ((stance - 0.6) / 0.6).clamp(0.0, 0.3);
                    // Still: the hands barely moving (torso lengths a second).
                    let dt = ctx.dt().max(1e-3);
                    let speed = [lw, rw]
                        .iter()
                        .zip(self.last_wrists[slot].iter())
                        .filter_map(|(w, l)| Some(w.as_ref()?.distance(*l.as_ref()?) / torso / dt))
                        .fold(0.0f32, f32::max);
                    self.last_wrists[slot] = [lw, rw];
                    if speed < 1.6 {
                        self.pose_still[slot] += dt;
                        self.pose_open[slot] = self.pose_open[slot].max(open.min(1.0));
                    } else {
                        self.pose_still[slot] = 0.0;
                    }
                    if self.pose_still[slot] >= 0.2 && self.pose_open[slot] >= 0.55 {
                        self.posed_now[slot] = true;
                        self.posed[slot] = true;
                    }
                }
            }
            if s >= pt && !self.pose_seen {
                self.pose_seen = true;
                crate::sfx(ctx, "fr_pose.wav", 0.6);
            }
            if cue && !self.pose_seen && now - self.said > 20.0 {
                // (The spoken cue is above; this keeps a second pose quiet
                // when the first was under 20 s ago.)
            }
            if s >= pt + 0.35 && !self.pose_judged {
                self.pose_judged = true;
                for &slot in &present {
                    let (chest, _) = Self::body3d(ctx, slot, self.lanes[slot]);
                    let big = if self.posed_now[slot] { 1.0 } else { 0.55 }
                        * if present.len() > 1 { 1.8 } else { 2.6 };
                    self.fx[slot].last_hit = Some((s, chest + Vec3::new(0.0, -0.1, 0.2), big));
                    self.joy_until[slot] = s + if self.posed_now[slot] { 1.6 } else { 0.8 };
                }
                ctx.log(&format!(
                    "francci-redux: pose at {pt:.1} s {:?} (open {:?})",
                    self.posed_now, self.pose_open
                ));
            }
            if s >= pt + 0.35 && s < pt + 1.9 {
                let n_posed = present.iter().filter(|&&p| self.posed_now[p]).count();
                cue_text = if n_posed > 0 {
                    "Fabulous pose!".into()
                } else {
                    "Nice groove!".into()
                };
            }
            // Desktop bots strike a pose: arms out wide, a little up (a ta-da;
            // not the V over the head, which is the core's take-over).
            if s >= pt - 0.6 && s < pt + 0.9 {
                for &slot in &present {
                    let Some(body) = ctx.player(slot) else {
                        continue;
                    };
                    let (o, torso) = body_frame(&body);
                    for h in 0..2 {
                        let side = if h == 1 { 1.0 } else { -1.0 };
                        ctx.set_transform(
                            self.bots[slot][h],
                            Tf::at_v(o + Vec2::new(side * 1.3, 0.35) * torso, 0.0),
                        );
                        ctx.bot_reach(self.bots[slot][h], h == 1, now + 0.05);
                    }
                }
            }
            for slot in 0..PLAYERS {
                let u = (s - (pt - 1.7)) / 1.7;
                let size = if present.len() > 1 { 0.62 } else { 1.0 };
                let sc = if !(0.0..1.0).contains(&u) || !self.present[slot] {
                    0.0
                } else {
                    (2.4 - 1.35 * u) * size
                };
                let c = Vec3::new(self.lanes[slot], 1.0, 0.15);
                ctx.set_transform3d(
                    self.pose_rings[slot],
                    Tf3 {
                        pos: c,
                        rot: face_to(c, cpos),
                        scale: Vec3::new(sc * 0.75, sc, sc),
                    },
                );
            }
        }
        let fk = flare * flare * 0.015;
        ctx.set_params(self.flash.1, 0, &[[fk, fk, fk, 1.0]]);

        // The world answers: beat pulse, chorus bloom, hits, the pose.
        let r = &look.react;
        let bi = self.beats.partition_point(|&b| b <= s);
        let last_beat = bi.checked_sub(1).map(|i| self.beats[i]).unwrap_or(s - 1.0);
        let pulse = (-(s - last_beat) * 7.0).exp();
        let chorus_start = self
            .choruses
            .iter()
            .find(|c| s >= c.0 && s < c.1)
            .map(|c| c.0);
        let chorus = chorus_start.is_some();
        let cho = chorus_start.map_or(0.0, |c| smooth((s - c) / 1.2));
        self.cam_chorus = cho;
        if self.chorus_shown != Some(chorus) {
            for (i, nd) in r.chorus_on.iter().enumerate() {
                // At Low, every other one stays off.
                ctx.set_visible(*nd, chorus && !(stage.low && i % 2 == 1));
            }
            if chorus && self.chorus_shown.is_some() {
                crate::sfx(ctx, "fr_chorus.wav", 0.45);
            }
            self.chorus_shown = Some(chorus);
        }
        if let Some(c) = chorus_start {
            // Once, when nothing else is being said (the pose comes first).
            if !self.chorus_cued && s - c < 4.0 && cue_text.is_empty() {
                cue_text = "Here comes the chorus!".into();
                self.chorus_shown_at.get_or_insert(s);
            }
            if self.chorus_shown_at.is_some_and(|t| s - t > 1.6) || s - c >= 4.0 {
                self.chorus_cued = true;
            }
        }
        let boost = 0.7 + 0.45 * pulse + 0.5 * world_hit.min(0.6) + 0.7 * flare;
        for (mat, idx, base, vg, cg) in &r.beat {
            let g = (vg + (cg - vg) * cho) * boost;
            ctx.set_params(
                *mat,
                *idx,
                &[[base[0] * g, base[1] * g, base[2] * g, base[3]]],
            );
        }
        for (i, (nd, base, h)) in r.bars.iter().enumerate() {
            let e = 0.5 + 0.5 * (s * 5.3 + i as f32 * 1.7).sin() * (s * 2.1 + i as f32 * 0.6).cos();
            let lvl = h
                * (0.15 + (0.35 + 0.65 * cho) * (0.35 + 0.65 * e) * (0.7 + 0.6 * pulse))
                * (1.0 + flare);
            ctx.set_transform3d(
                *nd,
                Tf3 {
                    scale: Vec3::new(1.0, lvl.max(0.02), 1.0),
                    ..*base
                },
            );
        }
        let nch = r.chase.len().max(1);
        for (j, (mat, idx, base)) in r.chase.iter().enumerate() {
            let lit = bi % nch == j;
            let g = (0.05 + if lit { 1.3 * pulse + 0.15 } else { 0.0 }) * (0.7 + 0.5 * cho)
                + flare * 1.5;
            ctx.set_params(
                *mat,
                *idx,
                &[[base[0] * g, base[1] * g, base[2] * g, base[3]]],
            );
        }
        ctx.post3d(&Post {
            tonemap: stage.tonemap(),
            exposure_ev: 0.0,
            bloom: r.bloom.0 + (r.bloom.1 - r.bloom.0) * cho + 0.06 * flare,
            bloom_boost: 0.7,
            bloom_threshold: 0.0,
        });

        // Swaying to the music (the hips moving sideways or bouncing) is
        // answered: the halo spots swell and glow. Unjudged, never counted:
        // something to do between moves, above all on EASY.
        let dt_s = ctx.dt().max(1e-3);
        for &slot in &present {
            let Some(body) = ctx.player(slot) else {
                continue;
            };
            let (_, torso) = body_frame(&body);
            let hip = match (
                body.joint(landmark::LEFT_HIP),
                body.joint(landmark::RIGHT_HIP),
            ) {
                (Some(a), Some(b)) => Some((a + b) * 0.5),
                _ => None,
            };
            let v = match (hip, self.last_hip[slot]) {
                (Some(h), Some(l)) => (h - l).length() / torso / dt_s,
                _ => 0.0,
            };
            self.last_hip[slot] = hip;
            let k = 1.0 - (-dt_s / 0.35).exp();
            self.sway[slot] += ((v / 0.8).min(1.0) - self.sway[slot]) * k;
        }
        let gap_ahead = present.iter().any(|&slot| {
            let next = self.moves[slot]
                .get(self.cursor[slot])
                .map_or(f32::INFINITY, |m| m.time);
            LEVELS[self.levels[slot]].min_gap >= 2.0
                && next - s > 2.2
                && self.live.iter().all(|l| l.slot != slot)
        });
        // Said once, in the quiet start of a gentle level.
        if gap_ahead && !self.sway_cued && cue_text.is_empty() && s > 2.6 {
            cue_text = "Sway to the music!".into();
            if s > 7.0 {
                self.sway_cued = true;
            }
        }
        // The halo spots breathe on the beat round each dancer.
        for &slot in &present {
            let sway = self.sway[slot];
            let (chest, kk) = Self::body3d(ctx, slot, self.lanes[slot]);
            let items: Vec<Tf3> = (0..8u8)
                .map(|dir| {
                    let side = if (1..=3).contains(&dir)
                        || (dir == 0 && slot % 2 == 1)
                        || (dir == 4 && slot % 2 == 0)
                    {
                        Side::Right
                    } else {
                        Side::Left
                    };
                    let (end, _) = halo_spot(dir, side);
                    let p = chest + (end - Vec3::new(0.0, CHEST_Y, 0.0)) * kk - Vec3::Z * 0.05;
                    Tf3 {
                        pos: p,
                        rot: face_to(p, cpos),
                        scale: Vec3::splat(0.028 * (1.0 + 0.9 * pulse) * (1.0 + 1.4 * sway)),
                    }
                })
                .collect();
            ctx.set_instances3d(self.fx[slot].dots, 0, &items);
        }
        // Faces.
        for &slot in &present {
            let want = if s < self.joy_until[slot] {
                Mood::Joy
            } else if self.pose_t.is_some_and(|p| s >= p - 1.7 && s < p) {
                Mood::Focus
            } else {
                Mood::Happy
            };
            if self.mood[slot] != Some(want) {
                ctx.avatar_mood(slot, want, if want == Mood::Joy { 0.08 } else { 0.25 });
                self.mood[slot] = Some(want);
            }
        }

        // HUD.
        let total = self.total();
        let moves = match (total, present.len() > 1) {
            // Never a zero on screen: the count shows from the first move.
            (0, _) => String::new(),
            (1, false) => "1 move".to_string(),
            (n, false) => format!("{n} moves"),
            (n, true) => format!("{n} moves together"),
        };
        self.text(ctx, 0, &moves);
        if s < 2.5 {
            cue_text = "Let's dance!".into();
        }
        self.text(ctx, 1, &cue_text);
        let progress = (s / self.duration).clamp(0.0, 1.0);
        let hh = ctx.field().y * 0.5;
        ctx.set_transform(
            self.bar,
            Tf::at(-380.0, hh - 40.0, Z_HUD + 0.1).scaled_xy(Vec2::new(760.0 * progress, 1.0)),
        );
        let _ = (cream(), self.song);
        s > self.duration + 0.6 && self.live.is_empty()
    }
}
