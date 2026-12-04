//! **Pet Paradise**: a walk round a sunny pet paradise, meeting the Pet
//! Pals animals where they live (Pet Pals' fourth card on the title).
//!
//! The rules are sim.rs (walking, the animals' lives, meeting them, the
//! discoveries, the goals, the picnic), the place map.rs, the world's
//! meshes build.rs, the reading of each player read.rs, the cameras cam.rs
//! and the split screen split.rs. This file builds it all on the title
//! (a few meshes a frame), puts it on screen each frame, and plays its
//! sounds and words.
//!
//! - **Solo** is full screen, a third-person camera behind your avatar.
//!   **Two players** share one view while they're close; wandering apart,
//!   the screen splits smoothly (and joins again as they meet).
//! - The animals are the visits' own, in the look chosen on the title
//!   (Cosy or Fluffy), lighter for the open meadow (pets3d's
//!   `Zoo::paradise`: a near model, and a lighter far one swapped in by
//!   distance, with a margin so it never flickers).
//! - Quality tiers and a governor like the other 3D games (the visits'
//!   governor; a tier lower while split); no real-time shadows and no
//!   point lights at all (soft blob shadows under everything).

pub mod build;
pub mod cam;
pub mod map;
pub mod read;
pub mod sim;
pub mod split;

use dadtainment_sdk::protocol::{MAX_PLAYERS as SLOTS, op};
use dadtainment_sdk::scene3d::{
    Alpha, Avatar3d, Camera3, Card, Fog, Grade, Light, MaterialId, Mesh3, Pbr, Post, Quat, Scene3d,
    ShaderMat, ShaderSrc, Tf3, Vec3,
};
use dadtainment_sdk::ui::{cream, gold, z};
use dadtainment_sdk::{Color, Ctx, MeshId, Music, Node, Shape, Tf, Vec2, Voice};

use crate::cosy::hex;
use crate::gesture::{Gesture, demo};
use crate::mesh::Part;
use crate::pets3d::{Act, Pet3, Species, Zoo};
use crate::plans::At;
use crate::style::Style;
use crate::tools::{self, Food, Library, Picture, Tool};
use cam::{Rig, View};
use read::Reader;
use sim::{BallState, Cue, Ev, FindKind, FindState, Mode, Phase, Sim};

/// Pet Paradise's quality tiers (the visits' governor picks the index; a
/// step lower while the screen is split, which draws the scene twice).
#[derive(Clone, Copy, Debug)]
pub struct PTier {
    pub name: &'static str,
    pub render_scale: f32,
    pub msaa: u8,
    /// Animals nearer than this to a camera use the near model (m).
    pub near: f32,
    /// Fur shells drawn on near Fluffy animals.
    pub shells: u32,
}

pub const PTIERS: [PTier; 4] = [
    PTier {
        name: "high",
        render_scale: 0.75,
        msaa: 4,
        near: 9.0,
        shells: 4,
    },
    PTier {
        name: "medium",
        render_scale: 0.667,
        msaa: 2,
        near: 7.5,
        shells: 3,
    },
    PTier {
        name: "low",
        render_scale: 0.6,
        msaa: 2,
        near: 6.0,
        shells: 2,
    },
    PTier {
        name: "lowest",
        render_scale: 0.55,
        msaa: 1,
        near: 5.0,
        shells: 1,
    },
];

/// The lights: one sun for the Fluffy look (the Cosy look's shaders light
/// themselves), never casting real-time shadows, and no point lights.
pub const SUN_SHADOWS: u8 = 0;

/// At most this many animals use the near model at once (the nearest).
/// (Two since the camera moved back: the third nearest is several metres
/// off and reads the same far, which keeps a view under 100k triangles.)
pub const NEAR_MAX: usize = 2;

/// Does animal `k` (its camera distances `dist`) use the near model? The
/// nearest `NEAR_MAX` within the tier's distance, with a margin either
/// way (a metre and a rank), so it never flickers between the two.
pub fn near_model(dist: &[f32], k: usize, is_far: bool, tier: &PTier) -> bool {
    let rank = dist.iter().filter(|d| **d < dist[k]).count();
    if is_far {
        rank < NEAR_MAX && dist[k] < tier.near - 0.6
    } else {
        rank <= NEAR_MAX && dist[k] < tier.near + 0.6
    }
}

/// The tier in use: the governor's, one lower while split.
pub fn tier_index(governor: usize, split: bool) -> usize {
    (governor + split as usize).min(PTIERS.len() - 1)
}

/// The day's and the sunset's colours.
const DAY_HORIZON: u32 = 0xFFEAF0;
const DAY_ZENITH: u32 = 0x9ED3FF;
const EVE_HORIZON: u32 = 0xFFC27A;
const EVE_MIDDLE: u32 = 0xFF9F9A;
const EVE_ZENITH: u32 = 0x8E86C8;

fn lin3(c: u32) -> [f32; 3] {
    let l = hex(c).to_linear_array();
    [l[0], l[1], l[2]]
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// The paradise world shader's params.
fn world_params(mode: f32, sunset: f32) -> [[f32; 4]; 7] {
    let haze = mix3(lin3(DAY_HORIZON), lin3(EVE_HORIZON), sunset * 0.8);
    // (A light haze, starting further out: depth without washing the
    // colours out.)
    [
        [mode, 0.06, 1.5, 0.3],
        [
            crate::cosy::KEY[0],
            crate::cosy::KEY[1],
            crate::cosy::KEY[2],
            0.28,
        ],
        [0.32, 0.14, 0.19, 0.3],
        [0.22, 1.0, 0.5, 0.98],
        [haze[0], haze[1], haze[2], 34.0],
        [1.0, 0.86, 0.74, 0.42 * sunset],
        [170.0, 0.0, 0.0, 0.0],
    ]
}

fn water_params(sunset: f32) -> [[f32; 4]; 4] {
    let sky = mix3(lin3(0xCFEFFF), lin3(EVE_MIDDLE), sunset);
    [
        [0.62, 0.86, 0.86, 0.55],
        [0.18, 0.55, 0.68, 0.7],
        [sky[0], sky[1], sky[2], 0.18],
        [1.0, 0.82, 0.7, 0.5 * sunset],
    ]
}

/// Towards the sun: high in the south-west by day, low in the
/// west-north-west at the picnic.
fn sun_dir(sunset: f32) -> Vec3 {
    Vec3::new(-0.45, 0.75, 0.45)
        .normalize()
        .lerp(Vec3::new(-0.82, 0.07, -0.56).normalize(), sunset)
        .normalize()
}

fn sky_params(sunset: f32) -> [[f32; 4]; 6] {
    let s = sun_dir(sunset);
    let f = |c: u32| {
        let l = lin3(c);
        [l[0], l[1], l[2], 0.0]
    };
    [
        [s.x, s.y, s.z, sunset],
        f(DAY_HORIZON),
        f(DAY_ZENITH),
        f(EVE_HORIZON),
        f(EVE_MIDDLE),
        f(EVE_ZENITH),
    ]
}

/// The world's materials.
struct Mats {
    toon: MaterialId,
    flat: MaterialId,
    lit: MaterialId,
    blend: MaterialId,
    water: MaterialId,
    sky: MaterialId,
}

impl Mats {
    fn new(ctx: &mut Ctx) -> Mats {
        let mat = |ctx: &mut Ctx, mode: f32| {
            let p = world_params(mode, 0.0);
            ctx.shader_material(&ShaderMat {
                vertex: true,
                fog: false,
                params: &p,
                ..ShaderMat::new(ShaderSrc::Asset("shaders/paradise.wgsl"))
            })
        };
        let toon = mat(ctx, 0.0);
        let flat = mat(ctx, 1.0);
        let lit = mat(ctx, 2.0);
        let blend = ctx.material3d(&Pbr {
            base: Color::WHITE,
            unlit: true,
            alpha: Alpha::Blend,
            fog: false,
            ..Pbr::default()
        });
        let wp = water_params(0.0);
        let water = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Blend,
            depth_write: false,
            fog: false,
            params: &wp,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/water.wgsl"))
        });
        let sp = sky_params(0.0);
        let sky = ctx.shader_material(&ShaderMat {
            fog: false,
            params: &sp,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/sky.wgsl"))
        });
        Mats {
            toon,
            flat,
            lit,
            blend,
            water,
            sky,
        }
    }

    fn sunset(&self, ctx: &mut Ctx, u: f32) {
        for (m, mode) in [(self.toon, 0.0), (self.flat, 1.0), (self.lit, 2.0)] {
            ctx.set_params(m, 0, &world_params(mode, u));
        }
        ctx.set_params(self.water, 0, &water_params(u));
        ctx.set_params(self.sky, 0, &sky_params(u));
    }
}

/// The small things built once: the ball, the treat, the feather toy, the
/// tug rope, a butterfly, a blob shadow, a splash ring.
struct Props {
    ball: MeshId,
    treat: MeshId,
    wand: MeshId,
    rope: MeshId,
    knot: MeshId,
    wing: MeshId,
    body: MeshId,
    shadow: MeshId,
    ring: MeshId,
}

/// A part as a mesh without the uv streams the world doesn't use (half
/// the bytes to send).
fn up(p: &Part) -> Mesh3 {
    let mut m = p.mesh();
    m.uv.clear();
    m.uv1.clear();
    m
}

fn lin(c: Color, a: f32) -> [f32; 4] {
    let mut l = c.to_linear_array();
    l[3] = a;
    l
}

/// A see-through disc (rings from the middle), its alpha by `f(radius)`.
fn soft_disc(rings: u32, f: &dyn Fn(f32) -> f32, c: Color) -> Part {
    let mut p = Part::new();
    let seg = 24;
    let l = c.to_linear_array();
    for j in 0..=rings {
        let t = j as f32 / rings as f32;
        for i in 0..seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            p.m.pos.push([a.cos() * t, 0.0, a.sin() * t]);
            p.m.nrm.push([0.0, 1.0, 0.0]);
            p.m.col.push([l[0], l[1], l[2], f(t)]);
        }
    }
    for j in 0..rings {
        for i in 0..seg {
            let (a, b) = (j * seg + i, j * seg + (i + 1) % seg);
            p.m.idx.extend([a, b, a + seg, b, b + seg, a + seg]);
        }
    }
    p
}

fn props_meshes(ctx: &mut Ctx) -> Props {
    let one = |c: Color| move |_: Vec3, _: Vec3| lin(c, 0.0);
    let mut ball = Part::new();
    ball.ellipsoid(
        Vec3::ZERO,
        Vec3::splat(0.1),
        Quat::IDENTITY,
        14,
        8,
        |d, _| {
            lin(
                if d.y.abs() < 0.22 {
                    hex(0xFFFDF8)
                } else {
                    hex(0xFF6F8E)
                },
                0.0,
            )
        },
    );
    let mut treat = Part::new();
    treat.ellipsoid(
        Vec3::ZERO,
        Vec3::new(0.07, 0.022, 0.022),
        Quat::IDENTITY,
        10,
        6,
        one(hex(0xE9B67E)),
    );
    for (x, z) in [
        (-0.07f32, -0.022f32),
        (-0.07, 0.022),
        (0.07, -0.022),
        (0.07, 0.022),
    ] {
        treat.ellipsoid(
            Vec3::new(x, 0.0, z),
            Vec3::splat(0.03),
            Quat::IDENTITY,
            8,
            6,
            one(hex(0xE9B67E)),
        );
    }
    let mut wand = Part::new();
    wand.tube(
        &[Vec3::ZERO, Vec3::new(0.0, 0.5, 0.05)],
        6,
        1,
        |_| 0.012,
        |_, _| lin(hex(0xB98B62), 0.0),
    );
    for (o, c) in [
        (Vec3::new(0.0, 0.56, 0.06), hex(0xFF9FB2)),
        (Vec3::new(0.04, 0.6, 0.05), hex(0xC9B3E6)),
        (Vec3::new(-0.04, 0.6, 0.07), hex(0xFFE07A)),
    ] {
        wand.ellipsoid(
            o,
            Vec3::new(0.035, 0.09, 0.02),
            Quat::from_rotation_z(o.x * 6.0),
            8,
            6,
            one(c),
        );
    }
    // A rope a metre long along +y (scaled to its length), striped.
    let mut rope = Part::new();
    rope.tube(
        &[Vec3::ZERO, Vec3::Y],
        8,
        1,
        |_| 0.028,
        |t, _| {
            lin(
                if (t * 8.0) as i32 % 2 == 0 {
                    hex(0xFFF1DC)
                } else {
                    hex(0x7FB8F0)
                },
                0.0,
            )
        },
    );
    let mut knot = Part::new();
    knot.ellipsoid(
        Vec3::ZERO,
        Vec3::splat(0.05),
        Quat::IDENTITY,
        8,
        6,
        one(hex(0x7FB8F0)),
    );
    // A butterfly's wing (two-sided: drawn with a double-sided material),
    // and its little body.
    let mut wing = Part::new();
    let pts = [
        Vec2::new(0.0, 0.0),
        Vec2::new(0.05, 0.05),
        Vec2::new(0.09, 0.03),
        Vec2::new(0.08, -0.02),
        Vec2::new(0.05, -0.05),
        Vec2::new(0.02, -0.04),
    ];
    for p in pts {
        wing.m.pos.push([p.x, 0.0, p.y]);
        wing.m.nrm.push([0.0, 1.0, 0.0]);
        wing.m.col.push([1.0, 1.0, 1.0, 1.0]);
    }
    for i in 1..pts.len() as u32 - 1 {
        wing.m.idx.extend([0, i + 1, i]);
    }
    let mut body = Part::new();
    body.ellipsoid(
        Vec3::ZERO,
        Vec3::new(0.012, 0.012, 0.04),
        Quat::IDENTITY,
        6,
        4,
        one(hex(0x5A4A55)),
    );
    let shadow = soft_disc(4, &|t| 0.32 * (1.0 - t * t).powi(2), hex(0x4F7A55));
    let ring = soft_disc(
        6,
        &|t| {
            if t > 0.55 {
                0.7 * ((t - 0.78) * 7.0).cos().max(0.0)
            } else {
                0.0
            }
        },
        Color::WHITE,
    );
    Props {
        ball: ctx.mesh3d(&up(&ball)),
        treat: ctx.mesh3d(&up(&treat)),
        wand: ctx.mesh3d(&up(&wand)),
        rope: ctx.mesh3d(&up(&rope)),
        knot: ctx.mesh3d(&up(&knot)),
        wing: ctx.mesh3d(&up(&wing)),
        body: ctx.mesh3d(&up(&body)),
        shadow: ctx.mesh3d(&up(&shadow)),
        ring: ctx.mesh3d(&up(&ring)),
    }
}

/// The world's meshes on the core, merged for a look (build.rs
/// `Chunk::merged`: three a chunk).
struct WorldIds {
    style: Style,
    chunks: Vec<[Option<MeshId>; 3]>,
    water: MeshId,
    sky: MeshId,
}

/// Sending the world, a few chunks a frame.
struct Upload {
    style: Style,
    next: usize,
    ids: Vec<[Option<MeshId>; 3]>,
}

/// Chunks sent each frame while getting ready on the title.
const CHUNKS_A_FRAME: usize = 4;

/// Each chunk mesh's material slot for a look.
fn chunk_mats(m: &Mats, style: Style) -> [MaterialId; 3] {
    if style == Style::Cosy {
        [m.flat, m.toon, m.blend]
    } else {
        [m.lit, m.flat, m.blend]
    }
}

/// A 2D effect: a heart, a twinkle, a pea, a z.
struct Spark {
    node: Node,
    pos: Vec2,
    vel: Vec2,
    life: f32,
    max: f32,
    size: f32,
    fall: f32,
}

/// The care moves on the strip under a player with an animal.
const STRIP: [(Gesture, &str); 6] = [
    (Gesture::Pat, "Pet"),
    (Gesture::Offer, "Treat"),
    (Gesture::Throw, "Fetch"),
    (Gesture::Wiggle, "Feather"),
    (Gesture::Hug, "Hug"),
    (Gesture::Tickle, "Tickle"),
];

fn strip_tool(g: Gesture) -> Option<Tool> {
    match g {
        Gesture::Offer => Some(Tool::Food(Food::Biscuit)),
        Gesture::Throw => Some(Tool::Ball),
        Gesture::Wiggle => Some(Tool::Wand),
        _ => None,
    }
}

fn find_tool(k: FindKind) -> Option<Tool> {
    match k {
        FindKind::Burrow => Some(Tool::Food(Food::Carrot)),
        FindKind::Nest => Some(Tool::Peas),
        _ => None,
    }
}

/// Each family's colour on the hello row (the animals' own coats).
const PAW_COLORS: [u32; 5] = [0xF8CF95, 0xF6B58A, 0xE8C9A6, 0xE8A86C, 0xFFE07A];

fn heart_shape(on: bool) -> Shape {
    let mut s = Shape::new();
    if on {
        crate::props::heart(&mut s, Vec2::ZERO, 20.0, Color::srgb(1.0, 0.45, 0.6));
    } else {
        crate::props::heart(&mut s, Vec2::ZERO, 20.0, Color::srgba(1.0, 1.0, 1.0, 0.95));
        crate::props::heart(
            &mut s,
            Vec2::new(0.0, 1.0),
            13.0,
            Color::srgba(0.85, 0.75, 0.8, 0.8),
        );
    }
    s
}

fn paw_shape(c: Color) -> Shape {
    let mut s = Shape::new();
    s.circle(Vec2::new(0.0, -4.0), 11.0, c);
    for (x, y) in [(-11.0, 7.0), (-4.0, 12.0), (4.0, 12.0), (11.0, 7.0)] {
        s.circle(Vec2::new(x, y), 4.5, c);
    }
    s
}

fn fade_shape(a: f32) -> Shape {
    let mut s = Shape::new();
    s.rounded_rect(
        Vec2::ZERO,
        Vec2::new(4000.0, 2400.0),
        0.0,
        Color::srgba(1.0, 0.86, 0.72, a),
        Color::srgba(1.0, 0.8, 0.66, a),
    );
    s
}

const FADES: [&str; 6] = ["fade0", "fade1", "fade2", "fade3", "fade4", "fade5"];

/// What's on the 2D layer.
struct Hud {
    nodes: Vec<Node>,
    goal_heart: [Node; 3],
    goal_text: [Node; 3],
    paws: [Node; 5],
    meter_fill: Node,
    toast: Node,
    toast_t: f32,
    divider: Node,
    /// Each player's prompt (a discovery's move) and care strip, and the
    /// desktop bots' hands.
    prompts: Vec<(usize, Picture, Option<FindKind>)>,
    strips: Vec<(usize, Vec<Picture>, bool)>,
    bots: Vec<(usize, [Node; 2])>,
    headline: Option<Node>,
    heart_on: MeshId,
    heart_off: MeshId,
    paw_on: [MeshId; 5],
    paw_off: MeshId,
    shown_goals: [bool; 3],
    shown_paws: [bool; 5],
}

/// Everything on screen while the paradise is played.
struct Run {
    sim: Sim,
    style: Style,
    nodes: Vec<Node>,
    pets: Vec<Pet3>,
    shadows: Vec<Node>,
    balls: Vec<(usize, Node)>,
    held: Vec<(usize, Node, Node)>,
    rope: [Node; 3],
    butterflies: Vec<[Node; 3]>,
    readers: Vec<Reader>,
    rig: Rig,
    hud: Hud,
    sparks: Vec<Spark>,
    rings: Vec<(Node, Vec3, f32)>,
    loops: [Music; 2],
    sunset: f32,
    sunset_sent: f32,
    fade: Option<(Node, f32, usize)>,
    /// The tier last applied (the governor's, split).
    applied: Option<(usize, bool)>,
    bot_t: f32,
    /// A screenshot's set-up (`shot=`), if any.
    shot: Option<String>,
}

#[derive(Default)]
pub struct Paradise {
    /// The world's meshes as built (kept to send again for the other look).
    built: Option<Box<build::World>>,
    upload: Option<Upload>,
    world: Option<WorldIds>,
    mats: Option<Mats>,
    props: Option<Props>,
    /// The paradise's animals, per look (built when needed).
    zoos: Vec<Zoo>,
    run: Option<Run>,
}

impl Paradise {
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    /// Getting ready on the title (Pet Paradise chosen): the world built
    /// once, sent a few chunks a frame (merged for the look), then the
    /// look's animals. True once everything is ready.
    pub fn prepare(&mut self, ctx: &mut Ctx, style: Style) -> bool {
        if !ctx.has_3d() {
            return false;
        }
        if self.mats.is_none() {
            self.mats = Some(Mats::new(ctx));
            self.props = Some(props_meshes(ctx));
        }
        let Some(built) = &self.built else {
            self.built = Some(Box::new(build::world()));
            return false;
        };
        if self.world.as_ref().is_none_or(|w| w.style != style) {
            // (Sent again for the other look: into the same meshes.)
            if self.upload.as_ref().is_none_or(|u| u.style != style) {
                let ids = self
                    .world
                    .as_ref()
                    .map_or_else(|| vec![[None; 3]; built.chunks.len()], |w| w.chunks.clone());
                self.upload = Some(Upload {
                    style,
                    next: 0,
                    ids,
                });
            }
            let Some(u) = &mut self.upload else {
                return false;
            };
            let end = (u.next + CHUNKS_A_FRAME).min(built.chunks.len());
            for c in u.next..end {
                for (k, part) in built.chunks[c]
                    .merged(style == Style::Cosy)
                    .iter()
                    .enumerate()
                {
                    if part.m.idx.is_empty() {
                        // (Nothing of this kind here in this look.)
                        u.ids[c][k] = None;
                        continue;
                    }
                    let m = up(part);
                    match u.ids[c][k] {
                        Some(id) => ctx.replace_mesh3d(id, &m),
                        None => u.ids[c][k] = Some(ctx.mesh3d(&m)),
                    }
                }
            }
            u.next = end;
            if u.next >= built.chunks.len() {
                let (water, sky) = match &self.world {
                    Some(w) => (w.water, w.sky),
                    None => (ctx.mesh3d(&up(&built.water)), ctx.mesh3d(&built.sky)),
                };
                let ids = std::mem::take(&mut u.ids);
                self.world = Some(WorldIds {
                    style,
                    chunks: ids,
                    water,
                    sky,
                });
                self.upload = None;
                ctx.log(&format!("pet-pals: paradise built ({})", style.name()));
            }
            return false;
        }
        if !self.zoos.iter().any(|z| z.style == style) {
            self.zoos.push(Zoo::paradise(ctx, style));
            ctx.log(&format!(
                "pet-pals: paradise animals built ({})",
                style.name()
            ));
        }
        true
    }

    /// Puts the paradise on screen for these players (the count-in).
    pub fn start(
        &mut self,
        ctx: &mut Ctx,
        lib: &mut Library,
        slots: &[usize],
        style: Style,
        round: Option<f32>,
    ) {
        self.clear(ctx);
        // Anything not built yet, now.
        let mut guard = 0;
        while ctx.has_3d() && !self.prepare(ctx, style) && guard < 1000 {
            guard += 1;
        }
        let (Some(world), Some(mats), Some(props)) = (&self.world, &self.mats, &self.props) else {
            return;
        };
        let Some(zoo) = self.zoos.iter().find(|z| z.style == style) else {
            return;
        };
        let cosy = style == Style::Cosy;
        let mut nodes = Vec::new();
        // Cosy: flat paint, toon shapes and their outlines. Fluffy: lit by
        // the sun like its animals, no outlines.
        let slot_mats = chunk_mats(mats, style);
        for ids in &world.chunks {
            for (id, mat) in ids.iter().zip(slot_mats) {
                if let Some(id) = id {
                    nodes.push(ctx.spawn3d_with(
                        Some(*id),
                        Some(mat),
                        None,
                        Tf3::IDENTITY,
                        op::NODEF_VISIBLE,
                        1,
                    ));
                }
            }
        }
        nodes.push(ctx.spawn3d_with(
            Some(world.water),
            Some(mats.water),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        ));
        nodes.push(ctx.spawn3d_with(
            Some(world.sky),
            Some(mats.sky),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        ));
        if !cosy {
            // The Fluffy look's fur and world are lit: one sun (no
            // shadows) and the sky's ambient light.
            nodes.push(ctx.light3d(
                &Light::sun(Color::srgb(1.0, 0.95, 0.86), 7_000.0, SUN_SHADOWS),
                None,
                Tf3::looking_dir(-sun_dir(0.2)),
            ));
        }
        let mut sim = Sim::new(slots);
        if let Some(r) = round {
            sim.explore_secs = r;
        }
        let shot = ctx.arg("shot").map(str::to_string);
        if let Some(s) = &shot {
            stage_shot(&mut sim, s);
        }
        let mut pets = Vec::new();
        let mut shadows = Vec::new();
        for p in &sim.pals {
            let mut pet = Pet3::spawn(ctx, zoo, p.sp, p.at(), p.yaw, p.scale);
            pet.joy = 0.5;
            pets.push(pet);
            shadows.push(ctx.spawn3d_with(
                Some(props.shadow),
                Some(mats.blend),
                None,
                Tf3::at(p.pos.x, 0.012, p.pos.y).scaled(0.3 * p.scale),
                op::NODEF_VISIBLE,
                1,
            ));
        }
        let rope = [
            ctx.spawn3d_with(Some(props.rope), Some(mats.toon), None, Tf3::IDENTITY, 0, 1),
            ctx.spawn3d_with(Some(props.knot), Some(mats.toon), None, Tf3::IDENTITY, 0, 1),
            ctx.spawn3d_with(Some(props.knot), Some(mats.toon), None, Tf3::IDENTITY, 0, 1),
        ];
        let wing_cols = [
            0xFFC2D1u32,
            0xC9B3E6,
            0xFFE07A,
            0x9AD3FF,
            0xFFB98A,
            0xFFFFFF,
        ];
        let mut butterflies = Vec::new();
        for i in 0..sim::BUTTERFLIES {
            let m = ctx.material3d(&Pbr {
                base: hex(wing_cols[i % wing_cols.len()]),
                unlit: true,
                fog: false,
                double_sided: true,
                ..Pbr::default()
            });
            let root = ctx.spawn3d_with(
                Some(props.body),
                Some(mats.flat),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            );
            let l = ctx.spawn3d_with(
                Some(props.wing),
                Some(m),
                Some(root),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            );
            let r = ctx.spawn3d_with(
                Some(props.wing),
                Some(m),
                Some(root),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            );
            butterflies.push([root, l, r]);
        }
        let held = Self::held(ctx, props, mats, slots);
        let hud = Hud::spawn(ctx, lib, slots);
        // `hud=0`: no goals or meter on screen (the title card's key art).
        if ctx.arg("hud") == Some("0") {
            for n in hud
                .nodes
                .iter()
                .chain(&hud.goal_heart)
                .chain(&hud.goal_text)
                .chain(&hud.paws)
                .chain([&hud.meter_fill])
            {
                ctx.set_visible(*n, false);
            }
        }
        let loops = [
            ctx.music("birds.wav", 0.0, true),
            ctx.music("water.wav", 0.0, true),
        ];
        let finish = match ctx.arg("finish") {
            Some("comic") => op::AV3F_COMIC,
            Some("lowpoly") => op::AV3F_LOWPOLY,
            _ => op::AV3F_REALISTIC,
        };
        ctx.player_card(
            None,
            &Card {
                mode: op::CARD_OFF,
                ..Card::default()
            },
        );
        // Solid (a see-through body reads as a dotted screen at the TV's
        // distance); the animals stand beside it, not behind it.
        ctx.avatar3d(
            None,
            &Avatar3d {
                style: op::AV3_PLAIN,
                view: op::AV3_BEHIND,
                alpha: 1.0,
                rim: 0.6,
                outline: 0.012,
                variant: 255,
                flags: op::AV3F_SHADOW | op::AV3F_CONTACT | finish,
            },
        );
        mats.sunset(ctx, 0.0);
        self.run = Some(Run {
            sim,
            style,
            nodes,
            pets,
            shadows,
            balls: Vec::new(),
            held,
            rope,
            butterflies,
            readers: (0..SLOTS).map(|_| Reader::new()).collect(),
            rig: Rig::default(),
            hud,
            sparks: Vec::new(),
            rings: Vec::new(),
            loops,
            sunset: 0.0,
            sunset_sent: -1.0,
            fade: None,
            applied: None,
            bot_t: 0.0,
            shot,
        });
        ctx.log(&format!(
            "pet-pals: paradise for {} player(s) ({})",
            slots.len(),
            style.name()
        ));
    }

    /// The treat and the feather toy each player can hold (shown while
    /// they offer or wiggle), at their right wrist.
    fn held(
        ctx: &mut Ctx,
        props: &Props,
        mats: &Mats,
        slots: &[usize],
    ) -> Vec<(usize, Node, Node)> {
        slots
            .iter()
            .map(|&s| {
                let treat = ctx.spawn3d_with(
                    Some(props.treat),
                    Some(mats.toon),
                    None,
                    Tf3::IDENTITY,
                    0,
                    1,
                );
                let wand =
                    ctx.spawn3d_with(Some(props.wand), Some(mats.toon), None, Tf3::IDENTITY, 0, 1);
                ctx.attach3d(
                    treat,
                    s,
                    op::JOINT_RIGHT_WRIST,
                    Vec3::new(0.0, 0.0, 0.06),
                    false,
                );
                ctx.attach3d(wand, s, op::JOINT_RIGHT_WRIST, Vec3::ZERO, false);
                (s, treat, wand)
            })
            .collect()
    }

    /// Everyone faces the TV as play starts: their turn's neutral.
    pub fn begin(&mut self, ctx: &mut Ctx) {
        let Some(run) = &mut self.run else { return };
        for w in &run.sim.walkers {
            if let Some(b) = ctx.player(w.slot) {
                run.readers[w.slot].calibrate(&b);
            }
        }
    }

    /// The players changed mid-walk.
    pub fn reseat(&mut self, ctx: &mut Ctx, lib: &mut Library, slots: &[usize]) {
        let (Some(run), Some(props), Some(mats)) = (&mut self.run, &self.props, &self.mats) else {
            return;
        };
        run.sim.set_slots(slots);
        for (_, t, w) in run.held.drain(..) {
            ctx.despawn(t);
            ctx.despawn(w);
        }
        run.held = Self::held(ctx, props, mats, slots);
        for r in run.readers.iter_mut() {
            *r = Reader::new();
        }
        run.hud.clear(ctx);
        run.hud = Hud::spawn(ctx, lib, slots);
        ctx.log(&format!("pet-pals: paradise now {} player(s)", slots.len()));
    }

    /// The sunset picnic has begun.
    pub fn picnic(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|r| matches!(r.sim.phase, Phase::Picnic(_)))
    }

    /// Everyone has gathered at the picnic (time for the end choice).
    pub fn gathered(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.sim.finished())
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        let Some(mut run) = self.run.take() else {
            return;
        };
        for n in run.nodes.drain(..) {
            ctx.despawn(n);
        }
        for p in run.pets.drain(..) {
            p.despawn(ctx);
        }
        for n in run
            .shadows
            .drain(..)
            .chain(run.balls.drain(..).map(|b| b.1))
            .chain(run.rope)
        {
            ctx.despawn(n);
        }
        for (_, t, w) in run.held.drain(..) {
            ctx.despawn(t);
            ctx.despawn(w);
        }
        for b in run.butterflies.drain(..) {
            ctx.despawn(b[0]);
        }
        for s in run.sparks.drain(..) {
            ctx.despawn(s.node);
        }
        for (n, _, _) in run.rings.drain(..) {
            ctx.despawn(n);
        }
        if let Some((n, _, _)) = run.fade.take() {
            ctx.despawn(n);
        }
        run.hud.clear(ctx);
        for m in run.loops {
            ctx.music_control(m, op::MUSIC_STOP, 0.0);
        }
        ctx.say_stop();
    }

    // ---- the look ------------------------------------------------------------------------

    fn apply_tier(ctx: &mut Ctx, zoo: &mut Zoo, t: &PTier, style: Style, sunset: f32) {
        ctx.scene3d(&Scene3d {
            msaa: t.msaa,
            render_scale: t.render_scale,
            sharpen: 0.3,
            clear: hex(DAY_HORIZON),
        });
        ctx.fog3d(&Fog::Off, None);
        if style == Style::Cosy {
            ctx.ambient3d(Color::WHITE, 300.0);
            ctx.post3d(&Post {
                tonemap: op::TONEMAP_NONE,
                exposure_ev: 0.0,
                bloom: 0.0,
                ..Post::default()
            });
        } else {
            ctx.ambient3d(Color::srgb(0.88, 0.93, 1.0), 700.0);
            ctx.post3d(&Post {
                tonemap: op::TONEMAP_TONY,
                exposure_ev: -0.2,
                bloom: 0.0,
                ..Post::default()
            });
        }
        Self::grade(ctx, sunset);
        zoo.set_shells(t.shells);
    }

    fn grade(ctx: &mut Ctx, sunset: f32) {
        let tint = Vec3::ONE.lerp(Vec3::new(1.07, 0.93, 0.84), sunset);
        ctx.grade3d(&Grade {
            contrast: 1.04,
            saturation: 1.06 + 0.06 * sunset,
            vignette: 0.12 + 0.12 * sunset,
            vignette_softness: 0.75,
            tint,
            ..Grade::default()
        });
    }

    // ---- one frame -----------------------------------------------------------------------

    /// One frame. `live`: the walk is on (else the count-in: everything
    /// shows and idles, nobody moves).
    pub fn update(&mut self, ctx: &mut Ctx, lib: &mut Library, governor: usize, live: bool) {
        let (Some(run), Some(mats), Some(props)) = (&mut self.run, &self.mats, &self.props) else {
            return;
        };
        let Some(zoo) = self.zoos.iter_mut().find(|z| z.style == run.style) else {
            return;
        };
        let dt = ctx.dt();
        // Quality: the governor's tier, one lower while split.
        let split_now = run.rig.split.active() && ctx.split3d_available();
        if run.applied != Some((governor, split_now)) {
            let t = &PTIERS[tier_index(governor, split_now)];
            Self::apply_tier(ctx, zoo, t, run.style, run.sunset);
            run.applied = Some((governor, split_now));
            ctx.log(&format!(
                "pet-pals: paradise quality {}{}",
                t.name,
                if split_now { " (split)" } else { "" }
            ));
        }
        let tier = PTIERS[tier_index(governor, split_now)];

        // Each player: read them (or the desktop's bot), then the rules.
        let slots: Vec<usize> = run.sim.walkers.iter().map(|w| w.slot).collect();
        let mut intents = Vec::new();
        run.bot_t += dt;
        for &s in &slots {
            let listen = run.sim.listen(s);
            run.readers[s].listen(&listen);
            let body = ctx.player(s);
            let mut i = run.readers[s].update(body.as_ref(), dt);
            if let Some(shot) = &run.shot {
                i = shot_intent(&run.sim, shot, shot_move(ctx.arg("move")));
            } else if ctx.autoplay() {
                i = run.sim.autopilot(s, dt);
            }
            // The bot's hands play its move (the avatar shows it).
            if ctx.autoplay()
                && let Some(d) = i.doing
            {
                let rd = run.readers[s].last;
                if rd.scale > 0.0
                    && let Some((_, nodes)) = run.hud.bots.iter().find(|b| b.0 == s)
                {
                    let hands = demo(d.g, run.bot_t, Vec2::new(0.1, -0.45));
                    let due = ctx.time() + 0.1;
                    for (k, h) in hands.into_iter().enumerate() {
                        ctx.set_transform(nodes[k], Tf::at_v(rd.to_world(h), 0.0));
                        ctx.bot_reach(nodes[k], k == 1, due);
                    }
                }
            }
            intents.push((s, i));
        }
        if live {
            run.sim.step(dt, &intents);
        }
        let events = std::mem::take(&mut run.sim.events);

        // The sunset: warming over the last minute, golden at the picnic.
        let u = match run.sim.phase {
            Phase::Picnic(t) => (0.8 + t / 6.0).min(1.0),
            Phase::Explore => 0.8 * smooth((run.sim.t - (run.sim.explore_secs - 55.0)) / 55.0),
        };
        run.sunset = u;
        if (u - run.sunset_sent).abs() > 0.02 {
            mats.sunset(ctx, u);
            Self::grade(ctx, u);
            run.sunset_sent = u;
        }

        let views = Self::cameras(run, ctx, dt);

        // The avatars where their players walk (the title card's key art
        // is the animals' alone).
        let card = run.shot.as_deref() == Some("card");
        for w in &run.sim.walkers {
            let y = if card { -50.0 } else { w.y };
            ctx.avatar3d_place(
                w.slot,
                Vec3::new(w.pos.x, y, w.pos.y),
                Quat::from_rotation_y(-w.heading),
                1.0,
                0.0,
            );
        }

        // The animals: the nearest few close to a camera in full, the rest
        // lighter.
        let dist: Vec<f32> = run
            .sim
            .pals
            .iter()
            .map(|p| {
                views
                    .iter()
                    .map(|v| v.1.pos.distance(p.at()))
                    .fold(f32::MAX, f32::min)
            })
            .collect();
        let near: Vec<bool> = (0..dist.len())
            .map(|k| near_model(&dist, k, run.pets[k].is_far(), &tier))
            .collect();
        let burrow_peek = run.sim.finds[1].state == FindState::Shown;
        let time = ctx.time();
        for (k, p) in run.sim.pals.iter_mut().enumerate() {
            let pet = &mut run.pets[k];
            let mut at = p.at();
            if matches!(p.mode, Mode::Held) && p.sp == Species::Bunny {
                // In the burrow: ears peeping, popping up when found.
                at.y += if burrow_peek {
                    0.2 + 0.04 * (time * 3.0 + k as f32).sin().abs()
                } else {
                    0.08
                };
            }
            if p.swimming {
                at.y += 0.012 * (time * 2.2 + k as f32).sin();
            }
            pet.pos = at;
            pet.yaw = p.yaw;
            pet.scale = p.scale;
            pet.bliss = p.feel.bliss;
            pet.joy = p.feel.joy;
            pet.wag = p.feel.wag;
            pet.nuzzle = p.feel.nuzzle;
            pet.purr = p.feel.purr;
            pet.munch = p.feel.munch;
            if p.feel.beat > 0.0 {
                pet.beat(p.feel.beat);
            }
            pet.look = p.look;
            if let Some(c) = p.cue.take() {
                pet.play(match c {
                    Cue::Do(m) => Act::Do(m),
                    Cue::Happy => Act::Happy,
                    Cue::Special => Act::Special,
                    Cue::Pounce => Act::Pounce,
                });
            }
            let hop = p.hopping && !p.swimming;
            match pet.act() {
                Act::Idle if hop => pet.play(Act::Hop(1.0)),
                Act::Hop(_) if !hop => pet.play(Act::Idle),
                _ => {}
            }
            pet.set_far(ctx, !near[k]);
            pet.update(ctx, zoo, dt);
            let gy = if p.swimming {
                -1.0
            } else {
                map::ground_y(p.pos) + 0.012
            };
            let s = 0.32
                * p.scale
                * if matches!(p.mode, Mode::Held) && p.y > 1.0 {
                    0.0
                } else {
                    1.0
                };
            ctx.set_transform3d(
                run.shadows[k],
                Tf3 {
                    pos: Vec3::new(p.pos.x, gy, p.pos.y),
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(s, 1.0, s * 0.85),
                },
            );
        }

        Self::props_frame(run, ctx, zoo, props, mats);
        Self::sound_frame(run, ctx, &views);
        Self::events(run, ctx, lib, &events, &views, mats, props);
        Self::sparks(run, ctx, dt);
        Self::hud_frame(run, ctx, lib, &views, dt);
    }

    /// The views (cam.rs's rig), sent to the core: one camera, or the two
    /// halves while split.
    fn cameras(run: &mut Run, ctx: &mut Ctx, dt: f32) -> Vec<View> {
        let views = run.rig.update(&run.sim, dt, ctx.split3d_available());
        if views.len() == 2 && views[0].2 != cam::FULL {
            ctx.camera3d_view(0, &views[0].1, views[0].2);
            ctx.camera3d_view(1, &views[1].1, views[1].2);
        } else if let Some(v) = views.first() {
            ctx.camera3d(&v.1);
        }
        views
    }

    fn props_frame(run: &mut Run, ctx: &mut Ctx, zoo: &Zoo, props: &Props, mats: &Mats) {
        // The ball in flight, on the grass, or carried back.
        for b in &run.sim.balls {
            if !run.balls.iter().any(|x| x.0 == b.slot) {
                let n = ctx.spawn3d_with(
                    Some(props.ball),
                    Some(mats.toon),
                    None,
                    Tf3::at_v(b.pos),
                    op::NODEF_VISIBLE,
                    1,
                );
                run.balls.push((b.slot, n));
            }
        }
        let balls = &run.sim.balls;
        run.balls.retain(|(s, n)| {
            let keep = balls.iter().any(|b| b.slot == *s);
            if !keep {
                ctx.despawn(*n);
            }
            keep
        });
        let time = ctx.time();
        for b in &run.sim.balls {
            if let Some((_, n)) = run.balls.iter().find(|x| x.0 == b.slot) {
                let spin = if matches!(b.state, BallState::Flying { .. }) {
                    Quat::from_rotation_x(time * 12.0)
                } else {
                    Quat::IDENTITY
                };
                ctx.set_transform3d(
                    *n,
                    Tf3 {
                        pos: b.pos + Vec3::Y * 0.02,
                        rot: spin,
                        scale: Vec3::ONE,
                    },
                );
            }
        }
        // The treat and the feather toy in the hand that's offering or
        // wiggling.
        for (s, treat, wand) in &run.held {
            let d = run
                .sim
                .walker(*s)
                .and_then(|w| w.doing)
                .filter(|d| d.active);
            ctx.set_visible(*treat, d.is_some_and(|d| d.g == Gesture::Offer));
            ctx.set_visible(*wand, d.is_some_and(|d| d.g == Gesture::Wiggle));
        }
        // Biscuit's tug rope: from his mouth to the hands tugging it (or
        // lying on the grass in front of him).
        let biscuit = &run.sim.pals[0];
        let show = biscuit.rope;
        for n in run.rope {
            ctx.set_visible(n, show);
        }
        if show {
            let a = run.pets[0].spot(zoo, At::Mouth);
            let tugging = biscuit.with_slot().filter(|s| {
                run.sim
                    .walker(*s)
                    .is_some_and(|w| w.doing.is_some_and(|d| d.g == Gesture::Towel && d.active))
            });
            let b = match tugging.and_then(|s| {
                ctx.avatar_joint(s, op::JOINT_LEFT_WRIST)
                    .zip(ctx.avatar_joint(s, op::JOINT_RIGHT_WRIST))
            }) {
                Some((l, r)) => (l + r) * 0.5,
                None => {
                    let f = biscuit.facing();
                    Vec3::new(biscuit.pos.x + f.x * 0.75, 0.03, biscuit.pos.y + f.y * 0.75)
                }
            };
            let d = b - a;
            let len = d.length().max(0.01);
            let rot = Quat::from_rotation_arc(Vec3::Y, d / len);
            ctx.set_transform3d(
                run.rope[0],
                Tf3 {
                    pos: a,
                    rot,
                    scale: Vec3::new(1.0, len, 1.0),
                },
            );
            ctx.set_transform3d(run.rope[1], Tf3::at_v(a));
            ctx.set_transform3d(run.rope[2], Tf3::at_v(b));
        }
        // The butterflies (where the animals chase them), wings beating.
        for (i, b) in run.butterflies.iter().enumerate() {
            let p = sim::butterfly(i, run.sim.t);
            let q = sim::butterfly(i, run.sim.t + 0.1);
            let d = q - p;
            ctx.set_transform3d(
                b[0],
                Tf3 {
                    pos: p,
                    rot: Quat::from_rotation_y(d.x.atan2(d.z)),
                    scale: Vec3::splat(1.8),
                },
            );
            let flap = 0.2 + 1.0 * (time * 18.0 + i as f32).sin().abs();
            ctx.set_transform3d(
                b[1],
                Tf3 {
                    pos: Vec3::ZERO,
                    rot: Quat::from_rotation_z(flap),
                    scale: Vec3::ONE,
                },
            );
            ctx.set_transform3d(
                b[2],
                Tf3 {
                    pos: Vec3::ZERO,
                    rot: Quat::from_rotation_z(std::f32::consts::PI - flap),
                    scale: Vec3::ONE,
                },
            );
        }
        // Splash rings spreading on the pond.
        let dt = ctx.dt();
        run.rings.retain_mut(|(n, at, age)| {
            *age += dt;
            if *age > 1.1 {
                ctx.despawn(*n);
                return false;
            }
            let s = 0.3 + 1.0 * *age;
            ctx.set_transform3d(
                *n,
                Tf3 {
                    pos: *at,
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(s, 1.0, s),
                },
            );
            true
        });
    }

    fn sound_frame(run: &mut Run, ctx: &mut Ctx, views: &[View]) {
        // Birdsong over the meadow (softer at the sunset), the water's
        // babble near the pond and the stream.
        let near_water = views
            .iter()
            .map(|v| {
                let p = Vec2::new(v.1.pos.x, v.1.pos.z);
                let pond = (map::pond_r(p) - 1.0).max(0.0) * map::POND_R.x;
                pond.min(map::stream_dist(p))
            })
            .fold(f32::MAX, f32::min);
        let water = 0.45 * (1.0 - ((near_water - 2.0) / 12.0).clamp(0.0, 1.0));
        let birds = 0.3 * (1.0 - 0.6 * run.sunset);
        ctx.music_control(run.loops[0], op::MUSIC_VOLUME, birds);
        ctx.music_control(run.loops[1], op::MUSIC_VOLUME, water);
    }

    /// The view a player is seen in (for effects over their animals).
    fn view_of(views: &[View], slot: usize) -> Option<(Camera3, [f32; 4])> {
        views
            .iter()
            .find(|v| v.0 == slot)
            .or(views.first())
            .map(|v| (v.1, v.2))
    }

    #[allow(clippy::too_many_arguments)]
    fn events(
        run: &mut Run,
        ctx: &mut Ctx,
        lib: &mut Library,
        events: &[Ev],
        views: &[View],
        mats: &Mats,
        props: &Props,
    ) {
        let field = ctx.field();
        for e in events {
            match *e {
                Ev::Sound(s, v) => ctx.sound(s, v),
                Ev::Say(l) => {
                    ctx.say_next(
                        l,
                        if sim::bright(l) {
                            Voice::Bright
                        } else {
                            Voice::Guide
                        },
                    );
                    ctx.log(&format!("pet-pals: say {l}"));
                }
                Ev::Hearts(at, slot) | Ev::Twinkle(at, slot) => {
                    let heart = matches!(e, Ev::Hearts(..));
                    let mesh = if heart {
                        lib.get(ctx, "heart", tools::heart)
                    } else {
                        lib.get(ctx, "twinkle", tools::twinkle)
                    };
                    if let Some((cam, rect)) = Self::view_of(views, slot)
                        && let Some(p) = cam::project(&cam, at, field, rect)
                    {
                        let r = (ctx.time() * 7.7).sin();
                        Self::spark(
                            run,
                            ctx,
                            mesh,
                            p + Vec2::new(r * 30.0, 0.0),
                            Vec2::new(r * 40.0, 90.0),
                            0.9,
                            0.7 + 0.2 * r.abs(),
                            0.0,
                        );
                    }
                }
                Ev::Peas(at, slot) => {
                    let mesh = lib.get(ctx, "pea", tools::pea);
                    if let Some((cam, rect)) = Self::view_of(views, slot)
                        && let Some(p) = cam::project(&cam, at, field, rect)
                    {
                        for i in 0..8 {
                            let r = ((i * 7) as f32 * 1.7).sin();
                            Self::spark(
                                run,
                                ctx,
                                mesh,
                                p + Vec2::new(r * 30.0, 40.0),
                                Vec2::new(r * 140.0, 320.0),
                                0.9,
                                0.9,
                                900.0,
                            );
                        }
                    }
                }
                Ev::Dirt(at) | Ev::Zzz(at) => {
                    let zzz = matches!(e, Ev::Zzz(_));
                    for (_, cam, rect) in views.iter().take(2) {
                        if cam.pos.distance(at) > 14.0 {
                            continue;
                        }
                        let Some(p) = cam::project(cam, at, field, *rect) else {
                            continue;
                        };
                        if zzz {
                            let n = ctx.spawn_text(
                                "z",
                                34.0,
                                Color::srgb(0.75, 0.82, 1.0),
                                4.0,
                                None,
                                Tf::at_v(p, z::EFFECT),
                            );
                            run.sparks.push(Spark {
                                node: n,
                                pos: p,
                                vel: Vec2::new(18.0, 50.0),
                                life: 1.6,
                                max: 1.6,
                                size: 1.0,
                                fall: 0.0,
                            });
                        } else {
                            let mesh = lib.get(ctx, "dirt", dirt);
                            for i in 0..4 {
                                let r = ((i * 5) as f32 * 2.3).sin();
                                Self::spark(
                                    run,
                                    ctx,
                                    mesh,
                                    p,
                                    Vec2::new(r * 120.0, 160.0 + 40.0 * r.abs()),
                                    0.6,
                                    0.7,
                                    700.0,
                                );
                            }
                        }
                        break;
                    }
                }
                Ev::Splash(at) => {
                    if run.rings.len() < 6 {
                        let pos = Vec3::new(at.x, map::WATER_Y + 0.01, at.z);
                        let n = ctx.spawn3d_with(
                            Some(props.ring),
                            Some(mats.blend),
                            None,
                            Tf3::at_v(pos).scaled(0.3),
                            op::NODEF_VISIBLE,
                            1,
                        );
                        run.rings.push((n, pos, 0.0));
                    }
                }
                Ev::Hello(i) => {
                    let line = run.sim.pals[i].who.hello();
                    run.hud.toast(ctx, line);
                }
                Ev::Found(k) => {
                    let line = match k {
                        FindKind::Tree => "Pepper is down!",
                        FindKind::Burrow => "You found Clover!",
                        FindKind::Nest => "Baby ducklings!",
                        FindKind::Tug => "Tug of war!",
                    };
                    run.hud.toast(ctx, line);
                    ctx.sound("sparkle.wav", 0.45);
                }
                Ev::Parade(_) => {}
                Ev::Picnic => {
                    let m = lib.get(ctx, FADES[0], || fade_shape(0.15));
                    let n = ctx.spawn_mesh(m, None, Tf::at(0.0, 0.0, z::OVERLAY));
                    run.fade = Some((n, 0.0, 0));
                    ctx.sound("chime.wav", 0.5);
                    let h = ctx.spawn_text(
                        "A sunset picnic with all your friends!",
                        62.0,
                        gold(),
                        8.0,
                        None,
                        Tf::at(0.0, field.y * 0.5 - 150.0, z::HUD),
                    );
                    run.hud.headline = Some(h);
                }
            }
        }
        // The picnic's soft warm fade (everyone settling round the blanket).
        if let Some((n, t, shown)) = &mut run.fade {
            *t += ctx.dt();
            let a = if *t < 0.45 {
                *t / 0.45
            } else {
                1.0 - ((*t - 0.8) / 1.2).clamp(0.0, 1.0)
            };
            let level = ((a * 5.0).round() as usize).min(5);
            if level != *shown {
                let alpha = level as f32 / 5.0 * 0.92;
                let m = lib.get(ctx, FADES[level], move || fade_shape(alpha));
                ctx.set_mesh(*n, m);
                *shown = level;
            }
            if *t > 2.1 {
                ctx.despawn(*n);
                run.fade = None;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spark(
        run: &mut Run,
        ctx: &mut Ctx,
        mesh: MeshId,
        pos: Vec2,
        vel: Vec2,
        life: f32,
        size: f32,
        fall: f32,
    ) {
        if run.sparks.len() > 48 {
            let s = run.sparks.remove(0);
            ctx.despawn(s.node);
        }
        let node = ctx.spawn_mesh(mesh, None, Tf::at_v(pos, z::EFFECT).scaled(0.01));
        run.sparks.push(Spark {
            node,
            pos,
            vel,
            life,
            max: life,
            size,
            fall,
        });
    }

    fn sparks(run: &mut Run, ctx: &mut Ctx, dt: f32) {
        let mut i = 0;
        while i < run.sparks.len() {
            let s = &mut run.sparks[i];
            s.life -= dt;
            if s.life <= 0.0 {
                ctx.despawn(s.node);
                run.sparks.swap_remove(i);
                continue;
            }
            s.vel.y -= s.fall * dt;
            s.vel *= if s.fall > 0.0 { 1.0 } else { 1.0 - dt * 2.0 };
            s.pos += s.vel * dt;
            let age = 1.0 - s.life / s.max;
            let k = (age / 0.15).min(1.0) * (1.0 - ((age - 0.7) / 0.3).clamp(0.0, 1.0));
            ctx.set_transform(
                s.node,
                Tf::at_v(s.pos, z::EFFECT).scaled(s.size * k.max(0.01)),
            );
            i += 1;
        }
    }

    fn hud_frame(run: &mut Run, ctx: &mut Ctx, lib: &mut Library, views: &[View], dt: f32) {
        let field = ctx.field();
        let sim = &run.sim;
        let hud = &mut run.hud;
        // The goals, each ticked off with a pink heart.
        let goals = [sim.goals.hello_all, sim.goals.bunny, sim.goals.parade];
        for (k, done) in goals.into_iter().enumerate() {
            if done != hud.shown_goals[k] {
                hud.shown_goals[k] = done;
                ctx.set_mesh(
                    hud.goal_heart[k],
                    if done { hud.heart_on } else { hud.heart_off },
                );
                ctx.set_text_color(hud.goal_text[k], if done { gold() } else { cream() });
            }
        }
        let met = sim.groups_met();
        for k in 0..5 {
            if met[k] != hud.shown_paws[k] {
                hud.shown_paws[k] = met[k];
                ctx.set_mesh(
                    hud.paws[k],
                    if met[k] { hud.paw_on[k] } else { hud.paw_off },
                );
            }
        }
        // The friendship meter (it only fills).
        ctx.set_transform(
            hud.meter_fill,
            Tf::at(-170.0, field.y * 0.5 - 62.0, z::HUD + 0.2)
                .scaled_xy(Vec2::new(340.0 * sim.meter.clamp(0.0, 1.0), 1.0)),
        );
        // A hello or a discovery, for a moment.
        if hud.toast_t > 0.0 {
            hud.toast_t -= dt;
            let a = (hud.toast_t / 0.4).min(1.0);
            ctx.set_transform(
                hud.toast,
                Tf::at(0.0, field.y * 0.5 - 150.0, z::HUD).scaled(0.7 + 0.3 * a),
            );
            if hud.toast_t <= 0.0 {
                ctx.set_visible(hud.toast, false);
            }
        }
        // Each player's own part of the screen: their prompt and strip.
        let split = views.len() == 2 && views[0].2 != views[1].2;
        let n = sim.walkers.len().max(1);
        let picnic = matches!(sim.phase, Phase::Picnic(_));
        for (i, w) in sim.walkers.iter().enumerate() {
            let (cx, width) = if split {
                let r = views
                    .iter()
                    .find(|v| v.0 == w.slot)
                    .map_or([0.0, 0.0, 1.0, 1.0], |v| v.2);
                ((r[0] + r[2] * 0.5 - 0.5) * field.x, r[2] * field.x)
            } else {
                (
                    ((i as f32 + 0.5) / n as f32 - 0.5) * field.x,
                    field.x / n as f32,
                )
            };
            let bottom = -field.y * 0.5;
            let prompt = if picnic { None } else { sim.prompt(w.slot) };
            if let Some((_, pic, shown)) = hud.prompts.iter_mut().find(|p| p.0 == w.slot) {
                match prompt {
                    Some((k, progress)) => {
                        if *shown != Some(k) {
                            pic.show(ctx, lib, k.gesture(), find_tool(k), k.short());
                            *shown = Some(k);
                        }
                        pic.place(ctx, Vec2::new(cx, bottom + 200.0), z::HUD, 0.85);
                        pic.fill(ctx, progress);
                        pic.update(ctx, dt);
                    }
                    None => {
                        if shown.is_some() {
                            pic.hide(ctx);
                            *shown = None;
                        }
                    }
                }
            }
            // The care strip: an animal with them, standing still, no prompt.
            let strip = !picnic
                && prompt.is_none()
                && w.focus.is_some()
                && w.calm > 1.2
                && w.doing.is_none_or(|d| !d.active);
            if let Some((_, pics, on)) = hud.strips.iter_mut().find(|s| s.0 == w.slot) {
                if strip != *on {
                    *on = strip;
                    for (k, p) in pics.iter_mut().enumerate() {
                        if strip {
                            p.show(ctx, lib, STRIP[k].0, strip_tool(STRIP[k].0), STRIP[k].1);
                        } else {
                            p.hide(ctx);
                        }
                    }
                }
                if strip {
                    let gap = (width / 6.4).min(160.0);
                    for (k, p) in pics.iter_mut().enumerate() {
                        p.place(
                            ctx,
                            Vec2::new(cx + (k as f32 - 2.5) * gap, bottom + 115.0),
                            z::HUD,
                            (gap / 330.0).min(0.46),
                        );
                        p.update(ctx, dt);
                    }
                }
            }
        }
        // The divider over the seam.
        ctx.set_visible(hud.divider, split);
        if split {
            ctx.set_transform(
                hud.divider,
                Tf::at((run.rig.split.seam() - 0.5) * field.x, 0.0, z::HUD - 0.5),
            );
        }
    }
}

impl Hud {
    fn spawn(ctx: &mut Ctx, lib: &mut Library, slots: &[usize]) -> Hud {
        let field = ctx.field();
        let left = -field.x * 0.5 + 30.0;
        let top = field.y * 0.5 - 30.0;
        let mut nodes = Vec::new();
        let mut panel = Shape::new();
        panel.rounded_rect(
            Vec2::ZERO,
            Vec2::new(500.0, 250.0),
            26.0,
            Color::srgba(0.36, 0.3, 0.38, 0.42),
            Color::srgba(0.3, 0.25, 0.32, 0.36),
        );
        let pm = ctx.mesh(&panel, false);
        nodes.push(ctx.spawn_mesh(pm, None, Tf::at(left + 250.0, top - 125.0, z::HUD - 0.2)));
        let heart_on = ctx.mesh(&heart_shape(true), false);
        let heart_off = ctx.mesh(&heart_shape(false), false);
        let lines = [
            "Say hello to every animal",
            "Find the hidden bunny",
            "Make a pet parade",
        ];
        let mut goal_heart = Vec::new();
        let mut goal_text = Vec::new();
        for (k, l) in lines.into_iter().enumerate() {
            let y = top - 36.0 - k as f32 * 62.0 - if k > 0 { 36.0 } else { 0.0 };
            goal_heart.push(ctx.spawn_mesh(heart_off, None, Tf::at(left + 32.0, y, z::HUD)));
            // (Text is drawn centred: it starts just right of its heart.)
            goal_text.push(ctx.spawn_text(
                l,
                32.0,
                cream(),
                5.0,
                None,
                Tf::at(left + 62.0 + l.len() as f32 * 7.4, y, z::HUD),
            ));
        }
        let paw_off = ctx.mesh(&paw_shape(Color::srgba(1.0, 1.0, 1.0, 0.45)), false);
        let paw_on: [MeshId; 5] =
            std::array::from_fn(|k| ctx.mesh(&paw_shape(hex(PAW_COLORS[k])), false));
        let paws: [Node; 5] = std::array::from_fn(|k| {
            ctx.spawn_mesh(
                paw_off,
                None,
                Tf::at(left + 82.0 + k as f32 * 44.0, top - 80.0, z::HUD),
            )
        });
        // The friendship meter, top middle.
        let mut bg = Shape::new();
        bg.rounded_rect(
            Vec2::ZERO,
            Vec2::new(360.0, 30.0),
            15.0,
            Color::srgba(1.0, 1.0, 1.0, 0.8),
            Color::srgba(0.96, 0.9, 0.95, 0.8),
        );
        let bgm = ctx.mesh(&bg, false);
        nodes.push(ctx.spawn_mesh(bgm, None, Tf::at(0.0, field.y * 0.5 - 62.0, z::HUD)));
        let mut fill = Shape::new();
        fill.rounded_rect(
            Vec2::new(0.5, 0.0),
            Vec2::new(1.0, 20.0),
            0.0,
            Color::srgb(1.0, 0.55, 0.7),
            Color::srgb(1.0, 0.72, 0.6),
        );
        let fm = ctx.mesh(&fill, false);
        let meter_fill = ctx.spawn_mesh(
            fm,
            None,
            Tf::at(-170.0, field.y * 0.5 - 62.0, z::HUD + 0.2).scaled_xy(Vec2::new(0.0, 1.0)),
        );
        nodes.push(ctx.spawn_mesh(
            heart_on,
            None,
            Tf::at(-196.0, field.y * 0.5 - 62.0, z::HUD + 0.3).scaled(1.25),
        ));
        nodes.push(ctx.spawn_text(
            "Friendship",
            28.0,
            cream(),
            4.0,
            None,
            Tf::at(0.0, field.y * 0.5 - 28.0, z::HUD),
        ));
        let toast = ctx.spawn_text(
            "",
            64.0,
            gold(),
            8.0,
            None,
            Tf::at(0.0, field.y * 0.5 - 150.0, z::HUD),
        );
        let mut dv = Shape::new();
        dv.rounded_rect(
            Vec2::ZERO,
            Vec2::new(10.0, field.y + 40.0),
            5.0,
            Color::srgb(1.0, 0.98, 0.95),
            Color::srgb(1.0, 0.94, 0.9),
        );
        let dvm = ctx.mesh(&dv, false);
        let divider = ctx.spawn_mesh(dvm, None, Tf::at(field.x, 0.0, z::HUD - 0.5));
        ctx.set_visible(divider, false);
        let mut prompts = Vec::new();
        let mut strips = Vec::new();
        let mut bots = Vec::new();
        for &s in slots {
            let mut p = Picture::spawn(ctx, lib, s, Vec2::new(0.0, -3000.0), z::HUD);
            p.hide(ctx);
            prompts.push((s, p, None));
            let pics = (0..6)
                .map(|_| {
                    let mut p = Picture::spawn(ctx, lib, s, Vec2::new(0.0, -3000.0), z::HUD);
                    p.hide(ctx);
                    p
                })
                .collect();
            strips.push((s, pics, false));
            bots.push((
                s,
                [
                    ctx.spawn_empty(None, Tf::at(0.0, -3000.0, 0.0)),
                    ctx.spawn_empty(None, Tf::at(0.0, -3000.0, 0.0)),
                ],
            ));
        }
        Hud {
            nodes,
            goal_heart: [goal_heart[0], goal_heart[1], goal_heart[2]],
            goal_text: [goal_text[0], goal_text[1], goal_text[2]],
            paws,
            meter_fill,
            toast,
            toast_t: 0.0,
            divider,
            prompts,
            strips,
            bots,
            headline: None,
            heart_on,
            heart_off,
            paw_on,
            paw_off,
            shown_goals: [false; 3],
            shown_paws: [false; 5],
        }
    }

    fn toast(&mut self, ctx: &mut Ctx, text: &str) {
        ctx.set_text(self.toast, text);
        ctx.set_visible(self.toast, true);
        self.toast_t = 2.4;
    }

    fn clear(&mut self, ctx: &mut Ctx) {
        let mut all = vec![self.meter_fill, self.toast, self.divider];
        all.append(&mut self.nodes);
        all.extend(self.goal_heart);
        all.extend(self.goal_text);
        all.extend(self.paws);
        for (_, p, _) in self.prompts.drain(..) {
            all.push(p.node);
        }
        for (_, pics, _) in self.strips.drain(..) {
            all.extend(pics.into_iter().map(|p| p.node));
        }
        for (_, b) in self.bots.drain(..) {
            all.extend(b);
        }
        all.extend(self.headline.take());
        for n in all {
            ctx.despawn(n);
        }
    }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn dirt() -> Shape {
    let mut s = Shape::new();
    s.circle(Vec2::ZERO, 7.0, Color::srgb(0.72, 0.52, 0.38));
    s
}

// ---- screenshots (`shot=` start option: the desktop's key art) ------------------------

/// Sets the paradise up for a screenshot: `walk`, `meet-<who>`, `tree`,
/// `burrow`, `nest`, `tug`, `parade`, `split`, `picnic`, `card`.
fn stage_shot(sim: &mut Sim, shot: &str) {
    fn face(sim: &mut Sim, wi: usize, at: Vec2, look: Vec2) {
        let d = look - at;
        sim.walkers[wi].pos = at;
        sim.walkers[wi].heading = d.x.atan2(-d.y);
    }
    fn with(sim: &mut Sim, k: usize, wi: usize) {
        let w = &sim.walkers[wi];
        let spot = map::nearest_walkable(w.pos + w.fwd() * sim::GAP, sim.pals[k].who.foot());
        let slot = w.slot;
        let p = &mut sim.pals[k];
        p.pos = spot;
        p.y = 0.0;
        p.swimming = false;
        p.mode = Mode::With { slot };
        p.met = true;
    }
    match shot {
        "walk" => face(sim, 0, Vec2::new(1.0, 9.0), Vec2::new(-1.0, -2.0)),
        "card" => {
            // Key art: Biscuit and Peanut on the beach path, Sunny paddling
            // by the shore, the pond and the bridge beyond.
            face(sim, 0, Vec2::new(0.4, 5.0), Vec2::new(-4.5, -1.8));
            with(sim, 0, 0);
            with(sim, 3, 0);
            sim.finds[3].state = FindState::Done;
            sim.pals[4].pos = Vec2::new(-4.4, -1.4);
        }
        "tree" => face(
            sim,
            0,
            map::KITTEN_TREE + Vec2::new(2.6, -0.4),
            map::KITTEN_TREE,
        ),
        "burrow" => face(sim, 0, map::BURROW + Vec2::new(-0.6, 2.6), map::BURROW),
        "nest" => face(sim, 0, map::NEST + Vec2::new(2.0, -1.4), map::NEST),
        "tug" => {
            face(sim, 0, Vec2::new(9.5, 6.0), Vec2::new(9.5, 3.0));
            with(sim, 0, 0);
        }
        "parade" => {
            face(sim, 0, Vec2::new(0.5, 2.5), Vec2::new(4.0, -4.0));
            let slot = sim.walkers[0].slot;
            for (r, k) in [3usize, 0, 4].into_iter().enumerate() {
                let p = &mut sim.pals[k];
                p.friend = 2.0;
                p.met = true;
                p.mode = Mode::Follow { slot };
                p.parade = Some((slot, r as u32));
                p.pos = Vec2::new(-0.6 * r as f32, 3.6 + r as f32);
                p.y = 0.0;
                p.swimming = false;
            }
            sim.finds[3].state = FindState::Done;
        }
        "split" => {
            if sim.walkers.len() > 1 {
                face(sim, 0, Vec2::new(-5.0, 4.5), Vec2::new(-9.0, -1.0));
                face(sim, 1, Vec2::new(7.0, 4.0), Vec2::new(11.0, 0.0));
            }
        }
        "picnic" => sim.explore_secs = 0.5,
        s if s.starts_with("meet-") => {
            let k = match &s[5..] {
                "biscuit" | "puppy" => 0,
                "pepper" | "kitten" => 1,
                "clover" | "bunny" => 2,
                "peanut" | "guinea" => 3,
                _ => 4,
            };
            let at = if k == 4 {
                Vec2::new(-2.0, 0.6)
            } else {
                Vec2::new(0.5, 4.5)
            };
            face(sim, 0, at, at + Vec2::new(-0.6, -2.0));
            with(sim, k, 0);
            sim.finds[3].state = FindState::Done;
            if k == 1 {
                sim.finds[0].state = FindState::Done;
            }
            if k == 2 {
                sim.finds[1].state = FindState::Done;
            }
        }
        _ => {}
    }
}

/// A screenshot's care move (`move=pet|stroke|treat|fetch|feather|hug|tickle`).
fn shot_move(arg: Option<&str>) -> Option<Gesture> {
    Some(match arg? {
        "pet" | "pat" => Gesture::Pat,
        "stroke" => Gesture::Stroke,
        "treat" | "offer" => Gesture::Offer,
        "fetch" | "throw" => Gesture::Throw,
        "feather" | "wiggle" => Gesture::Wiggle,
        "hug" => Gesture::Hug,
        "tickle" => Gesture::Tickle,
        _ => return None,
    })
}

/// What a screenshot's player does (`shot=meet-<who>` cycles the care
/// moves, or does `move=`; `tree` arms up, `tug` tugs...).
fn shot_intent(sim: &Sim, shot: &str, mv: Option<Gesture>) -> sim::Intent {
    let t = sim.t;
    let g = match shot {
        "tree" => Some(Gesture::ArmsUp),
        "burrow" => Some(Gesture::Offer),
        "tug" => Some(Gesture::Towel),
        s if s.starts_with("meet-") => mv.or(Some(
            [Gesture::Pat, Gesture::Offer, Gesture::Hug, Gesture::Tickle][((t / 3.0) as usize) % 4],
        )),
        _ => None,
    };
    let march = matches!(shot, "walk" | "parade" | "split") && t > 1.0;
    // (A discovery shows itself a moment before its move.)
    let wait = if matches!(shot, "tree" | "burrow" | "nest" | "tug") {
        3.5
    } else {
        1.0
    };
    let pulse = |every: f32| (t % every) < 1.0 / 30.0 && t > wait;
    let doing = match g {
        _ if shot == "nest" => pulse(1.5).then_some(sim::Doing {
            g: Gesture::Scoop,
            active: true,
            fired: true,
            strength: 1.0,
            vigor: 1.0,
            beat: false,
        }),
        Some(Gesture::Throw) => pulse(6.0).then_some(sim::Doing {
            g: Gesture::Throw,
            active: true,
            fired: true,
            strength: 1.0,
            vigor: 1.0,
            beat: false,
        }),
        g => g.filter(|_| t > wait).map(|g| sim::Doing {
            beat: (t * 2.5).fract() < 0.08,
            ..sim::Doing::hold(g)
        }),
    };
    sim::Intent {
        march,
        pace: 1.0,
        turn: 0.0,
        doing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pets3d::{Mat, NEAR_DETAIL, build_in, far_model};
    use cam::{FULL, sees};

    /// What one view draws.
    #[derive(Clone, Copy, Default, Debug)]
    struct Cost {
        tris: usize,
        draws: usize,
        pets: usize,
    }

    /// Each species' near and far triangles and draws.
    fn animals(style: Style, shells: u32) -> Vec<(Cost, Cost)> {
        Species::ALL
            .into_iter()
            .map(|sp| {
                let near = crate::mesh::with_detail(NEAR_DETAIL, || build_in(style, sp));
                let far = far_model(style, sp);
                let fur = |m: &Mat| {
                    if *m == Mat::Fur && style == Style::Fluffy {
                        1 + shells as usize
                    } else {
                        1
                    }
                };
                let n = Cost {
                    tris: near
                        .pieces
                        .iter()
                        .map(|(_, m, p)| p.m.idx.len() / 3 * fur(m))
                        .sum(),
                    draws: near.pieces.len(),
                    pets: 0,
                };
                let f = Cost {
                    tris: far.pieces.iter().map(|(_, _, p)| p.m.idx.len() / 3).sum(),
                    draws: far.pieces.len(),
                    pets: 0,
                };
                (n, f)
            })
            .collect()
    }

    struct Scene {
        /// Each chunk's bounds and cost (Cosy with outlines, Fluffy without).
        chunks: Vec<(Vec3, Vec3, Cost, Cost)>,
        water: usize,
    }

    fn scene() -> Scene {
        let w = build::world();
        let chunks = w
            .chunks
            .iter()
            .map(|c| {
                let (lo, hi) = c.bounds();
                let cost = |cosy: bool| {
                    let m = c.merged(cosy);
                    Cost {
                        tris: m.iter().map(|p| p.m.idx.len() / 3).sum(),
                        draws: m.iter().filter(|p| !p.m.idx.is_empty()).count(),
                        pets: 0,
                    }
                };
                (lo, hi, cost(true), cost(false))
            })
            .collect();
        Scene {
            chunks,
            water: w.water.m.idx.len() / 3,
        }
    }

    /// What each view draws now, at this tier, in this look (the engine
    /// culls by bounds the same way).
    fn costs(
        scene: &Scene,
        zoo: &[(Cost, Cost)],
        sim: &Sim,
        views: &[View],
        tier: &PTier,
        style: Style,
    ) -> Vec<Cost> {
        views
            .iter()
            .map(|(_, cam, rect)| {
                let aspect = 16.0 / 9.0 * rect[2] / rect[3].max(1e-3);
                // The water and the sky dome.
                let mut c = Cost {
                    tris: scene.water + 32 * 16 * 2,
                    draws: 2,
                    pets: 0,
                };
                for (lo, hi, cosy, fluffy) in &scene.chunks {
                    if sees(cam, *lo, *hi, aspect) {
                        let k = if style == Style::Cosy { cosy } else { fluffy };
                        c.tris += k.tris;
                        c.draws += k.draws;
                    }
                }
                let dist: Vec<f32> = sim
                    .pals
                    .iter()
                    .map(|p| {
                        views
                            .iter()
                            .map(|v| v.1.pos.distance(p.at()))
                            .fold(f32::MAX, f32::min)
                    })
                    .collect();
                for (k, p) in sim.pals.iter().enumerate() {
                    let at = p.at() + Vec3::Y * 0.3 * p.scale;
                    let r = Vec3::splat(0.4 * p.scale);
                    if !sees(cam, at - r, at + r, aspect) {
                        continue;
                    }
                    // (The most it could be: near, inside the margin.)
                    let (near, far) = zoo[p.sp as usize];
                    let m = if near_model(&dist, k, false, tier) {
                        near
                    } else {
                        far
                    };
                    // Its blob shadow too.
                    c.tris += m.tris + 192;
                    c.pets += m.tris + 192;
                    c.draws += m.draws + 1;
                }
                c
            })
            .collect()
    }

    #[test]
    fn every_view_stays_under_100k_triangles_on_the_phone_and_the_desktop() {
        for style in Style::ALL {
            for (sp, (n, f)) in Species::ALL.into_iter().zip(animals(style, 2)) {
                eprintln!(
                    "{style:?} {sp:?}: near {} triangles in {} draws, far {} in {}",
                    n.tris, n.draws, f.tris, f.draws
                );
            }
        }
        let scene = scene();
        for style in Style::ALL {
            for slots in [vec![0usize], vec![0, 1]] {
                for governor in [0usize, 2] {
                    let mut sim = Sim::new(&slots);
                    let mut rig = Rig::default();
                    let dt = 1.0 / 30.0;
                    let (mut worst, mut sum, mut n, mut draws, mut split_seen, mut worst_pets) =
                        (0usize, 0usize, 0usize, 0usize, false, 0usize);
                    let mut frame = 0;
                    while !sim.finished() && sim.t < 400.0 {
                        let intents: Vec<(usize, sim::Intent)> =
                            slots.iter().map(|&k| (k, sim.autopilot(k, dt))).collect();
                        sim.step(dt, &intents);
                        sim.events.clear();
                        let views = rig.update(&sim, dt, true);
                        frame += 1;
                        if frame % 10 != 0 {
                            continue;
                        }
                        let split = views.len() == 2 && views[0].2 != FULL;
                        split_seen |= split;
                        let tier = PTIERS[tier_index(governor, split)];
                        let zoo = animals(style, tier.shells);
                        for c in costs(
                            &scene,
                            &zoo,
                            &sim,
                            &views[..if split { 2 } else { 1 }],
                            &tier,
                            style,
                        ) {
                            if c.tris > worst {
                                worst = c.tris;
                                worst_pets = c.pets;
                            }
                            draws = draws.max(c.draws);
                            sum += c.tris;
                            n += 1;
                        }
                    }
                    eprintln!(
                        "{:?} {} player(s), {} tier: worst {worst} triangles a view (animals {worst_pets}) (mean {}), at most {draws} draws{}",
                        style,
                        slots.len(),
                        PTIERS[governor].name,
                        sum / n.max(1),
                        if split_seen { ", split seen" } else { "" }
                    );
                    assert!(
                        worst < 100_000,
                        "{style:?} {slots:?} tier {governor}: {worst} triangles in a view"
                    );
                    assert!(draws < 260, "{style:?} {slots:?}: {draws} draws in a view");
                }
            }
        }
    }

    #[test]
    fn the_phone_budget_stays_with_the_visits() {
        // Pet Pals' visits run cool on the S10e at their Low tier (Cosy:
        // 60% scale, 2x MSAA, no lights, no bloom). The paradise's Low is
        // the same picture size; split, it drops a step (each half has
        // half the pixels: the pixels stay the same, the scene is drawn
        // twice).
        let visits = crate::quality::TIERS[2];
        let low = PTIERS[tier_index(2, false)];
        let split = PTIERS[tier_index(2, true)];
        assert!(low.render_scale <= visits.cosy_scale && low.msaa <= visits.cosy_msaa);
        assert!(
            split.render_scale <= low.render_scale
                && split.msaa <= low.msaa
                && split.near <= low.near
        );
        assert_eq!(
            crate::quality::Governor::new(true, None).tier,
            2,
            "the phone starts at Low"
        );
        // No real-time shadows and no point or spot lights, anywhere.
        assert_eq!(SUN_SHADOWS, 0);
        let src = include_str!("mod.rs");
        for banned in [concat!("Light::", "point"), concat!("Light::", "spot")] {
            assert_eq!(src.matches(banned).count(), 0, "{banned}");
        }
        // Lower tiers never cost more.
        for w in PTIERS.windows(2) {
            assert!(
                w[1].render_scale <= w[0].render_scale
                    && w[1].msaa <= w[0].msaa
                    && w[1].near <= w[0].near
                    && w[1].shells <= w[0].shells
            );
        }
    }

    #[test]
    fn two_players_split_apart_and_join_together_smoothly() {
        let mut sim = Sim::new(&[0, 1]);
        let mut rig = Rig::default();
        let dt = 1.0 / 30.0;
        let mut last: Option<Vec<View>> = None;
        let step =
            |sim: &mut Sim, rig: &mut Rig, secs: f32, last: &mut Option<Vec<View>>| -> Vec<View> {
                let mut v = Vec::new();
                for _ in 0..(secs / dt) as usize {
                    sim.step(
                        dt,
                        &[(0, sim::Intent::default()), (1, sim::Intent::default())],
                    );
                    sim.events.clear();
                    v = rig.update(sim, dt, true);
                    // The picture never jumps: each view's camera moves a
                    // little a frame (the same view as the frame before).
                    if let Some(l) = last.as_ref() {
                        for (a, b) in v.iter().zip(l.iter()) {
                            if a.0 == b.0 && a.2[0] == b.2[0] {
                                assert!(
                                    a.1.pos.distance(b.1.pos) < 0.6,
                                    "a camera jump of {}",
                                    a.1.pos.distance(b.1.pos)
                                );
                            }
                        }
                    }
                    *last = Some(v.clone());
                }
                v
            };
        let v = step(&mut sim, &mut rig, 1.0, &mut last);
        assert!(v.iter().all(|x| x.2 == FULL), "together: one picture");
        // Red walks off west, Blue east.
        sim.walkers[0].pos = Vec2::new(-6.0, 6.0);
        sim.walkers[1].pos = Vec2::new(6.0, 6.0);
        last = None;
        let v = step(&mut sim, &mut rig, 0.3, &mut last);
        assert!(v[0].2 == FULL, "not at once");
        let v = step(
            &mut sim,
            &mut rig,
            split::SPLIT_HOLD + split::SLIDE_SECS + 0.2,
            &mut last,
        );
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].2, [0.0, 0.0, 0.5, 1.0]);
        assert_eq!(v[0].0, 0, "Red (further left) has the left half");
        // Together again: it holds a moment, then slides back to one.
        sim.walkers[1].pos = Vec2::new(-4.5, 6.0);
        last = None;
        let v = step(&mut sim, &mut rig, 0.5, &mut last);
        assert!(v[0].2 != FULL, "a moment close doesn't join");
        let v = step(
            &mut sim,
            &mut rig,
            split::JOIN_HOLD + split::SLIDE_SECS + 0.3,
            &mut last,
        );
        assert!(v.iter().all(|x| x.2 == FULL));
        // Alone: always full screen, however far.
        let mut solo = Sim::new(&[0]);
        let mut rig = Rig::default();
        solo.walkers[0].pos = Vec2::new(15.0, -15.0);
        for _ in 0..60 {
            let v = rig.update(&solo, dt, true);
            assert!(v.len() == 1 && v[0].2 == FULL);
        }
    }

    #[test]
    fn the_quality_tiers_drop_a_step_while_split() {
        assert_eq!(tier_index(0, false), 0);
        assert_eq!(tier_index(0, true), 1);
        assert_eq!(tier_index(2, true), 3);
        assert_eq!(tier_index(3, true), 3);
    }
}
