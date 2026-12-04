//! Splat Squad: bring the colour back to a place gone grey, together.
//!
//! One or two painters (Red and Blue) stand on the plaza, a lone painter
//! in the middle, a pair side by side, seen from behind as painters (the
//! engine's sculpted AVATAR3D, style PAINTER, comic finish), each in their
//! own colour, facing a grey place: the town square, the harbour, the
//! playground park or the castle courtyard (level.rs; picked on the
//! title's carousel). They throw paint balloons at it:
//! - **aim** by turning the body on the spot (aim.rs): an arc and a ring in
//!   their colour show where the paint will land, and a little aim assist
//!   pulls it to the nearest grey that way;
//! - **throw** (an overhand pitch, either hand: wind up by the head, then
//!   throw at the screen; a straight-down swing works too. The arm's
//!   speed is how far: a soft lob paints the plaza, a big throw reaches
//!   the walls and climbs them: gesture.rs);
//! - **paint wave** (both hands from the chest pushed straight out): a
//!   wave of their colour rolls across the plaza the way they face and
//!   breaks on a wall or the fountain;
//! - **endless paint:** each painter's tap keeps their bucket full, so
//!   there's nothing to refill (2026-11-12: every player just enjoys the
//!   game, with no extra mechanism to manage).
//!
//! Every splat stays (engine paint targets) and drips; around it the place
//! gets its colour back, spreading from the impact. The squad fills one
//! colour meter together; landmarks wake as their part gets its colour
//! (the fountain runs, flowers bloom, boats bob, swings swing, flags
//! climb). The amount to paint scales to the squad (pace.rs): once
//! they've painted it, the rest floods with colour and the round ends,
//! about two or three minutes in. No painting each other, nothing to
//! miss: every throw paints something.
//!
//! Flow: the Play Card (the SDK's shared setup, docs/SETUP.md in
//! DadTainment: take a seat; the place is the middle card of its carousel,
//! shown live behind the card, where the painters can try a few throws; a
//! raised hand starts, after the core's count-in, and each painter's
//! facing then is their straight ahead) -> Playing (at most 3 minutes; the
//! last minute is golden: mega balloons) -> Results over the place they
//! painted -> the core's end band (KEEP PLAYING: the same place again; GO
//! BACK: home). The core's back choice goes from play back to the card.
//! No end-of-game photo (2026-11-12).
//!
//! The look is the Comic Graffiti direction of the proposal: a newsprint
//! grey town, colour coming back as flat fills with inked rims, halftone
//! shade (assets/town.wgsl).

pub mod aim;
pub mod build;
pub mod castle;
pub mod fx;
pub mod gesture;
pub mod greys;
pub mod harbour;
pub mod level;
pub mod pace;
pub mod paint;
pub mod park;
pub mod props;
pub mod quality;
pub mod town;

use std::f32::consts::TAU;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::ui::{
    Announcer, Bob, CardEvent, Opt, PLAYER_COLORS, PlayCard, Step as CardStep, cream, gold, ink,
    player_light, player_name, z,
};
use dadtainment_sdk::{Color, Ctx, Game, MeshId, Node, Shape, Tf, Vec2, export_game};

use aim::Aim;
use fx::{Balloon, Drop, Hit, Wave};
use gesture::{Detector, Move};
use level::Kind;
use pace::{Bot, GOLDEN_SECS, MEGA_RADIUS, ROUND_SECS, SPLAT_RADIUS};
use paint::{PaintWorld, Stamps};
use quality::Governor;
use town::{Motion, PLAYER_Z, Pal};

/// One or two painters (Red and Blue).
const MAX_PLAYERS: usize = 2;
/// The seats, by slot (0: Red, 1: Blue).
const SLOTS: [usize; MAX_PLAYERS] = [0, 1];
/// A pair stands this far apart (m) on the plaza.
const PAIR_GAP: f32 = 2.1;
/// The painted place and the results show alone this long, then the
/// core's end band goes up over them (they stay under it).
const END_INPUT_DELAY: f32 = 2.5;
/// The card's goal line (one line, clear of the title).
const GOAL: &str = "Paint the grey place back to colour!";
/// The "how" line under the places.
const HOW: &str = "Turn to aim. Wind up by your head and throw!";
/// Behind the card, a new place comes in under a soft dip (out, the swap
/// at its darkest, back in; s), never a cut.
const SWAP_DIP: f32 = 0.6;
/// The dip's veil steps, faint to solid.
const VEIL_STEPS: usize = 9;

/// The veil for the card's place swap: over the 3D view and the comic
/// words, under the card. Hidden until a dip.
fn veil(ctx: &mut Ctx) -> (Node, Vec<MeshId>) {
    let f = ctx.field() * 0.6;
    let meshes: Vec<MeshId> = (0..VEIL_STEPS)
        .map(|k| {
            let mut s = Shape::new();
            let col = Color::srgba(0.05, 0.06, 0.09, k as f32 / (VEIL_STEPS - 1) as f32);
            s.poly(
                &[
                    Vec2::new(-f.x, -f.y),
                    Vec2::new(f.x, -f.y),
                    Vec2::new(f.x, f.y),
                    Vec2::new(-f.x, f.y),
                ],
                col,
            );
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
/// Droplets in flight per player colour (one instanced draw each).
const DROPS: usize = 64;
/// Fountain water drops (one instanced draw).
const WATER: usize = 96;
/// A landmark takes this long to wake fully.
const WAKE_SECS: f32 = 1.6;
/// Every landmark wakes by this share of the way to the goal at the
/// latest (a corner nobody aims at still comes alive).
const WAKE_ALL: f32 = 0.85;
/// The finale: the colour floods out over this long, from here, and the
/// results follow this long after it began.
const FLOOD_SECS: f32 = 2.6;
const FLOOD_FROM: Vec3 = Vec3::new(0.0, 0.0, -2.0);
const FLOOD_REACH: f32 = 60.0;
const FINALE_SECS: f32 = 4.2;
/// The aim indicator: dots along the arc, how fast the ring follows the
/// aim (seconds), and its size against a splat's.
const ARC_DOTS: usize = 9;
const MARK_FOLLOW: f32 = 0.12;
const MARK_SIZE: f32 = 0.85;

/// The Play Card: one step, the place (four cards on a carousel; the
/// middle card is the choice, and a raised hand starts). No level (the
/// aim assist does that job) and no grown-ups' setting.
fn play_card(kind: Kind) -> PlayCard {
    let mut places = CardStep::group("place", "Where shall we paint?");
    for k in Kind::ALL {
        places = places.option(
            Opt::new(k.arg(), k.name())
                .blurb(k.blurb())
                .image(k.card_image())
                .how(HOW),
        );
    }
    PlayCard::new(GOAL)
        .title(&[("SPLAT", PLAYER_COLORS[0]), ("SQUAD", PLAYER_COLORS[1])])
        .start_line("Bring the colour back!", "Bring the colour back together!")
        // (The players are their own painters on the plaza: no ghosts.)
        .ghosts(false)
        .step(places.default_id(kind.arg()))
}

/// The camera behind the squad, looking over the plaza at the main
/// building. (Pulled back 1.2 m and up 0.4 m, looking a touch lower,
/// because the painters were cut off at the chest,
/// in the castle down to a head. Now they show from the shins up, and the
/// buildings' tops keep about the same room as before.)
const CAM_POS: Vec3 = Vec3::new(0.0, 3.8, 10.2);
const CAM_AT: Vec3 = Vec3::new(0.0, 3.5, -8.0);
const CAM_FOV: f32 = 58.0;

/// A comic word's place, kept inside the screen (a word beside a splat
/// near the edge was cut off).
fn safe(p: Vec2, field: Vec2) -> Vec2 {
    let half = field * 0.5 - Vec2::new(150.0, 60.0);
    p.clamp(-half, half)
}

/// The comic's sound words over a burst.
const POPS: [&str; 4] = ["SPLAT!", "SPLOOSH!", "SPLOT!", "KA-SPLASH!"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// An engine without the 3D tier: a polite message.
    Update,
    /// Behind the Play Card: the place, live; the painters can try it.
    Title,
    /// KEEP PLAYING: a fresh grey place behind the core's count-in.
    Ready,
    Playing,
    Results,
}

/// One seat's player.
struct Painter {
    det: Detector,
    aim: Aim,
    bot: Bot,
    splats: u32,
    waves: u32,
    /// Where they stand (feet).
    spot: Vec3,
    /// The balloon in the hand while a throw is wound up.
    held: Node,
    held_on: Option<bool>,
    /// The paint tap beside them and its (always full) bucket.
    tap: Vec<Node>,
    bucket_fill: Node,
    /// The aim indicator: a ring where the paint will land (inked), the
    /// arc's dots, and where the ring is (smoothed) and faces.
    ring: Node,
    arc: Node,
    mark: Option<(Vec3, Vec3)>,
    mark_shown: bool,
}

/// The engine ids of the art made once (every level uses them).
struct Art {
    town: MaterialId,
    sky: MaterialId,
    paint: TexId,
    restore: TexId,
    balloon: MeshId,
    balloon_mats: [MaterialId; MAX_PLAYERS],
    hull_mat: MaterialId,
    ball_hull: MeshId,
    drop_mesh: MeshId,
    drop_groups: [Node; MAX_PLAYERS],
    water_mat: MaterialId,
    water_group: Node,
    disc: MeshId,
    wave: MeshId,
    ring: MeshId,
    /// The aim marks' material per player (unlit, over the town: mark.wgsl).
    mark_mats: [MaterialId; MAX_PLAYERS],
    /// The sun (re-made when a tier changes its shadows).
    sun: Option<Node>,
}

/// A level's moving part, spawned.
struct MoverNode {
    node: Node,
    lm: u32,
    pivot: Vec3,
    motion: Motion,
    appear: bool,
    /// A spin's angle so far.
    turned: f32,
}

/// The level on show: its nodes (despawned when another is picked).
struct Scene {
    nodes: Vec<Node>,
    /// The ink outline nodes by chunk (the tiers thin them out).
    hulls: Vec<(&'static str, Node)>,
    houses: HouseLod,
    flowers: Vec<(Node, u32, Vec<Tf3>)>,
    /// The fountain (middle, landmark) and its two water discs.
    fountain: Option<(Vec3, u32, [Node; 2])>,
    movers: Vec<MoverNode>,
    /// Coverage regions registered (to blank the extra ones next time).
    regions: Vec<u32>,
}

/// The background: full or low detail (quality tiers).
struct HouseLod {
    node: Node,
    full: MeshId,
    lod: MeshId,
    full_hull: MeshId,
    lod_hull: MeshId,
}

/// The town's AO, baked a slice a frame after it's built.
struct Baking {
    grid: build::AoGrid,
    chunks: Vec<(build::Builder, MeshId)>,
    chunk: usize,
    at: usize,
}

/// Vertices of AO baked a frame. 2500 (estimated ~5 ms on a phone) took
/// 15-57 ms of the game's tick a frame even on a desktop (DAD_SLOW_FRAMES,
/// 2026-11-23): 25-45 ms frames for the bake's first second and a half.
/// 600 keeps it to a few ms; the AO comes in over ~2 s instead.
const BAKE_PER_FRAME: usize = 600;

struct SplatSquad {
    baking: Option<Baking>,
    state: State,
    clock: f32,
    kind: Kind,
    pal: Pal,
    art: Option<Art>,
    scene: Option<Scene>,
    /// Meshes made so far, reused level to level (the engine has no way to
    /// free one): `pool_used` of them belong to the level on show.
    pool: Vec<MeshId>,
    pool_used: usize,
    world: PaintWorld,
    landmarks: Vec<town::Landmark>,
    /// Each landmark's wake (0..1), by id 1..8.
    awake: [f32; 9],
    woken: [bool; 9],
    /// The town's colour (the engine's coverage of the meter's parts), and
    /// the way to the round's goal (pace.rs).
    meter: f32,
    progress: f32,
    painters: [Option<Painter>; MAX_PLAYERS],
    balloons: Vec<(Balloon, Node)>,
    drops: [Vec<Drop>; MAX_PLAYERS],
    /// Drops drawn last frame, per colour.
    drops_shown: [usize; MAX_PLAYERS],
    water: Vec<Drop>,
    waves: Vec<(Wave, Node)>,
    stamps: Stamps,
    camera: Camera3,
    seed: u32,
    golden: bool,
    /// The finale: when it began (the round's clock), and the flood's reach.
    finale: Option<f32>,
    flood: f32,
    /// Players in the round (the goal scales with them).
    squad: usize,
    screen: Vec<Node>,
    bobs: Vec<Bob>,
    announcer: Announcer,
    /// The Play Card (the place, the seats, the ready check, the core's
    /// count-in and end band).
    card: PlayCard,
    /// The core's end band asked for (once per results).
    ended: bool,
    /// The place swap's dip behind the card (time into it, swapped yet),
    /// and its veil (node, meshes faint to solid, the step shown).
    dip: Option<(f32, bool)>,
    veil: Option<(Node, Vec<MeshId>)>,
    veil_step: usize,
    pops: Vec<(Node, Vec3, f32)>,
    hud_meter: Option<(Node, Node, u32)>,
    hud_time: Option<(Node, u32)>,
    errors_logged: bool,
    gov: Governor,
    /// Frames since start (paint batching).
    frame_n: u32,
    /// `stats=1`: the meter every 10 s in the log.
    stats: bool,
    stats_at: f32,
    /// `aim=<turn>`: the autoplay painters hold this turn (-1 .. 1), for
    /// screenshots of the aim indicator.
    fixed_aim: Option<f32>,
    /// `stay=1`: the results stay up without the core's end band
    /// (screenshots).
    stay: bool,
    /// `card=1`: the results without their panel (the place's card art,
    /// with DAD_NO_TEXT).
    card_art: bool,
}

fn player_color(slot: usize) -> Color {
    PLAYER_COLORS[slot % MAX_PLAYERS]
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The sky dome: a big inverted sphere, vertex colours horizon -> zenith,
/// drawn by the town shader (kind 6: unlit, halftoned).
fn sky_mesh(pal: &Pal) -> Mesh3 {
    let mut m = Mesh3::sphere(400.0, 24, 12);
    let a = build::code_alpha(build::K_SKY, town::LM_TOWN, 1.0);
    m.col = m
        .pos
        .iter()
        .map(|p| {
            let y = (p[1] / 400.0).max(0.0).powf(0.3);
            let c = pal.sky_horizon.lerp(pal.sky_top, y);
            [c.x, c.y, c.z, a]
        })
        .collect();
    m.uv1 = vec![[-1.0, -1.0]; m.pos.len()];
    // Seen from inside: reverse the winding.
    for t in m.idx.chunks_mut(3) {
        t.swap(1, 2);
    }
    for n in m.nrm.iter_mut() {
        *n = [-n[0], -n[1], -n[2]];
    }
    m
}

/// The paint wave: a curling sheet, 1 m across (scaled), crest towards -Z.
fn wave_mesh() -> Mesh3 {
    let prof = [
        (0.7, 0.0),
        (0.35, 0.3),
        (0.05, 0.75),
        (-0.2, 1.1),
        (-0.5, 1.3),
        (-0.8, 1.25),
        (-1.0, 1.0),
        (-1.02, 0.78),
    ];
    let nx = 16;
    let mut m = Mesh3::new();
    for i in 0..=nx {
        let x = i as f32 / nx as f32 - 0.5;
        let lip = 1.0 + 0.12 * (x * 19.0).sin() + 0.06 * (x * 41.0).sin();
        let edge = 1.0 - (x.abs() * 2.0).powi(4);
        for (j, (zz, y)) in prof.iter().enumerate() {
            let (jn, jp) = ((j + 1).min(prof.len() - 1), j.saturating_sub(1));
            let n = Vec3::new(0.0, -(prof[jn].0 - prof[jp].0), prof[jn].1 - prof[jp].1).normalize();
            let k = j as f32 / (prof.len() - 1) as f32;
            m.pos.push([
                x,
                y * edge * (1.0 + (lip - 1.0) * k),
                zz * (0.6 + 0.4 * edge),
            ]);
            m.nrm.push(n.to_array());
        }
    }
    let w = prof.len() as u32;
    for i in 0..nx as u32 {
        for j in 0..w - 1 {
            let a = i * w + j;
            m.idx
                .extend_from_slice(&[a, a + w, a + 1, a + 1, a + w, a + w + 1]);
        }
    }
    m
}

/// The aim ring: a flat target 1 m across in the XZ plane, facing +Y: a
/// band in the player's colour between ink rims, four ink notches, and a
/// dot in the middle (vertex colour red 1: the colour, 0: ink; mark.wgsl).
fn ring_mesh() -> Mesh3 {
    let mut m = Mesh3::new();
    let band = |m: &mut Mesh3, r0: f32, r1: f32, col: &dyn Fn(f32) -> f32| {
        let seg = 48;
        let base = m.pos.len() as u32;
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * TAU;
            for r in [r0, r1] {
                m.pos.push([a.cos() * r, 0.0, a.sin() * r]);
                m.nrm.push([0.0, 1.0, 0.0]);
                let c = col(a);
                m.col.push([c, c, c, 1.0]);
            }
        }
        for i in 0..seg as u32 {
            let (a, b) = (base + i * 2, base + i * 2 + 2);
            m.idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    };
    // Four short ink notches make it read as a target, not a hoop.
    let notch = |a: f32| {
        if ((a * 4.0 / TAU + 0.5).fract() - 0.5).abs() < 0.05 {
            0.0
        } else {
            1.0
        }
    };
    band(&mut m, 0.46, 0.5, &|_| 0.0);
    band(&mut m, 0.35, 0.46, &notch);
    band(&mut m, 0.31, 0.35, &|_| 0.0);
    band(&mut m, 0.07, 0.1, &|_| 0.0);
    band(&mut m, 0.0, 0.07, &|_| 1.0);
    m
}

/// A mover's transform: `rot` and `scale` about its pivot, then `offset`.
fn about(pivot: Vec3, rot: Quat, scale: f32, offset: Vec3) -> Tf3 {
    Tf3 {
        pos: pivot + offset - rot * (pivot * scale),
        rot,
        scale: Vec3::splat(scale),
    }
}

impl SplatSquad {
    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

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

    /// A comic panel (white, inked border) behind HUD text.
    fn panel(&mut self, ctx: &mut Ctx, pos: Vec2, size: Vec2) -> Node {
        let mut s = Shape::new();
        s.rounded_rect(
            Vec2::new(6.0, -6.0),
            size + Vec2::splat(10.0),
            10.0,
            ink().with_alpha(0.35),
            ink().with_alpha(0.35),
        );
        s.rounded_rect(Vec2::ZERO, size + Vec2::splat(10.0), 10.0, ink(), ink());
        s.rounded_rect(
            Vec2::ZERO,
            size,
            6.0,
            Color::WHITE,
            Color::srgb(0.95, 0.95, 0.92),
        );
        let mesh = ctx.mesh(&s, false);
        let n = ctx.spawn_mesh(mesh, None, Tf::at_v(pos, z::BEHIND_HUD));
        self.screen.push(n);
        n
    }

    /// A mesh for the level on show (reusing one an earlier level made).
    fn mesh(&mut self, ctx: &mut Ctx, m: &Mesh3) -> MeshId {
        if self.pool_used < self.pool.len() {
            let id = self.pool[self.pool_used];
            ctx.replace_mesh3d(id, m);
            self.pool_used += 1;
            id
        } else {
            let id = ctx.mesh3d(m);
            self.pool.push(id);
            self.pool_used = self.pool.len();
            id
        }
    }

    // ---- setup ----------------------------------------------------------

    /// The art every level shares: materials, paint targets, balloons,
    /// droplets, the wave, the aim marks (once).
    fn build_art(&mut self, ctx: &mut Ctx) -> Art {
        // (The scene's resolution, MSAA and the sun's shadows come from
        // the quality tier: `apply_tier`.)
        ctx.camera3d(&self.camera);
        ctx.ambient3d(Color::WHITE, 1600.0);
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_NONE,
            bloom: 0.0,
            ..Post::default()
        });
        ctx.grade3d(&Grade {
            contrast: 1.1,
            saturation: 1.08,
            vignette: 0.08,
            ..Grade::default()
        });
        // The paint targets: the town's two atlases.
        let paint = ctx.paint_target(paint::PAINT_SIZE, paint::PAINT_SIZE, Color::NONE);
        let restore = ctx.paint_target(paint::RESTORE_SIZE, paint::RESTORE_SIZE, Color::BLACK);
        let params = self.params(ctx.time());
        let town = ctx.shader_material(&ShaderMat {
            params: &params,
            textures: [paint, restore, TexId::NONE, TexId::NONE],
            ..ShaderMat::new(ShaderSrc::Asset("town.wgsl"))
        });
        let sky = ctx.shader_material(&ShaderMat {
            params: &params,
            textures: [paint, restore, TexId::NONE, TexId::NONE],
            fog: false,
            ..ShaderMat::new(ShaderSrc::Asset("town.wgsl"))
        });
        let hull_mat = ctx.material3d(&Pbr {
            base: ink(),
            unlit: true,
            ..Pbr::default()
        });
        // Balloons (an inked shiny sphere in each colour), droplets, water.
        let balloon = ctx.mesh3d(&Mesh3::sphere(1.0, 16, 10));
        let mut hull = Mesh3::sphere(1.08, 12, 8);
        for t in hull.idx.chunks_mut(3) {
            t.swap(1, 2);
        }
        let ball_hull = ctx.mesh3d(&hull);
        let balloon_mats = SLOTS.map(|s| {
            let c = player_color(s).0;
            ctx.material3d(&Pbr {
                base: player_color(s),
                emissive: Vec3::new(c[0], c[1], c[2]) * 0.6,
                unlit: true,
                ..Pbr::default()
            })
        });
        let drop_mesh = ctx.mesh3d(&Mesh3::sphere(1.0, 8, 6));
        let hidden = vec![Tf3::IDENTITY.scaled(0.0); DROPS];
        let drop_groups = SLOTS.map(|s| {
            ctx.instances3d(
                drop_mesh,
                balloon_mats[s],
                None,
                &hidden,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            )
        });
        let w = self.pal.water;
        let water_mat = ctx.material3d(&Pbr {
            base: Color::linear_rgba(w.x, w.y, w.z, 0.85),
            roughness: 0.05,
            alpha: Alpha::Blend,
            emissive: w * 0.2,
            ..Pbr::default()
        });
        let water_group = ctx.instances3d(
            drop_mesh,
            water_mat,
            None,
            &vec![Tf3::IDENTITY.scaled(0.0); WATER],
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let disc = ctx.mesh3d(&Mesh3::cylinder(1.0, 0.04, 32));
        let wave = ctx.mesh3d(&wave_mesh());
        let ring = ctx.mesh3d(&ring_mesh());
        let mark_mats = SLOTS.map(|s| {
            let c = player_color(s).0;
            ctx.shader_material(&ShaderMat {
                params: &[[c[0], c[1], c[2], 1.0]],
                double_sided: true,
                depth_test: false,
                depth_write: false,
                fog: false,
                ..ShaderMat::new(ShaderSrc::Asset("mark.wgsl"))
            })
        });
        Art {
            town,
            sky,
            paint,
            restore,
            balloon,
            balloon_mats,
            hull_mat,
            ball_hull,
            drop_mesh,
            drop_groups,
            water_mat,
            water_group,
            disc,
            wave,
            ring,
            mark_mats,
            sun: None,
        }
    }

    /// Builds a level: its meshes, coverage regions, landmarks, flowers,
    /// fountain and moving parts (the last level's go). The AO is baked a
    /// slice a frame after (`bake`), each chunk replaced when it's done.
    fn build_level(&mut self, ctx: &mut Ctx, kind: Kind) {
        let old_regions = self
            .scene
            .as_ref()
            .map(|s| s.regions.clone())
            .unwrap_or_default();
        if let Some(old) = self.scene.take() {
            for n in old.nodes {
                ctx.despawn(n);
            }
        }
        self.clear_flight(ctx);
        self.water.clear();
        self.pool_used = 0;
        self.kind = kind;
        let mut t = kind.build();
        self.pal = std::mem::replace(&mut t.pal, town::palette());
        let Some((town_mat, sky_mat, paint_t, restore_t, hull_mat, disc, water_mat)) =
            self.art.as_ref().map(|a| {
                (
                    a.town,
                    a.sky,
                    a.paint,
                    a.restore,
                    a.hull_mat,
                    a.disc,
                    a.water_mat,
                )
            })
        else {
            return;
        };
        let h = self.pal.sky_horizon;
        ctx.fog3d(
            &Fog::Linear {
                color: Color::linear_rgba(h.x, h.y, h.z, 1.0),
                start: 60.0,
                end: 250.0,
            },
            None,
        );
        let w = self.pal.water;
        ctx.set_material3d(
            water_mat,
            &Pbr {
                base: Color::linear_rgba(w.x, w.y, w.z, 0.85),
                roughness: 0.05,
                alpha: Alpha::Blend,
                emissive: w * 0.2,
                ..Pbr::default()
            },
        );
        let grid = town::ao_grid(&t);
        let mut surfaces = std::mem::take(&mut t.surfaces);
        paint::pack(&mut surfaces);
        let mut nodes = Vec::new();
        let mut chunks = Vec::new();
        let mut hulls = Vec::new();
        let mut houses = None;
        for (name, b) in t.chunks.drain(..) {
            let mesh = self.mesh(ctx, &b.finish(&surfaces));
            let flags = if name == "ground" {
                op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW
            } else {
                op::NODEF_DEFAULT
            };
            let node = ctx.spawn3d_with(Some(mesh), Some(town_mat), None, Tf3::IDENTITY, flags, 1);
            nodes.push(node);
            let mut hull_mesh = None;
            if b.ink_tri_count() > 0 {
                let hull = self.mesh(ctx, &b.outline(0.045));
                let hn = ctx.spawn3d_with(
                    Some(hull),
                    Some(hull_mat),
                    None,
                    Tf3::IDENTITY,
                    op::NODEF_VISIBLE,
                    1,
                );
                hulls.push((name, hn));
                nodes.push(hn);
                hull_mesh = Some(hull);
            }
            if name == "houses" {
                houses = Some((node, mesh, hull_mesh));
            }
            chunks.push((b, mesh));
        }
        // The background's low-detail version (and its outline), swapped
        // in by the cheaper tiers; its AO is baked last.
        let lod = self.mesh(ctx, &t.houses_lod.finish(&surfaces));
        let lod_hull = self.mesh(ctx, &t.houses_lod.outline(0.045));
        chunks.push((std::mem::take(&mut t.houses_lod), lod));
        let (houses_node, houses_full, houses_full_hull) =
            houses.expect("every level has a background");
        let houses = HouseLod {
            node: houses_node,
            full: houses_full,
            lod,
            full_hull: houses_full_hull.unwrap_or(lod_hull),
            lod_hull,
        };
        self.baking = Some(Baking {
            grid,
            chunks,
            chunk: 0,
            at: 0,
        });
        let sky_m = self.mesh(ctx, &sky_mesh(&self.pal));
        nodes.push(ctx.spawn3d_with(
            Some(sky_m),
            Some(sky_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        ));

        // Coverage regions: every surface on both atlases (the meter, each
        // player's share, the landmarks), and the level's parts of the
        // ground (the reachable plaza, the landmarks' patches). Regions the
        // last level had and this one doesn't are blanked.
        let mut regions = Vec::new();
        for (i, s) in surfaces.iter().enumerate() {
            ctx.paint_region(restore_t, i as u32, s.uv_min, s.uv_max);
            ctx.paint_region(paint_t, i as u32, s.uv_min, s.uv_max);
            regions.push(i as u32);
        }
        for p in &t.regions {
            let s = &surfaces[p.surf];
            let (a, b) = (
                s.uv(Vec2::new(p.rect[0], p.rect[1])),
                s.uv(Vec2::new(p.rect[2], p.rect[3])),
            );
            ctx.paint_region(restore_t, p.region, a, b);
            ctx.paint_region(paint_t, p.region, a, b);
            regions.push(p.region);
        }
        for r in old_regions.iter().filter(|r| !regions.contains(r)) {
            ctx.paint_region(restore_t, *r, Vec2::ZERO, Vec2::ZERO);
            ctx.paint_region(paint_t, *r, Vec2::ZERO, Vec2::ZERO);
        }
        self.landmarks = std::mem::take(&mut t.landmarks);
        self.world = PaintWorld::new(surfaces, std::mem::take(&mut t.regions));

        // Flowers: one instanced draw per landmark (they bloom together).
        let mut flowers = Vec::new();
        let mut lms: Vec<u32> = t.flowers.iter().map(|f| f.1).collect();
        lms.sort_unstable();
        lms.dedup();
        for lm in lms {
            let items: Vec<Tf3> = t
                .flowers
                .iter()
                .filter(|f| f.1 == lm)
                .map(|(p, _, s)| Tf3::at_v(*p).scaled(*s))
                .collect();
            let mesh = self.mesh(
                ctx,
                &town::flower_cluster(&self.pal, lm, lm).finish(&self.world.surfaces),
            );
            let group = ctx.instances3d(
                mesh,
                town_mat,
                None,
                &Self::bloom(&items, 0.0),
                op::NODEF_VISIBLE,
                1,
            );
            nodes.push(group);
            flowers.push((group, lm, items));
        }
        // The fountain's water, if it has one.
        let fountain = t.fountain.map(|(c, lm)| {
            let discs = [(2.25, 0.62), (1.05, 1.92)].map(|(r, y)| {
                let n = ctx.spawn3d_with(
                    Some(disc),
                    Some(water_mat),
                    None,
                    Tf3::at_v(c + Vec3::Y * y).scaled_xyz(Vec3::new(r, 1.0, r)),
                    op::NODEF_RECEIVE_SHADOW,
                    1,
                );
                ctx.set_visible(n, false);
                n
            });
            nodes.extend(discs);
            (c, lm, discs)
        });
        // The moving parts (the town's material, inked where they're
        // drawn so).
        let mut movers = Vec::new();
        for m in std::mem::take(&mut t.movers) {
            let mesh = self.mesh(ctx, &m.b.finish(&self.world.surfaces));
            let node = ctx.spawn3d_with(
                Some(mesh),
                Some(town_mat),
                None,
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            nodes.push(node);
            if m.b.ink_tri_count() > 0 {
                let hull = self.mesh(ctx, &m.b.outline(0.04));
                nodes.push(ctx.spawn3d_with(
                    Some(hull),
                    Some(hull_mat),
                    Some(node),
                    Tf3::IDENTITY,
                    op::NODEF_VISIBLE,
                    1,
                ));
            }
            if m.appear {
                ctx.set_visible(node, false);
            }
            movers.push(MoverNode {
                node,
                lm: m.lm,
                pivot: m.pivot,
                motion: m.motion,
                appear: m.appear,
                turned: 0.0,
            });
        }
        self.scene = Some(Scene {
            nodes,
            hulls,
            houses,
            flowers,
            fountain,
            movers,
            regions,
        });
        self.apply_tier(ctx);
        if self.stats {
            ctx.log(&format!(
                "splat-squad: built {} ({} meshes in the pool)",
                kind.name(),
                self.pool.len()
            ));
        }
    }

    /// Applies the quality tier (at start, and when the governor steps
    /// down): the 3D resolution and MSAA, the sun's shadows, the ink
    /// outline, the background's detail. (Paint batching, spray and water
    /// read the tier as they go.)
    fn apply_tier(&mut self, ctx: &mut Ctx) {
        let tier = *self.gov.tier();
        ctx.log(&format!("splat-squad: quality {} (render scale {}, msaa {}, shadows {}, outline {}, houses lod {})", tier.name, tier.render_scale, tier.msaa, tier.shadows, tier.outline, tier.houses_lod));
        ctx.scene3d(&Scene3d {
            msaa: tier.msaa,
            render_scale: tier.render_scale,
            sharpen: 0.25,
            clear: Color::srgb(0.73, 0.9, 0.99),
        });
        let Some(art) = self.art.as_mut() else { return };
        // Bright, flat comic light: a high sun, lots of fill, no tone curve.
        if let Some(sun) = art.sun.take() {
            ctx.despawn(sun);
        }
        let dir = Vec3::new(0.35, 0.8, 0.6).normalize();
        art.sun = Some(ctx.light3d(
            &Light {
                shadow_distance: 40.0,
                ..Light::sun(Color::WHITE, 5000.0, tier.shadows)
            },
            None,
            Tf3::looking_dir(-dir),
        ));
        let Some(scene) = self.scene.as_ref() else {
            return;
        };
        for (name, node) in &scene.hulls {
            let building = matches!(*name, "hall" | "shops" | "houses");
            ctx.set_visible(*node, tier.outline == 2 || (tier.outline == 1 && building));
        }
        let h = &scene.houses;
        let (mesh, hull) = if tier.houses_lod {
            (h.lod, h.lod_hull)
        } else {
            (h.full, h.full_hull)
        };
        ctx.set_mesh3d(h.node, Some(mesh), None);
        if let Some((_, node)) = scene.hulls.iter().find(|(n, _)| *n == "houses") {
            ctx.set_mesh3d(*node, Some(hull), None);
        }
    }

    /// Flower instances at a bloom of `v` (buds at 0, full at 1).
    fn bloom(items: &[Tf3], v: f32) -> Vec<Tf3> {
        let k = 0.3 + 0.7 * v * (2.0 - v);
        items
            .iter()
            .map(|t| Tf3 {
                scale: t.scale * k,
                ..*t
            })
            .collect()
    }

    /// The town shader's params this frame (see town.wgsl).
    fn params(&self, now: f32) -> Vec<[f32; 4]> {
        let a = &self.awake;
        let mut p = vec![
            [self.progress, 1.0, 0.004, 0.95],
            [a[1], a[2], a[3], a[4]],
            [a[5], a[6], (self.progress * 0.9).min(1.0), 1.0],
            [
                1.0 / paint::PAINT_SIZE as f32,
                0.18,
                7.0,
                paint::RESTORE_REACH * SPLAT_RADIUS,
            ],
        ];
        p.extend(self.world.impact_params());
        p.push([now, self.flood, FLOOD_FROM.x, FLOOD_FROM.z]);
        p
    }

    // ---- players --------------------------------------------------------

    /// Where seated players stand: a lone player in the middle, a pair
    /// side by side (Red on the left, Blue on the right), each in the
    /// middle of their own half.
    fn spots(seated: &[usize], z: f32) -> Vec<(usize, Vec3)> {
        match *seated {
            [s] => vec![(s, Vec3::new(0.0, 0.0, z))],
            _ => seated
                .iter()
                .map(|&s| {
                    (
                        s,
                        Vec3::new(if s == 0 { -PAIR_GAP } else { PAIR_GAP } * 0.5, 0.0, z),
                    )
                })
                .collect(),
        }
    }

    fn avatar_look() -> Avatar3d {
        Avatar3d {
            style: op::AV3_PAINTER,
            view: op::AV3_BEHIND,
            alpha: 1.0,
            rim: 1.0,
            outline: 0.02,
            flags: op::AV3F_SHADOW | op::AV3F_CONTACT | op::AV3F_COMIC,
            ..Avatar3d::default()
        }
    }

    /// Makes (or drops) each seat's painter and places the avatars.
    fn seat_players(&mut self, ctx: &mut Ctx) {
        let seated: Vec<usize> = (0..MAX_PLAYERS)
            .filter(|&s| ctx.player(s).is_some())
            .collect();
        let spots = Self::spots(&seated, PLAYER_Z);
        for slot in 0..MAX_PLAYERS {
            let spot = spots.iter().find(|(s, _)| *s == slot).map(|(_, p)| *p);
            match (spot, self.painters[slot].is_some()) {
                (Some(p), true) => {
                    if let Some(pt) = self.painters[slot].as_mut() {
                        if pt.spot != p {
                            pt.spot = p;
                            Self::place_tap(ctx, pt);
                        }
                    }
                    ctx.avatar3d_place(slot, p, Quat::IDENTITY, 1.0, 1.2);
                }
                (Some(p), false) => {
                    let mut pt = self.new_painter(ctx, slot, p);
                    // A newcomer faces the TV as they sit down.
                    if let Some(b) = ctx.player(slot) {
                        pt.aim.calibrate(&b);
                    }
                    self.painters[slot] = Some(pt);
                    ctx.avatar3d(Some(slot), &Self::avatar_look());
                    ctx.avatar3d_place(slot, p, Quat::IDENTITY, 1.0, 1.2);
                }
                (None, true) => {
                    if let Some(pt) = self.painters[slot].take() {
                        Self::drop_painter(ctx, pt);
                    }
                    ctx.avatar3d_off(Some(slot));
                }
                (None, false) => {}
            }
        }
    }

    fn new_painter(&mut self, ctx: &mut Ctx, slot: usize, spot: Vec3) -> Painter {
        let art = self.art.as_ref().expect("scene built");
        let held = ctx.spawn3d_with(
            Some(art.balloon),
            Some(art.balloon_mats[slot]),
            None,
            Tf3::IDENTITY.scaled(0.17),
            op::NODEF_VISIBLE,
            1,
        );
        ctx.set_visible(held, false);
        // The paint tap beside them: a standpipe in their colour with a
        // spout over their bucket (always full).
        let c = player_color(slot);
        let pipe = ctx.material3d(&Pbr {
            base: c,
            roughness: 0.3,
            ..Pbr::default()
        });
        let metal = ctx.material3d(&Pbr {
            base: Color::srgb(0.55, 0.57, 0.6),
            metallic: 0.8,
            roughness: 0.35,
            ..Pbr::default()
        });
        let post = ctx.mesh3d(&Mesh3::cylinder(0.06, 1.05, 10));
        let knob = ctx.mesh3d(&Mesh3::sphere(0.09, 10, 6));
        let spout = ctx.mesh3d(&Mesh3::cylinder(0.045, 0.32, 8));
        let bucket = ctx.mesh3d(&Mesh3::cylinder(0.2, 0.3, 14));
        let fill = ctx.mesh3d(&Mesh3::cylinder(0.18, 0.02, 14));
        let tap = vec![
            ctx.spawn3d(Some(post), Some(pipe), None, Tf3::IDENTITY),
            ctx.spawn3d(Some(knob), Some(pipe), None, Tf3::IDENTITY),
            ctx.spawn3d(Some(spout), Some(pipe), None, Tf3::IDENTITY),
            ctx.spawn3d(Some(bucket), Some(metal), None, Tf3::IDENTITY),
        ];
        let bucket_fill = ctx.spawn3d(
            Some(fill),
            Some(art.balloon_mats[slot]),
            None,
            Tf3::IDENTITY,
        );
        // The aim indicator: the ring (inked under it) and the arc's dots,
        // unlit in their colour.
        let ring = ctx.spawn3d_with(
            Some(art.ring),
            Some(art.mark_mats[slot]),
            None,
            Tf3::at(0.0, -50.0, 0.0),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let arc = ctx.instances3d(
            art.drop_mesh,
            art.mark_mats[slot],
            None,
            &vec![Tf3::IDENTITY.scaled(0.0); ARC_DOTS],
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        ctx.set_visible(ring, false);
        ctx.set_visible(arc, false);
        let mut p = Painter {
            det: Detector::default(),
            aim: Aim::default(),
            bot: Bot::new(slot as u32 * 7 + 3),
            splats: 0,
            waves: 0,
            spot,
            held,
            held_on: None,
            tap,
            bucket_fill,
            ring,
            arc,
            mark: None,
            mark_shown: false,
        };
        Self::place_tap(ctx, &mut p);
        p
    }

    fn place_tap(ctx: &mut Ctx, p: &mut Painter) {
        let t = p.spot + Vec3::new(0.85, 0.0, -0.55);
        let bucket = t + Vec3::new(-0.32, 0.0, 0.16);
        let tfs = [
            Tf3::at_v(t),
            Tf3::at_v(t + Vec3::Y * 1.05),
            Tf3::at_v(t + Vec3::new(-0.15, 1.02, 0.08))
                .rotated(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            Tf3::at_v(bucket),
        ];
        for (n, tf) in p.tap.iter().zip(tfs) {
            ctx.set_transform3d(*n, tf);
        }
        // Endless paint: the bucket is always full.
        ctx.set_transform3d(p.bucket_fill, Tf3::at_v(bucket + Vec3::Y * 0.28));
        p.mark = None;
    }

    fn drop_painter(ctx: &mut Ctx, p: Painter) {
        for n in p
            .tap
            .iter()
            .chain([p.held, p.bucket_fill, p.ring, p.arc].iter())
        {
            ctx.despawn(*n);
        }
    }

    /// Reads every player's moves and aim (or the bots' in autoplay),
    /// throws and waves. `live`: moves count (else just the balloon in
    /// hand and the aim).
    fn players(&mut self, ctx: &mut Ctx, live: bool) {
        let (t, dt) = (ctx.time(), ctx.dt());
        let auto = ctx.autoplay();
        let fixed = self.fixed_aim;
        let mut moves: Vec<(usize, Move)> = Vec::new();
        for slot in 0..MAX_PLAYERS {
            let body = ctx.player(slot);
            let Some(p) = self.painters[slot].as_mut() else {
                continue;
            };
            if auto {
                // Autoplay: the bot turns and throws like a child would.
                let m = p.bot.step(self.clock, dt, p.spot, &self.world);
                p.aim.steer(fixed.unwrap_or(p.bot.turn), t, false);
                if let Some(m) = m.filter(|_| live) {
                    moves.push((slot, m));
                }
            } else {
                if let Some(b) = &body {
                    for m in p.det.update(b, t, dt) {
                        moves.push((slot, m));
                    }
                }
                p.aim.update(body.as_ref(), t, dt, p.det.cocked().is_some());
            }
            // The balloon in the hand while a throw is wound up.
            let cocked = p.det.cocked().filter(|_| live && !auto);
            if cocked != p.held_on {
                match cocked {
                    Some(right) => {
                        ctx.attach3d(
                            p.held,
                            slot,
                            if right {
                                op::JOINT_RIGHT_WRIST
                            } else {
                                op::JOINT_LEFT_WRIST
                            },
                            Vec3::new(0.0, -0.17, 0.0),
                            true,
                        );
                        ctx.set_visible(p.held, true);
                    }
                    None => {
                        ctx.detach3d(p.held);
                        ctx.set_visible(p.held, false);
                    }
                }
                p.held_on = cocked;
            }
        }
        if !live {
            return;
        }
        for (slot, m) in moves {
            match m {
                Move::Throw { power, right } => self.throw(ctx, slot, power, right),
                Move::Push => self.push(ctx, slot),
            }
        }
    }

    fn throw(&mut self, ctx: &mut Ctx, slot: usize, power: f32, right: bool) {
        let Some(p) = self.painters[slot].as_mut() else {
            return;
        };
        let joint = if right {
            op::JOINT_RIGHT_WRIST
        } else {
            op::JOINT_LEFT_WRIST
        };
        let hand = ctx
            .avatar_joint(slot, joint)
            .unwrap_or(pace::hand_at(p.spot, right));
        let shot = aim::resolve(p.spot, hand, p.aim.yaw(), power, &self.world);
        p.aim.thrown(power);
        let seed = (ctx.time() * 1000.0) as u32 ^ (slot as u32 * 7919);
        let art = self.art.as_ref().expect("scene built");
        let mega = self.golden;
        let node = ctx.spawn3d_with(
            Some(art.balloon),
            Some(art.balloon_mats[slot]),
            None,
            Tf3::at_v(hand).scaled(if mega { 0.3 } else { 0.2 }),
            op::NODEF_VISIBLE | op::NODEF_CAST_SHADOW,
            1,
        );
        ctx.spawn3d_with(
            Some(art.ball_hull),
            Some(art.hull_mat),
            Some(node),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        );
        self.balloons.push((
            Balloon {
                pos: hand,
                vel: fx::launch(hand, shot.target),
                slot,
                age: 0.0,
                seed,
                mega,
            },
            node,
        ));
        ctx.sound("throw.wav", 0.5);
    }

    fn push(&mut self, ctx: &mut Ctx, slot: usize) {
        let Some(p) = self.painters[slot].as_mut() else {
            return;
        };
        p.waves += 1;
        let yaw = p.aim.yaw();
        let at = p.spot + Vec3::new(yaw.sin(), 0.0, -yaw.cos()) * 0.8;
        let seed = (ctx.time() * 1000.0) as u32 ^ (slot as u32 * 104_729);
        let art = self.art.as_ref().expect("scene built");
        let node = ctx.spawn3d_with(
            Some(art.wave),
            Some(art.balloon_mats[slot]),
            None,
            Tf3::at_v(at).scaled_xyz(Vec3::new(3.2, 0.1, 0.8)),
            op::NODEF_VISIBLE,
            1,
        );
        self.waves.push((Wave::new(at, yaw, slot, seed), node));
        ctx.sound("wave.wav", 0.6);
    }

    /// The aim indicators: where each painter's paint would land now (at
    /// how hard they've been throwing), an arc of dots from the hand to a
    /// ring there, in their colour, following the aim smoothly.
    fn aim_marks(&mut self, ctx: &mut Ctx, shown: bool) {
        let dt = ctx.dt();
        let k = 1.0 - (-dt / MARK_FOLLOW).exp();
        let radius = if self.golden {
            MEGA_RADIUS
        } else {
            SPLAT_RADIUS
        };
        for slot in 0..MAX_PLAYERS {
            let Some(p) = self.painters[slot].as_mut() else {
                continue;
            };
            if !shown {
                if p.mark_shown {
                    ctx.set_visible(p.ring, false);
                    ctx.set_visible(p.arc, false);
                    p.mark_shown = false;
                }
                p.mark = None;
                continue;
            }
            let hand = pace::hand_at(p.spot, true);
            let shot = aim::resolve(p.spot, hand, p.aim.yaw(), p.aim.power, &self.world);
            let target = shot.target;
            // The surface it lands on: a wall's face, else the ground.
            let normal = self
                .world
                .surfaces
                .iter()
                .filter(|s| s.vertical)
                .find(|s| {
                    let (m, d) = s.local(target);
                    d.abs() < 0.05 && s.inside(m, 0.05)
                })
                .map_or(Vec3::Y, |s| s.n);
            let (pos, n) = match p.mark {
                Some((pos, n)) => (
                    pos + (target - pos) * k,
                    (n + (normal - n) * k).normalize_or(Vec3::Y),
                ),
                None => (target, normal),
            };
            p.mark = Some((pos, n));
            ctx.set_transform3d(
                p.ring,
                Tf3 {
                    pos: pos + n * 0.07,
                    rot: Quat::from_rotation_arc(Vec3::Y, n),
                    scale: Vec3::splat(radius * 2.0 * MARK_SIZE),
                },
            );
            // The arc: the flight from the hand to the ring.
            let vel = fx::launch(hand, pos);
            let tf = 0.5 + pos.distance(hand) * 0.035;
            let items: Vec<Tf3> = (0..ARC_DOTS)
                .map(|i| {
                    let f = 0.1 + 0.8 * i as f32 / (ARC_DOTS - 1) as f32;
                    let s = tf * f;
                    Tf3::at_v(hand + vel * s - Vec3::Y * 0.5 * fx::GRAVITY * s * s).scaled(0.1)
                })
                .collect();
            ctx.set_instances3d(p.arc, 0, &items);
            if !p.mark_shown {
                ctx.set_visible(p.ring, true);
                ctx.set_visible(p.arc, true);
                p.mark_shown = true;
            }
        }
    }

    // ---- paint ----------------------------------------------------------

    /// A balloon (or a wave) bursts: paint, the colour coming back, spray,
    /// a sound and the comic's word.
    fn burst(
        &mut self,
        ctx: &mut Ctx,
        at: Vec3,
        normal: Vec3,
        vel: Vec3,
        slot: usize,
        seed: u32,
        radius: f32,
    ) {
        let now = ctx.time();
        self.world.burst(
            &mut self.stamps,
            at + normal * 0.02,
            vel,
            player_color(slot),
            slot as u8,
            seed,
            radius,
            now,
        );
        let n = self.drops[slot].len();
        let room = DROPS.saturating_sub(n);
        self.drops[slot].extend(fx::spray(
            at,
            normal,
            vel,
            room.min(self.gov.tier().spray),
            seed,
        ));
        ctx.sound(
            ["splat1.wav", "splat2.wav", "splat3.wav"][(seed % 3) as usize],
            0.6,
        );
        // The comic's sound word, beside the splat (alternating sides).
        if let Some(pos) = self.camera.project(
            at + normal * 0.6 + Vec3::Y * 1.3 + Vec3::X * if seed % 2 == 0 { 2.4 } else { -2.4 },
            ctx.field(),
        ) {
            let mut s = Shape::new();
            s.rounded_rect(Vec2::ZERO, Vec2::new(240.0, 72.0), 16.0, ink(), ink());
            s.rounded_rect(
                Vec2::ZERO,
                Vec2::new(230.0, 62.0),
                12.0,
                Color::WHITE,
                Color::WHITE,
            );
            let mesh = ctx.mesh(&s, false);
            let node = ctx.spawn_mesh(
                mesh,
                None,
                Tf::at_v(safe(pos, ctx.field()), z::EFFECT).scaled(0.2),
            );
            ctx.spawn_text(
                POPS[(seed / 3 % 4) as usize],
                44.0,
                player_color(slot),
                0.0,
                Some(node),
                Tf::at(0.0, 0.0, 0.1),
            );
            self.pops.push((node, at, 0.0));
        }
    }

    fn fountain(&self) -> Option<Vec3> {
        self.scene.as_ref().and_then(|s| s.fountain.map(|f| f.0))
    }

    /// One frame of everything in flight.
    fn fly(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let now = ctx.time();
        let fountain = self.fountain();
        // Balloons.
        let mut bursts = Vec::new();
        let surfaces = &self.world.surfaces;
        self.balloons.retain_mut(|(b, node)| {
            match b.step(dt, surfaces, fountain) {
                Some(hit) => {
                    ctx.despawn(*node);
                    bursts.push((hit, b.vel, b.slot, b.seed, b.mega));
                    false
                }
                None => {
                    // Squash and stretch along the flight, a little wobble.
                    let wob = 1.0 + 0.08 * (b.age * 22.0).sin();
                    let k = if b.mega { 1.5 } else { 1.0 };
                    let rot = Quat::from_rotation_arc(Vec3::Y, -b.vel.normalize_or(Vec3::Y));
                    ctx.set_transform3d(
                        *node,
                        Tf3 {
                            pos: b.pos,
                            rot,
                            scale: Vec3::new(0.2 / wob.sqrt(), 0.23 * wob, 0.2 / wob.sqrt()) * k,
                        },
                    );
                    true
                }
            }
        });
        for (hit, vel, slot, seed, mega) in bursts {
            let normal = match hit {
                Hit::Wall { surf, .. } => self.world.surfaces[surf].n,
                _ => Vec3::Y,
            };
            self.burst(
                ctx,
                hit.at(),
                normal,
                vel,
                slot,
                seed,
                if mega { MEGA_RADIUS } else { SPLAT_RADIUS },
            );
            if let Some(p) = self.painters[slot].as_mut() {
                p.splats += 1;
            }
        }
        // Paint waves: a swath behind them, colour along the way, a big
        // splash where they break.
        let ground = self.world.find("ground").unwrap_or(0);
        let mut breaks = Vec::new();
        let mut i = 0;
        while i < self.waves.len() {
            let (w, _) = &mut self.waves[i];
            let broke = w.step(dt, &self.world.surfaces, fountain);
            let c = player_color(w.slot);
            if w.travelled >= w.next_swath {
                w.next_swath += 0.3;
                self.world.swath(
                    &mut self.stamps,
                    ground,
                    w.pos - w.dir * 0.4,
                    w.dir,
                    w.width * (1.0 + w.travelled * 0.04),
                    c,
                    w.slot as u8,
                    w.seed.wrapping_add(w.next_swath as u32 * 13),
                );
            }
            if w.travelled >= w.next_grow {
                w.next_grow += pace::WAVE_GROW_EVERY;
                let (pos, slot, seed) = (w.pos, w.slot, w.seed);
                self.world.burst(
                    &mut self.stamps,
                    pos + Vec3::Y * 0.05,
                    Vec3::new(0.0, -6.0, -3.0),
                    c,
                    slot as u8,
                    seed ^ w.next_grow as u32,
                    pace::WAVE_GROW_R,
                    now,
                );
            }
            let (w, node) = &mut self.waves[i];
            let rot = Quat::from_rotation_arc(-Vec3::Z, w.dir);
            ctx.set_transform3d(
                *node,
                Tf3 {
                    pos: w.pos,
                    rot,
                    scale: Vec3::new(w.width * (1.0 + w.travelled * 0.04), 0.62 * w.height(), 0.8),
                },
            );
            if let Some((at, n)) = broke {
                ctx.despawn(*node);
                breaks.push((at, n, w.dir, w.slot, w.seed));
                self.waves.remove(i);
            } else {
                i += 1;
            }
        }
        for (at, n, dir, slot, seed) in breaks {
            self.burst(ctx, at, n, dir * 8.0, slot, seed, pace::WAVE_BREAK_R);
        }
        // Droplets: land and leave a little splat on the plaza.
        let gs = self.world.surfaces[ground].clone();
        for slot in 0..MAX_PLAYERS {
            let mut items = vec![Tf3::IDENTITY.scaled(0.0); DROPS];
            let c = player_color(slot);
            let mut k = 0;
            let stamps = &mut self.stamps;
            self.drops[slot].retain_mut(|d| {
                if d.step(dt, 0.0) {
                    let (m, _) = gs.local(d.pos);
                    if d.stamps && gs.inside(m, 0.0) {
                        let r = d.size * 3.5 + 0.08;
                        let uv = gs.uv(m);
                        let s = r * 2.0 * gs.uv_per_m();
                        stamps.paint.push(Stamp {
                            uv,
                            size: Vec2::splat(s),
                            angle: d.vel.z.atan2(d.vel.x),
                            color: c,
                            brush: op::BRUSH_SPLAT,
                            seed: (d.pos.x * 977.0) as u32,
                            channel: slot as u8,
                        });
                    }
                    return false;
                }
                if k < DROPS {
                    let sp = d.vel.length();
                    items[k] = Tf3 {
                        pos: d.pos,
                        rot: Quat::from_rotation_arc(Vec3::Y, d.vel / sp.max(0.01)),
                        scale: Vec3::new(d.size, d.size * (1.0 + sp * 0.12), d.size),
                    };
                    k += 1;
                }
                true
            });
            // (Once more after the last one lands, to hide it.)
            if let Some(art) = self.art.as_ref() {
                if k > 0 || self.drops_shown[slot] > 0 {
                    ctx.set_instances3d(art.drop_groups[slot], 0, &items);
                }
            }
            self.drops_shown[slot] = k;
        }
        // The paint: growing colour and running drips.
        self.world.step(&mut self.stamps, now, dt);
    }

    /// Sends the stamps (every frame, or batched every 2nd / 3rd frame on
    /// the cheaper tiers: the core rasterises and uploads them).
    fn flush_paint(&mut self, ctx: &mut Ctx) {
        self.frame_n = self.frame_n.wrapping_add(1);
        if self.frame_n % self.gov.tier().paint_every != 0 {
            return;
        }
        let Some(art) = self.art.as_ref() else { return };
        if !self.stamps.paint.is_empty() {
            ctx.paint_stamps(art.paint, &self.stamps.paint);
        }
        if !self.stamps.restore.is_empty() {
            ctx.paint_stamps(art.restore, &self.stamps.restore);
        }
        self.stamps.paint.clear();
        self.stamps.restore.clear();
    }

    /// The meter and the way to the goal, the landmarks (woken with a
    /// toast, a chime and their effect), the town shader's params.
    fn town_life(&mut self, ctx: &mut Ctx, live: bool) {
        let Some(art) = self.art.as_ref() else { return };
        let restore_t = art.restore;
        let reported = ctx.paint_reports().iter().any(|r| r.target == restore_t.0);
        if reported {
            self.meter = self
                .world
                .meter(|r| ctx.paint_coverage(restore_t, r).map(|c| c[0]));
        }
        self.progress = if self.finale.is_some() {
            1.0
        } else {
            pace::progress(self.meter, pace::goal(self.kind, self.squad))
        };
        let dt = ctx.dt();
        let mut toast = None;
        for l in &self.landmarks {
            let id = l.id as usize;
            if !self.woken[id] {
                let woke = if l.regions.is_empty() {
                    self.progress >= l.threshold
                } else {
                    let v: Vec<f32> = l
                        .regions
                        .iter()
                        .filter_map(|&r| ctx.paint_coverage(restore_t, r).map(|c| c[0]))
                        .collect();
                    let life = if v.is_empty() {
                        0.0
                    } else {
                        v.iter().sum::<f32>() / v.len() as f32
                    };
                    life >= l.threshold || self.progress >= WAKE_ALL
                };
                if woke && live {
                    self.woken[id] = true;
                    toast = Some(l.msg);
                }
            }
            if self.woken[id] {
                self.awake[id] = (self.awake[id] + dt / WAKE_SECS).min(1.0);
            }
        }
        if let Some(msg) = toast.filter(|_| self.finale.is_none()) {
            self.announcer.say(ctx, msg, gold(), 64.0, 250.0, 2.6);
            ctx.sound("wake.wav", 0.7);
        }
        let params = self.params(ctx.time());
        let Some(art) = self.art.as_ref() else { return };
        let (town, sky) = (art.town, art.sky);
        ctx.set_params(town, 0, &params);
        ctx.set_params(sky, 0, &params[..1]);
        self.living(ctx);
    }

    /// The fountain's water: jets from the top and a curtain off the upper
    /// bowl, a few new drops a frame.
    fn feed_water(&mut self, c: Vec3) {
        while self.water.len() < self.gov.tier().water.min(WATER) {
            let s = self.rand();
            let a = self.rand() * TAU;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let (pos, vel) = if s < 0.45 {
                (
                    c + Vec3::Y * 2.7,
                    d * (0.7 + 0.4 * self.rand()) + Vec3::Y * (2.6 + 0.6 * self.rand()),
                )
            } else {
                (
                    c + Vec3::Y * 1.98 + d * 1.12,
                    d * (0.5 + 0.3 * self.rand()) + Vec3::Y * 0.4,
                )
            };
            let size = 0.022 + 0.022 * self.rand();
            self.water.push(Drop {
                pos,
                vel,
                size,
                stamps: false,
            });
            if self.rand() < 0.9 {
                break;
            }
        }
    }

    /// What wakes: flowers bloom, the fountain runs, the moving parts move.
    fn living(&mut self, ctx: &mut Ctx) {
        let fountain = self.scene.as_ref().and_then(|s| s.fountain);
        let fv = fountain.map_or(0.0, |f| self.awake[f.1 as usize]);
        if let Some((c, ..)) = fountain.filter(|_| fv > 0.3) {
            self.feed_water(c);
        }
        let (t, dt) = (ctx.time(), ctx.dt());
        let Some(art) = self.art.as_ref() else { return };
        let Some(scene) = self.scene.as_mut() else {
            return;
        };
        for (group, lm, items) in &scene.flowers {
            let v = self.awake[*lm as usize];
            if v > 0.0 && v < 1.0 {
                ctx.set_instances3d(*group, 0, &Self::bloom(items, v));
            }
        }
        if let Some((c, _, discs)) = fountain {
            for (k, n) in discs.iter().enumerate() {
                ctx.set_visible(*n, fv > 0.05);
                let (r, y) = [(2.25, 0.62), (1.05, 1.92)][k];
                ctx.set_transform3d(
                    *n,
                    Tf3::at_v(c + Vec3::Y * y).scaled_xyz(Vec3::new(r, fv.max(0.01), r)),
                );
            }
            if fv > 0.3 {
                let mut items = vec![Tf3::IDENTITY.scaled(0.0); WATER];
                let mut k = 0;
                self.water.retain_mut(|d| {
                    let in_bowl = Vec3::new(d.pos.x - c.x, 0.0, d.pos.z - c.z).length() < 1.1
                        && d.pos.y < 1.98
                        && d.pos.y > 1.7
                        && d.vel.y < 0.0;
                    if d.step(dt, 0.62) || in_bowl {
                        return false;
                    }
                    if k < WATER {
                        items[k] = Tf3::at_v(d.pos).scaled(d.size);
                        k += 1;
                    }
                    true
                });
                ctx.set_instances3d(art.water_group, 0, &items);
            }
        }
        // The moving parts: still while asleep, moving as they wake.
        for m in &mut scene.movers {
            let v = self.awake[m.lm as usize];
            if v <= 0.0 {
                continue;
            }
            let e = smoothstep(v);
            let (rot, offset) = match m.motion {
                Motion::Spin { axis, speed } => {
                    m.turned = (m.turned + speed * e * dt) % TAU;
                    (Quat::from_axis_angle(axis, m.turned), Vec3::ZERO)
                }
                Motion::Swing {
                    axis,
                    amp,
                    freq,
                    phase,
                } => (
                    Quat::from_axis_angle(axis, amp * e * (TAU * freq * t + phase).sin()),
                    Vec3::ZERO,
                ),
                Motion::Bob { amp, freq, phase } => {
                    let w = TAU * freq * t + phase;
                    (
                        Quat::from_rotation_x(0.035 * e * (w * 0.8 + 1.0).sin())
                            * Quat::from_rotation_z(0.02 * e * (w * 1.3).sin()),
                        Vec3::Y * amp * e * w.sin(),
                    )
                }
                Motion::Rise { lift } => (Quat::IDENTITY, lift * e),
            };
            let scale = if m.appear { e.max(0.01) } else { 1.0 };
            if m.appear {
                ctx.set_visible(m.node, true);
            }
            ctx.set_transform3d(m.node, about(m.pivot, rot, scale, offset));
        }
    }

    /// The moving parts back at rest (a new round).
    fn rest_movers(&mut self, ctx: &mut Ctx) {
        let Some(scene) = self.scene.as_mut() else {
            return;
        };
        for m in &mut scene.movers {
            m.turned = 0.0;
            ctx.set_transform3d(m.node, Tf3::IDENTITY);
            if m.appear {
                ctx.set_visible(m.node, false);
            }
        }
    }

    // ---- states ---------------------------------------------------------

    fn go(&mut self, ctx: &mut Ctx, next: State) {
        // (The card runs the seats, the back choice, the ready check, the
        // count-in and the end band. Every word of the last screen goes:
        // the results' headline, cheers and counts, the finale's line.)
        for n in self.screen.drain(..) {
            ctx.despawn(n);
        }
        self.bobs.clear();
        self.announcer.clear(ctx);
        self.hud_meter = None;
        self.hud_time = None;
        self.ended = false;
        self.dip = None;
        self.set_veil(ctx, 0.0);
        self.state = next;
        self.clock = 0.0;
        match next {
            State::Update => {}
            State::Title => self.enter_title(ctx),
            State::Ready => self.enter_ready(ctx),
            State::Playing => self.enter_playing(ctx),
            State::Results => self.enter_results(ctx),
        }
    }

    fn clear_flight(&mut self, ctx: &mut Ctx) {
        for (_, n) in self.balloons.drain(..) {
            ctx.despawn(n);
        }
        for (_, n) in self.waves.drain(..) {
            ctx.despawn(n);
        }
        for d in self.drops.iter_mut() {
            d.clear();
        }
        for p in self.pops.drain(..) {
            ctx.despawn(p.0);
        }
    }

    /// A fresh grey place: paint and colour cleared, landmarks asleep.
    fn reset_town(&mut self, ctx: &mut Ctx) {
        self.clear_flight(ctx);
        self.world.clear();
        self.awake = [0.0; 9];
        self.woken = [false; 9];
        self.meter = 0.0;
        self.progress = 0.0;
        self.finale = None;
        self.flood = 0.0;
        self.water.clear();
        if let Some(art) = self.art.as_ref() {
            ctx.paint_clear(art.paint, Color::NONE);
            ctx.paint_clear(art.restore, Color::BLACK);
            ctx.set_instances3d(art.water_group, 0, &vec![Tf3::IDENTITY.scaled(0.0); WATER]);
        }
        if let Some(scene) = self.scene.as_ref() {
            for (group, _, items) in &scene.flowers {
                ctx.set_instances3d(*group, 0, &Self::bloom(items, 0.0));
            }
            if let Some((_, _, discs)) = scene.fountain {
                for n in discs {
                    ctx.set_visible(n, false);
                }
            }
        }
        self.rest_movers(ctx);
        for p in self.painters.iter_mut().flatten() {
            p.splats = 0;
            p.waves = 0;
        }
    }

    fn set_camera(&mut self, ctx: &mut Ctx, pos: Vec3, at: Vec3, fov: f32) {
        self.camera = Camera3 {
            fov_y_deg: fov,
            ..Camera3::looking_at(pos, at)
        };
        ctx.camera3d(&self.camera);
    }

    fn play_view(&mut self, ctx: &mut Ctx) {
        self.set_camera(ctx, CAM_POS, CAM_AT, CAM_FOV);
        ctx.player_card(
            None,
            &Card {
                mode: op::CARD_OFF,
                ..Card::default()
            },
        );
        for slot in 0..MAX_PLAYERS {
            if let Some(p) = self.painters[slot].as_ref() {
                ctx.avatar3d(Some(slot), &Self::avatar_look());
                ctx.avatar3d_place(slot, p.spot, Quat::IDENTITY, 1.0, 1.2);
                for n in &p.tap {
                    ctx.set_visible(*n, true);
                }
                ctx.set_visible(p.bucket_fill, true);
            }
        }
    }

    /// Behind the Play Card (it draws the title, the goal, the places and
    /// runs the seats and the ready check): the place, grey, live; the
    /// painters can try a few throws (cleared at the start).
    fn enter_title(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(false);
        self.reset_town(ctx);
        self.play_view(ctx);
    }

    /// KEEP PLAYING: the results go and the place is grey again while the
    /// core counts in.
    fn enter_ready(&mut self, ctx: &mut Ctx) {
        ctx.avatar_fade(false);
        self.reset_town(ctx);
        self.play_view(ctx);
    }

    /// The place is the card's answer (its middle card): built if it's
    /// another one.
    fn set_place(&mut self, ctx: &mut Ctx) -> bool {
        let Some(k) = self
            .card
            .answer("place")
            .and_then(Kind::from_arg)
            .filter(|&k| k != self.kind)
        else {
            return false;
        };
        self.build_level(ctx, k);
        self.reset_town(ctx);
        true
    }

    /// The card turned to another place: it comes in live behind the card
    /// under a soft dip (the swap at its darkest), never a cut.
    fn swap_step(&mut self, ctx: &mut Ctx) {
        match self.dip {
            Some((t, swapped)) => {
                let t = t + ctx.dt();
                let half = SWAP_DIP * 0.5;
                if !swapped && t >= half && self.set_place(ctx) {
                    ctx.sound("core:join", 0.5);
                }
                let a = if t < half {
                    t / half
                } else {
                    1.0 - (t - half) / half
                };
                self.set_veil(ctx, a);
                self.dip = if t >= SWAP_DIP {
                    None
                } else {
                    Some((t, swapped || t >= half))
                };
            }
            None => {
                if self
                    .card
                    .answer("place")
                    .and_then(Kind::from_arg)
                    .is_some_and(|k| k != self.kind)
                {
                    self.dip = Some((0.0, false));
                }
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
    /// start line): a fresh grey place, and play at once.
    fn begin(&mut self, ctx: &mut Ctx) {
        self.set_place(ctx);
        self.seat_players(ctx);
        ctx.avatar_fade(false);
        self.reset_town(ctx);
        self.play_view(ctx);
        self.golden = false;
        self.squad = self.painters.iter().flatten().count().max(1);
        // Everyone just raised a hand facing the TV: their straight ahead.
        // (Autoplay's bots start their round afresh too: their timing is
        // on the round's clock, which starts again at 0 on KEEP PLAYING.)
        for slot in 0..MAX_PLAYERS {
            if let Some(p) = self.painters[slot].as_mut() {
                p.bot = Bot::new(slot as u32 * 7 + 3);
            }
            if let (Some(p), Some(b)) = (self.painters[slot].as_mut(), ctx.player(slot)) {
                p.aim.calibrate(&b);
            }
        }
        self.go(ctx, State::Playing);
    }

    fn enter_playing(&mut self, ctx: &mut Ctx) {
        let half = ctx.field() * 0.5;
        self.panel(ctx, Vec2::new(0.0, half.y - 70.0), Vec2::new(660.0, 96.0));
        let text = self.label(
            ctx,
            "COLOUR!",
            36.0,
            ink(),
            0.0,
            Vec2::new(0.0, half.y - 48.0),
            z::HUD,
        );
        let mut bar = Shape::new();
        bar.rounded_rect(
            Vec2::new(0.5, 0.0),
            Vec2::new(1.0, 22.0),
            0.0,
            Color::srgb(1.0, 0.62, 0.1),
            Color::srgb(1.0, 0.45, 0.05),
        );
        let bar_mesh = ctx.mesh(&bar, false);
        let mut back = Shape::new();
        back.rounded_rect(Vec2::ZERO, Vec2::new(612.0, 30.0), 6.0, ink(), ink());
        back.rounded_rect(
            Vec2::ZERO,
            Vec2::new(604.0, 22.0),
            4.0,
            Color::srgb(0.88, 0.88, 0.86),
            Color::srgb(0.88, 0.88, 0.86),
        );
        let back_mesh = ctx.mesh(&back, false);
        let back_node = ctx.spawn_mesh(back_mesh, None, Tf::at(0.0, half.y - 92.0, z::HUD));
        self.screen.push(back_node);
        let fill = ctx.spawn_mesh(
            bar_mesh,
            None,
            Tf::at(-302.0, half.y - 92.0, z::HUD + 0.1).scaled_xy(Vec2::new(0.0, 1.0)),
        );
        self.screen.push(fill);
        self.hud_meter = Some((text, fill, u32::MAX));
        let time = self.label(
            ctx,
            "",
            46.0,
            gold(),
            6.0,
            Vec2::new(half.x - 160.0, half.y - 60.0),
            z::HUD,
        );
        self.hud_time = Some((time, u32::MAX));
        self.stats_at = 0.0;
    }

    fn enter_results(&mut self, ctx: &mut Ctx) {
        // Balloons in flight finish nowhere: the round is over.
        self.clear_flight(ctx);
        ctx.sound("core:fanfare", 0.5);
        let pct = (self.progress * 100.0).round() as u32;
        let headline = if self.finale.is_some() {
            self.kind.done_line()
        } else {
            match pct {
                0..=24 => "The colour is coming back!",
                25..=49 => "What a splash!",
                _ => "It's waking up!",
            }
        };
        if !self.card_art {
            self.panel(ctx, Vec2::new(0.0, 360.0), Vec2::new(1180.0, 190.0));
        }
        self.bob(
            ctx,
            headline,
            76.0,
            PLAYER_COLORS[0],
            Vec2::new(0.0, 390.0),
            0.0,
        );
        // The amount is a small detail under the cheer (none shown at 0).
        if pct > 0 {
            self.label(
                ctx,
                &format!("{}: {pct}% painted", self.kind.name()),
                34.0,
                ink().with_alpha(0.7),
                0.0,
                Vec2::new(0.0, 305.0),
                z::HUD,
            );
        }
        let seated: Vec<usize> = (0..MAX_PLAYERS)
            .filter(|&s| self.painters[s].is_some())
            .collect();
        let n = seated.len() as f32;
        for (i, &slot) in seated.iter().enumerate() {
            let x = (i as f32 - (n - 1.0) * 0.5) * 520.0;
            // A cheer by colour, no tallies (positive only: nothing to
            // compare side by side).
            let cheer = ["Super splatter!", "Colour hero!"][slot % MAX_PLAYERS];
            let line = format!("{}: {cheer}", player_name(slot));
            // (Just under the headline's panel, clear of the core's end
            // band, which goes up over the middle and bottom.)
            self.label(
                ctx,
                &line,
                40.0,
                player_light(slot),
                5.0,
                Vec2::new(x, 200.0),
                z::HUD,
            );
        }
        // (Painting again is the core's end band: KEEP PLAYING.)
    }

    // ---- per frame ------------------------------------------------------

    fn title(&mut self, ctx: &mut Ctx) {
        self.seat_players(ctx);
        // Players can try throwing (and aiming) on the title: cleared at the start.
        self.players(ctx, true);
        self.aim_marks(ctx, true);
        self.fly(ctx);
        self.town_life(ctx, false);
        // A slow sway of the camera over the square.
        let t = ctx.time();
        let pos = CAM_POS + Vec3::new((t * 0.15).sin() * 0.6, (t * 0.11).sin() * 0.15, 0.0);
        self.set_camera(ctx, pos, CAM_AT, CAM_FOV);
        // The place is the card's middle card (the start is the card's
        // ready check and the core's count-in: `begin`).
        self.swap_step(ctx);
    }

    /// KEEP PLAYING, behind the core's count-in: the painters stand ready
    /// (aiming, not throwing) over the grey place.
    fn ready_step(&mut self, ctx: &mut Ctx) {
        self.seat_players(ctx);
        self.players(ctx, false);
        self.aim_marks(ctx, true);
        self.town_life(ctx, false);
    }

    fn playing(&mut self, ctx: &mut Ctx) {
        self.seat_players(ctx);
        self.players(ctx, self.finale.is_none());
        self.aim_marks(ctx, self.finale.is_none());
        self.fly(ctx);
        self.town_life(ctx, true);
        if self.stats && self.clock >= self.stats_at {
            self.stats_at += 10.0;
            ctx.log(&format!(
                "splat-squad: {} {:.0} s: meter {:.3} (model {:.3}), goal {:.2}",
                self.kind.arg(),
                self.clock,
                self.meter,
                self.world.greys.meter(),
                pace::goal(self.kind, self.squad)
            ));
        }
        // The meter and the clock.
        let pct = (self.progress * 100.0).round() as u32;
        if let Some((text, fill, shown)) = self.hud_meter.as_mut() {
            if *shown != pct {
                // (No "0%": the number appears with the first colour.)
                ctx.set_text(
                    *text,
                    &if pct > 0 {
                        format!("COLOUR! {pct}%")
                    } else {
                        "COLOUR!".to_string()
                    },
                );
                let half = ctx.field() * 0.5;
                ctx.set_transform(
                    *fill,
                    Tf::at(-302.0, half.y - 92.0, z::HUD + 0.1)
                        .scaled_xy(Vec2::new(604.0 * self.progress.max(0.01), 1.0)),
                );
                *shown = pct;
            }
        }
        if let Some(at) = self.finale {
            // The colour floods out over everything; then the results.
            let f = ((self.clock - at) / FLOOD_SECS).clamp(0.0, 1.0);
            self.flood = FLOOD_REACH * (1.0 - (1.0 - f).powi(2));
            if self.clock - at >= FINALE_SECS {
                self.go(ctx, State::Results);
            }
            return;
        }
        let left = (ROUND_SECS - self.clock).ceil().max(0.0) as u32;
        if let Some((node, shown)) = self.hud_time.as_mut() {
            if *shown != left {
                ctx.set_text(*node, &format!("{}:{:02}", left / 60, left % 60));
                if left <= 5 && left > 0 {
                    ctx.sound("core:tick", 0.5);
                }
                *shown = left;
            }
        }
        if !self.golden && self.clock > ROUND_SECS - GOLDEN_SECS {
            self.golden = true;
            self.announcer.say(
                ctx,
                "Golden minute: MEGA balloons!",
                gold(),
                72.0,
                120.0,
                2.8,
            );
            ctx.sound("core:golden", 0.6);
        }
        if self.meter >= pace::goal(self.kind, self.squad) {
            // The squad painted their share: the rest floods with colour.
            ctx.log(&format!(
                "splat-squad: {} with {} painted its goal at {:.1} s (meter {:.3}, model {:.3})",
                self.kind.arg(),
                self.squad,
                self.clock,
                self.meter,
                self.world.greys.meter()
            ));
            self.finale = Some(self.clock);
            for l in &self.landmarks {
                self.woken[l.id as usize] = true;
            }
            self.world.greys.restore_all();
            self.announcer
                .say(ctx, self.kind.done_line(), gold(), 80.0, 120.0, FINALE_SECS);
            ctx.sound("wake.wav", 0.8);
            ctx.sound("core:cheer", 0.5);
            if let Some((node, _)) = self.hud_time.as_mut() {
                ctx.set_text(*node, "");
            }
        } else if self.clock >= ROUND_SECS {
            ctx.log(&format!(
                "splat-squad: {} with {}: time up (meter {:.3}, model {:.3})",
                self.kind.arg(),
                self.squad,
                self.meter,
                self.world.greys.meter()
            ));
            ctx.sound("core:whistle", 0.5);
            self.go(ctx, State::Results);
        }
    }

    fn results(&mut self, ctx: &mut Ctx) {
        self.aim_marks(ctx, false);
        self.town_life(ctx, false);
        self.fly(ctx);
        // The celebration has had its moment: the core's end band (KEEP
        // PLAYING: the same place again; GO BACK and its quiet time-out:
        // home) goes up over it.
        if !self.ended && !self.stay && self.clock >= END_INPUT_DELAY {
            self.ended = true;
            self.card.round_over(ctx);
        }
    }

    /// Bakes the next slice of the town's AO; a finished chunk replaces
    /// its mesh.
    fn bake(&mut self, ctx: &mut Ctx) {
        let Some(b) = self.baking.as_mut() else {
            return;
        };
        let mut budget = BAKE_PER_FRAME;
        while budget > 0 && b.chunk < b.chunks.len() {
            let (builder, mesh) = &mut b.chunks[b.chunk];
            let n = builder.vertex_count();
            let to = (b.at + budget).min(n);
            builder.bake_range(&b.grid, b.at, to);
            budget -= to - b.at;
            b.at = to;
            if to >= n {
                ctx.replace_mesh3d(*mesh, &builder.finish(&self.world.surfaces));
                b.chunk += 1;
                b.at = 0;
            }
        }
        if b.chunk >= b.chunks.len() {
            self.baking = None;
        }
    }

    /// The comic words pop in, float up and go.
    fn pops(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt();
        let cam = self.camera;
        let field = ctx.field();
        self.pops.retain_mut(|(node, at, age)| {
            *age += dt;
            if *age > 1.1 {
                ctx.despawn(*node);
                return false;
            }
            let s = if *age < 0.12 {
                0.2 + *age / 0.12 * 1.0
            } else if *age > 0.9 {
                (1.1 - *age) / 0.2
            } else {
                1.0
            };
            if let Some(p) = cam.project(*at + Vec3::Y * (1.3 + *age * 0.6), field) {
                ctx.set_transform(
                    *node,
                    Tf::at_v(safe(p, field), z::EFFECT).scaled(s.max(0.01)),
                );
            }
            true
        });
    }
}

impl Game for SplatSquad {
    fn new(ctx: &mut Ctx) -> Self {
        let kind = ctx
            .arg("level")
            .and_then(Kind::from_arg)
            .unwrap_or(Kind::Square);
        let mut game = SplatSquad {
            baking: None,
            state: State::Title,
            clock: 0.0,
            kind,
            pal: town::palette(),
            art: None,
            scene: None,
            pool: Vec::new(),
            pool_used: 0,
            world: PaintWorld::new(Vec::new(), Vec::new()),
            landmarks: Vec::new(),
            awake: [0.0; 9],
            woken: [false; 9],
            meter: 0.0,
            progress: 0.0,
            painters: [None, None],
            balloons: Vec::new(),
            drops: [Vec::new(), Vec::new()],
            drops_shown: [0; MAX_PLAYERS],
            water: Vec::new(),
            waves: Vec::new(),
            stamps: Stamps::default(),
            camera: Camera3 {
                fov_y_deg: CAM_FOV,
                ..Camera3::looking_at(CAM_POS, CAM_AT)
            },
            seed: 0x5EED_5A1A,
            golden: false,
            finale: None,
            flood: 0.0,
            squad: 1,
            screen: Vec::new(),
            bobs: Vec::new(),
            announcer: Announcer::default(),
            card: play_card(kind),
            ended: false,
            dip: None,
            veil: None,
            veil_step: 0,
            pops: Vec::new(),
            hud_meter: None,
            hud_time: None,
            errors_logged: false,
            // The phone starts at Medium, a desktop at High; quality=0|1|2 pins one.
            gov: Governor::new(ctx.phone(), Governor::parse(ctx.arg("quality"))),
            frame_n: 0,
            stats: ctx.arg("stats") == Some("1"),
            stats_at: 0.0,
            fixed_aim: ctx
                .arg("aim")
                .and_then(|a| a.parse::<f32>().ok())
                .map(|a| a.clamp(-1.0, 1.0)),
            stay: ctx.arg("stay") == Some("1"),
            card_art: ctx.arg("card") == Some("1"),
        };
        ctx.ambient(0.0);
        if !ctx.has_3d() {
            // An older DadTainment: say so kindly, nothing else.
            game.state = State::Update;
            ctx.seats(op::SEATS_HIDDEN);
            game.bob(
                ctx,
                "SPLAT SQUAD",
                140.0,
                PLAYER_COLORS[0],
                Vec2::new(0.0, 200.0),
                0.0,
            );
            game.label(
                ctx,
                "This game needs a newer DadTainment.",
                54.0,
                cream(),
                6.0,
                Vec2::new(0.0, 0.0),
                z::HUD,
            );
            game.label(
                ctx,
                "Please update the app, then come back to paint the town!",
                40.0,
                cream(),
                5.0,
                Vec2::new(0.0, -80.0),
                z::HUD,
            );
            return game;
        }
        ctx.seat_limit(MAX_PLAYERS);
        // The card opens on the place kept for this session (else the
        // `level=` start option, else the town square); it's built there.
        game.card.open(ctx);
        let kind = game
            .card
            .answer("place")
            .and_then(Kind::from_arg)
            .unwrap_or(kind);
        let art = game.build_art(ctx);
        game.art = Some(art);
        game.veil = Some(veil(ctx));
        game.build_level(ctx, kind);
        game.go(ctx, State::Title);
        game
    }

    fn update(&mut self, ctx: &mut Ctx) {
        self.clock += ctx.dt();
        for b in &self.bobs {
            b.update(ctx);
        }
        self.announcer.update(ctx);
        if self.state == State::Update {
            return;
        }
        // The Play Card: the place, the start (after the core's count-in),
        // KEEP PLAYING (the same place again), back to the card.
        match self.card.update(ctx) {
            Some(CardEvent::Start) => self.begin(ctx),
            // (The new place comes in under a dip: `swap_step`.)
            Some(CardEvent::Changed(_)) => {}
            // KEEP PLAYING: the results go while the core counts in.
            Some(CardEvent::Replaying) => self.go(ctx, State::Ready),
            Some(CardEvent::ToCard) => self.go(ctx, State::Title),
            _ => {}
        }
        if !self.errors_logged && ctx.material_errors().next().is_some() {
            ctx.log("splat-squad: town.wgsl failed to compile; drawing plain");
            self.errors_logged = true;
        }
        // Quality: down a tier if the frames run slow or the phone warms.
        if self
            .gov
            .frame(ctx.dt(), ctx.frame_load(), ctx.thermal_level())
        {
            self.apply_tier(ctx);
        }
        match self.state {
            State::Update => {}
            State::Title => self.title(ctx),
            State::Ready => self.ready_step(ctx),
            State::Playing => self.playing(ctx),
            State::Results => self.results(ctx),
        }
        self.pops(ctx);
        self.flush_paint(ctx);
        self.bake(ctx);
    }
}

export_game!(SplatSquad);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_player_stands_in_the_middle_and_a_pair_side_by_side() {
        for slot in 0..MAX_PLAYERS {
            let one = SplatSquad::spots(&[slot], PLAYER_Z);
            assert_eq!(one, vec![(slot, Vec3::new(0.0, 0.0, PLAYER_Z))]);
        }
        let two = SplatSquad::spots(&[0, 1], PLAYER_Z);
        let (red, blue) = (two[0].1.x, two[1].1.x);
        assert!(red < 0.0 && blue > red + 1.5, "{red} {blue}");
        assert!((red + blue).abs() < 1e-4, "centred");
    }

    #[test]
    fn the_play_card_asks_only_for_the_place_on_a_carousel_of_four() {
        let card = play_card(Kind::Square);
        let rail = card.rail();
        // One step, the place: four cards on a carousel, the last step
        // (the middle card is the choice; the ready check starts). No
        // level (the aim assist does that), no per-player step, no
        // grown-ups' setting.
        assert_eq!(rail.steps.len(), 1);
        assert_eq!(rail.live_steps(), vec![0]);
        let place = &rail.steps[0];
        assert_eq!(place.key, "place");
        assert_eq!(place.kind, dadtainment_sdk::playcard::StepKind::Group);
        assert_eq!(place.options.len(), 4);
        assert!(
            place
                .options
                .iter()
                .all(|o| o.image.is_some() && Kind::from_arg(&o.id).is_some())
        );
        assert_eq!(card.answer("place"), Some("square"));
        assert_eq!(card.setting_value("lights"), None);
    }

    #[test]
    fn the_card_opens_on_the_start_option_place() {
        for k in Kind::ALL {
            assert_eq!(play_card(k).answer("place"), Some(k.arg()));
        }
    }

    #[test]
    fn the_goal_and_how_lines_fit_on_one_line() {
        // (About 40 characters, so the goal clears the title.)
        assert!(GOAL.len() <= 40, "{}", GOAL.len());
        assert!(HOW.len() <= 48, "{}", HOW.len());
    }

    #[test]
    fn flowers_bloom_from_buds() {
        let items = [Tf3::at(0.0, 0.0, 0.0).scaled(1.0)];
        assert!((SplatSquad::bloom(&items, 0.0)[0].scale.x - 0.3).abs() < 1e-4);
        assert!((SplatSquad::bloom(&items, 1.0)[0].scale.x - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_mover_turns_and_grows_about_its_pivot() {
        let pivot = Vec3::new(3.0, 2.0, -1.0);
        let tf = about(pivot, Quat::from_rotation_y(1.0), 1.0, Vec3::ZERO);
        // The pivot stays put; a point beside it goes round it.
        assert!(tf.matrix().transform_point3(pivot).distance(pivot) < 1e-4);
        let p = pivot + Vec3::X;
        assert!((tf.matrix().transform_point3(p).distance(pivot) - 1.0).abs() < 1e-4);
        let up = about(pivot, Quat::IDENTITY, 1.0, Vec3::Y * 2.0);
        assert!(
            up.matrix()
                .transform_point3(pivot)
                .distance(pivot + Vec3::Y * 2.0)
                < 1e-4
        );
        let half = about(pivot, Quat::IDENTITY, 0.5, Vec3::ZERO);
        assert!(half.matrix().transform_point3(pivot).distance(pivot) < 1e-4);
        assert!((half.matrix().transform_point3(p).distance(pivot) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn the_aim_ring_faces_up_and_is_a_metre_across() {
        let m = ring_mesh();
        let r = m
            .pos
            .iter()
            .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
            .fold(0.0, f32::max);
        assert!((r - 0.5).abs() < 1e-3);
        assert!(m.pos.iter().all(|p| p[1] == 0.0));
        // Wound to face +Y.
        for t in m.idx.chunks(3) {
            let (a, b, c) = (
                Vec3::from(m.pos[t[0] as usize]),
                Vec3::from(m.pos[t[1] as usize]),
                Vec3::from(m.pos[t[2] as usize]),
            );
            assert!((b - a).cross(c - a).y >= -1e-6);
        }
    }
}
