//! The pond on screen: the looks (one per pond), the scene's materials and
//! nodes, and what moves each frame.
//!
//! - **The water** mirrors the sky, the banks, the willows, the reeds, the
//!   flowers and the frogs through a mirror view (VIEW_MIRROR at y = 0, its
//!   own render layer), with slow ripples and rings from every landing and
//!   splash. At the lowest tier the mirror is off and the water reflects
//!   the sky's colours from its shader.
//! - **The pads** are one instanced draw; the buds, the golden buds and the
//!   blooms in each colour are one each, with a slot per pad (a bud blooms
//!   by shrinking its slot and growing the bloom's). The creek's pads
//!   drift; a pad dips when a frog lands on it.
//! - **The frogs** are four nodes each (body, back legs, throat): they
//!   turn to where they'd jump, squash as their player crouches, stretch
//!   their legs out in the air, paddle when they swim, puff the throat
//!   when they croak. Each wears a Fresnel rim in its player's colour.
//! - **The guide**, a dragonfly with a soft teal glow, flies to the pad the
//!   frog that most needs a hand should hop to next.
//! - **The aim**: a dashed ring on the pad a jump would land on, and a
//!   dotted arc to it, in the frog's colour (gold for a big leap).
//! - **The fireflies** wander over their pads; caught, they fly to the
//!   frog and circle it.
//!
//! Everything is built on the title screen; play only moves, shows and
//! hides things (and sends shader params).

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Camera3, Fog, Grade, Light, MaterialId, Mesh3, Pbr, Post, Quat, Scene3d, ShaderMat,
    ShaderSrc, TexId, Tf3, Vec3, View,
};
use dadtainment_sdk::ui::PLAYER_COLORS;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::art::{self, LEG_HIP, THROAT, lin};
use crate::frog::{Event, Frog, HOP_HEIGHT, Hop, LEAP_HEIGHT, Phase, arc};
use crate::pond::{GOLD, Kind, PadKind, Pond, Rand, bank_half_width, centre_x};
use crate::quality::Tier;
use crate::shaders;

/// Render layers: everything, and what the water mirrors.
pub const L_MAIN: u32 = 1;
pub const L_REFL: u32 = 2;
const BOTH: u32 = L_MAIN | L_REFL;
/// Frogs (by slot: the game has two seats).
pub const FROGS: usize = 2;
/// Fireflies circling a frog, the aim's dots, the burst pool, the family.
const SWIRL: usize = 10;
const DOTS: usize = 9;
const BURSTS: usize = 6;
const FAMILY: usize = 4;
/// Colours of blooms: the four players, gold.
const BLOOM_COLOURS: usize = 5;

fn p4(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

fn player(slot: usize) -> Vec3 {
    let c = PLAYER_COLORS[slot % 4].0;
    Vec3::new(c[0], c[1], c[2])
}

fn hide() -> Tf3 {
    Tf3 {
        pos: Vec3::new(0.0, -50.0, 0.0),
        rot: Quat::IDENTITY,
        scale: Vec3::ZERO,
    }
}

/// A shader material of `src` with `params`, otherwise as `m`.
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

/// A pond's look: its light, sky, water and colours.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub below: Vec3,
    /// Towards the sun (or the moon).
    pub sun_dir: Vec3,
    pub sun_disc: f32,
    pub sun_col: Vec3,
    pub sun_glow: f32,
    pub stars: f32,
    pub clouds: f32,
    pub cloud_lit: f32,
    pub moon: bool,
    pub light: Color,
    pub lux: f32,
    pub ambient: Color,
    pub ambient_lux: f32,
    pub fog: Color,
    pub fog_density: f32,
    pub fog_sun: Color,
    pub exposure: f32,
    pub bloom: f32,
    pub grade: Grade,
    pub deep: Vec3,
    pub shallow: Vec3,
    pub reflect: f32,
    pub glint: Vec3,
    pub pad: Vec3,
    pub lip: Vec3,
    pub grass: Vec3,
    pub dry: Vec3,
    pub mud: Vec3,
    pub blossoms: f32,
    pub tint: Vec3,
    pub through: f32,
    /// Flowers glow (the night pond).
    pub glow: f32,
    pub motes: Vec3,
    pub motes_strength: f32,
    pub night: f32,
    pub firefly: Vec3,
    /// How bright the aim's ring and dots glow (more in daylight).
    pub aim: f32,
}

impl Look {
    pub fn of(kind: Kind) -> Look {
        match kind {
            // A golden afternoon: the sun low ahead to the left, warm light
            // through the reeds, a blue sky with soft clouds.
            Kind::Sunny => Look {
                zenith: Vec3::new(0.16, 0.36, 0.85),
                horizon: Vec3::new(1.0, 0.86, 0.66),
                below: Vec3::new(0.25, 0.3, 0.2),
                sun_dir: Vec3::new(-0.42, 0.36, -0.83).normalize(),
                sun_disc: 0.9993,
                sun_col: Vec3::new(1.6, 1.15, 0.65),
                sun_glow: 1.0,
                stars: 0.0,
                clouds: 0.8,
                cloud_lit: 1.25,
                moon: false,
                light: Color::srgb(1.0, 0.88, 0.68),
                lux: 11_000.0,
                ambient: Color::srgb(0.62, 0.74, 1.0),
                ambient_lux: 1_100.0,
                fog: Color::srgb(0.72, 0.78, 0.8),
                fog_density: 0.0028,
                fog_sun: Color::srgba(1.0, 0.8, 0.5, 0.35),
                exposure: -0.1,
                bloom: 0.12,
                grade: Grade {
                    lift: Vec3::new(0.0, 0.005, 0.02),
                    gamma: Vec3::ONE,
                    gain: Vec3::new(1.04, 1.0, 0.95),
                    contrast: 1.12,
                    saturation: 1.18,
                    vignette: 0.28,
                    vignette_softness: 0.6,
                    tint: Vec3::ONE,
                },
                deep: Vec3::new(0.02, 0.07, 0.06),
                shallow: Vec3::new(0.09, 0.17, 0.08),
                reflect: 0.95,
                glint: Vec3::new(6.0, 4.5, 2.5),
                pad: Vec3::new(0.16, 0.42, 0.09),
                lip: Vec3::new(0.45, 0.18, 0.12),
                grass: Vec3::new(0.2, 0.42, 0.08),
                dry: Vec3::new(0.48, 0.5, 0.16),
                mud: Vec3::new(0.12, 0.09, 0.05),
                blossoms: 0.12,
                tint: Vec3::ONE,
                through: 0.08,
                glow: 0.0,
                motes: Vec3::new(1.0, 0.85, 0.5),
                motes_strength: 1.2,
                night: 0.0,
                firefly: Vec3::new(1.0, 0.9, 0.4),
                aim: 2.6,
            },
            // Sunset on a slow stream: the sun on the horizon ahead to the
            // right, orange and pink, long reflections.
            Kind::Creek => Look {
                zenith: Vec3::new(0.12, 0.13, 0.42),
                horizon: Vec3::new(1.35, 0.6, 0.38),
                below: Vec3::new(0.2, 0.12, 0.12),
                sun_dir: Vec3::new(0.38, 0.1, -0.92).normalize(),
                sun_disc: 0.9992,
                sun_col: Vec3::new(2.0, 0.85, 0.35),
                sun_glow: 1.3,
                stars: 0.0,
                clouds: 0.9,
                cloud_lit: 1.3,
                moon: false,
                light: Color::srgb(1.0, 0.68, 0.45),
                lux: 7_500.0,
                ambient: Color::srgb(0.75, 0.6, 0.85),
                ambient_lux: 800.0,
                fog: Color::srgb(0.85, 0.55, 0.5),
                fog_density: 0.0035,
                fog_sun: Color::srgba(1.0, 0.55, 0.3, 0.45),
                exposure: 0.2,
                bloom: 0.15,
                grade: Grade {
                    lift: Vec3::new(0.02, 0.01, 0.04),
                    gamma: Vec3::ONE,
                    gain: Vec3::new(1.05, 0.98, 0.94),
                    contrast: 1.05,
                    saturation: 1.1,
                    vignette: 0.32,
                    vignette_softness: 0.6,
                    tint: Vec3::ONE,
                },
                deep: Vec3::new(0.03, 0.04, 0.06),
                shallow: Vec3::new(0.1, 0.1, 0.07),
                reflect: 1.0,
                glint: Vec3::new(7.0, 3.5, 1.4),
                pad: Vec3::new(0.15, 0.38, 0.1),
                lip: Vec3::new(0.5, 0.17, 0.12),
                grass: Vec3::new(0.2, 0.36, 0.08),
                dry: Vec3::new(0.5, 0.42, 0.14),
                mud: Vec3::new(0.12, 0.08, 0.05),
                blossoms: 0.1,
                tint: Vec3::new(1.0, 0.95, 0.9),
                through: 0.12,
                glow: 0.05,
                motes: Vec3::new(1.0, 0.7, 0.4),
                motes_strength: 1.1,
                night: 0.0,
                firefly: Vec3::new(1.0, 0.85, 0.35),
                aim: 2.0,
            },
            // A storybook night: deep blue, a big moon ahead, stars,
            // glowing flowers and fireflies everywhere.
            Kind::Night => Look {
                zenith: Vec3::new(0.012, 0.025, 0.09),
                horizon: Vec3::new(0.09, 0.16, 0.32),
                below: Vec3::new(0.03, 0.05, 0.06),
                sun_dir: Vec3::new(-0.25, 0.32, -0.91).normalize(),
                sun_disc: 0.99955,
                sun_col: Vec3::new(0.7, 0.8, 1.0),
                sun_glow: 0.45,
                stars: 1.0,
                clouds: 0.5,
                cloud_lit: 0.35,
                moon: true,
                light: Color::srgb(0.62, 0.72, 1.0),
                lux: 2_600.0,
                ambient: Color::srgb(0.35, 0.48, 0.9),
                ambient_lux: 650.0,
                fog: Color::srgb(0.1, 0.15, 0.28),
                fog_density: 0.006,
                fog_sun: Color::srgba(0.5, 0.6, 0.9, 0.3),
                exposure: 1.1,
                bloom: 0.2,
                grade: Grade {
                    lift: Vec3::new(0.01, 0.02, 0.05),
                    gamma: Vec3::new(1.0, 1.0, 1.04),
                    gain: Vec3::ONE,
                    contrast: 1.05,
                    saturation: 1.15,
                    vignette: 0.35,
                    vignette_softness: 0.6,
                    tint: Vec3::ONE,
                },
                deep: Vec3::new(0.005, 0.015, 0.03),
                shallow: Vec3::new(0.02, 0.04, 0.05),
                reflect: 1.0,
                glint: Vec3::new(1.5, 1.8, 2.4),
                pad: Vec3::new(0.12, 0.34, 0.12),
                lip: Vec3::new(0.3, 0.12, 0.16),
                grass: Vec3::new(0.12, 0.26, 0.12),
                dry: Vec3::new(0.2, 0.28, 0.16),
                mud: Vec3::new(0.06, 0.05, 0.05),
                blossoms: 0.06,
                tint: Vec3::new(0.85, 0.95, 1.1),
                through: 0.03,
                glow: 0.6,
                motes: Vec3::new(0.85, 1.0, 0.35),
                motes_strength: 2.5,
                night: 1.0,
                firefly: Vec3::new(0.85, 1.0, 0.35),
                aim: 1.0,
            },
        }
    }
}

/// One frog's nodes.
struct FrogNodes {
    root: Node,
    body: Node,
    legs: [Node; 2],
    throat: Node,
}

/// A bud blooming: its pad, how far through.
struct Blooming {
    pad: usize,
    t: f32,
}

/// A caught firefly flying to its frog (then circling it).
#[derive(Clone, Copy)]
struct Swirler {
    from: Vec3,
    t: f32,
}

pub struct World {
    pub kind: Kind,
    pub look: Look,
    length: f32,
    // Meshes.
    pad_mesh: MeshId,
    bud_mesh: MeshId,
    bloom_mesh: MeshId,
    quad: MeshId,
    terrain_mesh: MeshId,
    trees_mesh: MeshId,
    reed_meshes: [MeshId; 3],
    tuft_mesh: MeshId,
    motes_mesh: MeshId,
    // Materials.
    sky_mat: MaterialId,
    water_mat: MaterialId,
    pad_mat: MaterialId,
    bud_mat: MaterialId,
    gold_bud_mat: MaterialId,
    bloom_mats: [MaterialId; BLOOM_COLOURS],
    decor_bloom_mat: MaterialId,
    ground_mat: MaterialId,
    foliage_mat: MaterialId,
    firefly_mat: MaterialId,
    swirl_mat: MaterialId,
    guide_glow_mat: MaterialId,
    ring_mats: [MaterialId; FROGS],
    dot_mats: [MaterialId; FROGS],
    burst_mats: Vec<MaterialId>,
    motes_mat: MaterialId,
    // Nodes.
    sky: Node,
    sun: Option<Node>,
    /// The sun's shadow cascades and reach (from the tier).
    shadows: (u8, f32),
    mirror: Option<TexId>,
    scenery: Vec<Node>,
    plants: Vec<Node>,
    course: Vec<Node>,
    pads: Option<Node>,
    buds: Option<Node>,
    gold_buds: Option<Node>,
    blooms: [Option<Node>; BLOOM_COLOURS],
    fireflies: Option<Node>,
    frogs: Vec<FrogNodes>,
    family: Vec<FrogNodes>,
    rings: [Node; FROGS],
    dots: [Node; FROGS],
    swirls: [Node; FROGS],
    dragon: Node,
    dragon_wings: [Node; 2],
    // State.
    ripples: [[f32; 4]; 8],
    next_ripple: usize,
    ripple_clock: f32,
    dips: Vec<f32>,
    blooming: Vec<Blooming>,
    swirl: [Vec<Swirler>; FROGS],
    croak: [f32; FROGS],
    aim_at: [Vec3; FROGS],
    dragon_pos: Vec3,
    dragon_vel: Vec3,
    dragon_yaw: f32,
    pub family_joy: f32,
    next_burst: usize,
    rng: Rand,
    tier_plants: f32,
    tier_motes: u32,
    shown_frogs: usize,
}

impl World {
    pub fn new(ctx: &mut Ctx, tier: &Tier, pond: &Pond) -> World {
        let kind = pond.kind;
        let look = Look::of(kind);
        // Meshes.
        let pad_mesh = ctx.mesh3d(&art::pad());
        let bud_mesh = ctx.mesh3d(&art::bud());
        let bloom_mesh = ctx.mesh3d(&art::bloom());
        let quad = ctx.mesh3d(&Mesh3::quad(1.0, 1.0));
        let terrain_mesh = ctx.mesh3d(&art::terrain(kind, pond.length));
        let trees_mesh = ctx.mesh3d(&art::trees(kind, pond.length, 7).m);
        let reed_meshes = [
            ctx.mesh3d(&art::reeds(1)),
            ctx.mesh3d(&art::reeds(2)),
            ctx.mesh3d(&art::reeds(3)),
        ];
        let tuft_mesh = ctx.mesh3d(&art::tuft(4));
        let motes_mesh = ctx.mesh3d(&art::sprites(tier.motes, 21));
        let ring_mesh = ctx.mesh3d(&Mesh3::plane(2.0, 2.0));
        let burst_mesh = ctx.mesh3d(&art::sprites(36, 5));
        let parts = art::frog();
        let body_mesh = ctx.mesh3d(&parts.body.m);
        let leg_l_mesh = ctx.mesh3d(&parts.leg.m);
        let leg_r_mesh = ctx.mesh3d(&art::mirrored(&parts.leg).m);
        let throat_mesh = ctx.mesh3d(&parts.throat.m);
        let dragon_mesh = ctx.mesh3d(&art::dragonfly());
        let wings_mesh = ctx.mesh3d(&art::wings());

        // Materials.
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
        let water_mat = shader(ctx, shaders::WATER, &[[0.0; 4]; 16], plain);
        let pad_mat = shader(
            ctx,
            shaders::PAD,
            &[[0.0; 4]; 2],
            ShaderMat {
                vertex: true,
                ..plain
            },
        );
        let flower = ShaderMat {
            double_sided: true,
            ..plain
        };
        let bud_mat = shader(ctx, shaders::FLOWER, &[[0.0; 4]; 4], flower);
        let gold_bud_mat = shader(ctx, shaders::FLOWER, &[[0.0; 4]; 4], flower);
        let bloom_mats: [MaterialId; BLOOM_COLOURS] =
            std::array::from_fn(|_| shader(ctx, shaders::FLOWER, &[[0.0; 4]; 4], flower));
        let decor_bloom_mat = shader(ctx, shaders::FLOWER, &[[0.0; 4]; 4], flower);
        let ground_mat = shader(ctx, shaders::GROUND, &[[0.0; 4]; 4], plain);
        let foliage_mat = shader(
            ctx,
            shaders::FOLIAGE,
            &[[0.05, 1.3, 1.0, 0.0], [1.0, 1.0, 1.0, 0.1]],
            ShaderMat {
                vertex: true,
                double_sided: true,
                ..plain
            },
        );
        let additive = ShaderMat {
            vertex: true,
            alpha: Alpha::Add,
            depth_write: false,
            fog: false,
            ..plain
        };
        let firefly_mat = shader(
            ctx,
            shaders::GLOW,
            &[[1.0, 0.9, 0.4, 2.0], [6.0, 0.8, 0.12, 0.0]],
            additive,
        );
        let swirl_mat = shader(
            ctx,
            shaders::GLOW,
            &[[1.0, 0.9, 0.4, 2.0], [7.0, 0.0, 0.0, 0.0]],
            additive,
        );
        let guide_glow_mat = shader(
            ctx,
            shaders::GLOW,
            &[[0.3, 1.0, 0.9, 1.4], [2.0, 0.0, 0.0, 0.0]],
            additive,
        );
        let ring_mats: [MaterialId; FROGS] = std::array::from_fn(|_| {
            shader(
                ctx,
                shaders::RING,
                &[[1.0, 1.0, 1.0, 1.0]],
                ShaderMat {
                    alpha: Alpha::Add,
                    depth_write: false,
                    fog: false,
                    ..plain
                },
            )
        });
        let dot_mats: [MaterialId; FROGS] = std::array::from_fn(|_| {
            shader(
                ctx,
                shaders::GLOW,
                &[[1.0, 1.0, 1.0, 1.0], [3.0, 0.0, 0.0, 0.0]],
                additive,
            )
        });
        let burst_mats: Vec<MaterialId> = (0..BURSTS)
            .map(|_| {
                shader(
                    ctx,
                    shaders::BURST,
                    &[[-100.0, 0.0, -50.0, 0.0], [1.0; 4], [9.8, 1.0, 0.05, 1.0]],
                    additive,
                )
            })
            .collect();
        let motes_mat = shader(ctx, shaders::MOTES, &[[0.0; 4]; 3], additive);
        let family_mat = shader(
            ctx,
            shaders::FROG,
            &[
                p4(lin(0.42, 0.72, 0.22), 0.7),
                p4(lin(0.8, 1.0, 0.6), 0.35),
                p4(lin(0.95, 0.92, 0.7), 0.0),
            ],
            plain,
        );
        let wing_mat = shader(
            ctx,
            shaders::WING,
            &[[1.0, 1.0, 1.0, 1.0]],
            ShaderMat {
                alpha: Alpha::Blend,
                double_sided: true,
                depth_write: false,
                ..plain
            },
        );
        let dragon_mat = ctx.material3d(&Pbr {
            base: Color::WHITE,
            emissive: Vec3::new(0.05, 0.25, 0.25),
            roughness: 0.25,
            metallic: 0.6,
            ..Pbr::default()
        });

        // Nodes that last.
        let sky_mesh = ctx.mesh3d(&art::sky());
        let sky = ctx.spawn3d_with(
            Some(sky_mesh),
            Some(sky_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            BOTH,
        );
        let water_mesh = ctx.mesh3d(&Mesh3::plane(420.0, 520.0));
        ctx.spawn3d_with(
            Some(water_mesh),
            Some(water_mat),
            None,
            Tf3::at(0.0, 0.0, -60.0),
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            L_MAIN,
        );
        ctx.set_material_texture(water_mat, 1, TexId::NOISE);
        let frog_nodes = |ctx: &mut Ctx, mat: MaterialId| {
            let root = ctx.spawn3d_with(None, None, None, hide(), op::NODEF_VISIBLE, BOTH);
            let body = ctx.spawn3d_with(
                Some(body_mesh),
                Some(mat),
                Some(root),
                Tf3::IDENTITY,
                op::NODEF_DEFAULT,
                BOTH,
            );
            let l = ctx.spawn3d_with(
                Some(leg_l_mesh),
                Some(mat),
                Some(root),
                Tf3::at_v(LEG_HIP),
                op::NODEF_DEFAULT,
                BOTH,
            );
            let r = ctx.spawn3d_with(
                Some(leg_r_mesh),
                Some(mat),
                Some(root),
                Tf3::at_v(LEG_HIP * Vec3::new(-1.0, 1.0, 1.0)),
                op::NODEF_DEFAULT,
                BOTH,
            );
            let throat = ctx.spawn3d_with(
                Some(throat_mesh),
                Some(mat),
                Some(root),
                Tf3::at_v(THROAT).scaled(0.3),
                op::NODEF_VISIBLE,
                BOTH,
            );
            FrogNodes {
                root,
                body,
                legs: [l, r],
                throat,
            }
        };
        let frogs: Vec<FrogNodes> = (0..FROGS)
            .map(|s| {
                let mat = shader(ctx, shaders::FROG, &[[0.0; 4]; 3], plain);
                let c = player(s);
                // A rich colour (a little deeper than the player's own, which
                // the sunlight lifts), a lighter rim, a cream belly.
                ctx.set_params(
                    mat,
                    0,
                    &[
                        p4(c * 0.72, 0.6),
                        p4(c.lerp(Vec3::ONE, 0.35), 0.55),
                        p4(lin(1.0, 0.95, 0.8), 0.0),
                    ],
                );
                frog_nodes(ctx, mat)
            })
            .collect();
        let family: Vec<FrogNodes> = (0..FAMILY).map(|_| frog_nodes(ctx, family_mat)).collect();
        let rings: [Node; FROGS] = std::array::from_fn(|s| {
            ctx.spawn3d_with(
                Some(ring_mesh),
                Some(ring_mats[s]),
                None,
                hide(),
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            )
        });
        let dots: [Node; FROGS] = std::array::from_fn(|s| {
            ctx.instances3d(
                quad,
                dot_mats[s],
                None,
                &[hide(); DOTS],
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            )
        });
        let swirls: [Node; FROGS] = std::array::from_fn(|_| {
            ctx.instances3d(
                quad,
                swirl_mat,
                None,
                &[hide(); SWIRL],
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                BOTH,
            )
        });
        // The bursts and the motes place themselves (their vertex shaders).
        for &m in &burst_mats {
            ctx.spawn3d_with(
                Some(burst_mesh),
                Some(m),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                BOTH,
            );
        }
        ctx.spawn3d_with(
            Some(motes_mesh),
            Some(motes_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            L_MAIN,
        );
        // The dragonfly: body, a pair of wings each side, a soft glow.
        let dragon = ctx.spawn3d_with(None, None, None, hide(), op::NODEF_VISIBLE, BOTH);
        ctx.spawn3d_with(
            Some(dragon_mesh),
            Some(dragon_mat),
            Some(dragon),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_CAST_SHADOW,
            BOTH,
        );
        let wing_r = ctx.spawn3d_with(
            Some(wings_mesh),
            Some(wing_mat),
            Some(dragon),
            Tf3::at(0.025, 0.02, 0.0),
            op::NODEF_VISIBLE,
            BOTH,
        );
        let wing_l = ctx.spawn3d_with(
            Some(wings_mesh),
            Some(wing_mat),
            Some(dragon),
            Tf3::at(-0.025, 0.02, 0.0).scaled_xyz(Vec3::new(-1.0, 1.0, 1.0)),
            op::NODEF_VISIBLE,
            BOTH,
        );
        ctx.spawn3d_with(
            Some(quad),
            Some(guide_glow_mat),
            Some(dragon),
            Tf3::at(0.0, 0.0, 0.05).scaled(0.4),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            L_MAIN,
        );

        let mut w = World {
            kind,
            look,
            length: pond.length,
            pad_mesh,
            bud_mesh,
            bloom_mesh,
            quad,
            terrain_mesh,
            trees_mesh,
            reed_meshes,
            tuft_mesh,
            motes_mesh,
            sky_mat,
            water_mat,
            pad_mat,
            bud_mat,
            gold_bud_mat,
            bloom_mats,
            decor_bloom_mat,
            ground_mat,
            foliage_mat,
            firefly_mat,
            swirl_mat,
            guide_glow_mat,
            ring_mats,
            dot_mats,
            burst_mats,
            motes_mat,
            sky,
            sun: None,
            shadows: (tier.shadows, tier.shadow_distance),
            mirror: None,
            scenery: Vec::new(),
            plants: Vec::new(),
            course: Vec::new(),
            pads: None,
            buds: None,
            gold_buds: None,
            blooms: [None; BLOOM_COLOURS],
            fireflies: None,
            frogs,
            family,
            rings,
            dots,
            swirls,
            dragon,
            dragon_wings: [wing_l, wing_r],
            ripples: [[0.0, 0.0, -100.0, 0.0]; 8],
            next_ripple: 0,
            ripple_clock: 0.0,
            dips: Vec::new(),
            blooming: Vec::new(),
            swirl: Default::default(),
            croak: [0.0; FROGS],
            aim_at: [Vec3::ZERO; FROGS],
            dragon_pos: Vec3::new(0.0, 1.5, -3.0),
            dragon_vel: Vec3::ZERO,
            dragon_yaw: 0.0,
            family_joy: 0.0,
            next_burst: 0,
            rng: Rand::new(77),
            tier_plants: tier.plants,
            tier_motes: tier.motes,
            shown_frogs: 0,
        };
        w.apply_tier(ctx, tier);
        w.set_look(ctx);
        w.build_scenery(ctx, pond);
        w.set_pond(ctx, pond);
        w
    }

    /// The scene, sun, sky, water and colours for this pond's look.
    fn set_look(&mut self, ctx: &mut Ctx) {
        let l = self.look;
        ctx.ambient3d(l.ambient, l.ambient_lux);
        ctx.fog3d(
            &Fog::Exp {
                color: l.fog,
                density: l.fog_density,
            },
            Some((l.fog_sun, 10.0)),
        );
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_TONY,
            exposure_ev: l.exposure,
            bloom: l.bloom,
            ..Post::default()
        });
        ctx.grade3d(&l.grade);
        ctx.set_params(
            self.sky_mat,
            0,
            &[
                p4(l.zenith, 0.0),
                p4(l.horizon, 0.0),
                p4(l.sun_dir, l.sun_disc),
                p4(l.sun_col, l.sun_glow),
                [l.stars, l.clouds, l.moon as u8 as f32, l.cloud_lit],
                p4(l.below, 0.0),
            ],
        );
        let (near, far) = art::ends(self.length);
        let s = [17.0f32, 41.0, 73.0][self.kind.index()];
        ctx.set_params(
            self.water_mat,
            0,
            &[
                p4(l.deep, l.reflect),
                p4(l.shallow, if self.mirror.is_some() { 1.0 } else { 0.0 }),
                p4(l.horizon * 0.9, 0.0),
                p4(l.zenith, 0.0),
                p4(l.sun_dir, 1.0),
                p4(l.glint, 1.0),
                [1.4, 0.05, s, 10.5],
                [near, far, 0.0, 0.0],
            ],
        );
        ctx.set_params(self.pad_mat, 0, &[p4(l.pad, 0.012), p4(l.lip, 0.0)]);
        let sepal = lin(0.25, 0.45, 0.15);
        ctx.set_params(
            self.bud_mat,
            0,
            &[
                p4(lin(1.0, 0.78, 0.84), l.glow * 0.3),
                p4(lin(0.55, 0.72, 0.38), 0.0),
                p4(lin(1.0, 0.85, 0.3), 0.0),
                p4(sepal, 0.0),
            ],
        );
        ctx.set_params(
            self.gold_bud_mat,
            0,
            &[
                p4(lin(1.0, 0.78, 0.25), 0.25 + l.glow * 0.5),
                p4(lin(0.85, 0.8, 0.4), 0.0),
                p4(lin(1.0, 0.85, 0.3), 0.0),
                p4(sepal, 0.0),
            ],
        );
        for c in 0..BLOOM_COLOURS {
            let tip = if c < 4 {
                player(c).lerp(Vec3::ONE, 0.22)
            } else {
                lin(1.0, 0.76, 0.2)
            };
            let base = if c < 4 {
                lin(1.0, 0.96, 0.9)
            } else {
                lin(1.0, 0.97, 0.75)
            };
            ctx.set_params(
                self.bloom_mats[c],
                0,
                &[
                    p4(tip, l.glow * 0.6 + if c == 4 { 0.15 } else { 0.0 }),
                    p4(base, 0.0),
                    p4(lin(1.0, 0.82, 0.25), 0.0),
                    p4(sepal, 0.0),
                ],
            );
        }
        ctx.set_params(
            self.decor_bloom_mat,
            0,
            &[
                p4(lin(1.0, 0.62, 0.75), l.glow * 0.4),
                p4(lin(1.0, 0.97, 0.95), 0.0),
                p4(lin(1.0, 0.82, 0.25), 0.0),
                p4(sepal, 0.0),
            ],
        );
        ctx.set_params(
            self.ground_mat,
            0,
            &[
                p4(l.grass, 0.0),
                p4(l.dry, 0.0),
                p4(l.mud, 0.0),
                [l.blossoms, 0.0, 0.0, 0.0],
            ],
        );
        ctx.set_params(self.foliage_mat, 1, &[p4(l.tint, l.through)]);
        ctx.set_params(self.firefly_mat, 0, &[p4(l.firefly, 2.2 + 1.5 * l.night)]);
        ctx.set_params(self.swirl_mat, 0, &[p4(l.firefly, 2.0 + 1.5 * l.night)]);
        ctx.set_params(
            self.motes_mat,
            0,
            &[
                p4(l.motes, l.motes_strength),
                [16.0, 2.2, 14.0, 0.35],
                [l.night, 0.15, if l.night > 0.5 { 0.07 } else { 0.03 }, 0.0],
            ],
        );
        ctx.set_params(
            self.guide_glow_mat,
            0,
            &[p4(Vec3::new(0.3, 1.0, 0.9), 0.9 + 0.8 * l.night)],
        );
        self.set_sun(ctx);
    }

    /// The sun (or moon), with the tier's shadow.
    fn set_sun(&mut self, ctx: &mut Ctx) {
        if let Some(s) = self.sun.take() {
            ctx.despawn(s);
        }
        let mut sun = Light::sun(self.look.light, self.look.lux, self.shadows.0);
        sun.shadow_distance = self.shadows.1;
        self.sun = Some(ctx.light3d(&sun, None, Tf3::looking_dir(-self.look.sun_dir)));
    }

    /// A quality tier: the render scale, the sun's shadow, the mirror, the
    /// plants and the motes.
    pub fn apply_tier(&mut self, ctx: &mut Ctx, t: &Tier) {
        ctx.scene3d(&Scene3d {
            msaa: t.msaa,
            render_scale: t.render_scale,
            sharpen: 0.4,
            clear: Color::srgb(0.5, 0.6, 0.8),
        });
        let view = View {
            mode: op::VIEW_MIRROR,
            plane_y: 0.0,
            scale: t.mirror,
            hdr: true,
            layers: L_REFL,
            clear: Color::srgb(0.4, 0.5, 0.6),
            ..View::default()
        };
        match (self.mirror, t.mirror > 0.0) {
            (None, true) => {
                let tex = ctx.view3d(&view);
                ctx.set_material_texture(self.water_mat, 0, tex);
                self.mirror = Some(tex);
            }
            (Some(tex), true) => ctx.set_view3d(tex, &view),
            (Some(tex), false) => {
                ctx.view3d_off(tex);
                ctx.set_material_texture(self.water_mat, 0, TexId::WHITE);
                self.mirror = None;
            }
            (None, false) => ctx.set_material_texture(self.water_mat, 0, TexId::WHITE),
        }
        let l = self.look;
        ctx.set_params(
            self.water_mat,
            1,
            &[p4(l.shallow, if self.mirror.is_some() { 1.0 } else { 0.0 })],
        );
        self.shadows = (t.shadows, t.shadow_distance);
        self.set_sun(ctx);
        if (t.plants - self.tier_plants).abs() > 0.01 {
            self.tier_plants = t.plants;
            self.place_plants(ctx);
        }
        if t.motes != self.tier_motes {
            self.tier_motes = t.motes;
            ctx.replace_mesh3d(self.motes_mesh, &art::sprites(t.motes, 21));
        }
    }

    /// A different pond (or lane count): its look, its banks and trees
    /// (when the pond changes), and its course.
    pub fn set_pond_kind(&mut self, ctx: &mut Ctx, pond: &Pond) {
        if pond.kind != self.kind || (pond.length - self.length).abs() > 0.5 {
            self.kind = pond.kind;
            self.look = Look::of(pond.kind);
            self.length = pond.length;
            ctx.replace_mesh3d(self.terrain_mesh, &art::terrain(pond.kind, pond.length));
            ctx.replace_mesh3d(
                self.trees_mesh,
                &art::trees(pond.kind, pond.length, 7 + pond.kind.index() as u32).m,
            );
            self.set_look(ctx);
            self.place_plants(ctx);
        }
        self.set_pond(ctx, pond);
    }

    /// The banks, the trees and the plants (once per pond).
    fn build_scenery(&mut self, ctx: &mut Ctx, pond: &Pond) {
        for n in self.scenery.drain(..) {
            ctx.despawn(n);
        }
        self.length = pond.length;
        let t = ctx.spawn3d_with(
            Some(self.terrain_mesh),
            Some(self.ground_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            BOTH,
        );
        let trees = ctx.spawn3d_with(
            Some(self.trees_mesh),
            Some(self.foliage_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_DEFAULT,
            BOTH,
        );
        self.scenery.extend([t, trees]);
        self.place_plants(ctx);
    }

    /// Reeds at the water's edge and tufts on the banks (as many as the
    /// tier allows).
    fn place_plants(&mut self, ctx: &mut Ctx) {
        for n in self.plants.drain(..) {
            ctx.despawn(n);
        }
        let kind = self.kind;
        let len = self.length;
        let mut r = Rand::new(31 + kind.index() as u32);
        let mut reeds: [Vec<Tf3>; 3] = Default::default();
        let mut tufts = Vec::new();
        let (near, far) = art::ends(len);
        let mut z = near + 2.0;
        while z > far - 2.0 {
            for side in [-1.0f32, 1.0] {
                let w = bank_half_width(kind, z);
                if r.f() < 0.75 {
                    let n = 1 + (r.f() * 3.0) as usize;
                    for _ in 0..n {
                        let x = centre_x(z) + side * (w + r.range(-0.6, 0.9));
                        let zz = z + r.range(-0.8, 0.8);
                        reeds[(r.f() * 3.0) as usize % 3].push(Tf3 {
                            pos: Vec3::new(x, art::ground_y(kind, len, x, zz).min(0.0), zz),
                            rot: Quat::from_rotation_y(r.range(0.0, TAU)),
                            scale: Vec3::splat(r.range(0.8, 1.25)),
                        });
                    }
                }
                for _ in 0..3 {
                    let x = centre_x(z) + side * (w + r.range(0.6, 7.0));
                    let zz = z + r.range(-1.0, 1.0);
                    tufts.push(Tf3 {
                        pos: Vec3::new(x, art::ground_y(kind, len, x, zz), zz),
                        rot: Quat::from_rotation_y(r.range(0.0, TAU)),
                        scale: Vec3::splat(r.range(0.8, 1.5)),
                    });
                }
            }
            z -= r.range(1.3, 2.4);
        }
        // Along the near and far banks too.
        for zz in [near + 0.4, far - 0.4] {
            let mut x: f32 = -9.0;
            while x < 9.0 {
                if r.f() < 0.5 && x.abs() > 2.0 {
                    reeds[(r.f() * 3.0) as usize % 3].push(Tf3 {
                        pos: Vec3::new(x, -0.05, zz + r.range(-0.5, 0.5)),
                        rot: Quat::from_rotation_y(r.range(0.0, TAU)),
                        scale: Vec3::splat(r.range(0.8, 1.2)),
                    });
                }
                x += r.range(0.8, 1.6);
            }
        }
        // The tier's share of them, spread evenly.
        let keep = |v: &mut Vec<Tf3>, share: f32| {
            let all = std::mem::take(v);
            *v = all
                .into_iter()
                .enumerate()
                .filter(|(i, _)| ((i + 1) as f32 * share).floor() > (*i as f32 * share).floor())
                .map(|(_, t)| t)
                .collect();
        };
        let share = self.tier_plants;
        for (i, v) in reeds.iter_mut().enumerate() {
            keep(v, share);
            if !v.is_empty() {
                let g = ctx.instances3d(
                    self.reed_meshes[i],
                    self.foliage_mat,
                    None,
                    v,
                    op::NODEF_DEFAULT,
                    BOTH,
                );
                self.plants.push(g);
            }
        }
        keep(&mut tufts, share);
        let g = ctx.instances3d(
            self.tuft_mesh,
            self.foliage_mat,
            None,
            &tufts,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            L_MAIN,
        );
        self.plants.push(g);
    }

    /// Where a pad's flower sits (a little ahead to one side; the big
    /// lilies' lotus at the back).
    fn flower_at(p: &crate::pond::Pad, t: f32) -> Vec3 {
        let c = p.pos(t);
        let off = match p.kind {
            PadKind::Meet => Vec2::new(0.0, -1.15),
            PadKind::Home => Vec2::new(0.0, -2.0),
            _ => {
                let a: f32 = if (p.spin * 3.7).sin() > 0.0 {
                    0.8
                } else {
                    -0.8
                };
                Vec2::new(a.sin(), -a.cos()) * (p.r * 0.6)
            }
        };
        Vec3::new(c.x + off.x, 0.035, c.y + off.y)
    }

    fn bud_scale(kind: PadKind) -> f32 {
        match kind {
            PadKind::Golden => 1.3,
            PadKind::Meet => 2.3,
            PadKind::Home => 3.6,
            _ => 1.0,
        }
    }

    fn bloom_scale(kind: PadKind) -> f32 {
        match kind {
            PadKind::Golden => 1.45,
            PadKind::Meet => 2.8,
            PadKind::Home => 4.6,
            _ => 0.95,
        }
    }

    fn pad_tf(p: &crate::pond::Pad, t: f32, dip: f32) -> Tf3 {
        let c = p.pos(t);
        Tf3 {
            pos: Vec3::new(c.x, dip, c.y),
            rot: Quat::from_rotation_y(p.spin),
            scale: Vec3::new(p.r, 1.0, p.r),
        }
    }

    fn bud_tf(p: &crate::pond::Pad, t: f32, dip: f32) -> Tf3 {
        if !p.bud() || p.kind == PadKind::Plain || p.kind == PadKind::Start {
            return hide();
        }
        let at = Self::flower_at(p, t) + Vec3::Y * dip;
        Tf3 {
            pos: at,
            rot: Quat::from_rotation_y(p.spin),
            scale: Vec3::splat(Self::bud_scale(p.kind)),
        }
    }

    fn bloom_tf(p: &crate::pond::Pad, t: f32, dip: f32, k: f32) -> Tf3 {
        let at = Self::flower_at(p, t) + Vec3::Y * dip;
        // Opens with a little overshoot.
        let e = if k >= 1.0 {
            1.0
        } else {
            1.0 - (1.0 - k).powi(3) + (k * PI).sin() * 0.12
        };
        Tf3 {
            pos: at,
            rot: Quat::from_rotation_y(p.spin + (1.0 - k) * 0.6),
            scale: Vec3::splat(Self::bloom_scale(p.kind) * e),
        }
    }

    /// The course: pads, buds, blooms, fireflies, the small pads for
    /// looks and their flowers.
    pub fn set_pond(&mut self, ctx: &mut Ctx, pond: &Pond) {
        for n in self.course.drain(..) {
            ctx.despawn(n);
        }
        let n = pond.pads.len();
        let t = 0.0;
        self.dips = vec![0.0; n];
        self.blooming.clear();
        let pads: Vec<Tf3> = pond.pads.iter().map(|p| Self::pad_tf(p, t, 0.0)).collect();
        let buds: Vec<Tf3> = pond
            .pads
            .iter()
            .map(|p| {
                if p.kind == PadKind::Bud {
                    Self::bud_tf(p, t, 0.0)
                } else {
                    hide()
                }
            })
            .collect();
        let gold: Vec<Tf3> = pond
            .pads
            .iter()
            .map(|p| {
                if matches!(p.kind, PadKind::Golden | PadKind::Meet | PadKind::Home) {
                    Self::bud_tf(p, t, 0.0)
                } else {
                    hide()
                }
            })
            .collect();
        let none = vec![hide(); n];
        let flags = op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW | op::NODEF_CAST_SHADOW;
        let g = ctx.instances3d(
            self.pad_mesh,
            self.pad_mat,
            None,
            &pads,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            L_MAIN,
        );
        self.pads = Some(g);
        let b = ctx.instances3d(self.bud_mesh, self.bud_mat, None, &buds, flags, BOTH);
        self.buds = Some(b);
        let gb = ctx.instances3d(self.bud_mesh, self.gold_bud_mat, None, &gold, flags, BOTH);
        self.gold_buds = Some(gb);
        self.course.extend([g, b, gb]);
        for c in 0..BLOOM_COLOURS {
            let g = ctx.instances3d(
                self.bloom_mesh,
                self.bloom_mats[c],
                None,
                &none,
                flags,
                BOTH,
            );
            self.blooms[c] = Some(g);
            self.course.push(g);
        }
        let ff: Vec<Tf3> = pond
            .fireflies
            .iter()
            .map(|f| Tf3::at_v(f.at).scaled(0.4))
            .collect();
        if ff.is_empty() {
            self.fireflies = None;
        } else {
            let g = ctx.instances3d(
                self.quad,
                self.firefly_mat,
                None,
                &ff,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                BOTH,
            );
            self.fireflies = Some(g);
            self.course.push(g);
        }
        let decor: Vec<Tf3> = pond
            .decor
            .iter()
            .map(|d| Tf3 {
                pos: Vec3::new(d.at.x, -0.004, d.at.y),
                rot: Quat::from_rotation_y(d.spin),
                scale: Vec3::new(d.r, 0.8, d.r),
            })
            .collect();
        let g = ctx.instances3d(
            self.pad_mesh,
            self.pad_mat,
            None,
            &decor,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            L_MAIN,
        );
        self.course.push(g);
        let flowers: Vec<Tf3> = pond
            .decor
            .iter()
            .filter(|d| d.flower)
            .map(|d| Tf3 {
                pos: Vec3::new(d.at.x + d.r * 0.3, 0.025, d.at.y),
                rot: Quat::from_rotation_y(d.spin),
                scale: Vec3::splat(0.55 + d.r * 0.4),
            })
            .collect();
        if !flowers.is_empty() {
            let g = ctx.instances3d(
                self.bloom_mesh,
                self.decor_bloom_mat,
                None,
                &flowers,
                flags,
                BOTH,
            );
            self.course.push(g);
        }
        // Fresh frogs: no fireflies circling, no throats puffed.
        for s in 0..FROGS {
            self.swirl[s].clear();
            ctx.set_instances3d(self.swirls[s], 0, &[hide(); SWIRL]);
        }
        self.family_joy = 0.0;
        self.place_family(ctx, pond, 0.0);
        self.ripples = [[0.0, 0.0, -100.0, 0.0]; 8];
        ctx.set_params(self.water_mat, 8, &self.ripples);
    }

    fn ripple(&mut self, ctx: &mut Ctx, at: Vec3, strength: f32, time: f32) {
        self.ripples[self.next_ripple] = [at.x, at.z, time, strength];
        self.next_ripple = (self.next_ripple + 1) % self.ripples.len();
        ctx.set_params(self.water_mat, 8, &self.ripples);
    }

    /// A burst from the pool: droplets, petals or sparkles.
    fn burst(
        &mut self,
        ctx: &mut Ctx,
        at: Vec3,
        colour: Vec3,
        speed: f32,
        gravity: f32,
        life: f32,
        size: f32,
        bright: f32,
        time: f32,
    ) {
        let m = self.burst_mats[self.next_burst];
        self.next_burst = (self.next_burst + 1) % self.burst_mats.len();
        ctx.set_params(
            m,
            0,
            &[
                [time, at.x, at.y, at.z],
                p4(colour, speed),
                [gravity, life, size, bright],
            ],
        );
    }

    /// A frog came down on a pad: it dips, rings spread, a few drops.
    fn landed(&mut self, ctx: &mut Ctx, pond: &Pond, pad: usize, leap: bool, t: f32, time: f32) {
        let p = pond.pads[pad].pos(t);
        self.dips[pad] = 0.001;
        self.ripple(
            ctx,
            Vec3::new(p.x, 0.0, p.y),
            if leap { 0.9 } else { 0.6 },
            time,
        );
        self.burst(
            ctx,
            Vec3::new(p.x, 0.1, p.y),
            Vec3::new(0.75, 0.9, 1.0),
            0.8,
            7.0,
            0.6,
            0.025,
            1.2,
            time,
        );
    }

    /// What a game event looks like.
    pub fn event(&mut self, ctx: &mut Ctx, e: &Event, hop: &Hop) {
        let time = ctx.time();
        let pond = &hop.pond;
        match *e {
            Event::Jump { slot, leap, .. } => {
                if let Some(f) = hop.frogs.iter().find(|f| f.slot == slot) {
                    self.ripple(ctx, f.pos, if leap { 0.6 } else { 0.35 }, time);
                    if f.pad < self.dips.len() {
                        self.dips[f.pad] = 0.001;
                    }
                }
            }
            Event::Land { pad, leap, .. } => self.landed(ctx, pond, pad, leap, hop.time, time),
            Event::Climb { pad, .. } => self.landed(ctx, pond, pad, false, hop.time, time),
            Event::Bloom { slot, pad } => {
                self.blooming.push(Blooming { pad, t: 0.0 });
                let at = Self::flower_at(&pond.pads[pad], hop.time) + Vec3::Y * 0.2;
                let c = player(slot).lerp(Vec3::ONE, 0.3);
                self.burst(ctx, at, c, 1.2, 1.5, 1.2, 0.05, 2.0, time);
            }
            Event::BigBloom { pad, .. } => {
                self.blooming.push(Blooming { pad, t: 0.0 });
                let at = Self::flower_at(&pond.pads[pad], hop.time) + Vec3::Y * 0.5;
                self.burst(
                    ctx,
                    at,
                    Vec3::new(1.0, 0.8, 0.35),
                    2.0,
                    1.2,
                    1.6,
                    0.08,
                    2.5,
                    time,
                );
                self.burst(
                    ctx,
                    at,
                    Vec3::new(1.0, 0.6, 0.75),
                    1.4,
                    0.8,
                    1.8,
                    0.06,
                    2.0,
                    time,
                );
            }
            Event::AllHome => {
                self.blooming.push(Blooming {
                    pad: pond.home,
                    t: 0.0,
                });
                let at = Self::flower_at(&pond.pads[pond.home], hop.time) + Vec3::Y * 0.8;
                self.burst(
                    ctx,
                    at,
                    Vec3::new(1.0, 0.8, 0.35),
                    2.6,
                    0.8,
                    2.2,
                    0.1,
                    2.5,
                    time,
                );
                self.burst(
                    ctx,
                    at,
                    Vec3::new(1.0, 0.6, 0.8),
                    2.0,
                    0.6,
                    2.4,
                    0.08,
                    2.0,
                    time,
                );
                self.burst(
                    ctx,
                    at,
                    Vec3::new(0.6, 0.9, 1.0),
                    2.2,
                    0.7,
                    2.2,
                    0.07,
                    2.0,
                    time,
                );
                self.family_joy = 1.0;
            }
            Event::Home { .. } => self.family_joy = self.family_joy.max(0.5),
            Event::Firefly { slot, index, at } => {
                if let Some(g) = self.fireflies {
                    ctx.set_instances3d(g, index, &[hide()]);
                }
                let s = slot.min(FROGS - 1);
                if self.swirl[s].len() < SWIRL {
                    self.swirl[s].push(Swirler { from: at, t: 0.0 });
                }
            }
            Event::Splash { at, .. } => {
                self.ripple(ctx, at, 1.0, time);
                self.burst(
                    ctx,
                    at,
                    Vec3::new(0.8, 0.92, 1.0),
                    2.2,
                    9.8,
                    0.9,
                    0.045,
                    1.6,
                    time,
                );
            }
            Event::Spot { slot } => {
                if let Some(f) = hop.frogs.iter().find(|f| f.slot == slot) {
                    self.ripple(ctx, f.pos, 0.25, time);
                }
            }
            Event::Croak { slot } => self.croak[slot.min(FROGS - 1)] = 1.0,
        }
    }

    /// Shows the frogs in play (by slot) and hides the rest.
    pub fn show_frogs(&mut self, ctx: &mut Ctx, hop: &Hop) {
        for s in 0..FROGS {
            let on = hop.frogs.iter().any(|f| f.slot == s);
            ctx.set_visible(self.frogs[s].root, on);
            if !on {
                ctx.set_transform3d(self.frogs[s].root, hide());
                ctx.set_transform3d(self.rings[s], hide());
                ctx.set_instances3d(self.dots[s], 0, &[hide(); DOTS]);
                ctx.set_instances3d(self.swirls[s], 0, &[hide(); SWIRL]);
                self.swirl[s].clear();
            }
        }
        self.shown_frogs = hop.frogs.len();
    }

    /// One frame: the pads, the blooms, the frogs, their aim, the
    /// fireflies, the guide, the family, the sky and a ripple now and then.
    pub fn update(
        &mut self,
        ctx: &mut Ctx,
        hop: &Hop,
        cam: &Camera3,
        guide: Option<Vec3>,
        aiming: bool,
    ) {
        let dt = ctx.dt();
        let time = ctx.time();
        let pond = &hop.pond;
        ctx.set_transform3d(self.sky, Tf3::at_v(cam.pos));
        // Pads that move: drifting, dipping, blooming.
        let mut done = Vec::new();
        for b in self.blooming.iter_mut() {
            b.t += dt / 0.9;
            if b.t >= 1.0 {
                done.push(b.pad);
            }
        }
        for i in 0..pond.pads.len() {
            let p = &pond.pads[i];
            let dipping = self.dips[i] > 0.0;
            let blooming = self.blooming.iter().any(|b| b.pad == i);
            if p.drift == 0.0 && !dipping && !blooming {
                continue;
            }
            let mut dip = 0.0;
            if dipping {
                self.dips[i] += dt;
                let k = self.dips[i];
                dip = dip_at(k);
                if k > 1.5 {
                    self.dips[i] = 0.0;
                }
            }
            if let Some(g) = self.pads {
                ctx.set_instances3d(g, i, &[Self::pad_tf(p, hop.time, dip)]);
            }
            let bud = Self::bud_tf(p, hop.time, dip);
            let golden = matches!(p.kind, PadKind::Golden | PadKind::Meet | PadKind::Home);
            if let Some(g) = if golden { self.gold_buds } else { self.buds } {
                // While it blooms, the bud shrinks away.
                let shrink = self
                    .blooming
                    .iter()
                    .find(|b| b.pad == i)
                    .map(|b| (1.0 - b.t * 2.5).max(0.0));
                let tf = match shrink {
                    Some(s) => Tf3 {
                        scale: Vec3::splat(Self::bud_scale(p.kind) * s),
                        ..Self::bud_tf(
                            &crate::pond::Pad {
                                bloom: None,
                                ..p.clone()
                            },
                            hop.time,
                            dip,
                        )
                    },
                    None => bud,
                };
                if p.kind != PadKind::Plain && p.kind != PadKind::Start {
                    ctx.set_instances3d(g, i, &[tf]);
                }
            }
            if let Some(c) = p
                .bloom
                .map(|b| if b == GOLD { 4 } else { (b as usize).min(3) })
            {
                let k = self
                    .blooming
                    .iter()
                    .find(|b| b.pad == i)
                    .map_or(1.0, |b| b.t.min(1.0));
                if let Some(g) = self.blooms[c] {
                    ctx.set_instances3d(g, i, &[Self::bloom_tf(p, hop.time, dip, k)]);
                }
            }
            if let (Some(k), Some(g)) = (p.firefly, self.fireflies) {
                if !pond.fireflies[k].caught {
                    let c = p.pos(hop.time);
                    ctx.set_instances3d(
                        g,
                        k,
                        &[Tf3::at(c.x, pond.fireflies[k].at.y, c.y).scaled(0.4)],
                    );
                }
            }
        }
        self.blooming.retain(|b| !done.contains(&b.pad));

        // The frogs.
        for f in &hop.frogs {
            let s = f.slot.min(FROGS - 1);
            let dip = if f.sitting() && f.pad < self.dips.len() && self.dips[f.pad] > 0.0 {
                dip_at(self.dips[f.pad])
            } else {
                0.0
            };
            self.croak[s] = (self.croak[s] - dt / 0.8).max(0.0);
            let nodes = &self.frogs[s];
            let pose = frog_pose(f, time, self.croak[s], dip);
            ctx.set_transform3d(nodes.root, pose[0]);
            ctx.set_transform3d(nodes.body, pose[1]);
            ctx.set_transform3d(nodes.legs[0], pose[2]);
            ctx.set_transform3d(nodes.legs[1], pose[3]);
            ctx.set_transform3d(nodes.throat, pose[4]);
            // The aim: a ring on the pad, dots along the arc.
            let show = aiming && f.sitting() && !f.home && !f.waiting && f.sit > 0.25;
            let k = 1.0 - (-dt / 0.12).exp();
            self.aim_at[s] = if self.aim_at[s] == Vec3::ZERO {
                f.target_at
            } else {
                self.aim_at[s].lerp(f.target_at, k)
            };
            let leap = f.charged || f.helped;
            let colour = if leap {
                Vec3::new(1.0, 0.75, 0.2)
            } else {
                player(s).lerp(Vec3::ONE, 0.25)
            };
            if show {
                let (r, strength) = match f.target {
                    Some(p) => (pond.pads[p].r.min(1.4) * 0.85, 1.6 * self.look.aim),
                    None => (0.55, 0.8 * self.look.aim),
                };
                ctx.set_transform3d(
                    self.rings[s],
                    Tf3::at(self.aim_at[s].x, 0.07, self.aim_at[s].z)
                        .scaled_xyz(Vec3::new(r, 1.0, r)),
                );
                ctx.set_params(self.ring_mats[s], 0, &[p4(colour, strength)]);
                ctx.set_params(self.dot_mats[s], 0, &[p4(colour, 1.2 * self.look.aim)]);
                let h = if leap { LEAP_HEIGHT } else { HOP_HEIGHT };
                let from = f.pos + Vec3::Y * 0.25;
                let to = self.aim_at[s] + Vec3::Y * 0.15;
                let dots: Vec<Tf3> = (0..DOTS)
                    .map(|j| {
                        Tf3::at_v(arc(from, to, h * 0.8, (j + 1) as f32 / (DOTS + 1) as f32))
                            .scaled(0.13)
                    })
                    .collect();
                ctx.set_instances3d(self.dots[s], 0, &dots);
            } else {
                ctx.set_transform3d(self.rings[s], hide());
                ctx.set_instances3d(self.dots[s], 0, &[hide(); DOTS]);
            }
            // Fireflies circling the frog.
            if !self.swirl[s].is_empty() {
                let centre = f.pos + Vec3::Y * 0.55;
                let n = self.swirl[s].len();
                let items: Vec<Tf3> = (0..SWIRL)
                    .map(|j| {
                        if j >= n {
                            return hide();
                        }
                        let sw = &mut self.swirl[s][j];
                        sw.t = (sw.t + dt / 0.8).min(1.0);
                        let a = time * (0.9 + 0.13 * j as f32) + j as f32 * TAU / SWIRL as f32;
                        let orbit = centre
                            + Vec3::new(
                                a.cos() * (0.55 + 0.05 * (j % 3) as f32),
                                0.15 * (time * 1.7 + j as f32).sin() + 0.1 * (j % 4) as f32,
                                a.sin() * 0.55,
                            );
                        let e = sw.t * sw.t * (3.0 - 2.0 * sw.t);
                        Tf3::at_v(sw.from.lerp(orbit, e) + Vec3::Y * (e * (1.0 - e) * 1.2))
                            .scaled(0.3)
                    })
                    .collect();
                ctx.set_instances3d(self.swirls[s], 0, &items);
            }
        }

        // The guide: a calm spring to its spot, hovering.
        if let Some(target) = guide {
            let hover = Vec3::new(
                (time * 1.3).sin() * 0.12,
                (time * 2.1).sin() * 0.07,
                (time * 0.9).cos() * 0.1,
            );
            let want = target + hover;
            let acc = (want - self.dragon_pos) * 7.0 - self.dragon_vel * 4.2;
            self.dragon_vel += acc * dt;
            self.dragon_pos += self.dragon_vel * dt;
            let v = Vec2::new(self.dragon_vel.x, self.dragon_vel.z);
            // Flying, it faces where it goes; hovering, it turns side-on to
            // the camera (its long body and wings read best), swaying.
            let yaw = if v.length() > 0.6 {
                v.x.atan2(-v.y)
            } else {
                1.35 + 0.25 * (time * 0.4).sin()
            };
            {
                let mut d = yaw - self.dragon_yaw;
                while d > PI {
                    d -= TAU;
                }
                while d < -PI {
                    d += TAU;
                }
                self.dragon_yaw += d * (1.0 - (-dt / 0.25).exp());
            }
            let tilt = Quat::from_rotation_x(-0.15 + (time * 1.1).sin() * 0.05);
            ctx.set_transform3d(
                self.dragon,
                Tf3 {
                    pos: self.dragon_pos,
                    rot: Quat::from_rotation_y(-self.dragon_yaw) * tilt,
                    scale: Vec3::splat(2.2),
                },
            );
            // A soft flutter (not a buzz: calm on a 30 fps phone).
            let flap = (time * 24.0).sin() * 0.35;
            ctx.set_transform3d(
                self.dragon_wings[1],
                Tf3 {
                    pos: Vec3::new(0.025, 0.02, 0.0),
                    rot: Quat::from_rotation_z(flap),
                    scale: Vec3::ONE,
                },
            );
            ctx.set_transform3d(
                self.dragon_wings[0],
                Tf3 {
                    pos: Vec3::new(-0.025, 0.02, 0.0),
                    rot: Quat::from_rotation_z(-flap),
                    scale: Vec3::new(-1.0, 1.0, 1.0),
                },
            );
        } else {
            ctx.set_transform3d(self.dragon, hide());
        }

        // The family on the home lily.
        self.family_joy = (self.family_joy - dt * 0.02).max(0.0);
        self.place_family(ctx, pond, time);

        // A ripple now and then (a fish, a water bug).
        self.ripple_clock -= dt;
        if self.ripple_clock <= 0.0 {
            self.ripple_clock = self.rng.range(1.8, 3.5);
            let fwd = cam.rot * -Vec3::Z;
            let ahead = Vec2::new(fwd.x, fwd.z).normalize_or(Vec2::new(0.0, -1.0));
            let d = self.rng.range(5.0, 16.0);
            let side = Vec2::new(-ahead.y, ahead.x) * self.rng.range(-6.0, 6.0);
            let at = Vec2::new(cam.pos.x, cam.pos.z) + ahead * d + side;
            if art::outside(self.kind, self.length, at.x, at.y) < -1.0
                && pond.pads.iter().all(|p| p.at.distance(at) > p.r + 0.5)
            {
                self.ripple(ctx, Vec3::new(at.x, 0.0, at.y), 0.22, time);
            }
        }
    }

    /// The frog family on the home lily: a big frog and three froglets
    /// facing the way the frogs come; they bounce for joy at the end.
    fn place_family(&mut self, ctx: &mut Ctx, pond: &Pond, time: f32) {
        let home = &pond.pads[pond.home];
        let c = home.pos(0.0);
        // Waiting at the back, facing the frogs coming home (+z).
        let spots = [
            (-2.45, -1.2, 1.5),
            (2.1, -1.3, 0.6),
            (2.75, -0.25, 0.55),
            (-2.1, 0.6, 0.58),
        ];
        for (k, &(x, z, s)) in spots.iter().enumerate() {
            let hop_h = if self.family_joy > 0.0 {
                ((time * 5.0 + k as f32 * 1.7).sin().max(0.0)).powf(2.0)
                    * 0.18
                    * self.family_joy.min(1.0)
                    * if k == 0 { 0.5 } else { 1.0 }
            } else {
                0.0
            };
            let breathe = 1.0 + 0.02 * (time * 2.2 + k as f32).sin();
            let at = Vec3::new(c.x + x, 0.04 + hop_h, c.y + z);
            let yaw = PI - x.signum() * 0.35;
            let n = &self.family[k];
            ctx.set_transform3d(
                n.root,
                Tf3 {
                    pos: at,
                    rot: Quat::from_rotation_y(-yaw),
                    scale: Vec3::splat(s),
                },
            );
            ctx.set_transform3d(
                n.body,
                Tf3 {
                    pos: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(1.0, breathe, 1.0),
                },
            );
        }
    }
}

/// A frog's pose this frame: root, body, left leg, right leg, throat.
pub fn frog_pose(f: &Frog, time: f32, croak: f32, dip: f32) -> [Tf3; 5] {
    let ph = f.slot as f32 * 1.3;
    let mut pos = f.pos;
    let mut pitch = 0.0;
    let mut body = Vec3::ONE;
    let legs: [f32; 2];
    match f.phase {
        Phase::Sit => {
            pos.y += dip;
            let c = f.crouch.clamp(0.0, 1.0);
            let breathe = 1.0 + 0.02 * (time * 2.4 + ph).sin();
            body = Vec3::new(1.0 + 0.1 * c, (1.0 - 0.26 * c) * breathe, 1.0 + 0.1 * c);
            legs = [0.18 * c; 2];
            if f.waiting {
                // A happy little wiggle while it waits.
                pitch = 0.06 * (time * 4.0 + ph).sin();
            }
        }
        Phase::Air {
            t,
            dur,
            leap,
            from,
            to,
            ..
        } => {
            let k = (t / dur).clamp(0.0, 1.0);
            let e = smooth(0.0, 0.18, k) * (1.0 - smooth(0.62, 0.95, k));
            let tilt = if from == to {
                0.0
            } else if leap {
                0.45
            } else {
                0.35
            };
            pitch = tilt * (1.0 - 2.0 * k);
            body = Vec3::new(1.0 - 0.05 * e, 1.0 + 0.14 * e, 1.0 + 0.06 * e);
            legs = [-1.7 * e; 2];
        }
        Phase::Splash { t } => {
            pos.y = -0.22 + 0.05 * (t * 9.0).sin() * (1.0 - t);
            legs = [-0.6; 2];
        }
        Phase::Swim { .. } => {
            pos.y = -0.2 + 0.02 * (time * 6.0).sin();
            let s = (time * 7.0).sin();
            legs = [-0.9 + 0.6 * s, -0.9 - 0.6 * s];
            pitch = 0.08;
        }
    }
    let rot = Quat::from_rotation_y(-f.yaw) * Quat::from_rotation_x(pitch);
    let root = Tf3 {
        pos,
        rot,
        scale: Vec3::ONE,
    };
    let b = Tf3 {
        pos: Vec3::ZERO,
        rot: Quat::IDENTITY,
        scale: body,
    };
    let hip_l = LEG_HIP * Vec3::new(body.x, body.y, 1.0);
    let hip_r = hip_l * Vec3::new(-1.0, 1.0, 1.0);
    let l = Tf3 {
        pos: hip_l,
        rot: Quat::from_rotation_x(legs[0]),
        scale: Vec3::ONE,
    };
    let r = Tf3 {
        pos: hip_r,
        rot: Quat::from_rotation_x(legs[1]),
        scale: Vec3::ONE,
    };
    let puff = 0.3 + 0.75 * (croak * PI).sin().max(0.0);
    let th = Tf3 {
        pos: THROAT * Vec3::new(1.0, body.y, 1.0),
        rot: Quat::IDENTITY,
        scale: Vec3::splat(puff),
    };
    [root, b, l, r, th]
}

/// A pad's dip `k` seconds after a frog landed: down a little, a few soft
/// bounces (never under the water: the pad's top is 3 cm up).
fn dip_at(k: f32) -> f32 {
    -0.022 * (-k * 3.5).exp() * (k * 9.0).cos()
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frog::Hop;
    use crate::pond::SHARED;

    #[test]
    fn a_frog_squashes_when_its_player_crouches_and_stretches_in_the_air() {
        let mut hop = Hop::new(Pond::new(Kind::Sunny, 1, 0), &[0]);
        hop.frogs[0].crouch = 1.0;
        let low = frog_pose(&hop.frogs[0], 0.0, 0.0, 0.0);
        assert!(low[1].scale.y < 0.8);
        let f = &mut hop.frogs[0];
        f.phase = Phase::Air {
            from: Vec3::ZERO,
            to: Vec3::new(0.0, 0.0, -3.0),
            t: 0.35,
            dur: 0.72,
            height: 1.0,
            pad: None,
            leap: false,
        };
        let air = frog_pose(f, 0.0, 0.0, 0.0);
        assert!(air[1].scale.y > 1.05);
        assert!(air[2].rot.to_axis_angle().1 > 1.0, "the legs reach back");
    }

    #[test]
    fn every_look_lights_the_pond() {
        for k in Kind::ALL {
            let l = Look::of(k);
            assert!(
                l.sun_dir.y > 0.05 && l.sun_dir.z < 0.0,
                "{k:?}: the light ahead, above the horizon"
            );
            assert!(l.lux > 1000.0);
        }
    }

    #[test]
    fn every_pad_kind_has_its_flower_place() {
        let pond = Pond::new(Kind::Sunny, 2, 0);
        for p in &pond.pads {
            let f = World::flower_at(p, 0.0);
            let c = p.pos(0.0);
            let d = Vec2::new(f.x - c.x, f.z - c.y).length();
            assert!(
                d < p.r * 0.85,
                "{:?}: the flower is off its pad ({d})",
                p.kind
            );
            if p.lane != SHARED {
                assert!(
                    f.z < c.y + 0.01,
                    "the flower is on the far side, ahead of the frog"
                );
            }
        }
    }
}
