//! The world on screen: a picture-book meadow (the home world), and the
//! trail's regions the pet's adventures visit (the Lily Pond at sunset so
//! far), all in one storybook art system: soft toon shading with a thin
//! ink line, modelled props (props.rs), the question in an open storybook.
//!
//! - **The meadow:** rolling hills, lollipop and blossom trees, a white
//!   picket fence, a sandy path, flower clumps and toadstools; each
//!   player's garden bed behind them.
//! - **The pond:** a wooden dock the players stand on, mirror-calm water
//!   showing the sunset sky with a glitter path, lily pads, lotus flowers,
//!   reeds, a big lily pad where the creature sits.
//! - **The storybook:** each player's question board is an open book on a
//!   post behind them; the words and pictures sit on its pages (placed so
//!   the 2D board lines up with the book from the play camera).
//! - **The garden beds** hold one plant per mastered skill, each strand
//!   its own kind, one instanced draw per kind per bed. A seedling marks
//!   where they're learning now. New plants bloom up with a little bounce.
//! - **The pet** (always smiling) stands beside the players; **the
//!   creature** of the moment is as tall as a child, in the middle distance
//!   between the book and the players, and the pet's moves arc across the
//!   middle of the screen to it. A new friend dances under a petal shower.
//! - **The pads** are round storybook pages with a rim in their colour:
//!   a hand on one thickens its rim and lights it, and its colour washes up
//!   the page as the hand holds; the chosen one pops into petals for the
//!   bed; one set aside drifts down and goes pale.
//!
//! Everything is built once; play only moves, shows and hides things.

use std::f32::consts::TAU;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Avatar3d, Camera3, Fog, Grade, Light, MaterialId, Mesh3, Pbr, Post, Quat, Scene3d,
    ShaderMat, ShaderSrc, TexId, Tf3, Vec3, look_rotation,
};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::art;
use crate::learner::{Accessory, Learner};
use crate::pads::{self, Build, PADS};
use crate::props;
use crate::quality::Tier;
use crate::shaders;
use crate::skills::{LADDER, Strand};

/// Seats (the game has two).
pub const SEATS: usize = 2;
const PETALS: usize = 24;
/// The friend moment's petal shower (per colour).
const SHOWER: usize = 24;

/// Linear RGB from sRGB.
pub fn lin(r: f32, g: f32, b: f32) -> Vec3 {
    let c = Color::srgb(r, g, b).0;
    Vec3::new(c[0], c[1], c[2])
}

fn hex(h: u32) -> Vec3 {
    lin(
        ((h >> 16) & 255) as f32 / 255.0,
        ((h >> 8) & 255) as f32 / 255.0,
        (h & 255) as f32 / 255.0,
    )
}

fn hexc(h: u32) -> Color {
    Color::srgb(
        ((h >> 16) & 255) as f32 / 255.0,
        ((h >> 8) & 255) as f32 / 255.0,
        (h & 255) as f32 / 255.0,
    )
}

fn p4(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

fn hide() -> Tf3 {
    Tf3 {
        pos: Vec3::new(0.0, -50.0, 0.0),
        rot: Quat::IDENTITY,
        scale: Vec3::ZERO,
    }
}

/// A region's set, put away (well below the ground).
fn away() -> Tf3 {
    Tf3::at(0.0, -500.0, 0.0)
}

fn shader(
    ctx: &mut Ctx,
    src: &'static str,
    params: &[[f32; 4]],
    m: ShaderMat<'static>,
) -> MaterialId {
    ctx.shader_material(&ShaderMat {
        source: ShaderSrc::Inline(src),
        params,
        ..m
    })
}

/// The trail's regions as drawn (adventure.rs REGIONS order): the meadow
/// is home; the pond is built; the woods and the sky show the meadow until
/// theirs are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Meadow,
    Pond,
    /// Sky Islands: floating grassy islands over a sea of clouds.
    Sky,
    /// The Pop-up Paper Woods: layered card hills, cut-out trees on
    /// fold-out stands, a paper sun.
    Woods,
}

impl Region {
    pub fn of(region: usize) -> Region {
        match region {
            1 => Region::Pond,
            2 => Region::Woods,
            3 => Region::Sky,
            _ => Region::Meadow,
        }
    }

    /// Its place in adventure::REGIONS (its music).
    pub fn index(self) -> usize {
        match self {
            Region::Meadow => 0,
            Region::Pond => 1,
            Region::Woods => 2,
            Region::Sky => 3,
        }
    }
}

/// Where a seat's player stands (x on the lawn) for `n` players.
pub fn stand_x(order: usize, n: usize) -> f32 {
    if n <= 1 {
        0.0
    } else {
        (order as f32 - 0.5) * 4.3
    }
}

/// How far in front of the body the answer pads float (m).
pub const PAD_FRONT: f32 = 0.3;

/// A player's body in 3D, (the shoulders' middle, the torso's length),
/// before their avatar is drawn: standing at `x`.
pub fn body_at(x: f32) -> (Vec3, f32) {
    (Vec3::new(x, 1.42, 0.0), 0.5)
}

/// Where answer pad `i` floats round a body (its shoulders' middle and
/// torso length in 3D), from the player's own build: the same place, in
/// torso lengths, that their hand reaches for (pads.rs).
pub fn pad_home(body: (Vec3, f32), build: &Build, i: usize) -> Vec3 {
    let (c, torso) = body;
    let s = build.spot(i);
    c + Vec3::new(s.x * torso, s.y * torso, PAD_FRONT)
}

/// A pad's drawn radius (m) for a body of this torso length.
pub fn pad_radius(torso: f32) -> f32 {
    pads::DRAWN * torso
}

/// A plant's place in its bed (skill index), from the bed's centre: ten
/// to a row, four rows, the first row nearest.
pub fn plant_spot(skill: usize) -> Vec3 {
    let (row, col) = (skill / 10, skill % 10);
    let x = (col as f32 - 4.5) * 0.36 + if row % 2 == 1 { 0.12 } else { 0.0 };
    Vec3::new(x, 0.1, 0.56 - row as f32 * 0.37)
}

/// Where a seat's bed lies.
pub fn bed_centre(x: f32) -> Vec3 {
    Vec3::new(x, 0.0, -3.4)
}

/// The camera in play (it stays put while a question is up, so the 2D
/// boards stay on their books): position, look-at, vertical fov.
pub const PLAY_CAM: (Vec3, Vec3, f32) =
    (Vec3::new(0.0, 1.55, 4.9), Vec3::new(0.0, 1.5, -0.4), 44.0);
/// How far from the camera the storybooks stand (m, along its view).
const BOOK_DEPTH: f32 = 5.7;

/// The play camera.
pub fn play_camera() -> Camera3 {
    Camera3 {
        pos: PLAY_CAM.0,
        rot: look_rotation(PLAY_CAM.1 - PLAY_CAM.0, Vec3::Y),
        fov_y_deg: PLAY_CAM.2,
        near: 0.1,
        far: 800.0,
        layers: 1,
    }
}

/// The world point a 2D point (play-field units, origin at the centre)
/// shows at, `depth` metres in front of the camera; and the metres per 2D
/// unit there.
pub fn unproject(cam: &Camera3, s: Vec2, field: Vec2, depth: f32) -> (Vec3, f32) {
    let f = 1.0 / (cam.fov_y_deg.to_radians() * 0.5).tan();
    let aspect = field.x / field.y.max(1.0);
    let ndc = s / (field * 0.5);
    let local = Vec3::new(ndc.x * aspect / f * depth, ndc.y / f * depth, -depth);
    (cam.pos + cam.rot * local, depth / f / (field.y * 0.5))
}

/// How an answer pad looks this frame (set by the play logic).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pod {
    pub shown: bool,
    pub pos: Vec3,
    /// Its radius (m) at full size, and how big it is now (0..~1.3).
    pub size: f32,
    pub scale: f32,
    /// A hand on it, or the chosen glow (0..1).
    pub lit: f32,
    /// The hold filling it up (0..1).
    pub fill: f32,
    /// Set aside (0..1): paler.
    pub pale: f32,
    /// Shown (1) .. gone (0).
    pub fade: f32,
    /// The hint's "this one" pulse (0..1).
    pub pulse: f32,
}

struct Bed {
    root: Node,
    /// Per strand: the instanced plants (one slot per skill of the strand)
    /// and its skills in slot order.
    plants: Vec<(Node, Vec<usize>)>,
    glow: Node,
    sprout: Node,
    /// Per skill: bloomed since (for the bounce), or shown.
    bloom: [Option<f32>; LADDER.len()],
    shown: [bool; LADDER.len()],
    learning: Option<usize>,
}

/// The family pet.
struct Buddy {
    root: Node,
    body_mesh: MeshId,
    accessories: Vec<(Accessory, Node)>,
    /// What its mesh shows (stage, colour, ears).
    key: Option<(u8, usize, usize)>,
    stage: u8,
    worn: Vec<Accessory>,
    /// A happy hop since.
    hop: Option<f32>,
    /// Casting a move since (a spin).
    cast: Option<f32>,
}

/// The creature the pet is cheering up.
struct Guest {
    root: Node,
    mesh: MeshId,
    /// What its mesh shows (creature, cheer step).
    key: Option<(usize, u8)>,
    /// Came on at; became a friend at.
    since: f32,
    friend: Option<f32>,
    /// A cheered-up bounce since.
    bounce: Option<f32>,
    shown: bool,
}

/// A move flying from the pet to the creature.
#[derive(Clone, Copy)]
struct Spark {
    t0: f32,
    node: Node,
    mat: MaterialId,
}

/// A region's set of props, and the things in it thinned by the tier
/// (instanced: their full lists).
struct Set {
    root: Node,
    thinned: Vec<(Node, Vec<Tf3>)>,
}

/// How long a move flies.
pub const SPARK_FLIGHT: f32 = 0.75;
/// A new friend's happy dance, before it skips off.
pub const DANCE: f32 = 2.6;
/// The moves' colours (pet::MOVES order).
const MOVE_COLOURS: [(f32, f32, f32); 6] = [
    (0.45, 0.95, 0.4),
    (1.0, 0.55, 0.75),
    (0.45, 0.8, 1.0),
    (1.0, 0.85, 0.3),
    (0.9, 0.5, 1.0),
    (1.0, 1.0, 0.9),
];

pub struct World {
    sky_mat: MaterialId,
    meadow_mat: MaterialId,
    water_mat: MaterialId,
    toon_mat: MaterialId,
    sun: Option<Node>,
    meadow: Set,
    pond: Set,
    woods: Set,
    sky: Set,
    region: Region,
    beds: Vec<Bed>,
    /// Each seat's storybook (the book, its post).
    books: Vec<(Node, Node)>,
    pet: Buddy,
    guest: Guest,
    sparks: Vec<Spark>,
    /// Sparks not flying (reused).
    spark_pool: Vec<(Node, MaterialId)>,
    pods: Vec<[(Node, MaterialId); PADS]>,
    petals: Vec<(Node, Option<(f32, Vec3, Vec3)>)>,
    petal_count: usize,
    /// The friend moment's shower (three colours).
    shower: Vec<Node>,
    shower_on: bool,
    /// Where each seat's player stands (None: nobody).
    stands: [Option<f32>; SEATS],
    /// Each seat's pad rims: the child's own colour (linear).
    pad_colour: [Vec3; SEATS],
    pub cam: Camera3,
    cam_init: bool,
    tier: Tier,
}

/// The pads' colours (reading order: high left, high right, low left, low
/// right): coral, sky, sun, mint.
const POD_COLOURS: [(f32, f32, f32); PADS] = [
    (1.0, 0.5, 0.42),
    (0.3, 0.62, 1.0),
    (1.0, 0.72, 0.15),
    (0.3, 0.8, 0.5),
];

/// Deterministic scatter (xorshift), 0..1.
fn scatter(seed: u32) -> impl FnMut() -> f32 {
    let mut s = seed | 1;
    move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % 10_000) as f32 / 10_000.0
    }
}

impl World {
    pub fn new(ctx: &mut Ctx, tier: &Tier) -> World {
        let plain = ShaderMat::new(ShaderSrc::Inline(""));
        let sky_mat = shader(
            ctx,
            shaders::SKY,
            &[[0.0; 4]; 6],
            ShaderMat {
                double_sided: true,
                fog: false,
                ..plain
            },
        );
        let meadow_mat = shader(ctx, shaders::MEADOW, &[[0.0; 4]; 4], plain);
        ctx.set_material_texture(meadow_mat, 0, TexId::NOISE);
        let water_mat = shader(ctx, shaders::WATER, &[[0.0; 4]; 4], plain);
        ctx.set_material_texture(water_mat, 0, TexId::NOISE);
        // The storybook look: soft bands, rim light, a thin ink line.
        let toon_params = [[1.0, 1.0, 1.0, 0.75], [3.0, 0.08, 0.22, 0.5]];
        let toon_mat = shader(ctx, shaders::TOON, &toon_params, plain);
        // (The characters: the same, a touch more rim, a firmer line.)
        let toon_char = shader(
            ctx,
            shaders::TOON,
            &[[1.0, 1.0, 1.0, 0.9], [3.0, 0.1, 0.32, 0.45]],
            plain,
        );
        let lantern = ctx.material3d(&Pbr {
            base: Color::WHITE,
            emissive: lin(1.0, 0.75, 0.35) * 1.6,
            roughness: 0.5,
            ..Pbr::default()
        });
        let solid = op::NODEF_VISIBLE | op::NODEF_CAST_SHADOW | op::NODEF_RECEIVE_SHADOW;

        // The sky (shared; its colours per region).
        let sky_mesh = ctx.mesh3d(&Mesh3::sphere(380.0, 32, 16));
        ctx.spawn3d_with(
            Some(sky_mesh),
            Some(sky_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );

        // ---- the meadow --------------------------------------------------
        let mroot = ctx.spawn3d_with(None, None, None, Tf3::IDENTITY, op::NODEF_VISIBLE, 1);
        let mut mthin = Vec::new();
        let ground = ctx.mesh3d(&Mesh3::plane(400.0, 400.0));
        ctx.spawn3d_with(
            Some(ground),
            Some(meadow_mat),
            Some(mroot),
            Tf3::at(0.0, 0.0, -100.0),
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        );
        // Rolling hills (one mesh), greens getting paler with distance.
        let mut hills = Mesh3::new();
        let hill_cols = [
            hexc(0x8cc864),
            hexc(0xa4d478),
            hexc(0xb8e08a),
            hexc(0xc8e6a0),
        ];
        for (x, z, w, h, d, k) in [
            (-24.0f32, -30.0f32, 20.0f32, 6.5f32, 12.0f32, 0usize),
            (16.0, -36.0, 24.0, 8.0, 14.0, 1),
            (42.0, -50.0, 24.0, 9.5, 16.0, 2),
            (-52.0, -56.0, 30.0, 11.0, 18.0, 2),
            (0.0, -72.0, 45.0, 13.0, 20.0, 3),
            (-9.0, -22.0, 11.0, 2.8, 7.0, 0),
            (21.0, -20.0, 10.0, 2.4, 7.0, 1),
        ] {
            hills.extend(
                &Mesh3::sphere(1.0, 40, 16).colored(hill_cols[k]),
                &Tf3 {
                    pos: Vec3::new(x, -h * 0.3, z),
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(w, h, d),
                },
            );
        }
        let m = ctx.mesh3d(&hills);
        ctx.spawn3d_with(
            Some(m),
            Some(toon_mat),
            Some(mroot),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        );
        // Lollipop and blossom trees round the lawn (one mesh: they never move).
        let mut trees = Mesh3::new();
        for (k, (x, z, s, blossom)) in [
            (-7.5f32, -6.5f32, 1.0f32, false),
            (-10.5, -11.0, 1.15, false),
            (8.0, -7.5, 1.05, true),
            (11.5, -13.0, 1.2, false),
            (-5.0, -15.0, 0.95, true),
            (4.5, -17.0, 1.1, false),
            (-13.5, -3.5, 1.1, true),
            (14.0, -4.0, 1.0, false),
            (-1.5, -21.0, 1.0, false),
            (6.0, -11.0, 0.9, false),
        ]
        .into_iter()
        .enumerate()
        {
            trees.extend(
                &props::lollipop_tree(k as u32 + 3, blossom),
                &Tf3 {
                    pos: Vec3::new(x, 0.0, z),
                    rot: Quat::from_rotation_y(k as f32 * 1.3),
                    scale: Vec3::splat(s),
                },
            );
        }
        let m = ctx.mesh3d(&trees);
        ctx.spawn3d_with(
            Some(m),
            Some(toon_mat),
            Some(mroot),
            Tf3::IDENTITY,
            solid,
            1,
        );
        // A white picket fence along the left of the lawn and behind.
        let mut fences = Mesh3::new();
        for (x, z, ang, len) in [
            (-9.5f32, -1.0f32, 0.15f32, 5.0f32),
            (-6.0, -6.0, -0.05, 3.6),
            (6.5, -8.5, 0.08, 4.5),
        ] {
            fences.extend(
                &props::fence(len),
                &Tf3 {
                    pos: Vec3::new(x, 0.0, z),
                    rot: Quat::from_rotation_y(ang),
                    scale: Vec3::ONE,
                },
            );
        }
        let m = ctx.mesh3d(&fences);
        ctx.spawn3d_with(
            Some(m),
            Some(toon_mat),
            Some(mroot),
            Tf3::IDENTITY,
            solid,
            1,
        );
        // The sandy path winding off into the hills.
        let m = ctx.mesh3d(&props::path());
        ctx.spawn3d_with(
            Some(m),
            Some(toon_mat),
            Some(mroot),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        );
        // Flower clumps and toadstools dotted over the meadow (never on the
        // lawn, the path or the creature's spot), thinned by the tier.
        let mut rnd = scatter(0x1234_5678);
        let clear =
            |x: f32, z: f32| (x.abs() < 5.2 && z > -4.6) || (x < -1.5 && x > -4.2 && z > -3.2);
        for kind in 0..5 {
            let mut items = Vec::new();
            while items.len() < if kind == 4 { 14 } else { 45 } {
                let (x, z) = (rnd() * 34.0 - 17.0, rnd() * 24.0 - 21.0);
                if clear(x, z) {
                    continue;
                }
                items.push(Tf3 {
                    pos: Vec3::new(x, 0.0, z),
                    rot: Quat::from_rotation_y(rnd() * TAU),
                    scale: Vec3::splat(0.9 + rnd() * 0.6),
                });
            }
            let mesh = if kind == 4 {
                props::toadstool()
            } else {
                props::flower_clump(kind)
            };
            let m = ctx.mesh3d(&mesh);
            let node = ctx.instances3d(m, toon_mat, Some(mroot), &items, op::NODEF_VISIBLE, 1);
            mthin.push((node, items));
        }
        // A few flowers and toadstools right by the lawn's edge (always).
        let mut near = Mesh3::new();
        for (k, (x, z)) in [
            (-4.6f32, -0.4f32),
            (4.8, 0.6),
            (-5.3, 1.6),
            (5.6, -1.4),
            (-3.9, -3.9),
            (3.6, -4.2),
        ]
        .into_iter()
        .enumerate()
        {
            let piece = if k % 3 == 2 {
                props::toadstool()
            } else {
                props::flower_clump(k)
            };
            near.extend(
                &piece,
                &Tf3 {
                    pos: Vec3::new(x, 0.0, z),
                    rot: Quat::from_rotation_y(k as f32),
                    scale: Vec3::splat(1.3),
                },
            );
        }
        let m = ctx.mesh3d(&near);
        ctx.spawn3d_with(
            Some(m),
            Some(toon_mat),
            Some(mroot),
            Tf3::IDENTITY,
            solid,
            1,
        );
        let meadow = Set {
            root: mroot,
            thinned: mthin,
        };

        // ---- the pond ----------------------------------------------------
        let proot = ctx.spawn3d_with(None, None, None, away(), op::NODEF_VISIBLE, 1);
        let mut pthin = Vec::new();
        let water = ctx.mesh3d(&Mesh3::plane(400.0, 400.0));
        ctx.spawn3d_with(
            Some(water),
            Some(water_mat),
            Some(proot),
            Tf3::at(0.0, -0.12, -100.0),
            op::NODEF_VISIBLE,
            1,
        );
        let m = ctx.mesh3d(&props::dock(11.0, 3.4));
        ctx.spawn3d_with(
            Some(m),
            Some(toon_mat),
            Some(proot),
            Tf3::at(0.0, 0.0, 0.6),
            solid,
            1,
        );
        // The far bank: low hills in sunset greens, and reeds along it.
        let mut bank = Mesh3::new();
        for (x, z, w, h, d) in [
            (-30.0f32, -45.0f32, 26.0f32, 5.0f32, 10.0f32),
            (8.0, -55.0, 34.0, 7.0, 12.0),
            (40.0, -48.0, 24.0, 5.5, 10.0),
            (-60.0, -70.0, 40.0, 10.0, 14.0),
            (20.0, -85.0, 50.0, 12.0, 16.0),
        ] {
            bank.extend(
                &Mesh3::sphere(1.0, 36, 12).colored(hexc(0x5a8a3a)),
                &Tf3 {
                    pos: Vec3::new(x, -h * 0.35, z),
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(w, h, d),
                },
            );
        }
        let mut reeds = Mesh3::new();
        for (k, (x, z, s)) in [
            (-6.2f32, -2.5f32, 1.1f32),
            (-5.0, -4.2, 1.0),
            (-7.4, -0.8, 1.2),
            (6.0, -3.0, 1.15),
            (7.2, -1.2, 1.0),
            (5.2, -5.0, 0.9),
            (-2.8, -9.0, 1.0),
            (3.2, -10.5, 1.1),
        ]
        .into_iter()
        .enumerate()
        {
            reeds.extend(
                &props::reeds(k as u32 * 7 + 1),
                &Tf3 {
                    pos: Vec3::new(x, -0.12, z),
                    rot: Quat::from_rotation_y(k as f32 * 0.9),
                    scale: Vec3::splat(s),
                },
            );
        }
        bank.extend(&reeds, &Tf3::IDENTITY);
        let m = ctx.mesh3d(&bank);
        ctx.spawn3d_with(
            Some(m),
            Some(toon_mat),
            Some(proot),
            Tf3::IDENTITY,
            solid,
            1,
        );
        // The creature's own big lily pad, by the dock (solo and two).
        let mut stage = props::lily_pad(0.7);
        stage.extend(
            &props::lotus(),
            &Tf3 {
                pos: Vec3::new(0.32, 0.0, 0.2),
                rot: Quat::IDENTITY,
                scale: Vec3::splat(0.5),
            },
        );
        let stage_mesh = ctx.mesh3d(&stage);
        let stage_node = ctx.spawn3d_with(
            Some(stage_mesh),
            Some(toon_mat),
            Some(proot),
            Tf3::at(-2.7, -0.1, -2.0).scaled(2.6),
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        );
        let _ = stage_node;
        // Lily pads and lotus flowers over the water (thinned by the tier).
        let mut rnd = scatter(0x0bad_cafe);
        for kind in 0..3 {
            let mut items = Vec::new();
            while items.len() < if kind == 2 { 12 } else { 22 } {
                let (x, z) = (rnd() * 30.0 - 15.0, rnd() * 22.0 - 24.0);
                if (x.abs() < 6.0 && z > -1.4) || (x < -1.0 && x > -4.6 && z > -4.0) {
                    continue;
                }
                let s = if kind == 2 {
                    0.7 + rnd() * 0.4
                } else {
                    0.6 + rnd() * 0.9
                };
                items.push(Tf3 {
                    pos: Vec3::new(x, -0.11, z),
                    rot: Quat::from_rotation_y(rnd() * TAU),
                    scale: Vec3::splat(s),
                });
            }
            let mesh = if kind == 2 {
                props::lotus()
            } else {
                props::lily_pad(kind as f32)
            };
            let m = ctx.mesh3d(&mesh);
            let node = ctx.instances3d(m, toon_mat, Some(proot), &items, op::NODEF_VISIBLE, 1);
            pthin.push((node, items));
        }
        let pond = Set {
            root: proot,
            thinned: pthin,
        };

        // ---- the paper woods ---------------------------------------------
        let wroot = ctx.spawn3d_with(None, None, None, away(), op::NODEF_VISIBLE, 1);
        let mut wthin = Vec::new();
        // (The floor is the pop-up book's page: cream paper, a green paper
        // lawn laid on it, the fold running across behind.)
        let floor = ctx.mesh3d(&Mesh3::plane(400.0, 400.0).colored(hexc(0xf2e6c6)));
        ctx.spawn3d_with(
            Some(floor),
            Some(toon_mat),
            Some(wroot),
            Tf3::at(0.0, 0.0, -100.0),
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        );
        let mut paper = Mesh3::new();
        // Layers of card hills, paler and bluer further back.
        for (k, (z, w, h, col)) in [
            (-9.0f32, 44.0f32, 3.2f32, 0x7cb85a),
            (-15.0, 60.0, 5.0, 0x9ccb6e),
            (-24.0, 80.0, 7.5, 0xb6d48a),
            (-36.0, 110.0, 10.0, 0xc4d8b0),
            (-55.0, 150.0, 14.0, 0xc8d4d8),
        ]
        .into_iter()
        .enumerate()
        {
            paper.extend(
                &props::paper_hills(w, h, 4 + k, k as u32 + 7, hexc(col)),
                &Tf3::at(if k % 2 == 0 { 3.0 } else { -4.0 }, -0.05, z),
            );
        }
        // Cut-out trees on their stands, in rows down the sides and behind.
        let mut rnd = scatter(0x5eed_1234);
        let mut placed = 0;
        while placed < 22 {
            let (x, z) = (rnd() * 34.0 - 17.0, -1.0 - rnd() * 18.0);
            if (x.abs() < 5.4 && z > -5.0) || (x < -1.2 && x > -4.4 && z > -3.0) {
                continue;
            }
            let s = 1.4 + rnd() * 1.4;
            paper.extend(
                &props::paper_tree(placed),
                &Tf3 {
                    pos: Vec3::new(x, 0.0, z),
                    rot: Quat::from_rotation_y((rnd() - 0.5) * 0.4),
                    scale: Vec3::splat(s),
                },
            );
            placed += 1;
        }
        paper.extend(
            &props::paper_sun(),
            &Tf3 {
                pos: Vec3::new(9.0, 15.0, -48.0),
                rot: Quat::IDENTITY,
                scale: Vec3::splat(4.5),
            },
        );
        for (x, y, z, sc) in [
            (-12.0f32, 12.0f32, -40.0f32, 4.0f32),
            (16.0, 10.0, -34.0, 3.2),
            (-2.0, 16.0, -60.0, 5.0),
        ] {
            paper.extend(
                &props::paper_cloud(),
                &Tf3 {
                    pos: Vec3::new(x, y, z),
                    rot: Quat::IDENTITY,
                    scale: Vec3::splat(sc),
                },
            );
        }
        paper.extend(&props::path(), &Tf3::IDENTITY);
        // A paper lawn laid flat on the page round the players (a cut-out
        // with a wavy edge), and the book's fold across the back.
        // (Small: the cream page shows round it from both cameras.)
        for (cx, cz, rx, rz) in [(-2.2f32, 0.2f32, 1.9f32, 1.1f32), (2.2, 0.2, 1.9, 1.1)] {
            let lawn: Vec<Vec2> = (0..40)
                .map(|i| {
                    let a = i as f32 / 40.0 * TAU;
                    let r = 1.0 + 0.07 * (a * 7.0).sin();
                    Vec2::new(a.cos() * r * rx, a.sin() * r * rz)
                })
                .collect();
            paper.extend(
                &props::cutout(&lawn, Vec2::ZERO, 0.02, hexc(0x9ccc6a)),
                &Tf3 {
                    pos: Vec3::new(cx, 0.01, cz),
                    rot: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
                    scale: Vec3::ONE,
                },
            );
        }
        // The book's fold across the back, and the creases of the page's
        // folds, printed on the paper floor.
        paper.extend(
            &Mesh3::cuboid(Vec3::new(120.0, 0.02, 0.16)).colored(hexc(0xb89e72)),
            &Tf3::at(0.0, 0.012, -5.5),
        );
        for z in [-2.9f32, -9.0] {
            paper.extend(
                &Mesh3::cuboid(Vec3::new(120.0, 0.02, 0.05)).colored(hexc(0xd9c8a2)),
                &Tf3::at(0.0, 0.012, z),
            );
        }
        // Pop-up card flats standing behind the children, under the books:
        // low hills and bushes with their fold-out tabs.
        for (k, (x, w)) in [(-4.4f32, 2.6f32), (-1.0, 1.8), (1.6, 1.6), (4.6, 2.4)]
            .into_iter()
            .enumerate()
        {
            let mut flat = props::paper_hills(
                w,
                1.1,
                2,
                k as u32 + 20,
                [
                    hexc(0x7fbf5c),
                    hexc(0xf2a24c),
                    hexc(0x92c96a),
                    hexc(0xe58a4a),
                ][k],
            );
            flat.extend(
                &Mesh3::cuboid(Vec3::new(0.08, 0.5, 0.02)).colored(hexc(0xe9dcbc)),
                &Tf3 {
                    pos: Vec3::new(0.0, 0.25, -0.2),
                    rot: Quat::from_rotation_x(-0.5),
                    scale: Vec3::ONE,
                },
            );
            paper.extend(
                &flat,
                &Tf3 {
                    pos: Vec3::new(x, 0.0, -2.4),
                    rot: Quat::from_rotation_y((k as f32 - 1.5) * 0.12),
                    scale: Vec3::ONE,
                },
            );
        }
        // Pop-up flats at the sides, angled in like a book's folded
        // scenery: a hill card with trees printed on it.
        for side in [-1.0f32, 1.0] {
            let mut flat =
                props::paper_hills(7.0, 3.2, 2, if side < 0.0 { 3 } else { 4 }, hexc(0x8cc062));
            for (k, x) in [-2.2f32, -0.4, 1.6].into_iter().enumerate() {
                flat.extend(
                    &props::paper_tree(k + 1),
                    &Tf3 {
                        pos: Vec3::new(x, 0.4, 0.05),
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(1.1 + k as f32 * 0.15),
                    },
                );
            }
            paper.extend(
                &flat,
                &Tf3 {
                    pos: Vec3::new(side * 9.0, 0.0, -2.5),
                    rot: Quat::from_rotation_y(-side * 0.75),
                    scale: Vec3::ONE,
                },
            );
        }
        let m = ctx.mesh3d(&paper);
        ctx.spawn3d_with(
            Some(m),
            Some(toon_mat),
            Some(wroot),
            Tf3::IDENTITY,
            solid,
            1,
        );
        // Toadstools and flower clumps in the clearing's edges (thinned).
        let mut rnd = scatter(0x7777_1111);
        for kind in 0..2 {
            let mut items = Vec::new();
            while items.len() < 26 {
                let (x, z) = (rnd() * 30.0 - 15.0, rnd() * 18.0 - 18.0);
                if (x.abs() < 5.2 && z > -4.6) || (x < -1.2 && x > -4.4 && z > -3.2) {
                    continue;
                }
                items.push(Tf3 {
                    pos: Vec3::new(x, 0.0, z),
                    rot: Quat::from_rotation_y(rnd() * TAU),
                    scale: Vec3::splat(1.0 + rnd() * 0.8),
                });
            }
            let mesh = if kind == 0 {
                props::toadstool()
            } else {
                props::flower_clump(1)
            };
            let m = ctx.mesh3d(&mesh);
            let node = ctx.instances3d(m, toon_mat, Some(wroot), &items, op::NODEF_VISIBLE, 1);
            wthin.push((node, items));
        }
        let woods = Set {
            root: wroot,
            thinned: wthin,
        };

        // ---- the sky islands -----------------------------------------------
        let sroot = ctx.spawn3d_with(None, None, None, away(), op::NODEF_VISIBLE, 1);
        let mut sthin = Vec::new();
        let mut sky = Mesh3::new();
        // The players' own island (wide: its edge is out of view), with a
        // few trees and flowers at its rim.
        // (Small enough that its rim shows behind the players: the clouds
        // beyond it and below.)
        sky.extend(&props::sky_island(5.6, 3), &Tf3::at(0.0, 0.0, 1.2));
        // (The sky's own things: little low-poly pines and balloons, no
        // meadow trees.)
        for (k, (x, z, s)) in [
            (-3.9f32, -2.4f32, 1.1f32),
            (4.1, -2.0, 1.2),
            (-2.4, -3.8, 0.9),
            (2.6, -4.0, 0.8),
            (-4.6, -0.6, 0.9),
        ]
        .into_iter()
        .enumerate()
        {
            sky.extend(
                &props::sky_pine(k as u32),
                &Tf3 {
                    pos: Vec3::new(x, 0.0, z),
                    rot: Quat::from_rotation_y(k as f32),
                    scale: Vec3::splat(s),
                },
            );
        }
        for (k, (x, z)) in [(-3.4f32, -1.2f32), (3.6, -3.0)].into_iter().enumerate() {
            sky.extend(
                &props::balloons(k as u32 * 2),
                &Tf3 {
                    pos: Vec3::new(x, 0.0, z),
                    rot: Quat::from_rotation_y(k as f32 * 0.8),
                    scale: Vec3::splat(1.2),
                },
            );
        }
        for (k, (x, z)) in [(-4.2f32, 0.4f32), (4.4, 0.9), (-3.4, -2.0), (3.0, -3.2)]
            .into_iter()
            .enumerate()
        {
            sky.extend(
                &props::flower_clump(k),
                &Tf3 {
                    pos: Vec3::new(x, 0.0, z),
                    rot: Quat::IDENTITY,
                    scale: Vec3::splat(1.3),
                },
            );
        }
        // Islands floating off in the distance, one with a waterfall.
        for (k, (x, y, z, r)) in [
            (-14.0f32, 3.5f32, -22.0f32, 3.2f32),
            (12.0, 6.0, -28.0, 4.0),
            (-4.0, 9.5, -40.0, 3.0),
            (24.0, 1.0, -36.0, 3.6),
            (-26.0, 7.0, -44.0, 4.5),
            (4.0, 2.5, -55.0, 5.0),
        ]
        .into_iter()
        .enumerate()
        {
            sky.extend(&props::sky_island(r, k as u32 + 9), &Tf3::at(x, y, z));
            for j in 0..3 {
                sky.extend(
                    &props::sky_pine(k as u32 + j),
                    &Tf3 {
                        pos: Vec3::new(
                            x + r * (0.4 - j as f32 * 0.35),
                            y,
                            z - r * 0.2 + j as f32 * 0.3,
                        ),
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(1.3 - j as f32 * 0.2),
                    },
                );
            }
            if k == 1 {
                sky.extend(
                    &props::waterfall(7.0),
                    &Tf3 {
                        pos: Vec3::new(x - r * 0.5, y - 0.1, z + r * 0.8),
                        rot: Quat::IDENTITY,
                        scale: Vec3::new(1.4, 1.0, 1.0),
                    },
                );
            }
        }
        // Islands framed closer at the sides, so they show from the play
        // camera, solo and two.
        for (k, (x, y, z, r)) in [
            (-8.5f32, 2.6f32, -11.0f32, 2.2f32),
            (9.0, 3.4, -13.0, 2.6),
            (-11.0, 5.5, -17.0, 2.0),
        ]
        .into_iter()
        .enumerate()
        {
            sky.extend(&props::sky_island(r, k as u32 + 30), &Tf3::at(x, y, z));
            sky.extend(
                &props::sky_pine(k as u32 + 7),
                &Tf3 {
                    pos: Vec3::new(x - r * 0.2, y, z),
                    rot: Quat::IDENTITY,
                    scale: Vec3::splat(1.1),
                },
            );
            if k == 1 {
                sky.extend(
                    &props::balloons(3),
                    &Tf3 {
                        pos: Vec3::new(x + r * 0.3, y, z + 0.3),
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(1.3),
                    },
                );
            }
        }
        // A kite flying over the left islands.
        sky.extend(
            &props::kite(),
            &Tf3 {
                pos: Vec3::new(-9.0, 7.5, -16.0),
                rot: Quat::from_rotation_z(0.25),
                scale: Vec3::splat(1.6),
            },
        );
        let m = ctx.mesh3d(&sky);
        ctx.spawn3d_with(
            Some(m),
            Some(toon_mat),
            Some(sroot),
            Tf3::IDENTITY,
            solid,
            1,
        );
        // The sea of clouds below and around (thinned by the tier).
        let mut rnd = scatter(0x51c1_0d05);
        for kind in 0..2 {
            let mut items = Vec::new();
            while items.len() < 30 {
                let (x, z) = (rnd() * 120.0 - 60.0, -8.0 - rnd() * 80.0);
                let y = -9.0 + rnd() * 2.5 + if kind == 1 { 11.0 + rnd() * 10.0 } else { 0.0 };
                if kind == 1 && x.abs() < 8.0 {
                    continue;
                }
                let s = if kind == 0 {
                    7.0 + rnd() * 8.0
                } else {
                    3.0 + rnd() * 4.0
                };
                items.push(Tf3 {
                    pos: Vec3::new(x, y, z),
                    rot: Quat::from_rotation_y(rnd() * 0.6),
                    scale: Vec3::splat(s),
                });
            }
            let m = ctx.mesh3d(&props::cloud_puff(kind as u32 + 5));
            let node = ctx.instances3d(m, toon_mat, Some(sroot), &items, op::NODEF_VISIBLE, 1);
            sthin.push((node, items));
        }
        let sky_set = Set {
            root: sroot,
            thinned: sthin,
        };

        // ---- the garden beds, one per seat ---------------------------------
        let bed_mesh = ctx.mesh3d(&art::bed(3.9, 1.55));
        let plant_meshes: Vec<(MeshId, Option<MeshId>)> = Strand::ALL
            .iter()
            .map(|&s| {
                let (m, g) = art::plant(s);
                (ctx.mesh3d(&m), g.map(|g| ctx.mesh3d(&g)))
            })
            .collect();
        let sprout_mesh = ctx.mesh3d(&art::sprout());
        let beds = (0..SEATS)
            .map(|_| {
                let root = ctx.spawn3d_with(None, None, None, hide(), op::NODEF_VISIBLE, 1);
                ctx.spawn3d_with(
                    Some(bed_mesh),
                    Some(toon_mat),
                    Some(root),
                    Tf3::IDENTITY,
                    op::NODEF_DEFAULT,
                    1,
                );
                let mut plants = Vec::new();
                let mut glow = None;
                for (k, &strand) in Strand::ALL.iter().enumerate() {
                    let skills: Vec<usize> = (0..LADDER.len())
                        .filter(|&i| LADDER[i].strand == strand)
                        .collect();
                    let items = vec![hide(); skills.len()];
                    let node = ctx.instances3d(
                        plant_meshes[k].0,
                        toon_mat,
                        Some(root),
                        &items,
                        op::NODEF_VISIBLE | op::NODEF_CAST_SHADOW | op::NODEF_NO_CULL,
                        1,
                    );
                    if let Some(g) = plant_meshes[k].1 {
                        glow = Some(ctx.instances3d(
                            g,
                            lantern,
                            Some(root),
                            &items,
                            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                            1,
                        ));
                    }
                    plants.push((node, skills));
                }
                let sprout = ctx.spawn3d_with(
                    Some(sprout_mesh),
                    Some(toon_mat),
                    Some(root),
                    hide(),
                    op::NODEF_DEFAULT,
                    1,
                );
                Bed {
                    root,
                    plants,
                    glow: glow.unwrap_or(root),
                    sprout,
                    bloom: [None; LADDER.len()],
                    shown: [false; LADDER.len()],
                    learning: None,
                }
            })
            .collect();
        // ---- the storybooks (each seat's question board) -------------------
        let book_mesh = ctx.mesh3d(&props::storybook());
        let stand_mesh = ctx.mesh3d(&props::book_stand());
        let books = (0..SEATS)
            .map(|_| {
                let b = ctx.spawn3d_with(Some(book_mesh), Some(toon_mat), None, hide(), solid, 1);
                let s = ctx.spawn3d_with(Some(stand_mesh), Some(toon_mat), None, hide(), solid, 1);
                (b, s)
            })
            .collect();
        // The family pet.
        let pet = {
            let root = ctx.spawn3d_with(None, None, None, hide(), op::NODEF_VISIBLE, 1);
            let body_mesh = ctx.mesh3d(&art::pet(1, Color::WHITE, 0));
            let body = ctx.spawn3d_with(
                Some(body_mesh),
                Some(toon_char),
                Some(root),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            let accessories = Accessory::ALL
                .iter()
                .map(|&a| {
                    let m = ctx.mesh3d(&art::accessory(a));
                    let n = ctx.spawn3d_with(
                        Some(m),
                        Some(toon_char),
                        Some(body),
                        Tf3::IDENTITY,
                        op::NODEF_DEFAULT,
                        1,
                    );
                    ctx.set_visible(n, false);
                    (a, n)
                })
                .collect();
            Buddy {
                root,
                body_mesh,
                accessories,
                key: None,
                stage: 0,
                worn: Vec::new(),
                hop: None,
                cast: None,
            }
        };
        // The creature on the trail.
        let guest = {
            let root = ctx.spawn3d_with(None, None, None, hide(), op::NODEF_VISIBLE, 1);
            let c = &crate::adventure::CREATURES[0];
            let mesh = ctx.mesh3d(&art::creature(c.look, c.body(), c.accent(), 0.0));
            ctx.spawn3d_with(
                Some(mesh),
                Some(toon_char),
                Some(root),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                1,
            );
            Guest {
                root,
                mesh,
                key: None,
                since: 0.0,
                friend: None,
                bounce: None,
                shown: false,
            }
        };
        // The moves' sparks: glowing, unlit balls of light.
        let spark_mesh = ctx.mesh3d(&art::spark());
        let spark_pool = (0..6)
            .map(|_| {
                let mat = ctx.material3d(&Pbr {
                    base: Color::WHITE,
                    emissive: lin(1.0, 1.0, 1.0) * 3.0,
                    unlit: true,
                    ..Pbr::default()
                });
                (
                    ctx.spawn3d_with(
                        Some(spark_mesh),
                        Some(mat),
                        None,
                        hide(),
                        op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                        1,
                    ),
                    mat,
                )
            })
            .collect();
        // The pads: round storybook pages (a disc facing the player).
        let mut page = Mesh3::cylinder(1.0, 0.12, 40);
        for p in &mut page.pos {
            p[1] -= 0.06;
        }
        let mut disc = Mesh3::new();
        disc.extend(
            &page,
            &Tf3 {
                pos: Vec3::ZERO,
                rot: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                scale: Vec3::ONE,
            },
        );
        let pod_mesh = ctx.mesh3d(&disc);
        let page_mat = ShaderMat {
            alpha: Alpha::Premultiplied,
            depth_write: false,
            ..plain
        };
        let pods = (0..SEATS)
            .map(|_| {
                std::array::from_fn(|k| {
                    let (r, g, b) = POD_COLOURS[k];
                    let m = shader(
                        ctx,
                        shaders::PAGE,
                        &[
                            p4(lin(r, g, b), 0.0),
                            [1.0, 0.0, 0.0, 0.0],
                            [0.0, 1.0, 0.0, 1.0],
                        ],
                        page_mat,
                    );
                    (
                        ctx.spawn3d_with(
                            Some(pod_mesh),
                            Some(m),
                            None,
                            hide(),
                            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                            1,
                        ),
                        m,
                    )
                })
            })
            .collect();
        // The celebration petals.
        let petal_mesh = ctx.mesh3d(&art::burst_petal());
        let petal_mats = [
            ctx.material3d(&Pbr {
                base: art::c(1.0, 0.85, 0.3),
                emissive: lin(1.0, 0.7, 0.2) * 0.4,
                ..Pbr::default()
            }),
            ctx.material3d(&Pbr {
                base: art::c(1.0, 0.6, 0.75),
                emissive: lin(1.0, 0.5, 0.6) * 0.3,
                ..Pbr::default()
            }),
            ctx.material3d(&Pbr {
                base: art::c(0.55, 0.85, 1.0),
                emissive: lin(0.5, 0.8, 1.0) * 0.3,
                ..Pbr::default()
            }),
        ];
        // (Two per seat for its bed, two for the creature's cheers.)
        let petals = (0..SEATS * 2 + 2)
            .map(|k| {
                (
                    ctx.instances3d(
                        petal_mesh,
                        petal_mats[k % 2],
                        None,
                        &[hide(); PETALS],
                        op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                        1,
                    ),
                    None,
                )
            })
            .collect();
        let shower = (0..3)
            .map(|k| {
                ctx.instances3d(
                    petal_mesh,
                    petal_mats[k],
                    None,
                    &[hide(); SHOWER],
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    1,
                )
            })
            .collect();
        let mut w = World {
            sky_mat,
            meadow_mat,
            water_mat,
            toon_mat,
            sun: None,
            meadow,
            pond,
            woods,
            sky: sky_set,
            region: Region::Meadow,
            beds,
            books,
            pet,
            guest,
            sparks: Vec::new(),
            spark_pool,
            pods,
            petals,
            petal_count: PETALS,
            shower,
            shower_on: false,
            stands: [None; SEATS],
            pad_colour: std::array::from_fn(|k| {
                let c = dadtainment_sdk::ui::PLAYER_COLORS[k].0;
                Vec3::new(c[0], c[1], c[2])
            }),
            cam: Camera3::default(),
            cam_init: false,
            tier: *tier,
        };
        w.set_look(ctx);
        w.apply_tier(ctx, tier);
        w
    }

    /// The region drawn now.
    pub fn region(&self) -> Region {
        self.region
    }

    /// Turns the page to a region: its set, sky, light and air.
    pub fn set_region(&mut self, ctx: &mut Ctx, r: Region) {
        if self.region == r {
            return;
        }
        self.region = r;
        ctx.set_transform3d(
            self.meadow.root,
            if r == Region::Meadow {
                Tf3::IDENTITY
            } else {
                away()
            },
        );
        ctx.set_transform3d(
            self.pond.root,
            if r == Region::Pond {
                Tf3::IDENTITY
            } else {
                away()
            },
        );
        ctx.set_transform3d(
            self.woods.root,
            if r == Region::Woods {
                Tf3::IDENTITY
            } else {
                away()
            },
        );
        ctx.set_transform3d(
            self.sky.root,
            if r == Region::Sky {
                Tf3::IDENTITY
            } else {
                away()
            },
        );
        // (The garden beds are the meadow's.)
        for slot in 0..SEATS {
            let at = match (r, self.stands[slot]) {
                (Region::Meadow, Some(x)) => Tf3::at_v(bed_centre(x)),
                _ => hide(),
            };
            ctx.set_transform3d(self.beds[slot].root, at);
        }
        self.set_look(ctx);
        let tier = self.tier;
        self.set_sun(ctx, &tier);
    }

    /// The sun's direction (towards it) and colour, lux.
    fn sun_of(&self) -> (Vec3, Color, f32) {
        let dir = |el: f32, az: f32| {
            let (el, az) = (el.to_radians(), az.to_radians());
            Vec3::new(az.sin() * el.cos(), el.sin(), az.cos() * el.cos())
        };
        match self.region {
            // (High, behind the camera to the right: faces lit, the
            // picture-book's soft shadows falling back and left.)
            Region::Meadow => (dir(50.0, 30.0), hexc(0xfff3e0), 11_000.0),
            // (Low and warm: long sunset shadows.)
            Region::Pond => (dir(18.0, 35.0), hexc(0xffbf80), 14_000.0),
            // (A warm afternoon from the left: the cut-outs cast crisp
            // paper shadows.)
            Region::Woods => (dir(40.0, -28.0), hexc(0xffe8c8), 12_000.0),
            // (Bright and high: a clear day above the clouds.)
            Region::Sky => (dir(55.0, 20.0), hexc(0xfff8ee), 12_500.0),
        }
    }

    /// The region's sky, air and grade.
    fn set_look(&mut self, ctx: &mut Ctx) {
        let (sun_dir, sun_col, _) = self.sun_of();
        let sc = sun_col.0;
        let sun_lin = Vec3::new(sc[0], sc[1], sc[2]);
        match self.region {
            Region::Meadow => {
                ctx.ambient3d(hexc(0xfff6e8), 620.0);
                ctx.fog3d(
                    &Fog::Linear {
                        color: hexc(0xf4f0dc),
                        start: 24.0,
                        end: 110.0,
                    },
                    None,
                );
                ctx.post3d(&Post {
                    tonemap: op::TONEMAP_TONY,
                    exposure_ev: 0.25,
                    bloom: 0.15,
                    ..Post::default()
                });
                ctx.grade3d(&Grade {
                    contrast: 1.04,
                    saturation: 1.12,
                    vignette: 0.22,
                    vignette_softness: 0.6,
                    ..Grade::default()
                });
                ctx.set_params(
                    self.sky_mat,
                    0,
                    &[
                        p4(hex(0x5aaaf0), 0.0),
                        p4(hex(0xd8eef8), 0.0),
                        p4(sun_dir, 0.9993),
                        p4(sun_lin, 0.4),
                        [0.6, 1.2, 0.0, 0.0],
                        p4(hex(0xbfe8a0), 0.0),
                    ],
                );
                ctx.set_params(
                    self.meadow_mat,
                    0,
                    &[
                        p4(hex(0x98cc6c), 0.0),
                        p4(hex(0xb0dc80), 0.0),
                        p4(hex(0xd8e09a), 0.25),
                        [0.0, 0.3, 4.6, 0.45],
                    ],
                );
            }
            Region::Pond => {
                ctx.ambient3d(hexc(0xffd0b0), 380.0);
                ctx.fog3d(
                    &Fog::Exp {
                        color: hexc(0xe8a888),
                        density: 0.012,
                    },
                    Some((Color::srgba(1.0, 0.75, 0.5, 0.4), 8.0)),
                );
                ctx.post3d(&Post {
                    tonemap: op::TONEMAP_TONY,
                    exposure_ev: 0.25,
                    bloom: 0.24,
                    ..Post::default()
                });
                ctx.grade3d(&Grade {
                    gain: Vec3::new(1.05, 1.0, 0.95),
                    contrast: 1.06,
                    saturation: 1.15,
                    vignette: 0.33,
                    vignette_softness: 0.6,
                    ..Grade::default()
                });
                // (The sunset glow sits ahead over the far bank.)
                let glow_dir = Vec3::new(-0.25, 0.1, -0.96).normalize();
                ctx.set_params(
                    self.sky_mat,
                    0,
                    &[
                        p4(hex(0x4a6ab8), 0.0),
                        p4(hex(0xffb07a), 0.0),
                        p4(glow_dir, 0.9995),
                        p4(hex(0xffc080), 1.6),
                        [0.5, 1.0, 0.0, 0.0],
                        p4(hex(0x3a5a6a), 0.0),
                    ],
                );
                ctx.set_params(
                    self.water_mat,
                    0,
                    &[
                        p4(hex(0x24485a), 0.0),
                        p4(hex(0xf0a07c), 0.18),
                        p4(glow_dir, 2.4),
                        p4(hex(0xffd090), 0.0),
                    ],
                );
            }
            Region::Sky => {
                ctx.ambient3d(hexc(0xeaf4ff), 700.0);
                ctx.fog3d(
                    &Fog::Linear {
                        color: hexc(0xdcecfa),
                        start: 30.0,
                        end: 130.0,
                    },
                    None,
                );
                ctx.post3d(&Post {
                    tonemap: op::TONEMAP_TONY,
                    exposure_ev: 0.2,
                    bloom: 0.15,
                    ..Post::default()
                });
                ctx.grade3d(&Grade {
                    contrast: 1.04,
                    saturation: 1.12,
                    vignette: 0.2,
                    vignette_softness: 0.6,
                    ..Grade::default()
                });
                // (Below the horizon: the white of the cloud sea.)
                ctx.set_params(
                    self.sky_mat,
                    0,
                    &[
                        p4(hex(0x4a9cf0), 0.0),
                        p4(hex(0xd6ecff), 0.0),
                        p4(sun_dir, 0.9993),
                        p4(sun_lin, 0.4),
                        [0.45, 1.25, 0.0, 0.0],
                        p4(hex(0xf2f6ff), 0.0),
                    ],
                );
            }
            Region::Woods => {
                ctx.ambient3d(hexc(0xfff0dc), 650.0);
                ctx.fog3d(
                    &Fog::Linear {
                        color: hexc(0xf2e2c4),
                        start: 22.0,
                        end: 95.0,
                    },
                    None,
                );
                ctx.post3d(&Post {
                    tonemap: op::TONEMAP_TONY,
                    exposure_ev: 0.25,
                    bloom: 0.12,
                    ..Post::default()
                });
                ctx.grade3d(&Grade {
                    contrast: 1.05,
                    saturation: 1.08,
                    vignette: 0.25,
                    vignette_softness: 0.6,
                    ..Grade::default()
                });
                ctx.set_params(
                    self.sky_mat,
                    0,
                    &[
                        p4(hex(0x9cc8e8), 0.0),
                        p4(hex(0xfbe6c4), 0.0),
                        p4(sun_dir, 0.9993),
                        p4(sun_lin, 0.3),
                        [0.0, 1.0, 0.0, 0.0],
                        p4(hex(0xd8d08c), 0.0),
                    ],
                );
            }
        }
        ctx.set_params(
            self.toon_mat,
            0,
            &[[1.0, 1.0, 1.0, 0.75], [3.0, 0.08, 0.22, 0.5]],
        );
    }

    fn set_sun(&mut self, ctx: &mut Ctx, tier: &Tier) {
        if let Some(s) = self.sun.take() {
            ctx.despawn(s);
        }
        let (dir, col, lux) = self.sun_of();
        let mut sun = Light::sun(col, lux, tier.shadows);
        sun.shadow_distance = tier.shadow_distance;
        self.sun = Some(ctx.light3d(&sun, None, Tf3::looking_dir(-dir)));
    }

    /// A quality tier: the render scale and MSAA, the sun's shadow, the
    /// scattered flowers and lily pads, the petals.
    pub fn apply_tier(&mut self, ctx: &mut Ctx, t: &Tier) {
        self.tier = *t;
        ctx.scene3d(&Scene3d {
            msaa: t.msaa,
            render_scale: t.render_scale,
            sharpen: 0.4,
            clear: Color::srgb(0.6, 0.75, 0.95),
        });
        self.set_sun(ctx, t);
        for (node, items) in self
            .meadow
            .thinned
            .iter()
            .chain(&self.pond.thinned)
            .chain(&self.woods.thinned)
            .chain(&self.sky.thinned)
        {
            let keep = (items.len() as f32 * t.flowers) as usize;
            let shown: Vec<Tf3> = items
                .iter()
                .enumerate()
                .map(|(i, tf)| if i < keep { *tf } else { hide() })
                .collect();
            ctx.set_instances3d(*node, 0, &shown);
        }
        self.petal_count = t.petals.min(PETALS);
    }

    /// The players' 3D figures: plain clothes (no hat or costume), in the
    /// clean (realistic) finish: the comic halftone read as stubble on a child's face; facing the TV like a mirror.
    pub fn avatars(&self, ctx: &mut Ctx) {
        ctx.player_card(
            None,
            &dadtainment_sdk::scene3d::Card {
                mode: op::CARD_OFF,
                ..Default::default()
            },
        );
        ctx.avatar3d(
            None,
            &Avatar3d {
                style: op::AV3_PLAIN,
                view: op::AV3_FRONT,
                alpha: 1.0,
                rim: 0.55,
                outline: 0.012,
                variant: 255,
                flags: op::AV3F_SHADOW | op::AV3F_CONTACT | op::AV3F_REALISTIC,
            },
        );
    }

    /// A seat's pads take the child's own colour on their rims.
    pub fn set_pad_colour(&mut self, slot: usize, c: Color) {
        if slot < SEATS {
            self.pad_colour[slot] = Vec3::new(c.0[0], c.0[1], c.0[2]);
        }
    }

    /// A seat's storybook: open behind them so the 2D board (`centre`,
    /// `size` in play-field units) sits on its pages, on a post to the
    /// ground; None: put away.
    pub fn book(&mut self, ctx: &mut Ctx, slot: usize, board: Option<(Vec2, Vec2)>, field: Vec2) {
        let Some(&(book, post)) = self.books.get(slot) else {
            return;
        };
        let Some((centre, size)) = board else {
            ctx.set_transform3d(book, hide());
            ctx.set_transform3d(post, hide());
            return;
        };
        let cam = play_camera();
        let (at, per) = unproject(&cam, centre, field, BOOK_DEPTH);
        // (The board sits on the big right page, 0.82 x 0.6 of the book: a
        // margin round it; the spine is off to its left.)
        let scale = Vec3::new(
            size.x * per / 0.8,
            size.y * per / 0.56,
            size.y * per / 0.56 * 0.8,
        );
        let at = at - cam.rot * Vec3::X * (props::PAGE_MIDDLE * scale.x);
        ctx.set_transform3d(
            book,
            Tf3 {
                pos: at,
                rot: cam.rot,
                scale,
            },
        );
        let bottom = at.y - 0.31 * scale.y;
        ctx.set_transform3d(
            post,
            Tf3 {
                pos: Vec3::new(at.x, 0.0, at.z - 0.06),
                rot: Quat::IDENTITY,
                scale: Vec3::new(1.0, bottom.max(0.1), 1.0),
            },
        );
    }

    /// Who stands where: (seat's slot, x), the rest away.
    pub fn stand(&mut self, ctx: &mut Ctx, seats: &[(usize, f32)]) {
        for slot in 0..SEATS {
            let x = seats.iter().find(|s| s.0 == slot).map(|s| s.1);
            self.stands[slot] = x;
            match x {
                Some(x) => {
                    ctx.avatar3d_place(slot, Vec3::new(x, 0.0, 0.0), Quat::IDENTITY, 1.0, 0.0);
                    // (The garden beds are the meadow's.)
                    ctx.set_transform3d(
                        self.beds[slot].root,
                        if self.region == Region::Meadow {
                            Tf3::at_v(bed_centre(x))
                        } else {
                            hide()
                        },
                    );
                }
                None => {
                    ctx.avatar3d_place(slot, Vec3::new(0.0, -40.0, 10.0), Quat::IDENTITY, 1.0, 0.0);
                    ctx.set_transform3d(self.beds[slot].root, hide());
                    for (n, _) in &self.pods[slot] {
                        ctx.set_transform3d(*n, hide());
                    }
                }
            }
        }
    }

    /// A seat's garden from its learner (`t`: now, for new blooms).
    pub fn garden(&mut self, ctx: &mut Ctx, slot: usize, learner: &Learner, t: f32, animate: bool) {
        let bed = &mut self.beds[slot];
        for i in 0..LADDER.len() {
            let on = learner.skills[i].bloomed;
            if on && !bed.shown[i] {
                bed.bloom[i] = animate.then_some(t);
            }
            bed.shown[i] = on;
        }
        bed.learning = learner.frontier();
        self.place_plants(ctx, slot, t);
    }

    fn place_plants(&mut self, ctx: &mut Ctx, slot: usize, t: f32) {
        let bed = &self.beds[slot];
        for (k, (node, skills)) in bed.plants.iter().enumerate() {
            let items: Vec<Tf3> = skills
                .iter()
                .map(|&i| {
                    if !bed.shown[i] {
                        return hide();
                    }
                    let grow = bed.bloom[i].map_or(1.0, |t0| bloom_curve(t - t0));
                    let wobble = (i as f32 * 2.3).sin() * 0.4;
                    Tf3 {
                        pos: plant_spot(i),
                        rot: Quat::from_rotation_y(wobble),
                        scale: Vec3::splat(grow.max(0.001) * 1.25),
                    }
                })
                .collect();
            ctx.set_instances3d(*node, 0, &items);
            if Strand::ALL[k] == Strand::Decimals {
                ctx.set_instances3d(bed.glow, 0, &items);
            }
        }
        match bed.learning {
            Some(i) => ctx.set_transform3d(
                bed.sprout,
                Tf3::at_v(plant_spot(i)).scaled(1.0 + 0.06 * (t * 2.0).sin()),
            ),
            None => ctx.set_transform3d(bed.sprout, hide()),
        }
    }

    /// The family pet: its stage, colour, ears and what it wears.
    pub fn pet(&mut self, ctx: &mut Ctx, pet: &crate::pet::Pet) {
        let b = &mut self.pet;
        let key = (pet.stage(), pet.colour, pet.ears);
        if b.key != Some(key) {
            b.key = Some(key);
            ctx.replace_mesh3d(b.body_mesh, &art::pet(key.0, pet.colour(), key.2));
        }
        b.stage = key.0;
        let worn = pet.worn();
        if b.worn != worn {
            // (One thing on its head at a time: the crown, else the flower
            // crown, else the bow.)
            let head = [Accessory::Crown, Accessory::FlowerCrown, Accessory::Bow]
                .into_iter()
                .find(|h| worn.contains(h));
            for (a, n) in &b.accessories {
                let on_head = matches!(
                    a,
                    Accessory::Crown | Accessory::FlowerCrown | Accessory::Bow
                );
                ctx.set_visible(*n, worn.contains(a) && (!on_head || head == Some(*a)));
            }
            b.worn = worn;
        }
    }

    /// The pet hops for joy.
    pub fn cheer(&mut self, t: f32) {
        self.pet.hop = Some(t);
    }

    /// Where the pet stands (on the lawn by the players, or in front of
    /// the beds in the finale; centred on the pet screen).
    fn pet_spot(&self, focus: f32, show: f32) -> Vec3 {
        let xs: Vec<f32> = self.stands.iter().flatten().copied().collect();
        let play = match xs.len() {
            0 => Vec3::new(0.0, 0.0, 1.2),
            // (To the right, in front: clear of the low pad on that side;
            // its moves fly across the middle to the creature on the left.)
            // (Off the empty seat's spot, which is further forward.)
            1 => Vec3::new(xs[0] + 1.85, 0.0, -0.4),
            // (Two players: between them, beside the creature and a step in
            // front of it, below the inner pads and clear of its meter.)
            _ => Vec3::new(1.2, 0.0, -1.0),
        };
        let garden = Vec3::new(0.0, 0.0, -2.0);
        let stage = Vec3::new(0.0, 0.0, 3.0);
        play.lerp(garden, smooth(focus)).lerp(stage, smooth(show))
    }

    /// The pet's size (its stage, the pet screen's close-up).
    fn pet_size(&self, show: f32) -> f32 {
        (1.45 + 0.15 * self.pet.stage.min(5) as f32) * (1.0 + 0.1 * smooth(show))
    }

    /// Where the creature on the trail stands: close, about level with
    /// the players, as near the middle as the pads allow (solo: just left
    /// of the left pads; two: in the middle between the players).
    pub fn guest_spot(&self) -> Vec3 {
        let xs: Vec<f32> = self.stands.iter().flatten().copied().collect();
        if xs.len() <= 1 {
            Vec3::new(xs.first().copied().unwrap_or(0.0) - 2.15, 0.0, -0.5)
        } else {
            Vec3::new(-0.25, 0.0, -1.0)
        }
    }

    /// How big the creature is drawn: about as tall as a child on screen
    /// (it stands a little further back than they do).
    pub fn guest_scale(&self) -> f32 {
        if self.stands.iter().flatten().count() <= 1 {
            3.8
        } else {
            3.4
        }
    }

    /// A creature comes along the trail (None: nobody), cheered up this
    /// much (it shows in steps: its colours, eyes, smile).
    pub fn guest(&mut self, ctx: &mut Ctx, who: Option<usize>, cheer: f32, t: f32) {
        let g = &mut self.guest;
        let Some(i) = who else {
            if g.shown {
                g.shown = false;
                ctx.set_transform3d(g.root, hide());
            }
            return;
        };
        let step = (cheer.clamp(0.0, 1.0) * 8.0).round() as u8;
        if g.key.map(|k| k.0) != Some(i) {
            g.since = t;
            g.friend = None;
        }
        if g.key != Some((i, step)) {
            let c = &crate::adventure::CREATURES[i];
            ctx.replace_mesh3d(
                g.mesh,
                &art::creature(c.look, c.body(), c.accent(), step as f32 / 8.0),
            );
            g.key = Some((i, step));
        }
        if !g.shown {
            // (Shown again: it arrives afresh, e.g. after a page turn.)
            g.since = t;
        }
        g.shown = true;
    }

    /// The creature is a friend now: its dance.
    pub fn friend(&mut self, t: f32) {
        self.guest.friend = Some(t);
    }

    /// The pet casts a move (pet::MOVES index): a spark flies to the
    /// creature, landing after SPARK_FLIGHT.
    pub fn cast(&mut self, ctx: &mut Ctx, kind: usize, t: f32) {
        self.pet.cast = Some(t);
        let Some((node, mat)) = self.spark_pool.pop() else {
            return;
        };
        let (r, g, b) = MOVE_COLOURS[kind % MOVE_COLOURS.len()];
        ctx.set_material3d(
            mat,
            &Pbr {
                base: Color::srgb(r, g, b),
                emissive: lin(r, g, b) * 4.0,
                unlit: true,
                ..Pbr::default()
            },
        );
        self.sparks.push(Spark { t0: t, node, mat });
    }

    /// Petals burst from `at` and fly to the seat's bed.
    pub fn burst(&mut self, slot: usize, at: Vec3, t: f32) {
        let to = self.stands[slot].map_or(at, |x| bed_centre(x) + Vec3::new(0.0, 0.6, 0.0));
        for k in 0..2 {
            self.petals[slot * 2 + k].1 = Some((t + k as f32 * 0.05, at, to));
        }
    }

    /// Each frame: the bubbles, the pet, the creature and the moves,
    /// blooms, bursts, the camera (`show`: the pet screen, 0..1). Returns
    /// how many moves reached the creature this frame.
    pub fn update(
        &mut self,
        ctx: &mut Ctx,
        t: f32,
        pods: &[[Pod; PADS]; SEATS],
        focus: f32,
        show: f32,
    ) -> u32 {
        let landed = self.update_pet(ctx, t, focus, show);
        for slot in 0..SEATS {
            if self.stands[slot].is_none() {
                continue;
            }
            // Bubbles.
            for (k, (node, mat)) in self.pods[slot].iter().enumerate() {
                let p = pods[slot][k];
                if !p.shown || p.fade <= 0.01 {
                    ctx.set_transform3d(*node, hide());
                    continue;
                }
                // (A slow, small bob: the pad stays where the hand goes.)
                let bob = Vec3::new(
                    0.0,
                    (t * 1.7 + k as f32 * 2.1 + slot as f32).sin() * 0.015,
                    0.0,
                );
                let r3 = p.size * p.scale;
                let at = p.pos + bob;
                ctx.set_transform3d(*node, Tf3::at_v(at).scaled(r3));
                let rim = self.pad_colour[slot];
                ctx.set_params(
                    *mat,
                    0,
                    &[
                        p4(rim, p.lit),
                        [p.fade, p.pale, p.pulse, p.fill],
                        p4(at, r3.max(1e-3)),
                    ],
                );
            }
            // The bed: in play off to the side where it shows (its blooms
            // pop up as they're earned), back behind the child for the
            // garden at the end (`focus`).
            if self.region == Region::Meadow {
                if let Some(x) = self.stands[slot] {
                    let two = self.stands.iter().flatten().count() > 1;
                    let play = if two {
                        Tf3 {
                            pos: Vec3::new(x * 1.5, 0.0, -2.7),
                            rot: Quat::from_rotation_y(-x.signum() * 0.25),
                            scale: Vec3::splat(0.65),
                        }
                    } else {
                        Tf3 {
                            pos: Vec3::new(x + 3.0, 0.0, -2.4),
                            rot: Quat::from_rotation_y(-0.3),
                            scale: Vec3::splat(0.8),
                        }
                    };
                    let k = smooth(focus);
                    let end = bed_centre(x);
                    let tf = Tf3 {
                        pos: play.pos.lerp(end, k),
                        rot: play.rot.slerp(Quat::IDENTITY, k),
                        scale: play.scale.lerp(Vec3::ONE, k),
                    };
                    ctx.set_transform3d(self.beds[slot].root, tf);
                }
            }
            // New blooms bouncing up.
            if self.beds[slot]
                .bloom
                .iter()
                .any(|b| b.is_some_and(|t0| t - t0 < 1.6))
                || self.beds[slot].learning.is_some()
            {
                self.place_plants(ctx, slot, t);
            }
        }
        // The petals: up and out, then along to the bed, fading small.
        for (node, state) in &mut self.petals {
            let Some((t0, from, to)) = *state else {
                continue;
            };
            let k = t - t0;
            if k > 1.6 {
                *state = None;
                ctx.set_instances3d(*node, 0, &[hide(); PETALS]);
                continue;
            }
            let items: Vec<Tf3> = (0..PETALS)
                .map(|i| {
                    if i >= self.petal_count || k < 0.0 {
                        return hide();
                    }
                    let a = i as f32 / PETALS as f32 * TAU + t0;
                    let out = Vec3::new(a.cos(), 0.6 + (i % 3) as f32 * 0.3, a.sin() * 0.6)
                        * (0.6 + (i % 5) as f32 * 0.12);
                    let fly = smooth((k - 0.35) / 1.1);
                    let burst = from + out * smooth(k / 0.35) * (1.0 - fly);
                    let p = burst.lerp(to + out * 0.15, fly)
                        + Vec3::new(0.0, -0.4 * k * k * (1.0 - fly), 0.0);
                    let s = (1.0 - fly * 0.7) * smooth(k / 0.1);
                    Tf3 {
                        pos: p,
                        rot: Quat::from_rotation_y(a + k * 6.0)
                            * Quat::from_rotation_x(k * 5.0 + i as f32),
                        scale: Vec3::splat(s),
                    }
                })
                .collect();
            ctx.set_instances3d(*node, 0, &items);
        }
        self.update_shower(ctx, t);
        self.camera(ctx, focus, show);
        landed
    }

    /// The friend moment's petal shower: bursting up round the creature,
    /// then drifting down, twirling, as it dances.
    fn update_shower(&mut self, ctx: &mut Ctx, t: f32) {
        let k = self
            .guest
            .friend
            .map(|t0| t - t0)
            .filter(|&k| (0.0..DANCE + 1.2).contains(&k));
        let Some(k) = k else {
            if self.shower_on {
                self.shower_on = false;
                for n in &self.shower {
                    ctx.set_instances3d(*n, 0, &[hide(); SHOWER]);
                }
            }
            return;
        };
        self.shower_on = true;
        let c = self.guest_spot() + Vec3::new(0.0, 0.0, 0.5);
        let h = 0.55 * self.guest_scale();
        let count = (self.petal_count * SHOWER / PETALS).min(SHOWER);
        for (j, n) in self.shower.iter().enumerate() {
            let items: Vec<Tf3> = (0..SHOWER)
                .map(|i| {
                    if i >= count {
                        return hide();
                    }
                    let seed = (i * 3 + j) as f32;
                    let a = seed * 2.399_96;
                    let r = 0.5 + (i % 5) as f32 * 0.32;
                    let up = smooth(k / 0.45);
                    // (Up and out, then a slow fall with a sway.)
                    let top = h + 0.8 + (i % 7) as f32 * 0.22;
                    let fall = (k - 0.45).max(0.0) * (0.55 + (i % 4) as f32 * 0.12);
                    let y = (top * up - fall).max(0.05);
                    let sway = (k * 2.5 + seed).sin() * 0.15;
                    let p = c + Vec3::new(a.cos() * r * up + sway, y, a.sin() * r * 0.6 * up);
                    let s = 1.3 * smooth(k / 0.15) * (1.0 - smooth((k - DANCE - 0.6) / 0.6));
                    Tf3 {
                        pos: p,
                        rot: Quat::from_rotation_y(a + k * 3.0)
                            * Quat::from_rotation_x(k * 4.0 + seed),
                        scale: Vec3::splat(s.max(0.001)),
                    }
                })
                .collect();
            ctx.set_instances3d(*n, 0, &items);
        }
    }

    /// The pet (bobbing, hopping for joy, spinning as it casts), the
    /// creature (shy sway, bounces when cheered, a dance as a friend, then
    /// skipping off), the sparks in flight.
    fn update_pet(&mut self, ctx: &mut Ctx, t: f32, focus: f32, show: f32) -> u32 {
        let pet_at = self.pet_spot(focus, show);
        let guest_at = self.guest_spot();
        let gscale = self.guest_scale();
        let pet_size = self.pet_size(show);
        let b = &mut self.pet;
        let hop = b.hop.map_or(0.0, |t0| {
            let k = t - t0;
            if k > 1.2 {
                b.hop = None;
            }
            let k = (k / 0.45).fract();
            if t - t0 < 0.9 {
                (k * std::f32::consts::PI).sin() * 0.3
            } else {
                0.0
            }
        });
        let spin = b.cast.map_or(0.0, |t0| {
            let k = (t - t0) / 0.5;
            if k > 1.0 {
                b.cast = None;
            }
            smooth(k) * TAU
        });
        let size = pet_size;
        let breathe = 1.0 + 0.025 * (t * 2.2).sin();
        // It faces the TV, turned a little towards the creature.
        let turn = if self.guest.shown && show < 0.5 {
            ((guest_at.x - pet_at.x) * 0.15).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        ctx.set_transform3d(
            b.root,
            Tf3 {
                pos: pet_at + Vec3::new(0.0, hop, 0.0),
                rot: Quat::from_rotation_y(turn + spin),
                scale: Vec3::new(size, size * breathe, size),
            },
        );
        // The creature.
        let g = &mut self.guest;
        if g.shown {
            let since = t - g.since;
            let side = if guest_at.x > 0.5 { 1.0 } else { -1.0 };
            let bounce = g.bounce.map_or(0.0, |t0| {
                let k = (t - t0) / 0.5;
                if k >= 1.0 {
                    0.0
                } else {
                    (k * std::f32::consts::PI).sin() * 0.15
                }
            });
            let (off, mul, rot) = guest_motion(since, g.friend.map(|t0| t - t0), t, side);
            let pos = guest_at + off + Vec3::new(0.0, bounce, 0.0);
            let scale = gscale * mul;
            ctx.set_transform3d(
                g.root,
                Tf3 {
                    pos,
                    rot,
                    scale: Vec3::splat(scale),
                },
            );
        }
        // The sparks: up from the pet in an arc, down onto the creature.
        let from = pet_at + Vec3::new(0.0, 0.45 * pet_size, 0.0);
        let to = guest_at + Vec3::new(0.0, 0.3 * gscale, 0.25 * gscale);
        let mut landed = 0;
        let mut k = 0;
        while k < self.sparks.len() {
            let s = self.sparks[k];
            let f = (t - s.t0) / SPARK_FLIGHT;
            if f >= 1.0 {
                ctx.set_transform3d(s.node, hide());
                self.spark_pool.push((s.node, s.mat));
                self.sparks.swap_remove(k);
                landed += 1;
                self.guest.bounce = Some(t);
                // A burst of petals where it lands.
                let i = SEATS * 2 + (landed as usize % 2);
                if i < self.petals.len() {
                    self.petals[i].1 = Some((t, to, to + Vec3::new(0.0, 0.4, 0.0)));
                }
                continue;
            }
            let e = smooth(f);
            let p = from.lerp(to, e) + Vec3::new(0.0, (f * std::f32::consts::PI).sin() * 1.6, 0.0);
            let r = 0.14 + 0.04 * (t * 20.0).sin();
            ctx.set_transform3d(s.node, Tf3::at_v(p).scaled(r));
            k += 1;
        }
        landed
    }

    /// The camera: in front of the players looking on (focus 0), or up
    /// over their beds to see the garden grown (focus 1), or close on the
    /// pet (the pet screen, `show` 1).
    fn camera(&mut self, ctx: &mut Ctx, focus: f32, show: f32) {
        let f = smooth(focus);
        // (Close enough that the players and the answer pads round them
        // read from the sofa; the board keeps the top of the screen.)
        let play = PLAY_CAM;
        let garden = (Vec3::new(0.0, 3.6, 1.2), Vec3::new(0.0, 0.2, -3.6), 50.0);
        // (The pet in the left half; the screen's buttons are on the right.)
        let pet = (Vec3::new(0.0, 1.2, 6.6), Vec3::new(1.15, 0.6, 3.0), 34.0);
        let s = smooth(show);
        let pos = play.0.lerp(garden.0, f).lerp(pet.0, s);
        let look = play.1.lerp(garden.1, f).lerp(pet.1, s);
        let fov = play.2 + (garden.2 - play.2) * f;
        let fov = fov + (pet.2 - fov) * s;
        if !self.cam_init {
            self.cam_init = true;
            self.cam.pos = pos;
        }
        self.cam.pos = pos;
        self.cam.rot = look_rotation(look - pos, Vec3::Y);
        self.cam.fov_y_deg = fov;
        self.cam.near = 0.1;
        self.cam.far = 800.0;
        self.cam.layers = 1;
        ctx.camera3d(&self.cam);
    }
}

/// The creature's motion round its spot: (offset, scale factor, turn).
/// `since` it came; `friend` how long since it became a friend. It hops in
/// from just beside its spot, growing in (never half off the screen),
/// sways shyly; a friend steps forward a little bigger and dances in place
/// (hops, a side-to-side sway, always facing the children), then floats
/// back and shrinks away where it stands: never sideways out of the frame
/// or across a child's pads.
pub fn guest_motion(since: f32, friend: Option<f32>, t: f32, side: f32) -> (Vec3, f32, Quat) {
    let enter = smooth(since / 0.9);
    let hop_in = (since / 0.45 * std::f32::consts::PI).sin().max(0.0) * 0.25 * (1.0 - enter);
    let mut pos = Vec3::new(
        side * 0.6 * (1.0 - enter),
        hop_in + (t * 1.3).sin().abs() * 0.02,
        0.0,
    );
    let mut rot = Quat::from_rotation_y(-side * 0.4 * (1.0 - enter) - side * 0.2)
        * Quat::from_rotation_z((t * 0.9).sin() * 0.05);
    let mut scale = 0.35 + 0.65 * smooth(since / 0.5);
    if let Some(k) = friend {
        let fwd = smooth(k / 0.5) * (1.0 - smooth((k - DANCE) / 0.6));
        pos += Vec3::new(0.0, 0.0, 0.3 * fwd);
        scale *= 1.0 + 0.12 * fwd;
        pos.y += (k * 6.5).sin().abs() * 0.32 * (1.0 - smooth((k - DANCE + 0.6) / 0.6));
        let sway = (k * 5.0).sin() * 0.35 * (1.0 - smooth((k - DANCE) / 0.4));
        rot = Quat::from_rotation_y(sway) * Quat::from_rotation_z((k * 5.0).cos() * 0.08);
        let off = smooth((k - DANCE) / 0.9);
        pos += Vec3::new(0.0, 0.4 * off, -1.2 * off);
        scale *= 1.0 - 0.95 * off;
    }
    (pos, scale, rot)
}

fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// A bloom's growth over time: up with a little overshoot, settling at 1.
pub fn bloom_curve(k: f32) -> f32 {
    if k <= 0.0 {
        return 0.0;
    }
    if k >= 1.2 {
        return 1.0;
    }
    // A soft spring: one small overshoot (~15%), settled by 1.2 s.
    1.0 - (-6.0 * k).exp() * (10.0 * k).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_bubbles_and_beds_stay_apart() {
        // Two players: each one's pads stay in their own half, well clear
        // of the other's, even for broad shoulders and long arms (and the
        // biggest body the avatar draws).
        let (a, b) = (stand_x(0, 2), stand_x(1, 2));
        let big = Build {
            half_width: 0.55,
            arm: 1.5,
        };
        let torso = 0.6;
        let reach = |x: f32, i: usize| pad_home((Vec3::new(x, 1.5, 0.0), torso), &big, i).x;
        let a_right = (0..PADS).map(|i| reach(a, i)).fold(f32::MIN, f32::max) + pad_radius(torso);
        let b_left = (0..PADS).map(|i| reach(b, i)).fold(f32::MAX, f32::min) - pad_radius(torso);
        assert!(a_right < -0.3 && b_left > 0.3, "{a_right} {b_left}");
        assert_eq!(stand_x(0, 1), 0.0);
        // A pad never sits behind its player or overhead.
        for i in 0..PADS {
            let p = pad_home(body_at(0.0), &Build::TYPICAL, i);
            assert!(
                p.z > 0.0 && p.y < 1.42 + 0.5 && p.x.abs() > 0.4,
                "{i}: {p:?}"
            );
        }
        // The beds: every plant inside its bed, none on top of another.
        for i in 0..LADDER.len() {
            let p = plant_spot(i);
            assert!(p.x.abs() < 1.9 && p.z.abs() < 0.75, "{i} {p:?}");
            for j in 0..i {
                assert!(plant_spot(j).distance(p) > 0.3);
            }
        }
        // Two beds side by side don't overlap.
        assert!(bed_centre(b).x - bed_centre(a).x > 3.9);
    }

    /// Through a new friend's whole moment (its dance, the shower, its
    /// going), seen from the play camera every 0.05 s, the creature stays
    /// in the frame and clear of the screen's edges, solo and with two, at
    /// its size (the widest creature: its body plus arms, ~0.3 of its scale
    /// each side).
    #[test]
    fn a_new_friend_stays_in_the_frame_all_through_its_dance() {
        let cam = play_camera();
        let field = Vec2::new(1920.0, 1080.0);
        for (spot, scale) in [
            (Vec3::new(-2.15, 0.0, -0.5), 3.8f32),
            (Vec3::new(-0.25, 0.0, -1.0), 3.4),
        ] {
            let side = if spot.x > 0.5 { 1.0 } else { -1.0 };
            let mut k = 0.0f32;
            while k < DANCE + 1.2 {
                let (off, mul, _) = guest_motion(10.0, Some(k), 10.0 + k, side);
                let at = spot + off;
                let half = 0.32 * scale * mul;
                for corner in [
                    Vec3::new(-half, 0.0, 0.0),
                    Vec3::new(half, 0.0, 0.0),
                    Vec3::new(-half, 0.55 * scale * mul, 0.0),
                    Vec3::new(half, 0.55 * scale * mul, 0.0),
                ] {
                    let p = cam
                        .project(at + corner, field)
                        .expect("in front of the camera");
                    assert!(
                        p.x.abs() < field.x * 0.5 - 20.0,
                        "{spot:?} k {k:.2}: x {}",
                        p.x
                    );
                    assert!(p.y.abs() < field.y * 0.5, "{spot:?} k {k:.2}: y {}", p.y);
                }
                k += 0.05;
            }
        }
    }

    #[test]
    fn a_bloom_grows_up_and_settles() {
        assert_eq!(bloom_curve(0.0), 0.0);
        assert_eq!(bloom_curve(2.0), 1.0);
        let peak = (0..120)
            .map(|k| bloom_curve(k as f32 / 100.0))
            .fold(0.0, f32::max);
        assert!(peak > 1.0 && peak < 1.35, "{peak}");
    }
}
