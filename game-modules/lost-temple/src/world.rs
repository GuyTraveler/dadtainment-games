//! The danger run on screen: the region's look, its materials, and the
//! path built in 10 m segments, all of them made on the title screen
//! (a few a frame) so nothing is built during play.
//!
//! Detail is chosen by distance so the phone's budget (~250k triangles a
//! frame) holds; the quality governor scales these distances (quality.rs):
//! - plants: full detail within 16 m, simpler to 32 m, a sparse far set
//!   beyond;
//! - stone: dressed blocks within 28 m, plain boxes beyond;
//! - tree crowns: full within 36 m, stand-ins beyond;
//! - the temple: the carved one within 80 m, a stand-in beyond;
//! - nothing beyond 210 m (the fog has it).
//!
//! The regions: the jungle (Golden Ruins, or its midday variant), a red
//! canyon in the desert with a sandstone tomb, a snowy mountain pass with
//! an ice monastery. Each has its own ground, plants, hazards and sky.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::art::{self, Detail, Mb, Palette, lin, smoothstep};
use crate::course::{Course, Event, Kind, Lane, Rand};
use crate::props::Props;
use crate::quality::Tier;
use crate::region::Region;
use crate::trail::{Trail, WATER_Y, path_y, relic_spot};

pub const SEG: f32 = 10.0;
/// Level-of-detail distances (metres from the camera to a segment's
/// centre) at the full quality.
const NEAR: f32 = 16.0;
const MID: f32 = 32.0;
const STONE_NEAR: f32 = 28.0;
const CANOPY_NEAR: f32 = 36.0;
const TEMPLE_NEAR: f32 = 80.0;
/// Segments further than this are not drawn.
const DRAW: f32 = 210.0;
/// Split in two, each half draws the scene: nearer detail and less far.
const SPLIT_DRAW: f32 = 100.0;
const SPLIT_LOD: f32 = 0.6;

const FOLIAGE: u8 = op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW;
const SOLID: u8 = op::NODEF_DEFAULT;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LookKind {
    /// The shipped jungle look: warm El Dorado gold and jade at golden hour.
    Golden,
    /// The same ruins at midday: lush greens and humid haze.
    Midday,
    /// The desert canyon: red rock, sandstone, a high hard sun.
    Desert,
    /// The snowy pass: blue shadows, a low winter sun, gold roofs.
    Snow,
}

impl LookKind {
    pub fn for_region(r: Region, midday: bool) -> LookKind {
        match r {
            Region::Jungle if midday => LookKind::Midday,
            Region::Jungle => LookKind::Golden,
            Region::Desert => LookKind::Desert,
            Region::Snow => LookKind::Snow,
        }
    }
}

/// Everything a look sets: colours, light, fog, post and grade.
pub struct Look {
    pub kind: LookKind,
    pub pal: Palette,
    pub sun_dir: Vec3,
    pub sun: Color,
    pub sun_lux: f32,
    pub ambient: Color,
    pub ambient_brightness: f32,
    pub fog: Fog,
    pub fog_sun: (Color, f32),
    pub post: Post,
    pub grade: Grade,
    pub shaft: [f32; 4],
    pub moss: [f32; 4],
    pub detail: [f32; 4],
    pub water: (Vec3, Vec3),
    pub sun_disc: Vec3,
    pub sun_disc_size: f32,
}

pub fn look(kind: LookKind) -> Look {
    match kind {
        LookKind::Golden => Look {
            kind,
            pal: Palette {
                stone: [
                    lin(0.22, 0.50, 0.42),
                    lin(0.17, 0.42, 0.36),
                    lin(0.28, 0.56, 0.46),
                ],
                moss: lin(0.18, 0.38, 0.30),
                wood: lin(0.36, 0.20, 0.12),
                leaf_dark: lin(0.03, 0.26, 0.24),
                leaf_light: lin(0.10, 0.52, 0.40),
                leaf_tip: lin(0.62, 0.78, 0.32),
                flower: lin(1.0, 0.75, 0.25),
                gold: lin(1.0, 0.72, 0.28),
                ground: [lin(0.30, 0.18, 0.08), lin(0.16, 0.30, 0.18)],
                sky_zenith: lin(0.26, 0.28, 0.52),
                sky_horizon: lin(1.0, 0.60, 0.28),
                golden: true,
            },
            sun_dir: Vec3::new(0.26, -0.48, 0.84).normalize(),
            sun: Color::srgb(1.0, 0.78, 0.48),
            sun_lux: 12_000.0,
            ambient: Color::srgb(0.55, 0.88, 0.80),
            ambient_brightness: 1100.0,
            fog: Fog::Exp {
                color: Color::srgb(0.92, 0.58, 0.32),
                density: 0.0065,
            },
            fog_sun: (Color::srgba(1.0, 0.76, 0.36, 0.45), 10.0),
            post: Post {
                tonemap: op::TONEMAP_ACES,
                exposure_ev: 0.0,
                bloom: 0.22,
                ..Post::default()
            },
            grade: Grade {
                lift: Vec3::new(0.03, 0.01, 0.04),
                gamma: Vec3::new(1.02, 1.0, 0.96),
                gain: Vec3::new(1.06, 1.0, 0.9),
                contrast: 1.12,
                saturation: 1.18,
                vignette: 0.4,
                ..Grade::default()
            },
            shaft: [1.0, 0.72, 0.32, 1.4],
            moss: [0.16, 0.34, 0.27, 0.55],
            detail: [0.25, 0.3, 0.35, -0.1],
            water: (Vec3::new(0.18, 0.55, 0.50), Vec3::new(1.0, 0.92, 0.75)),
            sun_disc: Vec3::new(40.0, 24.0, 8.0),
            sun_disc_size: 48.0,
        },
        LookKind::Midday => Look {
            kind,
            pal: Palette {
                stone: [
                    lin(0.46, 0.46, 0.40),
                    lin(0.38, 0.40, 0.35),
                    lin(0.52, 0.50, 0.43),
                ],
                moss: lin(0.30, 0.40, 0.14),
                wood: lin(0.30, 0.25, 0.19),
                leaf_dark: lin(0.06, 0.20, 0.05),
                leaf_light: lin(0.20, 0.44, 0.08),
                leaf_tip: lin(0.46, 0.60, 0.14),
                flower: lin(0.90, 0.28, 0.10),
                gold: lin(0.70, 0.55, 0.28),
                ground: [lin(0.20, 0.16, 0.09), lin(0.14, 0.24, 0.07)],
                sky_zenith: lin(0.50, 0.66, 0.74),
                sky_horizon: lin(0.86, 0.90, 0.82),
                golden: false,
            },
            sun_dir: Vec3::new(0.30, -0.72, 0.62).normalize(),
            sun: Color::srgb(1.0, 0.93, 0.80),
            sun_lux: 15_000.0,
            ambient: Color::srgb(0.80, 0.88, 0.85),
            ambient_brightness: 700.0,
            fog: Fog::Exp {
                color: Color::srgb(0.68, 0.74, 0.68),
                density: 0.005,
            },
            fog_sun: (Color::srgba(1.0, 0.90, 0.62, 0.18), 14.0),
            post: Post {
                tonemap: op::TONEMAP_TONY,
                exposure_ev: 0.0,
                bloom: 0.16,
                ..Post::default()
            },
            grade: Grade {
                lift: Vec3::new(0.0, 0.02, 0.025),
                gamma: Vec3::new(1.05, 1.0, 1.04),
                gain: Vec3::new(1.06, 1.02, 0.94),
                contrast: 1.15,
                saturation: 1.2,
                vignette: 0.4,
                ..Grade::default()
            },
            shaft: [1.0, 0.88, 0.62, 1.1],
            moss: [0.27, 0.36, 0.12, 0.6],
            detail: [0.3, 0.3, 0.45, 0.0],
            water: (Vec3::new(0.30, 0.42, 0.40), Vec3::new(0.95, 0.98, 0.96)),
            sun_disc: Vec3::new(30.0, 26.0, 18.0),
            sun_disc_size: 26.0,
        },
        LookKind::Desert => Look {
            kind,
            pal: Palette {
                stone: [
                    lin(0.80, 0.56, 0.36),
                    lin(0.68, 0.44, 0.28),
                    lin(0.88, 0.66, 0.44),
                ],
                moss: lin(0.93, 0.74, 0.50),
                wood: lin(0.44, 0.30, 0.18),
                leaf_dark: lin(0.18, 0.32, 0.16),
                leaf_light: lin(0.38, 0.50, 0.24),
                leaf_tip: lin(0.78, 0.68, 0.40),
                flower: lin(0.95, 0.35, 0.45),
                gold: lin(1.0, 0.76, 0.30),
                ground: [lin(0.80, 0.46, 0.26), lin(0.62, 0.28, 0.16)],
                sky_zenith: lin(0.18, 0.40, 0.78),
                sky_horizon: lin(0.98, 0.82, 0.62),
                golden: true,
            },
            sun_dir: Vec3::new(0.38, -0.62, 0.68).normalize(),
            sun: Color::srgb(1.0, 0.88, 0.70),
            sun_lux: 16_000.0,
            ambient: Color::srgb(0.78, 0.82, 0.98),
            ambient_brightness: 800.0,
            fog: Fog::Exp {
                color: Color::srgb(0.96, 0.80, 0.60),
                density: 0.0045,
            },
            fog_sun: (Color::srgba(1.0, 0.85, 0.55, 0.3), 12.0),
            post: Post {
                tonemap: op::TONEMAP_ACES,
                exposure_ev: -0.2,
                bloom: 0.18,
                ..Post::default()
            },
            grade: Grade {
                lift: Vec3::new(0.02, 0.01, 0.03),
                gamma: Vec3::new(1.0, 1.0, 0.98),
                gain: Vec3::new(1.08, 1.0, 0.88),
                contrast: 1.1,
                saturation: 1.15,
                vignette: 0.35,
                ..Grade::default()
            },
            shaft: [1.0, 0.85, 0.55, 0.0],
            moss: [0.93, 0.74, 0.50, 0.55],
            detail: [0.3, 0.35, 0.35, -0.05],
            water: (Vec3::new(0.2, 0.4, 0.45), Vec3::ONE),
            sun_disc: Vec3::new(40.0, 32.0, 18.0),
            sun_disc_size: 32.0,
        },
        LookKind::Snow => Look {
            kind,
            pal: Palette {
                stone: [
                    lin(0.50, 0.54, 0.62),
                    lin(0.40, 0.44, 0.52),
                    lin(0.60, 0.64, 0.72),
                ],
                moss: lin(0.94, 0.96, 1.0),
                wood: lin(0.38, 0.20, 0.14),
                leaf_dark: lin(0.05, 0.17, 0.14),
                leaf_light: lin(0.10, 0.28, 0.20),
                leaf_tip: lin(0.88, 0.92, 0.98),
                flower: lin(0.85, 0.20, 0.18),
                gold: lin(1.0, 0.74, 0.32),
                ground: [lin(0.92, 0.94, 0.99), lin(0.72, 0.80, 0.92)],
                sky_zenith: lin(0.22, 0.40, 0.72),
                sky_horizon: lin(0.88, 0.91, 0.97),
                golden: true,
            },
            sun_dir: Vec3::new(0.30, -0.42, 0.86).normalize(),
            sun: Color::srgb(1.0, 0.92, 0.82),
            sun_lux: 13_000.0,
            ambient: Color::srgb(0.72, 0.82, 1.0),
            ambient_brightness: 1100.0,
            fog: Fog::Exp {
                color: Color::srgb(0.84, 0.89, 0.97),
                density: 0.006,
            },
            fog_sun: (Color::srgba(1.0, 0.92, 0.75, 0.25), 12.0),
            post: Post {
                tonemap: op::TONEMAP_ACES,
                exposure_ev: -0.45,
                bloom: 0.2,
                ..Post::default()
            },
            grade: Grade {
                lift: Vec3::new(0.0, 0.01, 0.03),
                gamma: Vec3::new(1.0, 1.0, 1.02),
                gain: Vec3::new(0.98, 1.0, 1.05),
                contrast: 1.08,
                saturation: 1.05,
                vignette: 0.35,
                ..Grade::default()
            },
            shaft: [1.0, 0.95, 0.85, 0.0],
            moss: [0.94, 0.96, 1.0, 0.95],
            detail: [0.2, 0.3, 0.3, 0.15],
            water: (Vec3::new(0.35, 0.55, 0.65), Vec3::ONE),
            sun_disc: Vec3::new(34.0, 31.0, 26.0),
            sun_disc_size: 30.0,
        },
    }
}

/// The materials of one look.
pub struct Mats {
    pub stone: MaterialId,
    pub ground: MaterialId,
    pub foliage: MaterialId,
    pub canopy: MaterialId,
    pub gold: MaterialId,
    shaft: MaterialId,
    falls: MaterialId,
    falls_back: MaterialId,
    leaves: MaterialId,
    motes: MaterialId,
    pub mist: MaterialId,
    sky: MaterialId,
    sun: MaterialId,
    water: MaterialId,
    pub relic: MaterialId,
    pub rope: MaterialId,
    pub glyph: MaterialId,
    pub glow: MaterialId,
    pub ice: MaterialId,
    pub river: MaterialId,
    pub shadow: MaterialId,
    /// Carved stone and timber that moves (the wind faces, the trolley):
    /// plain PBR over the vertex colours, so no world-space detail slides
    /// over it as it moves.
    pub carved: MaterialId,
    /// The Pot Tumble's fired clay: a soft sheen.
    pub clay: MaterialId,
    /// Baked contact shadows (their vertex alpha fades them out).
    pub contact: MaterialId,
}

fn wind(amp: f32, flutter: f32) -> [f32; 4] {
    [amp, 1.3, 0.6, flutter]
}

impl Mats {
    fn new(ctx: &mut Ctx, l: &Look) -> Mats {
        let back = match l.kind {
            LookKind::Golden => 1.2,
            LookKind::Midday => 0.8,
            _ => 0.4,
        };
        let foliage_params = |amp: f32, flutter: f32| {
            [
                wind(amp, flutter),
                [0.0; 4],
                [0.0; 4],
                [0.0; 4],
                [0.0; 4],
                [1.0, 1.0, 1.0, back],
            ]
        };
        let calm = matches!(l.kind, LookKind::Desert | LookKind::Snow);
        let fp = foliage_params(if calm { 0.06 } else { 0.16 }, 0.03);
        let cp = foliage_params(if calm { 0.1 } else { 0.30 }, 0.04);
        let foliage = ctx.shader_material(&leafy("shaders/foliage.wgsl", &fp));
        let canopy = ctx.shader_material(&leafy("shaders/foliage.wgsl", &cp));
        let stone_params = [l.moss, l.detail];
        let stone = ctx.shader_material(&ShaderMat {
            params: &stone_params,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/stone.wgsl"))
        });
        // The ground: the same shader, softer (no stone cracks far off).
        let ground_params = [
            [l.moss[0], l.moss[1], l.moss[2], l.moss[3] * 0.6],
            [0.15, 0.12, 0.2, 0.1],
        ];
        let ground = ctx.shader_material(&ShaderMat {
            params: &ground_params,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/stone.wgsl"))
        });
        let g = l.pal.gold;
        let gold = ctx.material3d(&Pbr {
            base: Color::linear_rgba(1.0, 1.0, 1.0, 1.0),
            emissive: if l.pal.golden { g * 0.25 } else { Vec3::ZERO },
            roughness: if l.pal.golden { 0.32 } else { 0.8 },
            metallic: if l.pal.golden { 0.55 } else { 0.0 },
            reflectance: 0.8,
            ..Pbr::default()
        });
        let shaft_params = [l.shaft, [9.0, 140.0, 0.0, 0.0]];
        let shaft = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            double_sided: true,
            depth_write: false,
            fog: false,
            params: &shaft_params,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/shaft.wgsl"))
        });
        let (deep, foam) = l.water;
        let falls_params = [
            [deep.x, deep.y, deep.z, 1.0],
            [foam.x, foam.y, foam.z, 1.0],
            [1.6, 1.0, 1.0, 0.95],
        ];
        let falls = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Blend,
            double_sided: true,
            params: &falls_params,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/falls.wgsl"))
        });
        let falls_back_params = [
            [deep.x, deep.y, deep.z, 1.0],
            [foam.x, foam.y, foam.z, 1.0],
            [1.4, 1.25, 1.6, 0.6],
        ];
        let falls_back = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Blend,
            double_sided: true,
            params: &falls_back_params,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/falls.wgsl"))
        });
        // Falling leaves, or snowflakes (smaller, slower, white).
        let leaves = if l.kind == LookKind::Snow {
            ctx.shader_material(&particle(
                Alpha::Opaque,
                &[
                    [12.0, 8.0, 20.0, 0.6],
                    [0.05, 0.0, 14.0, 0.0],
                    [1.0, 1.0, 1.0, 1.0],
                ],
            ))
        } else {
            ctx.shader_material(&particle(
                Alpha::Opaque,
                &[
                    [9.0, 6.0, 18.0, 1.0],
                    [0.09, 0.0, 14.0, 0.0],
                    [1.0, 1.0, 1.0, 1.0],
                ],
            ))
        };
        // Motes in the light: gold dust, blown sand, or ice sparkles.
        let s = match l.kind {
            LookKind::Desert => [1.0, 0.78, 0.5, 0.5],
            LookKind::Snow => [0.8, 0.9, 1.0, 0.45],
            _ => l.shaft,
        };
        let motes = ctx.shader_material(&particle(
            Alpha::Add,
            &[
                [
                    10.0,
                    5.0,
                    16.0,
                    if l.kind == LookKind::Desert { 3.0 } else { 1.0 },
                ],
                [0.05, 1.0, 12.0, 0.0],
                [s[0] * 3.0, s[1] * 3.0, s[2] * 3.0, 1.0],
            ],
        ));
        let mist = ctx.shader_material(&particle(
            Alpha::Blend,
            &[
                [2.5, 7.0, 4.5, 1.0],
                [2.2, 2.0, 0.0, 0.0],
                [1.0, 1.0, 1.0, 0.28],
            ],
        ));
        let sky = ctx.material3d(&Pbr {
            unlit: true,
            fog: false,
            double_sided: true,
            ..Pbr::default()
        });
        let d = l.sun_disc;
        let sun = ctx.material3d(&Pbr {
            base: Color::linear_rgba(d.x, d.y, d.z, 1.0),
            emissive: d,
            unlit: true,
            fog: false,
            ..Pbr::default()
        });
        let water = ctx.material3d(&Pbr {
            base: Color::linear_rgba(deep.x * 0.5, deep.y * 0.5, deep.z * 0.5, 1.0),
            roughness: 0.06,
            reflectance: 0.9,
            ..Pbr::default()
        });
        let relic = ctx.material3d(&Pbr {
            base: Color::srgb(1.0, 0.8, 0.3),
            emissive: Vec3::new(4.0, 2.6, 0.7),
            metallic: 0.6,
            roughness: 0.25,
            ..Pbr::default()
        });
        let rope = ctx.material3d(&Pbr {
            base: Color::linear_rgba(
                l.pal.wood.x * 0.8,
                l.pal.wood.y * 0.9,
                l.pal.wood.z * 0.6,
                1.0,
            ),
            roughness: 0.9,
            ..Pbr::default()
        });
        let glyph = ctx.material3d(&Pbr {
            base: Color::srgb(1.0, 0.8, 0.4),
            emissive: Vec3::new(1.6, 0.9, 0.25),
            metallic: 0.5,
            roughness: 0.3,
            ..Pbr::default()
        });
        let glow = ctx.material3d(&Pbr {
            unlit: true,
            ..Pbr::default()
        });
        let ice = ctx.material3d(&Pbr {
            base: Color::srgb(0.75, 0.88, 1.0),
            emissive: Vec3::new(0.05, 0.1, 0.16),
            roughness: 0.12,
            reflectance: 0.9,
            ..Pbr::default()
        });
        let river = ctx.material3d(&Pbr {
            base: Color::linear_rgba(deep.x * 0.25, deep.y * 0.32, deep.z * 0.34, 1.0),
            roughness: 0.18,
            reflectance: 0.45,
            ..Pbr::default()
        });
        let shadow = ctx.material3d(&Pbr {
            base: Color::linear_rgba(0.0, 0.0, 0.0, 0.55),
            alpha: Alpha::Blend,
            unlit: true,
            ..Pbr::default()
        });
        let carved = ctx.material3d(&Pbr {
            base: Color::linear_rgba(1.0, 1.0, 1.0, 1.0),
            roughness: 0.88,
            reflectance: 0.3,
            ..Pbr::default()
        });
        let clay = ctx.material3d(&Pbr {
            base: Color::linear_rgba(1.0, 1.0, 1.0, 1.0),
            roughness: 0.55,
            reflectance: 0.45,
            ..Pbr::default()
        });
        let contact = ctx.material3d(&Pbr {
            base: Color::linear_rgba(0.0, 0.0, 0.0, 0.5),
            alpha: Alpha::Blend,
            unlit: true,
            ..Pbr::default()
        });
        Mats {
            stone,
            ground,
            foliage,
            canopy,
            gold,
            shaft,
            falls,
            falls_back,
            leaves,
            motes,
            mist,
            sky,
            sun,
            water,
            relic,
            rope,
            glyph,
            glow,
            ice,
            river,
            shadow,
            carved,
            clay,
            contact,
        }
    }
}

// ---------------------------------------------------------------- layout

/// The ground's height beside the path: the jungle floor and its hills,
/// the canyon's walls, the mountains either side of the pass; chasms under
/// the vine, the zip-line and the rope bridges; the plateau past a wall.
pub fn ground_h(c: &Course, x: f32, s: f32) -> f32 {
    let ax = x.abs();
    let mut h = match c.region {
        Region::Jungle => {
            -1.5 + (art::vnoise(x * 0.06, s * 0.06) - 0.5) * 1.6
                + smoothstep(24.0, 70.0, ax)
                    * 16.0
                    * (0.6 + 0.8 * art::vnoise(x * 0.03 + 7.0, s * 0.03))
        }
        Region::Desert => {
            let edge = ax + (art::vnoise(s * 0.05, x.signum() * 3.0) - 0.5) * 6.0;
            let wall = smoothstep(11.0, 16.0, edge)
                * (20.0 + 14.0 * art::vnoise(x * 0.04 + 3.0, s * 0.03));
            // Ledges: the wall rises in steps.
            let ledge = (wall / 5.0).floor() * 5.0;
            -0.7 + (art::vnoise(x * 0.08, s * 0.05) - 0.5) * 0.8 + ledge * 0.5 + wall * 0.5
        }
        Region::Snow => {
            -0.9 + (art::vnoise(x * 0.07, s * 0.07) - 0.5) * 1.2
                + smoothstep(14.0, 55.0, ax)
                    * 30.0
                    * (0.5 + 0.9 * art::vnoise(x * 0.025 + 11.0, s * 0.025))
        }
    };
    let width = if c.region == Region::Desert {
        (8.0, 13.0)
    } else {
        (10.0, 26.0)
    };
    for e in &c.events {
        match e.kind {
            Kind::Vine { gap: len } | Kind::Zip { len } | Kind::Bridge { len } => {
                // A gorge under the fork's way (that side of the spine only).
                let inside = smoothstep(e.s - 6.0, e.s + 1.0, s)
                    * (1.0 - smoothstep(e.s + len - 1.0, e.s + len + 6.0, s));
                let side = if e.lane == Lane::Main {
                    1.0
                } else {
                    smoothstep(0.8, 1.8, x * e.lane.side())
                };
                let chasm = (1.0 - smoothstep(width.0, width.1, ax)) * side;
                h += (-12.0 - h) * inside * chasm;
            }
            Kind::Raft { len } => {
                // The river's channel under the raft's way.
                let inside = smoothstep(e.s - 4.0, e.s + 1.0, s)
                    * (1.0 - smoothstep(e.s + len - 1.0, e.s + len + 4.0, s));
                let lx = c.lane_x(e.lane, s);
                let chan = 1.0 - smoothstep(2.2, 3.2, (x - lx).abs());
                h += (-1.8 - h).min(0.0) * inside * chan;
            }
            _ => {}
        }
    }
    h
}

/// Where the path's slabs lie across (the fork's two ways round a spine).
pub fn path_half(c: &Course, s: f32) -> f32 {
    2.8 + 2.8 * c.fork_open(s)
}

/// Which way a point across the path belongs to (None: the fork's spine).
fn lane_of(c: &Course, x: f32, s: f32) -> Option<Lane> {
    if c.fork_open(s) < 0.35 {
        Some(Lane::Main)
    } else if x.abs() < 1.45 {
        None
    } else if x < 0.0 {
        Some(Lane::Left)
    } else {
        Some(Lane::Right)
    }
}

/// Whether the path's slabs are there (not over a pit, the river, a gorge
/// or the bridge's span).
fn slab_at(c: &Course, x: f32, s: f32) -> bool {
    let Some(lane) = lane_of(c, x, s) else {
        return false;
    };
    !c.events.iter().any(|e| {
        e.lane.meets(lane)
            && match e.kind {
                Kind::Pit => (s - e.s).abs() < 1.3,
                Kind::Vine { .. } | Kind::Zip { .. } | Kind::Bridge { .. } => {
                    s > e.s + 0.4 && s < e.s + e.len() - 0.4
                }
                Kind::Raft { .. } => s > e.s - 0.6 && s < e.s + e.len() + 0.6,
                _ => false,
            }
    })
}

/// The ground's colour: the jungle's earth and moss, the canyon's red
/// strata with sand on the floor, snow with rock on the steep slopes.
fn ground_col(c: &Course, p: &Palette, x: f32, s: f32, h: f32, n: Vec3) -> Vec3 {
    let k = art::vnoise(x * 0.15 + 3.0, s * 0.15);
    match c.region {
        Region::Jungle => p.ground[0].lerp(p.ground[1], smoothstep(0.35, 0.65, k)),
        Region::Desert => {
            let band = 0.5 + 0.5 * (h * 0.7 + art::vnoise(x * 0.05, s * 0.05) * 2.5).sin();
            let rock = p.ground[0].lerp(p.ground[1], band);
            let floor = 1.0 - smoothstep(2.0, 6.0, h);
            rock.lerp(
                p.moss,
                smoothstep(0.55, 0.85, n.y) * floor * (0.7 + 0.3 * k),
            )
        }
        Region::Snow => {
            let snow = p.ground[0].lerp(p.ground[1], smoothstep(0.3, 0.7, k));
            snow.lerp(p.stone[1] * 0.7, 1.0 - smoothstep(0.5, 0.75, n.y))
        }
    }
}

#[derive(Clone, Copy)]
struct Piece {
    c: Vec3,
    h: Vec3,
    rot: Quat,
    col: Vec3,
    top: Option<Vec3>,
    gold: bool,
}

#[derive(Clone, Copy)]
struct Plant {
    pos: Vec3,
    kind: u8,
    scale: f32,
    seed: u32,
}

#[derive(Clone, Copy)]
struct TreeSpec {
    pos: Vec3,
    h: f32,
    toward: f32,
    over_path: bool,
    seed: u32,
}

/// One 10 m stretch: what's in it, and the nodes drawing it.
struct Seg {
    k: i32,
    centre: Vec3,
    pieces: Vec<Piece>,
    plants: Vec<Plant>,
    trees: Vec<TreeSpec>,
    /// Always drawn while the segment is in range: trunks, ground, gold...
    always: Vec<Node>,
    fixed_tris: usize,
    /// Level-of-detail nodes and their triangles: built later (None).
    stone: [Option<(Node, usize)>; 2],
    gold: [Option<(Node, usize)>; 2],
    /// Plants: the inner ones (near the path) in full and simpler detail,
    /// the sparse far set, the outer ones (further out, never big on
    /// screen) in the simpler detail only.
    plants_lod: [Option<(Node, usize)>; 5],
    canopy: [Option<(Node, usize)>; 2],
    /// The baked contact shadows at the foot of the stone and the trees
    /// (drawn on the tiers without a shadow map) and their triangles.
    contact: Option<(Node, usize)>,
}

/// Plants this close to the path's middle get the full detail up close.
const INNER: f32 = 12.0;
/// The plant sets.
const INNER_NEAR: usize = 0;
const INNER_MID: usize = 1;
const FAR_SET: usize = 2;
const OUTER_MID: usize = 3;
/// Grass near the path: the same at every detail, so one set.
const INNER_GRASS: usize = 4;

impl Seg {
    fn complete(&self) -> bool {
        self.stone[0].is_some()
            && self.plants_lod[INNER_NEAR].is_some()
            && self.plants_lod[INNER_MID].is_some()
            && self.plants_lod[OUTER_MID].is_some()
            && self.plants_lod[INNER_GRASS].is_some()
            && self.canopy[0].is_some()
    }
}

pub struct World {
    pub look: Look,
    pub mats: Mats,
    pub course: Course,
    segs: Vec<Seg>,
    sky: Node,
    sun: Node,
    temple_near: (Node, usize),
    temple_far: (Node, usize),
    temple_gold: Node,
    gem: MeshId,
    shaft: MeshId,
    /// Set-piece art made once (the falls, the gate) and kept.
    fixed: Vec<Node>,
    falls_built: bool,
    gate_built: bool,
    /// Golden twinkles where relics were caught: node, age, where.
    bursts: Vec<(Node, f32, Vec3)>,
    burst_mesh: MeshId,
    relic_nodes: HashMap<usize, (Node, Vec<Tf3>)>,
    /// The moving and changing things: dangers, rafts, trolleys, the chase,
    /// the seal (props.rs).
    pub props: Props,
    /// The level-of-detail distances' scale (the quality tier's).
    lod: f32,
    tier: Tier,
    /// What each node was last set to (only changes are sent).
    shown: HashMap<u32, bool>,
    outdoors: bool,
    /// The sun with its shadow map, and the one without (apply_sun).
    suns: [Node; 2],
    /// The seal's clear air now (0..1: seal_air).
    clear: f32,
    /// Split in two (two cameras): nearer detail and draw distances.
    split: bool,
    /// Triangles drawn this frame (estimate: visible level-of-detail art).
    pub tris: usize,
}

fn seg_rand(k: i32, salt: u32) -> Rand {
    Rand((k as u32).wrapping_mul(2_654_435_761) ^ salt.wrapping_mul(40_503) ^ 0x9E37)
}

impl World {
    pub fn new(ctx: &mut Ctx, kind: LookKind, course: Course, tier: Tier) -> World {
        let l = look(kind);
        let mats = Mats::new(ctx, &l);
        let sky = {
            let m = ctx.mesh3d(&art::sky(&l.pal).m);
            ctx.spawn3d_with(
                Some(m),
                Some(mats.sky),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            )
        };
        let sun_mesh = ctx.mesh3d(&Mesh3::sphere(1.0, 16, 8));
        let sun = ctx.spawn3d_with(
            Some(sun_mesh),
            Some(mats.sun),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        // Two suns: one with a shadow map (the desktop's tiers), one
        // without (the phone's); the tier shows one (apply_sun).
        let sun_shadowed = ctx.light3d(
            &Light {
                shadow_distance: 48.0,
                ..Light::sun(l.sun, l.sun_lux, 1)
            },
            None,
            Tf3::looking_dir(l.sun_dir),
        );
        let sun_flat = ctx.light3d(
            &Light::sun(l.sun, l.sun_lux, 0),
            None,
            Tf3::looking_dir(l.sun_dir),
        );
        let mut fixed = vec![sky, sun];
        // Leaves (the jungle), snowflakes (the snow); none in the desert.
        if l.kind != LookKind::Desert {
            let cols = match l.kind {
                LookKind::Snow => vec![Vec3::ONE, Vec3::new(0.9, 0.95, 1.0)],
                _ => vec![
                    l.pal.leaf_tip,
                    l.pal.leaf_light,
                    if l.pal.golden {
                        l.pal.gold
                    } else {
                        l.pal.flower * 0.8
                    },
                ],
            };
            let n = if l.kind == LookKind::Snow { 220 } else { 90 };
            let leaves_mesh = ctx.mesh3d(&art::particles(n, 1.0, &cols).m);
            fixed.push(ctx.spawn3d_with(
                Some(leaves_mesh),
                Some(mats.leaves),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            ));
        }
        let motes_mesh = ctx.mesh3d(&art::particles(160, 1.0, &[Vec3::ONE]).m);
        fixed.push(ctx.spawn3d_with(
            Some(motes_mesh),
            Some(mats.motes),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        ));

        // The temple, near and far, past the door.
        let base = Vec3::new(0.0, 0.0, -course.temple_at);
        let (mut near, mut gold) = (Mb::new(), Mb::new());
        near.seg = 5.0;
        art::temple(&mut near, &mut gold, &l.pal, false);
        let (mut far, mut _g) = (Mb::new(), Mb::new());
        art::temple(&mut far, &mut _g, &l.pal, true);
        let (nt, ft) = (near.tris(), far.tris());
        let near_m = ctx.mesh3d(&near.m);
        let far_m = ctx.mesh3d(&far.m);
        let gold_m = ctx.mesh3d(&gold.m);
        let temple_near = (
            ctx.spawn3d_with(
                Some(near_m),
                Some(mats.stone),
                None,
                Tf3::at_v(base),
                SOLID,
                1,
            ),
            nt,
        );
        let temple_gold = ctx.spawn3d_with(
            Some(gold_m),
            Some(mats.gold),
            None,
            Tf3::at_v(base),
            SOLID,
            1,
        );
        let temple_far = (
            ctx.spawn3d_with(
                Some(far_m),
                Some(mats.stone),
                None,
                Tf3::at_v(base),
                SOLID & !op::NODEF_CAST_SHADOW,
                1,
            ),
            ft,
        );
        fixed.extend([temple_near.0, temple_far.0, temple_gold]);

        let gem = ctx.mesh3d(&art::gem().m);
        let shaft = ctx.mesh3d(&art::shaft_cone().m);
        let burst_mesh = ctx.mesh3d(&art::gem().m);
        let props = Props::new(ctx, &course, &l.pal, &mats, burst_mesh);
        let mut w = World {
            look: l,
            mats,
            course,
            segs: Vec::new(),
            sky,
            sun,
            temple_near,
            temple_far,
            temple_gold,
            gem,
            shaft,
            fixed,
            falls_built: false,
            gate_built: false,
            bursts: Vec::new(),
            burst_mesh,
            relic_nodes: HashMap::new(),
            props,
            lod: tier.lod,
            tier,
            shown: HashMap::new(),
            outdoors: true,
            suns: [sun_shadowed, sun_flat],
            clear: 0.0,
            split: false,
            tris: 0,
        };
        w.apply_look(ctx);
        w.apply_sun(ctx);
        w.props.set_blobs(!tier.shadows);
        w
    }

    /// The scene-wide settings of the look (after building, a switch, or
    /// coming back out of the temple).
    pub fn apply_look(&mut self, ctx: &mut Ctx) {
        let l = &self.look;
        ctx.scene3d(&Scene3d {
            msaa: self.tier.msaa,
            render_scale: self.tier.render_scale,
            sharpen: 0.4,
            clear: Color::linear_rgba(
                l.pal.sky_horizon.x,
                l.pal.sky_horizon.y,
                l.pal.sky_horizon.z,
                1.0,
            ),
        });
        ctx.ambient3d(l.ambient, l.ambient_brightness);
        ctx.fog3d(&l.fog, Some(l.fog_sun));
        ctx.post3d(&l.post);
        ctx.grade3d(&l.grade);
        ctx.player_card_light(&CardLight::default());
        self.clear = 0.0;
    }

    /// The air at the seal, `k` 0 (the look's own) to 1 (clear): facing
    /// the gate the camera looks up towards the low sun, and the sun's
    /// glow in the fog and the bloom washed the carvings and the door out.
    /// Clear, the sun's inscatter, the fog and the bloom step back.
    pub fn seal_air(&mut self, ctx: &mut Ctx, k: f32) {
        if !self.outdoors || (k - self.clear).abs() < 0.02 && !(k == 0.0 && self.clear != 0.0) {
            return;
        }
        self.clear = k;
        let l = &self.look;
        let fog = match l.fog {
            Fog::Exp { color, density } => Fog::Exp {
                color,
                density: density * (1.0 - 0.8 * k),
            },
            f => f,
        };
        let (c, pw) = l.fog_sun;
        let a = c.to_linear_array();
        ctx.fog3d(
            &fog,
            Some((
                Color::linear_rgba(a[0], a[1], a[2], a[3] * (1.0 - 0.9 * k)),
                pw,
            )),
        );
        ctx.post3d(&Post {
            bloom: l.post.bloom * (1.0 - 0.6 * k),
            exposure_ev: l.post.exposure_ev + 0.35 * k,
            ..l.post
        });
    }

    /// Split in two (two cameras) or one picture: the detail distances.
    pub fn set_split(&mut self, on: bool) {
        self.split = on;
        self.props.set_sight(if on { SPLIT_DRAW } else { DRAW });
    }

    /// A new quality tier: its detail distances (and its render settings
    /// while outdoors).
    pub fn set_tier(&mut self, ctx: &mut Ctx, tier: Tier) {
        self.tier = tier;
        self.lod = tier.lod;
        if self.outdoors {
            self.apply_look(ctx);
        }
        self.apply_sun(ctx);
        self.props.set_blobs(!tier.shadows);
    }

    /// The tier's sun: with its shadow map, or without (the phone's
    /// tiers: the baked contact shadows show instead). None inside.
    fn apply_sun(&mut self, ctx: &mut Ctx) {
        let (shadowed, out) = (self.tier.shadows, self.outdoors);
        let [a, b] = self.suns;
        self.vis(ctx, a, out && shadowed);
        self.vis(ctx, b, out && !shadowed);
    }

    /// Ropes, rafts and carts enough for everyone.
    pub fn set_runners(&mut self, ctx: &mut Ctx, n: usize) {
        self.props.set_players(ctx, n);
    }

    /// Segments the whole course needs.
    fn seg_count(&self) -> i32 {
        ((self.course.temple_at + 40.0) / SEG).ceil() as i32
    }

    /// Builds what's missing, at most `budget` pieces of work this frame:
    /// the title screen calls this so play never builds. True when all is
    /// built.
    pub fn prebuild(&mut self, ctx: &mut Ctx, run: &Trail, budget: usize) -> bool {
        let mut work = 0;
        for k in 0..self.seg_count() {
            if work >= budget {
                return false;
            }
            if !self.segs.iter().any(|s| s.k == k) {
                let seg = self.build_seg(ctx, k, run);
                self.segs.push(seg);
                work += 1;
            }
        }
        for i in 0..self.segs.len() {
            if self.segs[i].complete() {
                continue;
            }
            if work >= budget {
                return false;
            }
            self.build_near(ctx, i);
            work += 2;
        }
        true
    }

    /// Everything for a segment that's near (dressed stone, detailed
    /// plants, full crowns).
    fn build_near(&mut self, ctx: &mut Ctx, i: usize) {
        if self.segs[i].stone[0].is_none() {
            self.build_stone_near(ctx, i);
        }
        for set in [INNER_NEAR, INNER_MID, OUTER_MID, INNER_GRASS] {
            if self.segs[i].plants_lod[set].is_none() {
                self.build_plants(ctx, i, set);
            }
        }
        if self.segs[i].canopy[0].is_none() {
            self.build_canopy_near(ctx, i);
        }
    }

    fn vis(&mut self, ctx: &mut Ctx, n: Node, on: bool) {
        if self.shown.get(&n.0) != Some(&on) {
            self.shown.insert(n.0, on);
            ctx.set_visible(n, on);
        }
    }

    /// Out on the run (true), or inside the temple: everything out here
    /// hidden, the sun off.
    pub fn set_outdoors(&mut self, ctx: &mut Ctx, on: bool) {
        if self.outdoors == on {
            return;
        }
        self.outdoors = on;
        let mut all: Vec<Node> = self.fixed.clone();
        self.props.set_shown(ctx, on);
        for s in &self.segs {
            all.extend(s.always.iter().copied());
            for slot in s
                .stone
                .iter()
                .chain(&s.gold)
                .chain(&s.plants_lod)
                .chain(&s.canopy)
                .flatten()
            {
                all.push(slot.0);
            }
        }
        for n in all {
            if on {
                // Back out: sent afresh by the next update.
                self.shown.remove(&n.0);
            }
            ctx.set_visible(n, false);
        }
        if on {
            for n in self.fixed.clone() {
                self.vis(ctx, n, true);
            }
            self.apply_look(ctx);
        }
        self.apply_sun(ctx);
    }

    // ---- per frame ----------------------------------------------------

    /// Picks levels of detail (for every camera: two while split) and
    /// moves the set pieces.
    pub fn update(&mut self, ctx: &mut Ctx, run: &Trail, cams: &[Camera3]) {
        if !self.outdoors || cams.is_empty() {
            return;
        }
        let cam = cams[0];
        // Anything not yet built near a camera (a start option skipped the
        // title's prebuild): two a frame.
        let mut built = 0;
        for c in cams {
            let cam_s = -c.pos.z;
            let k0 = (cam_s / SEG).floor() as i32 - 2;
            for k in k0.max(0)..((cam_s + 120.0) / SEG) as i32 {
                if built >= 2 || k >= self.seg_count() {
                    break;
                }
                if !self.segs.iter().any(|s| s.k == k) {
                    let seg = self.build_seg(ctx, k, run);
                    self.segs.push(seg);
                    built += 1;
                }
            }
        }
        // Levels of detail: the nearest camera decides; every camera that
        // sees a segment draws it (the cost counts once per camera).
        self.tris = 0;
        for i in 0..self.segs.len() {
            let centre = self.segs[i].centre;
            let d = cams
                .iter()
                .map(|c| (centre - c.pos).length())
                .fold(f32::MAX, f32::min);
            let seen = cams
                .iter()
                .filter(|c| (centre - c.pos).dot(c.rot * Vec3::NEG_Z) >= -SEG)
                .count();
            self.lod(ctx, i, d, seen);
        }
        // The temple: near, far.
        let temple_d = cams
            .iter()
            .map(|c| (self.course.temple_at + c.pos.z).abs())
            .fold(f32::MAX, f32::min);
        let near = temple_d < TEMPLE_NEAR * self.lod.max(0.8);
        let (tn, tf, tg) = (self.temple_near.0, self.temple_far.0, self.temple_gold);
        self.vis(ctx, tn, near);
        self.vis(ctx, tg, near || temple_d < 200.0);
        self.vis(ctx, tf, !near);
        self.tris += cams.len()
            * if near {
                self.temple_near.1
            } else {
                self.temple_far.1
            };

        // The sky and sun follow the (first) camera; the sky is big enough
        // for both.
        ctx.set_transform3d(self.sky, Tf3::at_v(cam.pos));
        ctx.set_transform3d(
            self.sun,
            Tf3::at_v(cam.pos - self.look.sun_dir * 800.0).scaled(self.look.sun_disc_size),
        );
        // The wind's wake: where the players are.
        let mut p = [[0.0f32; 4]; 4];
        let mut i = 0;
        for party in &run.parties {
            for w in &party.walkers {
                if i < 4 {
                    let f = run.feet(party, w);
                    p[i] = [f[0], f[1], f[2], 2.2];
                    i += 1;
                }
            }
        }
        ctx.set_params(self.mats.foliage, 1, &p);
        ctx.set_params(self.mats.canopy, 1, &p);

        self.props.update(ctx, run);
        self.tris += self.props.tris * cams.len();
        let dt = ctx.dt();
        self.bursts.retain_mut(|(n, age, at)| {
            *age += dt;
            match art::twinkle(*at, *age) {
                Some(tf) => {
                    ctx.set_transform3d(*n, tf);
                    true
                }
                None => {
                    ctx.despawn(*n);
                    false
                }
            }
        });
    }

    fn lod(&mut self, ctx: &mut Ctx, i: usize, d: f32, seen: usize) {
        let k = self.lod * if self.split { SPLIT_LOD } else { 1.0 };
        let (near_d, mid_d, stone_d, canopy_d) =
            (NEAR * k, MID * k, STONE_NEAR * k, CANOPY_NEAR * k);
        let drawn = d < if self.split { SPLIT_DRAW } else { DRAW };
        // (Built late only when the title's prebuild was skipped.)
        if drawn && d < stone_d + 15.0 && !self.segs[i].complete() {
            self.build_near(ctx, i);
        }
        let seg = &self.segs[i];
        let mut sets: Vec<(Node, bool, usize)> = Vec::new();
        let mut put = |slot: &Option<(Node, usize)>, on: bool| {
            if let Some((n, t)) = slot {
                sets.push((*n, on && drawn, *t));
            }
        };
        let stone_near = d < stone_d && seg.stone[0].is_some();
        put(&seg.stone[0], stone_near);
        put(&seg.stone[1], !stone_near);
        put(&seg.gold[0], d < stone_d);
        put(&seg.gold[1], d >= stone_d);
        let band = if d < near_d && seg.plants_lod[INNER_NEAR].is_some() {
            INNER_NEAR
        } else if d < mid_d
            && seg.plants_lod[INNER_MID].is_some()
            && seg.plants_lod[OUTER_MID].is_some()
        {
            INNER_MID
        } else {
            FAR_SET
        };
        put(&seg.plants_lod[INNER_NEAR], band == INNER_NEAR);
        put(&seg.plants_lod[INNER_MID], band == INNER_MID);
        put(&seg.plants_lod[FAR_SET], band == FAR_SET);
        put(&seg.plants_lod[OUTER_MID], band != FAR_SET);
        put(&seg.plants_lod[INNER_GRASS], band != FAR_SET);
        let canopy_near = d < canopy_d && seg.canopy[0].is_some();
        put(&seg.canopy[0], canopy_near);
        put(&seg.canopy[1], !canopy_near);
        let always = seg.always.clone();
        let mut tris = if drawn { seg.fixed_tris } else { 0 };
        if let Some((n, t)) = seg.contact {
            let on = drawn && !self.tier.shadows;
            self.vis(ctx, n, on);
            if on {
                tris += t;
            }
        }
        for (n, on, t) in sets {
            self.vis(ctx, n, on);
            if on {
                tris += t;
            }
        }
        for n in always {
            self.vis(ctx, n, drawn);
        }
        self.tris += tris * seen;
    }

    // ---- building ---------------------------------------------------

    fn put(
        &mut self,
        ctx: &mut Ctx,
        m: Mb,
        mat: MaterialId,
        flags: u8,
        visible: bool,
    ) -> Option<(Node, usize)> {
        if m.m.idx.is_empty() {
            return None;
        }
        let tris = m.tris();
        let id = ctx.mesh3d(&m.m);
        let node = ctx.spawn3d_with(
            Some(id),
            Some(mat),
            None,
            Tf3::IDENTITY,
            if visible {
                flags
            } else {
                flags & !op::NODEF_VISIBLE
            },
            1,
        );
        self.shown.insert(node.0, visible);
        Some((node, tris))
    }

    /// A level-of-detail set: its node, or an empty node when there's
    /// nothing in it (it still counts as built).
    fn put_lod(&mut self, ctx: &mut Ctx, m: Mb, mat: MaterialId, flags: u8) -> (Node, usize) {
        match self.put(ctx, m, mat, flags, false) {
            Some(made) => made,
            None => {
                let n = ctx.spawn3d_with(None, None, None, Tf3::IDENTITY, 0, 1);
                self.shown.insert(n.0, false);
                (n, 0)
            }
        }
    }

    /// Lays out a segment and builds its far art.
    fn build_seg(&mut self, ctx: &mut Ctx, k: i32, run: &Trail) -> Seg {
        let course = self.course.clone();
        let c = &course;
        let region = c.region;
        let p = self.look.pal;
        let s0 = k as f32 * SEG;
        let s1 = s0 + SEG;
        let mut r = seg_rand(k, 1 + region.index() as u32 * 1000);
        let mut pieces = Vec::new();
        let mut wood = Mb::new();
        let mut moss = Mb::new();
        let mut ice = Mb::new();
        let past_door = s0 > c.door_at + 2.0;

        // The path: rows of slabs (wider where it forks round the spine).
        let slab = 1.4;
        let mut s = s0 + slab * 0.5;
        while s < s1 {
            let half = path_half(c, s);
            for i in 0..8 {
                let x = -4.9 + i as f32 * slab;
                if x.abs() > half - 0.65 || !slab_at(c, x, s) {
                    continue;
                }
                let y0 = path_y(c, lane_of(c, x, s).unwrap_or(Lane::Main), s);
                let hj = r.r(-0.04, 0.03);
                let rot = euler(r.r(-0.02, 0.02), r.r(-0.04, 0.04), r.r(-0.02, 0.02));
                let col = p.stone[(r.f() * 3.0) as usize % 3];
                let mossy = col.lerp(
                    p.moss,
                    smoothstep(0.55, 0.9, art::vnoise(x * 0.4, s * 0.4) * r.r(0.6, 1.2)) * 0.8,
                );
                pieces.push(pc(
                    Vec3::new(x, y0 - 0.25 + hj, -s),
                    Vec3::new(slab * 0.48, 0.25, slab * 0.48),
                    rot,
                    col * 0.9,
                    Some(mossy),
                    false,
                ));
            }
            s += slab;
        }
        // Side walls and supports every 2 m, outside the path's edges; the
        // fork's spine of rock between its two ways.
        let mut s = s0 + 1.0;
        while s < s1 {
            let half = path_half(c, s);
            for side in [-1.0f32, 1.0] {
                let x = side * (half + 0.35);
                if !slab_at(c, x - side * 0.8, s) {
                    continue;
                }
                let h = r.r(0.35, 0.6);
                let col = p.stone[1] * r.r(0.85, 1.05);
                pieces.push(pc(
                    Vec3::new(x, h * 0.5 - 0.1, -s),
                    Vec3::new(0.35, h * 0.5 + 0.1, 0.98),
                    Quat::from_rotation_y(r.r(-0.03, 0.03)),
                    col,
                    Some(col.lerp(p.moss, r.r(0.2, 0.8))),
                    false,
                ));
                let foot = ground_h(c, x, s).min(-0.5);
                let depth = -foot * 0.5 + 0.2;
                pieces.push(pc(
                    Vec3::new(x * 1.01, -depth - 0.2, -s),
                    Vec3::new(0.45, depth, 1.0),
                    Quat::IDENTITY,
                    p.stone[1] * 0.75,
                    None,
                    false,
                ));
                if p.golden && region == Region::Jungle {
                    pieces.push(pc(
                        Vec3::new(x - side * 0.33, 0.02, -s),
                        Vec3::new(0.05, 0.05, 1.0),
                        Quat::IDENTITY,
                        p.gold,
                        None,
                        true,
                    ));
                }
            }
            if c.fork_open(s) > 0.55 {
                // The spine: piled rock, taller in the middle of the fork.
                let tall = 1.2 + 2.2 * c.fork_open(s) * r.r(0.6, 1.2);
                let col = p.stone[0] * r.r(0.7, 0.95);
                pieces.push(pc(
                    Vec3::new(r.r(-0.15, 0.15), tall * 0.5 - 1.0, -s),
                    Vec3::new(r.r(0.95, 1.25), tall * 0.5 + 1.0, 1.05),
                    euler(0.0, r.r(-0.2, 0.2), r.r(-0.06, 0.06)),
                    col,
                    Some(p.moss),
                    false,
                ));
                if region == Region::Jungle && r.f() < 0.7 {
                    moss.leaf(
                        Vec3::new(r.r(-0.6, 0.6), tall - 0.9, -s),
                        Vec3::new(r.r(-1.0, 1.0), 0.0, 0.01),
                        r.r(1.0, 2.0),
                        0.08,
                        0.4,
                        -0.6,
                        4,
                        p.leaf_dark,
                        p.leaf_light,
                        0.1,
                        1.0,
                        0.0,
                        true,
                    );
                }
            }
            s += 2.0;
        }
        let centre_s = s0 + SEG * 0.5;
        let y_mid = 0.0;
        let near_set_piece = c.events.iter().any(|e| {
            !e.is_hazard()
                && !matches!(
                    e.kind,
                    Kind::Relics { .. } | Kind::Secret { .. } | Kind::Switch { .. }
                )
                && centre_s > e.s - 20.0
                && centre_s < e.s + e.len() + 12.0
        });
        let path_here = slab_at(c, -2.1, centre_s)
            && slab_at(c, 2.1, centre_s)
            && c.fork_open(centre_s) == 0.0
            && !past_door;
        // Pillars, some broken (obelisks in the canyon, prayer posts with
        // gold caps in the snow).
        if path_here {
            for side in [-1.0f32, 1.0] {
                let h = if r.f() < 0.5 {
                    r.r(1.4, 2.8)
                } else {
                    r.r(3.5, 5.5)
                };
                let px = side * 4.45;
                let col = p.stone[2] * r.r(0.8, 1.0);
                let (w, top_w) = if region == Region::Desert {
                    (0.5, 0.0)
                } else {
                    (0.55, 0.7)
                };
                pieces.push(pc(
                    Vec3::new(px, y_mid + h * 0.5, -(s0 + 4.0)),
                    Vec3::new(w, h * 0.5, w),
                    Quat::from_rotation_y(r.r(-0.05, 0.05)),
                    col,
                    Some(p.moss),
                    false,
                ));
                if region == Region::Desert {
                    // An obelisk's gold point.
                    pieces.push(pc(
                        Vec3::new(px, y_mid + h + 0.25, -(s0 + 4.0)),
                        Vec3::new(0.32, 0.25, 0.32),
                        Quat::from_rotation_y(PI / 4.0),
                        p.gold,
                        None,
                        true,
                    ));
                } else {
                    pieces.push(pc(
                        Vec3::new(px, y_mid + h + 0.15, -(s0 + 4.0)),
                        Vec3::new(top_w, 0.15, top_w),
                        Quat::IDENTITY,
                        if p.golden { p.gold } else { col * 0.95 },
                        Some(p.moss),
                        p.golden,
                    ));
                }
            }
        }
        // A gateway every 60 m, framing the run.
        if k % 6 == 3 && path_here && !near_set_piece {
            let z = -centre_s;
            for side in [-1.0f32, 1.0] {
                pieces.push(pc(
                    Vec3::new(side * 4.9, y_mid + 3.5, z),
                    Vec3::new(0.8, 3.7, 0.8),
                    Quat::IDENTITY,
                    p.stone[0],
                    Some(p.moss),
                    false,
                ));
            }
            pieces.push(pc(
                Vec3::new(0.0, y_mid + 7.6, z),
                Vec3::new(5.9, 0.55, 0.9),
                Quat::IDENTITY,
                p.stone[0],
                Some(p.moss),
                false,
            ));
            if region == Region::Snow {
                // A monastery gate's gold roof.
                pieces.push(pc(
                    Vec3::new(0.0, y_mid + 8.4, z),
                    Vec3::new(6.6, 0.25, 1.4),
                    Quat::IDENTITY,
                    p.gold,
                    None,
                    true,
                ));
            }
            pieces.push(pc(
                Vec3::new(0.0, y_mid + 7.6, z + 0.95),
                Vec3::new(0.9, 0.45, 0.06),
                Quat::IDENTITY,
                if p.golden { p.gold } else { p.stone[2] },
                None,
                p.golden,
            ));
            if region == Region::Jungle {
                for i in 0..9 {
                    let x = -5.0 + i as f32 * 1.25 + r.r(-0.3, 0.3);
                    moss.leaf(
                        Vec3::new(x, y_mid + 7.1, z + 0.9),
                        Vec3::Z * 0.01,
                        r.r(1.0, 3.2),
                        0.05,
                        -1.0,
                        0.0,
                        4,
                        p.leaf_dark,
                        p.leaf_light,
                        0.1,
                        1.2,
                        0.0,
                        true,
                    );
                }
            }
        }
        // A stone head beside the path every 20 m.
        if k % 2 == 0 && !near_set_piece && !past_door {
            let side = if k % 4 == 0 { -1.0 } else { 1.0 };
            let at = Vec3::new(side * 7.5, ground_h(c, side * 7.5, centre_s), -centre_s);
            let rot = Quat::from_rotation_y(-side * 0.4);
            let face = rot * Vec3::Z;
            let right = rot * Vec3::X;
            pieces.push(pc(
                at + Vec3::Y * 1.6,
                Vec3::new(1.3, 1.6, 1.1),
                rot,
                p.stone[0],
                Some(p.moss),
                false,
            ));
            pieces.push(pc(
                at + Vec3::Y * 3.4,
                Vec3::new(1.5, 0.3, 1.2),
                rot,
                if p.golden { p.gold } else { p.stone[2] },
                Some(p.moss),
                p.golden,
            ));
            for s in [-1.0f32, 1.0] {
                pieces.push(pc(
                    at + Vec3::Y * 2.3 + face * 1.05 + right * s * 0.5,
                    Vec3::new(0.3, 0.16, 0.12),
                    rot,
                    p.stone[0] * 0.25,
                    None,
                    false,
                ));
            }
            pieces.push(pc(
                at + Vec3::Y * 1.75 + face * 1.15,
                Vec3::new(0.18, 0.4, 0.16),
                rot,
                p.stone[2],
                None,
                false,
            ));
            pieces.push(pc(
                at + Vec3::Y * 1.05 + face * 1.08,
                Vec3::new(0.6, 0.1, 0.1),
                rot,
                p.stone[0] * 0.3,
                None,
                false,
            ));
        }
        // Dangers and set pieces: their still parts (props.rs moves the
        // rest).
        let events: Vec<(usize, Event)> = c
            .events
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, e)| e.s >= s0 && e.s < s1)
            .collect();
        for &(_, e) in &events {
            let lx = c.lane_x(e.lane, e.s);
            let half_w = if e.lane == Lane::Main { 2.9 } else { 1.5 };
            match e.kind {
                Kind::Pit => {
                    let mut m = Mb::new();
                    let (rim, deep) = match region {
                        Region::Snow => (Vec3::new(0.45, 0.65, 0.9), Vec3::new(0.01, 0.03, 0.09)),
                        Region::Jungle => (p.stone[1] * 0.5, Vec3::new(0.02, 0.03, 0.02)),
                        Region::Desert => (p.stone[1] * 0.45, Vec3::splat(0.02)),
                    };
                    art::pit(&mut m, -e.s, 2.6, half_w, 3.5, rim, deep);
                    shift(&mut m, Vec3::X * lx);
                    if region == Region::Snow {
                        ice.m.extend(&m.m, &Tf3::IDENTITY)
                    } else {
                        wood.m.extend(&m.m, &Tf3::IDENTITY)
                    }
                }
                // (The wind faces are props: their cheeks puff, they blow.)
                Kind::Swing => {
                    // The timber frame (the log swings: props.rs).
                    for side in [-1.0f32, 1.0] {
                        wood.tube(
                            Vec3::new(lx + side * (half_w + 0.9), -0.5, -e.s),
                            Vec3::new(lx + side * (half_w + 0.8), 4.4, -e.s),
                            0.2,
                            0.17,
                            6,
                            p.wood * 0.8,
                            p.wood,
                            0.0,
                            0.0,
                        );
                    }
                    wood.tube(
                        Vec3::new(lx - half_w - 1.2, 4.3, -e.s),
                        Vec3::new(lx + half_w + 1.2, 4.3, -e.s),
                        0.2,
                        0.2,
                        6,
                        p.wood,
                        p.wood * 0.9,
                        0.0,
                        0.0,
                    );
                }
                Kind::Vine { gap } => {
                    // A great branch over the gorge; the vines hang from it.
                    let mid = -(e.s + gap * 0.5);
                    wood.tube(
                        Vec3::new(lx + 12.0, 2.0, mid + 3.0),
                        Vec3::new(lx + 3.0, 12.5, mid),
                        1.1,
                        0.7,
                        8,
                        p.wood * 0.8,
                        p.wood,
                        0.0,
                        0.0,
                    );
                    wood.tube(
                        Vec3::new(lx + 3.0, 12.5, mid),
                        Vec3::new(lx - 6.0, 11.5, mid - 2.0),
                        0.7,
                        0.35,
                        8,
                        p.wood,
                        p.wood,
                        0.0,
                        0.0,
                    );
                    for i in 0..8 {
                        let x = lx - 3.0 + i as f32 * 0.9;
                        moss.leaf(
                            Vec3::new(x, 12.1, mid + r.r(-0.6, 0.6)),
                            Vec3::Z * 0.01,
                            r.r(3.0, 7.0),
                            0.06,
                            -1.0,
                            0.0,
                            6,
                            p.leaf_dark,
                            p.leaf_light,
                            0.2,
                            1.4,
                            0.0,
                            true,
                        );
                    }
                }
                Kind::Zip { len } => {
                    // Posts at both ends and the cable between.
                    let (a, b) = (Vec3::new(lx, 4.2, -e.s), Vec3::new(lx, 2.6, -(e.s + len)));
                    for (q, h) in [(a, 5.0), (b, 3.4)] {
                        for sx in [-1.2f32, 1.2] {
                            wood.tube(
                                q - Vec3::new(-sx, h, 0.0),
                                q + Vec3::new(sx, 0.6, 0.0),
                                0.25,
                                0.2,
                                6,
                                p.wood,
                                p.wood,
                                0.0,
                                0.0,
                            );
                        }
                        wood.tube(
                            q + Vec3::new(-1.3, 0.4, 0.0),
                            q + Vec3::new(1.3, 0.4, 0.0),
                            0.2,
                            0.2,
                            6,
                            p.wood,
                            p.wood,
                            0.0,
                            0.0,
                        );
                    }
                    wood.tube(
                        a + Vec3::Y * 0.3,
                        b + Vec3::Y * 0.3,
                        0.045,
                        0.045,
                        6,
                        Vec3::splat(0.25),
                        Vec3::splat(0.25),
                        0.0,
                        0.0,
                    );
                }
                Kind::Climb { height } => {
                    // A carved wall across the way with handholds.
                    let z = -(e.s + 1.2);
                    pieces.push(pc(
                        Vec3::new(lx, (height - 2.0) * 0.5, z),
                        Vec3::new(half_w + 0.6, (height + 2.0) * 0.5, 0.6),
                        Quat::IDENTITY,
                        p.stone[1],
                        Some(p.moss),
                        false,
                    ));
                    for row in 0..5 {
                        for col in 0..3 {
                            let x =
                                lx - 1.1 + col as f32 * 1.1 + if row % 2 == 0 { 0.0 } else { 0.55 };
                            pieces.push(pc(
                                Vec3::new(x, 0.6 + row as f32 * (height / 5.2), z + 0.62),
                                Vec3::new(0.2, 0.12, 0.14),
                                Quat::IDENTITY,
                                p.stone[2],
                                Some(p.moss),
                                false,
                            ));
                        }
                    }
                }
                Kind::Bridge { len } => {
                    for ps in [e.s, e.s + len] {
                        for sx in [-1.0f32, 1.0] {
                            wood.tube(
                                Vec3::new(lx + sx * 1.75, -1.0, -ps),
                                Vec3::new(lx + sx * 1.75, 1.6, -ps),
                                0.16,
                                0.13,
                                6,
                                p.wood * 0.8,
                                p.wood,
                                0.0,
                                0.0,
                            );
                        }
                    }
                }
                Kind::Seal(_) if !self.gate_built => {
                    self.gate_built = true;
                    let gate = pieces_gate(&p, 0.0);
                    self.build_gate(ctx, gate, e.s);
                }
                Kind::Secret { side } => {
                    // A plinth beside the cracked wall (the wall: props.rs).
                    let x = side * (path_half(c, e.s) + 1.6);
                    pieces.push(pc(
                        Vec3::new(x, 1.6, -e.s),
                        Vec3::new(0.5, 1.8, 2.2),
                        Quat::IDENTITY,
                        p.stone[0] * 0.9,
                        Some(p.moss),
                        false,
                    ));
                }
                _ => {}
            }
        }
        // The rope bridge's rails (its planks: props.rs, they fall).
        for e in c
            .events
            .iter()
            .filter(|e| matches!(e.kind, Kind::Bridge { .. }))
        {
            let (b0, b1) = (e.s.max(s0), (e.s + e.len()).min(s1));
            let lx = c.lane_x(e.lane, e.s + 1.0);
            let mut s = b0;
            while s < b1 - 0.01 {
                let s2 = (s + 1.0).min(b1);
                for sx in [-1.6f32, 1.6] {
                    let (ya, yb) = (path_y(c, e.lane, s) + 1.05, path_y(c, e.lane, s2) + 1.05);
                    wood.tube(
                        Vec3::new(lx + sx, ya, -s),
                        Vec3::new(lx + sx, yb, -s2),
                        0.04,
                        0.04,
                        4,
                        p.wood * 0.7,
                        p.wood * 0.7,
                        0.0,
                        0.0,
                    );
                    if (s - e.s) % 2.0 < 1.0 {
                        wood.tube(
                            Vec3::new(lx + sx, ya, -s),
                            Vec3::new(lx + sx * 0.95, path_y(c, e.lane, s) - 0.05, -s),
                            0.02,
                            0.02,
                            3,
                            p.wood * 0.7,
                            p.wood * 0.7,
                            0.0,
                            0.0,
                        );
                    }
                }
                s = s2;
            }
        }
        // The cart's rails, and both tracks at a switch.
        for e in c
            .events
            .iter()
            .filter(|e| matches!(e.kind, Kind::Trolley { .. }))
        {
            let (b0, b1) = (e.s.max(s0), (e.s + e.len() + 4.0).min(s1));
            let mut s = b0;
            while s < b1 - 0.01 {
                let s2 = (s + 0.8).min(b1);
                let tracks: Vec<(f32, f32)> = match (c.switch_at(s), c.switch_at(s2)) {
                    (Some((_, oa)), Some((_, ob))) if oa + ob > 0.0 => vec![(-oa, -ob), (oa, ob)],
                    _ => vec![(0.0, 0.0)],
                };
                for (ta, tb) in tracks {
                    for rx in [-0.55f32, 0.55] {
                        let (xa, xb) = (
                            ta * crate::course::TRACK_X + rx,
                            tb * crate::course::TRACK_X + rx,
                        );
                        wood.tube(
                            Vec3::new(xa, 0.12, -s),
                            Vec3::new(xb, 0.12, -s2),
                            0.05,
                            0.05,
                            4,
                            Vec3::splat(0.35),
                            Vec3::splat(0.4),
                            0.0,
                            0.0,
                        );
                    }
                    let xm = (ta + tb) * 0.5 * crate::course::TRACK_X;
                    pieces.push(pc(
                        Vec3::new(xm, 0.05, -(s + s2) * 0.5),
                        Vec3::new(0.85, 0.05, 0.12),
                        Quat::IDENTITY,
                        p.wood * 0.7,
                        None,
                        false,
                    ));
                }
                s = s2;
            }
        }
        // The waterfall stands in the jungle's gorge, its cliff behind it.
        if let Some(fa) = c.falls_at {
            if (fa - 20.0..fa).contains(&s0) {
                self.build_falls(ctx, &mut pieces, &p, fa);
            }
        }
        // The ground (the chasms, the canyon, the mountains).
        let mut ground = Mb::new();
        let (nx, ns) = (56usize, 4usize);
        let gv = |m: &mut Mb, x: f32, s: f32| {
            let h = ground_h(c, x, s);
            let n = Vec3::new(
                ground_h(c, x - 0.5, s) - ground_h(c, x + 0.5, s),
                1.0,
                ground_h(c, x, s + 0.5) - ground_h(c, x, s - 0.5),
            )
            .normalize();
            m.v(
                Vec3::new(x, h, -s),
                n,
                Vec2::new(x, s) * 0.25,
                ground_col(c, &p, x, s, h, n),
                0.0,
            )
        };
        let mut grid = Vec::new();
        for j in 0..=ns {
            for i in 0..=nx {
                grid.push(gv(
                    &mut ground,
                    -70.0 + i as f32 * 2.5,
                    s0 + j as f32 * SEG / ns as f32,
                ));
            }
        }
        for j in 0..ns {
            for i in 0..nx {
                let a = grid[j * (nx + 1) + i];
                let b = grid[(j + 1) * (nx + 1) + i];
                ground.t(a, a + 1, b);
                ground.t(a + 1, b + 1, b);
            }
        }
        // A river along the gorge's floor (frozen-looking in the snow).
        let water = region != Region::Desert
            && c.events.iter().any(|e| {
                matches!(
                    e.kind,
                    Kind::Vine { .. } | Kind::Zip { .. } | Kind::Bridge { .. }
                ) && s1 > e.s - 12.0
                    && s0 < e.s + e.len() + 12.0
            });
        // The raft's river, in its channel.
        let river: Vec<(f32, f32, Lane)> = c
            .events
            .iter()
            .filter_map(|e| {
                if let Kind::Raft { len } = e.kind {
                    (s1 > e.s - 3.0 && s0 < e.s + len + 3.0).then_some((
                        e.s - 3.0,
                        e.s + len + 3.0,
                        e.lane,
                    ))
                } else {
                    None
                }
            })
            .collect();

        // Plants and trees: positions now, art later.
        let (count, reach) = match region {
            Region::Jungle => (105usize, 32.0f32),
            Region::Desert => (34, 9.0),
            Region::Snow => (52, 26.0),
        };
        let mut plants = Vec::new();
        let mut tries = 0;
        while plants.len() < count && tries < count * 4 {
            tries += 1;
            let side = if r.f() < 0.5 { -1.0 } else { 1.0 };
            let x = side * (4.3 + r.f().powf(1.7) * reach);
            let s = r.r(s0, s1);
            let h = ground_h(c, x, s);
            // (Not up the canyon's walls, nor on the fork's wider path.)
            if h < -9.0
                || (region == Region::Desert && h > 1.5)
                || x.abs() < path_half(c, s) + 1.2
                || c.falls_at
                    .is_some_and(|fa| x > 16.0 && (s - fa).abs() < 18.0)
            {
                continue;
            }
            let kind = r.f();
            let kind = if kind < 0.42 {
                0
            } else if kind < 0.72 {
                1
            } else if kind < 0.92 || x.abs() < 7.5 {
                2
            } else {
                3
            };
            plants.push(Plant {
                pos: Vec3::new(x, h, -s),
                kind,
                scale: r.r(0.7, 1.6),
                seed: (r.f() * 1e6) as u32,
            });
        }
        // Overgrowth on the path's edges in the jungle (never in the lanes).
        if region == Region::Jungle && slab_at(c, 0.0, centre_s) {
            for _ in 0..5 {
                let side = if r.f() < 0.5 { -1.0 } else { 1.0 };
                let s = r.r(s0, s1);
                plants.push(Plant {
                    pos: Vec3::new(side * (path_half(c, s) + r.r(0.2, 0.7)), 0.0, -s),
                    kind: if r.f() < 0.6 { 1 } else { 0 },
                    scale: r.r(0.6, 1.0),
                    seed: (r.f() * 1e6) as u32,
                });
            }
        }
        let mut trees = Vec::new();
        if region != Region::Desert {
            for side in [-1.0f32, 1.0] {
                for _ in 0..2 {
                    if r.f() < 0.25 {
                        continue;
                    }
                    let x = side * r.r(7.5, 20.0);
                    let s = r.r(s0, s1);
                    let h = ground_h(c, x, s);
                    if h < -6.0
                        || c.falls_at
                            .is_some_and(|fa| x > 14.0 && (s - fa).abs() < 22.0)
                    {
                        continue;
                    }
                    // Branches over the path early in the jungle, so the
                    // sky (and the temple) opens up later.
                    let over =
                        region == Region::Jungle && s > 12.0 && s < c.door_at * 0.4 && r.f() < 0.6;
                    trees.push(TreeSpec {
                        pos: Vec3::new(x, h, -s),
                        h: r.r(13.0, 19.0),
                        toward: -side,
                        over_path: over,
                        seed: (r.f() * 1e6) as u32,
                    });
                }
            }
        }
        // Trunks now (seen from far); crowns' stand-ins now too.
        let mut far_crowns = Mb::new();
        for t in &trees {
            let mut tr = Rand(t.seed);
            let mut skip = Mb::new();
            if region == Region::Snow {
                art::pine(&mut far_crowns, &mut wood, &mut tr, &p, t.pos, t.h, 3, 6);
            } else {
                art::tree(
                    &mut wood,
                    &mut skip,
                    &mut far_crowns,
                    &mut tr,
                    &p,
                    t.pos,
                    t.h,
                    t.toward,
                    t.over_path,
                );
            }
        }

        let mut seg = Seg {
            k,
            centre: Vec3::new(0.0, y_mid, -centre_s),
            pieces,
            plants,
            trees,
            always: Vec::new(),
            fixed_tris: 0,
            stone: [None, None],
            gold: [None, None],
            plants_lod: [None, None, None, None, None],
            canopy: [None, None],
            contact: None,
        };
        // Far stone: plain boxes; gold pieces are always dressed (few).
        let (mut lo, mut gold, mut gold_lo) = (Mb::new(), Mb::new(), Mb::new());
        for pc in &seg.pieces {
            if pc.gold {
                gold.block(pc.c, pc.h, pc.rot, pc.col, None, 0.2);
                gold_lo.plain_box(pc.c, pc.h, pc.rot, pc.col, None);
            } else {
                lo.plain_box(pc.c, pc.h, pc.rot, pc.col, pc.top);
            }
        }
        // Contact shadows, baked: a soft pool at the foot of each stone on
        // the ground and each trunk, drawn out a little the way the sun's
        // shadow falls (the phone's tiers draw no shadow map).
        let mut contact = Mb::new();
        let fall = Vec2::new(self.look.sun_dir.x, self.look.sun_dir.z).normalize_or(Vec2::Y);
        let ground_at = |x: f32, s: f32| {
            if x.abs() < path_half(c, s) + 0.3 {
                path_y(c, Lane::Main, s)
            } else {
                ground_h(c, x, s)
            }
        };
        for pc in &seg.pieces {
            let (x, s) = (pc.c.x, -pc.c.z);
            let foot = pc.c.y - pc.h.y;
            let gy = ground_at(x, s);
            let r = pc.h.x.max(pc.h.z);
            if foot > gy + 0.4 || r < 0.15 || pc.h.y < 0.15 {
                continue;
            }
            let tall = (pc.c.y + pc.h.y - gy).max(0.0);
            contact_pool(
                &mut contact,
                Vec3::new(x, gy + 0.035, pc.c.z),
                fall,
                r * 1.25 + (tall * 0.35).min(2.2),
                r * 1.2,
                (tall * 0.35).min(2.2) * 0.5,
            );
        }
        for t in &seg.trees {
            contact_pool(&mut contact, t.pos + Vec3::Y * 0.05, fall, 1.6, 1.0, 0.8);
        }
        let contact_tris = contact.tris();
        let fixed = wood.tris() + ground.tris() + moss.tris() + ice.tris();
        let m = &self.mats;
        let (stone_m, ground_m, gold_m, canopy_m, water_m, ice_m, shaft_m, relic_m) = (
            m.stone, m.ground, m.gold, m.canopy, m.water, m.ice, m.shaft, m.relic,
        );
        seg.stone[1] = self.put(ctx, lo, stone_m, SOLID, true);
        let mut always = Vec::new();
        always.extend(self.put(ctx, wood, stone_m, SOLID, true).map(|n| n.0));
        always.extend(
            self.put(
                ctx,
                ground,
                ground_m,
                op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
                true,
            )
            .map(|n| n.0),
        );
        always.extend(self.put(ctx, moss, canopy_m, FOLIAGE, true).map(|n| n.0));
        always.extend(self.put(ctx, ice, ice_m, SOLID, true).map(|n| n.0));
        seg.gold = [
            self.put(ctx, gold, gold_m, SOLID, false),
            self.put(ctx, gold_lo, gold_m, SOLID, true),
        ];
        seg.canopy[1] = self.put(
            ctx,
            far_crowns,
            if region == Region::Snow {
                self.mats.foliage
            } else {
                canopy_m
            },
            SOLID,
            true,
        );
        seg.fixed_tris = fixed;
        let cm = self.mats.contact;
        seg.contact = self
            .put(ctx, contact, cm, op::NODEF_VISIBLE, false)
            .map(|(n, _)| (n, contact_tris));
        let far = self.plants_mesh(&seg, FAR_SET);
        let fm = self.mats.foliage;
        seg.plants_lod[FAR_SET] = Some(self.put_lod(ctx, far, fm, FOLIAGE));
        if water {
            let mut w = Mb::new();
            w.quad(
                Vec3::new(-40.0, -13.0, -s0),
                Vec3::new(40.0, -13.0, -s0),
                Vec3::new(40.0, -13.0, -s1),
                Vec3::new(-40.0, -13.0, -s1),
                Vec3::ONE,
                0.0,
            );
            always.extend(
                self.put(
                    ctx,
                    w,
                    water_m,
                    op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
                    true,
                )
                .map(|n| n.0),
            );
        }
        for (a, b, lane) in river {
            // The river's surface down its channel (bent with the fork).
            let mut w = Mb::new();
            let (a, b) = (a.max(s0), b.min(s1));
            let steps = 4;
            for i in 0..steps {
                let (sa, sb) = (
                    a + (b - a) * i as f32 / steps as f32,
                    a + (b - a) * (i + 1) as f32 / steps as f32,
                );
                let (xa, xb) = (c.lane_x(lane, sa), c.lane_x(lane, sb));
                w.quad(
                    Vec3::new(xa - 2.4, WATER_Y, -sa),
                    Vec3::new(xa + 2.4, WATER_Y, -sa),
                    Vec3::new(xb + 2.4, WATER_Y, -sb),
                    Vec3::new(xb - 2.4, WATER_Y, -sb),
                    Vec3::ONE,
                    0.0,
                );
            }
            always.extend(
                self.put(
                    ctx,
                    w,
                    self.mats.river,
                    op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
                    true,
                )
                .map(|n| n.0),
            );
        }
        // Light shafts through the jungle's canopy, with motes in them.
        if region == Region::Jungle {
            let mut items = Vec::new();
            let mut sr = seg_rand(k, 9);
            for _ in 0..if sr.f() < 0.6 { 1 } else { 2 } {
                let foot = Vec3::new(sr.r(-7.0, 7.0), y_mid, -sr.r(s0, s1));
                let len = 26.0;
                let rad = sr.r(1.0, 1.8);
                // None before the seal's gate: one hung between the camera
                // and the carvings, a glowing haze over them.
                if (-foot.z - c.door_at).abs() < 32.0 {
                    continue;
                }
                items.push(Tf3 {
                    pos: foot - self.look.sun_dir * len,
                    rot: Quat::from_rotation_arc(Vec3::NEG_Y, self.look.sun_dir),
                    scale: Vec3::new(rad, len, rad),
                });
            }
            always.push(ctx.instances3d(
                self.shaft,
                shaft_m,
                None,
                &items,
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            ));
        }
        // Relic trails that start here.
        for (ei, e) in events {
            if let Kind::Relics { n, .. } = e.kind {
                let items: Vec<Tf3> = (0..n)
                    .map(|j| {
                        let [x, y, s] = relic_spot(c, &e, j);
                        let taken = run.taken.get(ei).is_some_and(|t| t & (1 << j) != 0);
                        Tf3 {
                            pos: Vec3::new(x, y, -s),
                            rot: Quat::from_rotation_y(j as f32 * 0.7),
                            scale: Vec3::splat(if taken { 0.0 } else { 1.0 }),
                        }
                    })
                    .collect();
                let node = ctx.instances3d(self.gem, relic_m, None, &items, op::NODEF_VISIBLE, 1);
                self.relic_nodes.insert(ei, (node, items));
                always.push(node);
            }
        }
        for &n in &always {
            self.shown.insert(n.0, true);
        }
        seg.always = always;
        seg
    }

    fn build_stone_near(&mut self, ctx: &mut Ctx, i: usize) {
        let mut hi = Mb::new();
        hi.seg = 1.4;
        for pc in self.segs[i].pieces.iter().filter(|p| !p.gold) {
            hi.block(pc.c, pc.h, pc.rot, pc.col, pc.top, 1.0);
        }
        let stone = self.mats.stone;
        self.segs[i].stone[0] = Some(self.put_lod(ctx, hi, stone, SOLID));
    }

    /// One of a segment's plant sets (INNER_NEAR ...): the region's own.
    fn plants_mesh(&self, seg: &Seg, set: usize) -> Mb {
        let p = self.look.pal;
        let region = self.course.region;
        let d = match set {
            INNER_NEAR => Detail::Near,
            FAR_SET | OUTER_MID => Detail::Far,
            _ => Detail::Mid,
        };
        let mut m = Mb::new();
        let mut wood = Mb::new();
        for (n, pl) in seg.plants.iter().enumerate() {
            let mut r = Rand(pl.seed);
            let inner = pl.pos.x.abs() < INNER;
            let wanted = match set {
                INNER_NEAR | INNER_MID => inner && pl.kind != 1,
                INNER_GRASS => inner && pl.kind == 1,
                // (Grass out there is too small to see.)
                OUTER_MID => !inner && pl.kind != 1,
                // The far set: every third plant, no grass, simplest leaves.
                _ => n % 3 == 0 && pl.kind != 1 && pl.pos.x.abs() <= 22.0,
            };
            if !wanted {
                continue;
            }
            let level = |near: usize, mid: usize, far: usize| match d {
                Detail::Near => near,
                Detail::Mid => mid,
                Detail::Far => far,
            };
            match (region, pl.kind) {
                // Leaflets only on ferns near the path (further out they are
                // small on screen: the plain fronds do).
                (Region::Jungle, 0) => art::fern(&mut m, &mut r, &p, pl.pos, pl.scale, d),
                (Region::Jungle, 1) | (Region::Desert, 1) | (Region::Snow, 1) => {
                    art::grass(&mut m, &mut r, &p, pl.pos, pl.scale + 0.4)
                }
                (Region::Jungle, 2) => {
                    art::broadleaf(&mut m, None, &mut r, &p, pl.pos, pl.scale, level(5, 2, 2))
                }
                (Region::Jungle, _) => art::palm(
                    &mut m,
                    &mut wood,
                    &mut r,
                    &p,
                    pl.pos,
                    2.5 + pl.scale * 1.3,
                    level(4, 4, 2),
                ),
                (Region::Desert, 0) => art::cactus(
                    &mut m,
                    &mut r,
                    &p,
                    pl.pos,
                    1.2 + pl.scale * 1.6,
                    level(10, 7, 5),
                ),
                (Region::Desert, 2) | (Region::Snow, 2) => {
                    let top = p.moss;
                    let col = if region == Region::Snow {
                        p.stone[1]
                    } else {
                        p.stone[0] * 0.85
                    };
                    art::boulder(
                        &mut m,
                        pl.pos + Vec3::Y * 0.1 * pl.scale,
                        Vec3::new(0.7, 0.45, 0.6) * pl.scale,
                        col,
                        top,
                        pl.seed as f32 * 0.001,
                        level(10, 7, 5) as u32,
                    );
                }
                (Region::Desert, _) => {
                    art::fern(&mut m, &mut r, &p, pl.pos, pl.scale * 0.8, Detail::Far)
                }
                (Region::Snow, 0) => art::pine(
                    &mut m,
                    &mut wood,
                    &mut r,
                    &p,
                    pl.pos,
                    1.6 + pl.scale * 1.6,
                    level(4, 3, 2),
                    level(9, 7, 5),
                ),
                (Region::Snow, _) => art::pine(
                    &mut m,
                    &mut wood,
                    &mut r,
                    &p,
                    pl.pos,
                    3.0 + pl.scale * 2.2,
                    level(5, 4, 2),
                    level(9, 7, 5),
                ),
            }
        }
        m.m.extend(&tinted(wood).m, &Tf3::IDENTITY);
        m
    }

    fn build_plants(&mut self, ctx: &mut Ctx, i: usize, set: usize) {
        let m = self.plants_mesh(&self.segs[i], set);
        let fm = self.mats.foliage;
        self.segs[i].plants_lod[set] = Some(self.put_lod(ctx, m, fm, FOLIAGE));
    }

    fn build_canopy_near(&mut self, ctx: &mut Ctx, i: usize) {
        let p = self.look.pal;
        let snow = self.course.region == Region::Snow;
        let mut crown = Mb::new();
        for t in self.segs[i].trees.clone() {
            let mut r = Rand(t.seed);
            let (mut w, mut far) = (Mb::new(), Mb::new());
            if snow {
                art::pine(&mut crown, &mut w, &mut r, &p, t.pos, t.h, 6, 10);
            } else {
                art::tree(
                    &mut w,
                    &mut crown,
                    &mut far,
                    &mut r,
                    &p,
                    t.pos,
                    t.h,
                    t.toward,
                    t.over_path,
                );
            }
        }
        let cm = if snow {
            self.mats.foliage
        } else {
            self.mats.canopy
        };
        self.segs[i].canopy[0] = Some(self.put_lod(ctx, crown, cm, SOLID));
    }

    /// The waterfall, its cliff and its pool, beside the jungle's gorge.
    fn build_falls(&mut self, ctx: &mut Ctx, pieces: &mut Vec<Piece>, p: &Palette, fa: f32) {
        let fz = -fa;
        let mut r = Rand(99);
        for _ in 0..40 {
            let z = fz + r.r(-18.0, 18.0);
            let y = r.r(-12.0, 21.0);
            let gap = (z - fz).abs() < 6.5;
            let x = if gap {
                r.r(22.0, 25.0)
            } else {
                r.r(18.5, 23.0)
            };
            let sz = Vec3::new(r.r(1.5, 3.5), r.r(1.5, 3.5), r.r(1.5, 3.5));
            pieces.push(Piece {
                c: Vec3::new(x + sz.x * 0.5, y, z),
                h: sz,
                rot: euler(r.r(-0.3, 0.3), r.r(-0.5, 0.5), r.r(-0.3, 0.3)),
                col: p.stone[1] * r.r(0.6, 0.85),
                top: Some(p.moss),
                gold: false,
            });
        }
        pieces.push(Piece {
            c: Vec3::new(31.0, 6.0, fz),
            h: Vec3::new(9.0, 18.0, 22.0),
            rot: Quat::IDENTITY,
            col: p.stone[1] * 0.6,
            top: Some(p.moss),
            gold: false,
        });
        if self.falls_built {
            return;
        }
        self.falls_built = true;
        // Two sheets of falling water (a nearer, brighter one).
        for (layer, (xoff, zw)) in [(0.0f32, 6.2f32), (-0.6, 4.8)].into_iter().enumerate() {
            let mut m = Mb::new();
            let (nv, nu) = (28u32, 10u32);
            for i in 0..=nv {
                let v = i as f32 / nv as f32;
                let x = 21.2 + xoff - 2.6 * v.sqrt();
                let y = 21.0 - 34.0 * v;
                for j in 0..=nu {
                    let u = j as f32 / nu as f32;
                    let z = fz + (u - 0.5) * 2.0 * zw + (v * 3.0 + layer as f32).sin() * 0.3;
                    m.v(
                        Vec3::new(x, y, z),
                        Vec3::NEG_X,
                        Vec2::new(u, v),
                        Vec3::ONE,
                        1.0,
                    );
                }
            }
            for i in 0..nv {
                for j in 0..nu {
                    let a = i * (nu + 1) + j;
                    let b = a + nu + 1;
                    m.t(a, b, a + 1);
                    m.t(a + 1, b, b + 1);
                }
            }
            let id = ctx.mesh3d(&m.m);
            let mat = if layer == 0 {
                self.mats.falls
            } else {
                self.mats.falls_back
            };
            let n = ctx.spawn3d_with(
                Some(id),
                Some(mat),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            );
            self.fixed.push(n);
        }
        let mist = ctx.mesh3d(&art::particles(44, 1.0, &[Vec3::ONE]).m);
        let n = ctx.spawn3d_with(
            Some(mist),
            Some(self.mats.mist),
            None,
            Tf3::at(17.5, -12.5, fz),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.fixed.push(n);
    }

    /// The temple's outer gate at the door, with the rising slab.
    fn build_gate(&mut self, ctx: &mut Ctx, gate: (Mb, Mb), s: f32) {
        let (stone, gold) = gate;
        let y0 = 0.0;
        let z = -s;
        let t = Tf3::at(0.0, 0.0, z);
        let (a, b) = (ctx.mesh3d(&stone.m), ctx.mesh3d(&gold.m));
        let n1 = ctx.spawn3d_with(Some(a), Some(self.mats.stone), None, t, SOLID, 1);
        let n2 = ctx.spawn3d_with(Some(b), Some(self.mats.gold), None, t, SOLID, 1);
        self.fixed.extend([n1, n2]);
        let p = self.look.pal;
        let mut slab = Mb::new();
        slab.block(
            Vec3::new(0.0, 5.9, 0.0),
            Vec3::new(4.7, 5.9, 0.6),
            Quat::IDENTITY,
            p.stone[2] * 0.9,
            None,
            1.0,
        );
        for row in 0..4 {
            for col in 0..3 {
                if row == 2 && col == 1 {
                    continue;
                }
                slab.block(
                    Vec3::new(-3.0 + col as f32 * 3.0, 1.8 + row as f32 * 2.8, 0.66),
                    Vec3::new(1.15, 1.05, 0.1),
                    Quat::IDENTITY,
                    p.stone[0],
                    None,
                    1.0,
                );
            }
        }
        let sm = ctx.mesh3d(&slab.m);
        let slab_node = ctx.spawn3d_with(
            Some(sm),
            Some(self.mats.stone),
            None,
            Tf3::at(0.0, y0, z),
            SOLID,
            1,
        );
        // The light beyond the doorway: a passage glowing warmer the deeper
        // it goes, onto a lit back wall with steps and two pillars dark
        // against it (a hint of the room beyond), dust motes drifting in
        // the light, and a spot light spilling out over the players.
        // (Gold, never white: the brightest is kept low enough to keep its
        // colour through the bloom.)
        let gw = doorway_glow(y0, z);
        let gwm = ctx.mesh3d(&gw.m);
        let glow = ctx.spawn3d_with(
            Some(gwm),
            Some(self.mats.glow),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        );
        let dm = art::particles(60, 1.0, &[Vec3::ONE]);
        let dmesh = ctx.mesh3d(&dm.m);
        let dust_params = [
            [3.6, 10.5, 0.12, 0.45],
            [0.05, 0.0, 0.0, 0.0],
            [1.3, 0.8, 0.36, 0.8],
        ];
        let dust_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            vertex: true,
            double_sided: true,
            depth_write: false,
            params: &dust_params,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/reveal.wgsl"))
        });
        let dust = ctx.spawn3d_with(
            Some(dmesh),
            Some(dust_mat),
            None,
            Tf3::at(0.0, y0 + 0.3, z - 4.5),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.fixed.push(dust);
        let spot = ctx.light3d(
            &Light::spot(Color::srgb(1.0, 0.8, 0.5), 6.0e6, 40.0, 20.0, 48.0),
            None,
            Tf3::at(0.0, y0 + 3.0, z - 3.0).looking_at(Vec3::new(0.0, y0, z + 9.0)),
        );
        ctx.set_visible(spot, false);
        self.fixed.push(glow);
        self.props.set_gate(ctx, slab_node, spot, &self.mats);
    }

    /// A relic caught: hide it, and a small golden twinkle there.
    pub fn relic_taken(&mut self, ctx: &mut Ctx, event: usize, j: u32) {
        if let Some((node, items)) = self.relic_nodes.get_mut(&event) {
            if let Some(t) = items.get_mut(j as usize) {
                let pos = t.pos;
                t.scale = Vec3::ZERO;
                ctx.set_instances3d(*node, j as usize, &[*t]);
                let b = ctx.spawn3d_with(
                    Some(self.burst_mesh),
                    Some(self.mats.relic),
                    None,
                    art::twinkle(pos, 0.0).unwrap_or(Tf3::at_v(pos)),
                    op::NODEF_VISIBLE,
                    1,
                );
                self.bursts.push((b, 0.0, pos));
            }
        }
    }

    /// A new round: every relic is back (the trails are the course's).
    pub fn reset(&mut self, ctx: &mut Ctx) {
        for (node, items) in self.relic_nodes.values_mut() {
            for t in items.iter_mut() {
                t.scale = Vec3::ONE;
            }
            ctx.set_instances3d(*node, 0, items);
        }
        self.props.reset(ctx);
    }

    /// Everything off (another region, or no 3D any more).
    pub fn destroy(mut self, ctx: &mut Ctx) {
        for s in std::mem::take(&mut self.segs) {
            for n in s.always {
                ctx.despawn(n);
            }
            for slot in s
                .stone
                .iter()
                .chain(&s.gold)
                .chain(&s.plants_lod)
                .chain(&s.canopy)
                .flatten()
            {
                ctx.despawn(slot.0);
            }
        }
        for n in self.fixed.drain(..) {
            ctx.despawn(n);
        }
        for n in self.suns {
            ctx.despawn(n);
        }
        self.props.destroy(ctx);
        for (_, (n, _)) in self.relic_nodes.drain() {
            ctx.despawn(n);
        }
    }

    #[cfg(test)]
    pub fn segments(&self) -> usize {
        self.segs.len()
    }
}

/// A sheet of `nx` x `ny` cells from `o` along `u` and `v` (facing u x v),
/// coloured per vertex by `col(a, b)` (0..1 along each).
fn sheet(
    m: &mut Mb,
    o: Vec3,
    u: Vec3,
    v: Vec3,
    (nx, ny): (u32, u32),
    col: impl Fn(f32, f32) -> Vec3,
) {
    let n = u.cross(v).normalize();
    let base = m.m.pos.len() as u32;
    for j in 0..=ny {
        for i in 0..=nx {
            let (a, b) = (i as f32 / nx as f32, j as f32 / ny as f32);
            m.v(o + u * a + v * b, n, Vec2::new(a, b), col(a, b), 1.0);
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let a = base + j * (nx + 1) + i;
            m.t(a, a + 1, a + nx + 2);
            m.t(a, a + nx + 2, a + nx + 1);
        }
    }
}

/// The lit room beyond the seal's doorway (unlit vertex colours, in world
/// space; the doorway at `z`): a passage from shadow at the door to warm
/// light at its end, a back wall glowing brightest round an inner arch,
/// and steps and two pillars dark against it.
fn doorway_glow(y0: f32, z: f32) -> Mb {
    let mut m = Mb::new();
    let (hw, h, z0, len) = (4.6, 11.6, z - 0.7, 11.5);
    let zb = z0 - len;
    let shade = Vec3::new(0.09, 0.05, 0.022);
    let lit = Vec3::new(1.05, 0.58, 0.2);
    // Deeper is lighter (d: 0 at the door, 1 at the back).
    let wall = move |d: f32, up: f32| shade.lerp(lit, d.powf(1.7)) * (1.0 - 0.35 * up);
    sheet(
        &mut m,
        Vec3::new(-hw, y0, z0),
        Vec3::X * (2.0 * hw),
        Vec3::NEG_Z * len,
        (6, 8),
        |_, b| wall(b, 0.0) * 1.15,
    );
    sheet(
        &mut m,
        Vec3::new(-hw, y0 + h, zb),
        Vec3::X * (2.0 * hw),
        Vec3::Z * len,
        (6, 8),
        |_, b| wall(1.0 - b, 1.0),
    );
    sheet(
        &mut m,
        Vec3::new(-hw, y0, zb),
        Vec3::Y * h,
        Vec3::Z * len,
        (6, 8),
        |a, b| wall(1.0 - b, a),
    );
    sheet(
        &mut m,
        Vec3::new(hw, y0, zb),
        Vec3::Z * len,
        Vec3::Y * h,
        (8, 6),
        |a, b| wall(1.0 - a, b),
    );
    // The back wall: brightest round an arch in its middle (the way on),
    // falling off warmly to its edges.
    let back = |a: f32, b: f32| {
        let (x, y) = ((a - 0.5) * 2.0 * hw, b * h);
        let arch = if y < 5.5 {
            x.abs() - 1.9
        } else {
            Vec2::new(x, y - 5.5).length() - 1.9
        };
        let inner = 1.0 - smoothstep(-0.6, 1.4, arch);
        let round = (1.0 - Vec2::new(x / hw, (y - 4.0) / 8.0).length()).clamp(0.0, 1.0);
        Vec3::new(0.4, 0.2, 0.07).lerp(Vec3::new(1.15, 0.66, 0.26), round)
            + Vec3::new(0.45, 0.3, 0.14) * inner
    };
    sheet(
        &mut m,
        Vec3::new(-hw, y0, zb),
        Vec3::X * (2.0 * hw),
        Vec3::Y * h,
        (16, 14),
        back,
    );
    // Three steps up to the arch: risers in shadow, treads catching light.
    for k in 0..3 {
        let (w, y, zf) = (
            3.6 - k as f32 * 0.7,
            y0 + k as f32 * 0.45,
            zb + 3.0 - k as f32 * 0.9,
        );
        let riser = Vec3::new(0.16, 0.085, 0.035);
        m.quad(
            Vec3::new(-w, y, zf),
            Vec3::new(w, y, zf),
            Vec3::new(w, y + 0.45, zf),
            Vec3::new(-w, y + 0.45, zf),
            riser,
            1.0,
        );
        m.quad(
            Vec3::new(-w, y + 0.45, zf),
            Vec3::new(w, y + 0.45, zf),
            Vec3::new(w, y + 0.45, zf - 0.9),
            Vec3::new(-w, y + 0.45, zf - 0.9),
            Vec3::new(0.85, 0.48, 0.18),
            1.0,
        );
    }
    // Two pillars before the back wall, in silhouette with a warm edge.
    for s in [-1.0f32, 1.0] {
        let (x, zp, pw) = (s * 3.0, zb + 2.2, 0.45);
        sheet(
            &mut m,
            Vec3::new(x - pw, y0, zp),
            Vec3::X * (2.0 * pw),
            Vec3::Y * 9.0,
            (1, 4),
            |_, b| Vec3::new(0.07, 0.04, 0.02).lerp(Vec3::new(0.16, 0.09, 0.04), b),
        );
        // (The side towards the arch lit.)
        let (o, u) = if s < 0.0 {
            (Vec3::new(x + pw, y0, zp), Vec3::NEG_Z * 0.9)
        } else {
            (Vec3::new(x - pw, y0, zp - 0.9), Vec3::Z * 0.9)
        };
        sheet(&mut m, o, u, Vec3::Y * 9.0, (1, 4), |_, b| {
            Vec3::new(0.5, 0.27, 0.1) * (0.6 + 0.4 * b)
        });
    }
    m
}

/// The gate's static stone (pillars of stacked drums with serpent-head
/// capitals, a lintel with a glyph frieze, stepped flanking walls) and
/// its gold, in the gate's own space (doorway at z = 0).
fn pieces_gate(p: &Palette, y0: f32) -> (Mb, Mb) {
    let (mut m, mut g) = (Mb::new(), Mb::new());
    let y = |v: f32| v + y0;
    let mut gold_or = |m: &mut Mb, c: Vec3, h: Vec3, rot: Quat, col: Vec3| {
        if p.golden {
            g.block(c, h, rot, p.gold, None, 0.15)
        } else {
            m.block(c, h, rot, col, Some(p.moss), 1.0)
        }
    };
    for k in 0..3 {
        m.block(
            Vec3::new(0.0, y(-0.15 + k as f32 * 0.18), 3.2 - k as f32 * 0.9),
            Vec3::new(6.5 - k as f32 * 0.4, 0.2, 0.5),
            Quat::IDENTITY,
            p.stone[2],
            Some(p.moss),
            1.0,
        );
    }
    for side in [-1.0f32, 1.0] {
        let mut h0 = 0.0;
        for k in 0..6 {
            let h = if k % 2 == 0 { 1.0 } else { 0.9 };
            let w = if k % 2 == 0 { 1.55 } else { 1.4 };
            m.block(
                Vec3::new(side * 6.2, y(h0 + h), 0.2),
                Vec3::new(w, h, w + 0.1),
                Quat::from_rotation_y(0.03 * k as f32 * side),
                p.stone[k % 3],
                Some(p.moss),
                1.0,
            );
            h0 += h * 2.0;
        }
        gold_or(
            &mut m,
            Vec3::new(side * 6.2, y(12.0), 1.2),
            Vec3::new(1.4, 0.9, 1.9),
            Quat::IDENTITY,
            p.stone[0],
        );
        gold_or(
            &mut m,
            Vec3::new(side * 6.2, y(11.6), 3.0),
            Vec3::new(0.9, 0.5, 0.6),
            Quat::from_rotation_x(0.35),
            p.stone[0],
        );
        for t in 0..3 {
            m.block(
                Vec3::new(side * 12.5, y(3.2 + t as f32 * 5.6), -1.6 - t as f32 * 1.2),
                Vec3::new(5.0 - t as f32 * 0.8, 2.8, 1.0),
                Quat::IDENTITY,
                p.stone[t % 3] * 0.85,
                Some(p.moss),
                1.0,
            );
        }
        m.block(
            Vec3::new(side * 10.85, y(9.0), -2.3),
            Vec3::new(6.15, 10.0, 0.5),
            Quat::IDENTITY,
            p.stone[1] * 0.8,
            Some(p.moss),
            1.0,
        );
    }
    m.block(
        Vec3::new(0.0, y(13.6), 0.3),
        Vec3::new(8.2, 1.3, 1.9),
        Quat::IDENTITY,
        p.stone[0],
        Some(p.moss),
        1.0,
    );
    for i in 0..9 {
        let x = -6.4 + i as f32 * 1.6;
        if x.abs() < 1.8 {
            continue;
        }
        m.block(
            Vec3::new(x, y(13.6), 2.25),
            Vec3::new(0.55, 0.7, 0.15),
            Quat::IDENTITY,
            p.stone[2],
            None,
            1.0,
        );
    }
    gold_or(
        &mut m,
        Vec3::new(0.0, y(13.6), 2.3),
        Vec3::new(1.2, 1.2, 0.18),
        Quat::from_rotation_z(PI / 4.0),
        p.stone[2],
    );
    m.block(
        Vec3::new(0.0, y(16.6), -0.6),
        Vec3::new(10.5, 1.8, 2.2),
        Quat::IDENTITY,
        p.stone[1],
        Some(p.moss),
        1.0,
    );
    m.block(
        Vec3::new(0.0, y(15.5), -2.3),
        Vec3::new(4.8, 3.5, 0.5),
        Quat::IDENTITY,
        p.stone[1] * 0.8,
        Some(p.moss),
        1.0,
    );
    (m, g)
}

/// Moves every vertex of a mesh.
fn shift(m: &mut Mb, by: Vec3) {
    for p in &mut m.m.pos {
        p[0] += by.x;
        p[1] += by.y;
        p[2] += by.z;
    }
}

/// Trunks go in with the plants (the foliage shader): no wind on them
/// (alpha 0).
fn tinted(mut m: Mb) -> Mb {
    for c in &mut m.m.col {
        c[3] = 0.0;
    }
    m
}

/// A soft contact shadow on the ground: an oval pool round `foot`,
/// `half_len` along the way the sun's shadow falls (`fall`, on the
/// ground) and `half_w` across, its middle moved `ahead` that way; dark in
/// the middle, fading to nothing at its rim (the vertex alpha).
fn contact_pool(m: &mut Mb, foot: Vec3, fall: Vec2, half_len: f32, half_w: f32, ahead: f32) {
    let along = Vec3::new(fall.x, 0.0, fall.y);
    let across = Vec3::new(-fall.y, 0.0, fall.x);
    let c = foot + along * ahead;
    let centre = m.v(c, Vec3::Y, Vec2::ZERO, Vec3::ZERO, 1.0);
    let n = 14;
    let ring: Vec<u32> = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * TAU;
            m.v(
                c + along * (a.cos() * half_len) + across * (a.sin() * half_w),
                Vec3::Y,
                Vec2::ZERO,
                Vec3::ZERO,
                0.0,
            )
        })
        .collect();
    for i in 0..n {
        m.t(centre, ring[(i + 1) % n], ring[i]);
    }
}

fn pc(c: Vec3, h: Vec3, rot: Quat, col: Vec3, top: Option<Vec3>, gold: bool) -> Piece {
    Piece {
        c,
        h,
        rot,
        col,
        top,
        gold,
    }
}

/// A small rotation from x, y and z angles.
pub fn euler(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_rotation_x(x) * Quat::from_rotation_y(y) * Quat::from_rotation_z(z)
}

/// A foliage material: wind in the vertex shader, both sides lit.
fn leafy<'a>(src: &'a str, params: &'a [[f32; 4]]) -> ShaderMat<'a> {
    ShaderMat {
        vertex: true,
        double_sided: true,
        params,
        ..ShaderMat::new(ShaderSrc::Asset(src))
    }
}

/// A stateless particle material.
pub fn particle(alpha: Alpha, params: &[[f32; 4]]) -> ShaderMat<'_> {
    ShaderMat {
        alpha,
        vertex: true,
        double_sided: true,
        depth_write: alpha == Alpha::Opaque,
        params,
        ..ShaderMat::new(ShaderSrc::Asset("shaders/particles.wgsl"))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::course::LANE_X;
    use crate::quality::TIERS;
    use dadtainment_sdk::protocol::{Input, Writer};

    /// A frame boundary for a test Ctx (drops the commands sent so far).
    pub fn next_frame(ctx: &mut Ctx) {
        let mut w = Writer::default();
        Input::default().encode(&mut w);
        assert!(ctx.begin_frame(&w.buf));
    }

    /// Builds the whole course as the title does, then runs the camera
    /// down it: the most scenery triangles drawn in any frame (every
    /// camera's), and the bytes of meshes built. With `split`, two cameras
    /// where two players can be apart: from the fork (one down each way)
    /// to the cart, a gathering point (a few metres apart after the fork).
    /// Before the fork and from the cart on, everyone is together.
    fn worst_frame(
        kind: LookKind,
        region: Region,
        players: &[usize],
        tier: Tier,
        split: bool,
    ) -> (usize, usize) {
        let mut ctx = Ctx::new();
        let course = Course::new(region, 0);
        let mut run = Trail::new(course.clone(), players);
        let mut w = World::new(&mut ctx, kind, course.clone(), tier);
        w.set_split(split);
        w.set_runners(&mut ctx, players.len());
        let mut bytes = 0;
        let mut frames = 0;
        while !w.prebuild(&mut ctx, &run, 6) {
            bytes += ctx.commands().len();
            next_frame(&mut ctx);
            frames += 1;
            assert!(frames < 200, "the prebuild never ends");
        }
        let mut worst = 0;
        let mut s = 0.0;
        while s < course.temple_at - 6.0 {
            run.parties[0].s = s;
            let cam_at = |x: f32, s: f32| {
                Camera3::looking_at(Vec3::new(x, 2.5, -s + 4.5), Vec3::new(x, 1.5, -s - 10.0))
            };
            let cart = course
                .find(|k| matches!(k, Kind::Trolley { .. }))
                .map_or(0.0, |e| e.s);
            let cams = if split && s > course.fork.0 - 2.0 && s < cart {
                let open = course.fork_open(s);
                if open > 0.0 {
                    vec![cam_at(-LANE_X * open, s), cam_at(LANE_X * open, s)]
                } else {
                    vec![cam_at(0.0, s), cam_at(0.0, s - 8.0)]
                }
            } else {
                vec![cam_at(0.0, s)]
            };
            for _ in 0..2 {
                next_frame(&mut ctx);
                w.update(&mut ctx, &run, &cams);
            }
            worst = worst.max(w.tris);
            s += 7.5;
        }
        assert_eq!(w.segments() as i32, w.seg_count());
        (worst, bytes)
    }

    const LOOKS: [(LookKind, Region); 4] = [
        (LookKind::Golden, Region::Jungle),
        (LookKind::Midday, Region::Jungle),
        (LookKind::Desert, Region::Desert),
        (LookKind::Snow, Region::Snow),
    ];

    #[test]
    fn the_phone_budget_holds_along_each_regions_trail() {
        // The scenery's share of the ~250k triangle frame (the avatars,
        // particles and sky take the rest), at the highest quality.
        for (kind, region) in LOOKS {
            let (worst, bytes) = worst_frame(kind, region, &[0, 1], TIERS[0], false);
            // All of it is built up front: the meshes stay well inside the
            // phone's memory.
            assert!(bytes < 72 << 20, "{kind:?}: {} MB of meshes", bytes >> 20);
            assert!(worst < 215_000, "{kind:?}: {worst} triangles at worst");
        }
    }

    /// Split, the scene is drawn once per half: the game drops a tier
    /// (lib.rs), and at the phone's split tier both halves together stay
    /// within the same budget.
    #[test]
    fn the_phone_budget_holds_split_in_two() {
        for (kind, region) in LOOKS {
            let (worst, _) = worst_frame(kind, region, &[0, 1], TIERS[3], true);
            assert!(
                worst < 215_000,
                "{kind:?}: {worst} triangles at worst, split"
            );
        }
    }

    #[test]
    fn the_title_builds_everything_in_a_few_seconds() {
        // At six pieces a frame the title (30 fps) has it all built well
        // within the time a family takes to sit down; no frame's command
        // buffer is huge.
        for region in Region::ALL {
            let mut ctx = Ctx::new();
            let course = Course::new(region, 0);
            let run = Trail::new(course.clone(), &[0]);
            let mut w = World::new(
                &mut ctx,
                LookKind::for_region(region, false),
                course,
                TIERS[2],
            );
            w.set_runners(&mut ctx, 1);
            next_frame(&mut ctx);
            let mut frames = 0;
            let mut biggest = 0;
            while !w.prebuild(&mut ctx, &run, 6) {
                biggest = biggest.max(ctx.commands().len());
                next_frame(&mut ctx);
                frames += 1;
            }
            assert!(frames < 90, "{region:?}: {frames} frames to build");
            assert!(biggest < 8 << 20, "{region:?}: a {biggest} byte frame");
        }
    }

    #[test]
    fn lower_quality_draws_less() {
        let tris = |tier: Tier| {
            let mut ctx = Ctx::new();
            let course = Course::new(Region::Jungle, 0);
            let run = Trail::new(course.clone(), &[0]);
            let mut w = World::new(&mut ctx, LookKind::Golden, course, tier);
            while !w.prebuild(&mut ctx, &run, 50) {
                next_frame(&mut ctx);
            }
            let cam = Camera3::looking_at(Vec3::new(0.0, 2.5, -40.0), Vec3::new(0.0, 1.5, -60.0));
            next_frame(&mut ctx);
            w.update(&mut ctx, &run, &[cam]);
            w.tris
        };
        assert!(tris(TIERS[3]) < tris(TIERS[0]));
    }
}
