//! The lounge in 3D, in its retro look: a 1960s family
//! bowling alley and rec room. Polished maple
//! lanes, walnut panelling, amber pendant lamps, starbursts on the masking
//! unit over the pins, a teal dotted carpet, red vinyl settees; the table
//! tennis table in its own rec room with a dartboard and posters.
//!
//! Both rooms are built once, at start-up, and stay: the alley at the
//! origin, the rec room off to the side (`TT_X`); the camera goes to the
//! one in play. Static pieces are merged per material (a handful of
//! draws); what moves (pins, balls, the sweep bar, paddles) is the games'.
//!
//! Lane coordinates: x across (the bowler's left negative), d down the
//! lane from the foul line. In the world, lane `side`'s centre is
//! `LANE_X[side]`, d runs along -Z, the lane's surface is y = 0.
//!
//! Phone budget (quality.rs): one sun (its shadow map on High only),
//! ambient light, the lamps glowing by emission (their point lights on
//! High only), no reflections or mirror views, a few hundred triangles of
//! room per lane, the pins one 16-sided lathe each.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Camera3, Fog, Grade, Light, MaterialId, Mesh3, Pbr, Post, Quat, Scene3d, Tf3, Vec3,
};
use dadtainment_sdk::ui::PLAYER_COLORS;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2, mix, shade};

use crate::mesh::{self, block, slab, tint};
use crate::physics::{DECK_END, GUTTER, HEAD_PIN, LANE_HALF, WALL, spot};
use crate::quality::Tier;
use crate::tex;

/// The two lanes in play, centre to centre across the ball return.
pub const LANE_X: [f32; 2] = [-1.3, 1.3];
/// The house's other lanes either side (idle, racked, dimmer).
const HOUSE_X: [f32; 2] = [-3.24, 3.24];
/// The rec room's middle (far off to the side of the alley).
pub const TT_X: f32 = 40.0;
/// The table's top, above the floor.
pub const TABLE_TOP: f32 = 0.76;
const CEILING: f32 = 4.2;
const ALLEY_HALF_W: f32 = 4.6;
/// The approach runs back this far behind the foul line.
const APPROACH: f32 = 5.0;
const MASK_Z: f32 = -(HEAD_PIN + 0.55);

/// Where something on lane `side` (x across, d down it, h up) is.
pub fn on_lane(side: usize, x: f32, d: f32, h: f32) -> Vec3 {
    Vec3::new(LANE_X[side] + x, h, -d)
}

fn hexc(c: u32) -> Color {
    Color::srgb(
        ((c >> 16) & 255) as f32 / 255.0,
        ((c >> 8) & 255) as f32 / 255.0,
        (c & 255) as f32 / 255.0,
    )
}

fn lin(c: Color, k: f32) -> Vec3 {
    let a = c.to_linear_array();
    Vec3::new(a[0], a[1], a[2]) * k
}

/// Which room the camera is in (the lamps' point lights go with it).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Alley,
    Table,
    /// The gym corner (hoops.rs) and the putting room (golf.rs): their
    /// lamps' spots are theirs (`World::spots_for`).
    Gym,
    Golf,
}

/// The lounge's shared fittings, for the rooms built after the alley
/// (hoops.rs, golf.rs): the same walnut, carpet, maple, starburst band,
/// lamps and settees, so every room reads as one place, day and night.
#[derive(Clone, Copy)]
pub struct Kit {
    pub walls: MaterialId,
    pub carpet: MaterialId,
    pub boards: MaterialId,
    pub band: MaterialId,
    pub star: MaterialId,
    pub shade: MaterialId,
    pub bulb: MaterialId,
    pub vinyl: MaterialId,
    pub dark_wood: MaterialId,
    pub chrome: MaterialId,
    pub ceiling: MaterialId,
    pub felt: MaterialId,
    pub chalk: MaterialId,
    pub steel: MaterialId,
    /// The night's ringed planet (meshes and materials), for each room's
    /// back wall.
    pub planet: (MeshId, MaterialId),
    pub planet_ring: (MeshId, MaterialId),
}

/// Materials the games use for what they move.
#[derive(Clone, Copy)]
pub struct Mats {
    /// A bowling ball in each player's colour, and the house balls'.
    pub balls: [MaterialId; 4],
    /// Additive glows in each player's colour (trails, aim dots, rings).
    pub glows: [MaterialId; 4],
    pub pin: MaterialId,
    pub dark_wood: MaterialId,
    pub chrome: MaterialId,
    /// The table tennis ball (lit, a little glow so it reads at a
    /// distance) and its soft shadow.
    pub tt_ball: MaterialId,
    pub shadow: MaterialId,
    /// Paddle rubber in each player's colour, the computer's black, and
    /// the handle's wood.
    pub rubber: [MaterialId; 4],
    pub rubber_cpu: MaterialId,
    pub handle: MaterialId,
    /// The computer player: its cream shell, teal trim and glowing face.
    pub bot_shell: MaterialId,
    pub bot_trim: MaterialId,
    pub bot_face: MaterialId,
}

pub struct World {
    pub mats: Mats,
    pub pin_mesh: MeshId,
    pub ball_mesh: MeshId,
    sun: Option<Node>,
    points: Vec<Node>,
    place: Place,
    /// Every scene material's day and night looks, the night's mural, and
    /// whether it's night.
    themes: Vec<(MaterialId, Pbr, Pbr)>,
    mural: Vec<Node>,
    pub night: bool,
    pub kit: Kit,
    /// The point lights' spots in the gym and the putting room (set by
    /// their games as the camera moves).
    gym_spots: [Vec3; 2],
    golf_spots: [Vec3; 2],
}

/// A glowing material (unlit, additive).
fn additive(ctx: &mut Ctx, c: Color, k: f32) -> MaterialId {
    ctx.material3d(&Pbr {
        base: shade(c, k),
        unlit: true,
        alpha: Alpha::Add,
        fog: false,
        ..Pbr::default()
    })
}

impl World {
    pub fn new(ctx: &mut Ctx, tier: &Tier) -> World {
        let boards = tex::lane_boards(ctx, 0xdcaa6c, 0xc28a4e, 39);
        let approach_boards = tex::lane_boards(ctx, 0xd2a062, 0xb98045, 13);
        let walnut = tex::walnut(ctx);
        let carpet = tex::carpet(ctx, 0x2f8c88, 0x1f5f5e, 0.2);
        let stripes = tex::stripes(ctx);
        // The night (Cosmic Glow, the second style chosen): the same alley
        // with the lights down, blacklight colours: dark boards and walls,
        // glowing lane edges, pins and dots, neon cyan and pink. Every
        // material below has its day look and its night look (set_night).
        let night_boards = tex::lane_boards(ctx, 0x1a1430, 0x100c22, 39);
        let night_approach = tex::lane_boards(ctx, 0x171230, 0x0e0a20, 13);
        // (Small, dim dots: a dense bright pattern would shimmer on a TV.)
        let night_carpet = tex::carpet(ctx, 0x0a0618, 0x3a2490, 0.11);
        let night_stripes = tex::stripes_night(ctx);
        let mut th: Vec<(MaterialId, Pbr, Pbr)> = Vec::new();
        let mut t = |ctx: &mut Ctx, day: Pbr, night: Pbr| {
            let id = ctx.material3d(&day);
            th.push((id, day, night));
            id
        };
        let cyan = hexc(0x22e6ff);
        let pink = hexc(0xff2fd0);
        let glow = |c: Color, k: f32| Pbr {
            base: c,
            emissive: lin(c, k),
            ..Pbr::default()
        };
        let dim = |c: u32, rough: f32| Pbr {
            base: hexc(c),
            roughness: rough,
            ..Pbr::default()
        };
        let lane_mat = t(
            ctx,
            Pbr {
                base_tex: boards,
                roughness: 0.3,
                reflectance: 0.7,
                ..Pbr::default()
            },
            Pbr {
                base_tex: night_boards,
                roughness: 0.18,
                reflectance: 0.8,
                ..Pbr::default()
            },
        );
        let approach_mat = t(
            ctx,
            Pbr {
                base_tex: approach_boards,
                roughness: 0.22,
                reflectance: 0.7,
                ..Pbr::default()
            },
            Pbr {
                base_tex: night_approach,
                roughness: 0.2,
                ..Pbr::default()
            },
        );
        let wall_mat = t(
            ctx,
            Pbr {
                base_tex: walnut,
                roughness: 0.5,
                ..Pbr::default()
            },
            Pbr {
                base_tex: walnut,
                base: hexc(0x2a2050),
                roughness: 0.6,
                ..Pbr::default()
            },
        );
        let carpet_mat = t(
            ctx,
            Pbr {
                base_tex: carpet,
                roughness: 0.95,
                reflectance: 0.2,
                ..Pbr::default()
            },
            Pbr {
                base_tex: night_carpet,
                emissive_tex: night_carpet,
                emissive: Vec3::splat(0.55),
                roughness: 0.95,
                ..Pbr::default()
            },
        );
        let mask_mat = t(
            ctx,
            Pbr {
                base_tex: stripes,
                emissive: lin(hexc(0xffd8a0), 0.18),
                roughness: 0.6,
                ..Pbr::default()
            },
            Pbr {
                base_tex: night_stripes,
                base: hexc(0x30205a),
                emissive_tex: night_stripes,
                emissive: Vec3::splat(0.75),
                ..Pbr::default()
            },
        );
        let dark_wood = t(
            ctx,
            dim(0x5a2e18, 0.35),
            Pbr {
                base: hexc(0x1c0c2a),
                emissive: lin(pink, 0.45),
                roughness: 0.4,
                ..Pbr::default()
            },
        );
        let gutter = t(
            ctx,
            Pbr {
                base: hexc(0x8a8f98),
                roughness: 0.3,
                metallic: 0.9,
                ..Pbr::default()
            },
            glow(cyan, 2.2),
        );
        let pit = t(ctx, dim(0x120a06, 0.9), dim(0x000000, 0.9));
        let ceiling = t(ctx, dim(0x2a1a10, 0.8), dim(0x05030a, 0.9));
        let vinyl = t(
            ctx,
            Pbr {
                base: hexc(0xc0262e),
                roughness: 0.35,
                reflectance: 0.6,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x2a0a30),
                emissive: lin(pink, 0.35),
                ..Pbr::default()
            },
        );
        let chrome = t(
            ctx,
            Pbr {
                base: hexc(0xd8dde4),
                roughness: 0.15,
                metallic: 1.0,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x6a6a90),
                roughness: 0.2,
                metallic: 1.0,
                ..Pbr::default()
            },
        );
        let shade_mat = t(
            ctx,
            Pbr {
                base: hexc(0xd06a2a),
                roughness: 0.4,
                metallic: 0.3,
                double_sided: true,
                ..Pbr::default()
            },
            Pbr {
                base: hexc(0x1a1030),
                emissive: lin(pink, 0.5),
                double_sided: true,
                ..Pbr::default()
            },
        );
        let bulb = t(
            ctx,
            Pbr {
                base: hexc(0xffcf8a),
                emissive: lin(hexc(0xffb860), 8.0),
                unlit: true,
                ..Pbr::default()
            },
            Pbr {
                base: cyan,
                emissive: lin(cyan, 6.0),
                unlit: true,
                ..Pbr::default()
            },
        );
        let star = t(
            ctx,
            Pbr {
                base: hexc(0xffd34a),
                emissive: lin(hexc(0xffc030), 3.0),
                ..Pbr::default()
            },
            Pbr {
                base: Color::WHITE,
                emissive: lin(hexc(0xd8f8ff), 5.0),
                unlit: true,
                ..Pbr::default()
            },
        );
        // The pins light themselves a little (the deck is under the masking
        // unit's shadow): white and readable at TV distance on every tier;
        // at night they glow.
        let pin = t(
            ctx,
            Pbr {
                base: Color::WHITE,
                emissive: Vec3::splat(0.32),
                roughness: 0.22,
                reflectance: 0.6,
                ..Pbr::default()
            },
            Pbr {
                base: Color::WHITE,
                emissive: lin(hexc(0xe8dcff), 1.8),
                roughness: 0.3,
                ..Pbr::default()
            },
        );
        let deck_mat = t(
            ctx,
            Pbr {
                base_tex: boards,
                emissive: lin(hexc(0xffe2b0), 0.22),
                roughness: 0.2,
                reflectance: 0.7,
                ..Pbr::default()
            },
            Pbr {
                base_tex: night_boards,
                emissive: lin(hexc(0x6a3dff), 0.35),
                roughness: 0.2,
                ..Pbr::default()
            },
        );
        let house_pin = t(
            ctx,
            Pbr {
                base: Color::srgb(0.85, 0.83, 0.8),
                roughness: 0.3,
                ..Pbr::default()
            },
            Pbr {
                base: Color::WHITE,
                emissive: lin(hexc(0xc8b6ff), 0.9),
                ..Pbr::default()
            },
        );
        // (At night the top glows faintly violet: a surface, not just its edges.)
        let felt = t(
            ctx,
            dim(0x1f6b4a, 0.45),
            Pbr {
                base: hexc(0x1a1240),
                emissive: lin(hexc(0x5a3dc0), 0.55),
                roughness: 0.3,
                reflectance: 0.7,
                ..Pbr::default()
            },
        );
        let chalk = t(
            ctx,
            dim(0xf4f1ea, 0.5),
            Pbr {
                base: cyan,
                emissive: lin(cyan, 6.0),
                unlit: true,
                ..Pbr::default()
            },
        );
        let net = t(
            ctx,
            Pbr {
                base: hexc(0xf4f1ea).with_alpha(0.55),
                alpha: Alpha::Blend,
                double_sided: true,
                ..Pbr::default()
            },
            Pbr {
                base: pink.with_alpha(0.6),
                emissive: lin(pink, 2.0),
                alpha: Alpha::Blend,
                double_sided: true,
                ..Pbr::default()
            },
        );
        let steel = t(
            ctx,
            Pbr {
                base: hexc(0x2a2a2a),
                roughness: 0.5,
                metallic: 0.5,
                ..Pbr::default()
            },
            dim(0x1a1a2a, 0.5),
        );
        let poster = t(
            ctx,
            Pbr {
                base_tex: stripes,
                roughness: 0.7,
                ..Pbr::default()
            },
            Pbr {
                base_tex: night_stripes,
                emissive_tex: night_stripes,
                emissive: Vec3::splat(1.0),
                ..Pbr::default()
            },
        );
        let dart = t(ctx, dim(0x1b1b1b, 0.7), dim(0x08060f, 0.7));
        let dart_ring = t(ctx, dim(0xefe2c2, 0.7), glow(cyan, 3.0));

        // The ball glows a little in its colour (it reads down the lane; a
        // dark colour, blue, a little more); at night, a lot.
        let ball_glow = |c: Color| {
            let a = c.to_linear_array();
            let lum = 0.2126 * a[0] + 0.7152 * a[1] + 0.0722 * a[2];
            0.45 + (0.35 - lum).max(0.0) * 1.6
        };
        let balls = [0, 1, 2, 3].map(|s| {
            let c = PLAYER_COLORS[s];
            let bright = mix(c, Color::WHITE, 0.15);
            t(
                ctx,
                Pbr {
                    base: bright,
                    emissive: lin(mix(c, Color::WHITE, 0.2), ball_glow(c)),
                    roughness: 0.14,
                    reflectance: 0.75,
                    ..Pbr::default()
                },
                Pbr {
                    base: c,
                    emissive: lin(c, 3.0),
                    roughness: 0.2,
                    ..Pbr::default()
                },
            )
        });
        let glows =
            [0, 1, 2, 3].map(|s| additive(ctx, mix(PLAYER_COLORS[s], Color::WHITE, 0.15), 2.4));
        let rubber = [0, 1, 2, 3].map(|s| {
            t(
                ctx,
                Pbr {
                    base: PLAYER_COLORS[s],
                    roughness: 0.55,
                    ..Pbr::default()
                },
                Pbr {
                    base: PLAYER_COLORS[s],
                    emissive: lin(PLAYER_COLORS[s], 2.0),
                    ..Pbr::default()
                },
            )
        });
        let mats = Mats {
            balls,
            glows,
            pin,
            dark_wood,
            chrome,
            tt_ball: t(
                ctx,
                Pbr {
                    base: hexc(0xfff6e8),
                    emissive: lin(hexc(0xfff2dc), 1.4),
                    roughness: 0.4,
                    ..Pbr::default()
                },
                Pbr {
                    base: hexc(0xffd34a),
                    emissive: lin(hexc(0xffd34a), 7.0),
                    unlit: true,
                    ..Pbr::default()
                },
            ),
            shadow: ctx.material3d(&Pbr {
                base: Color::WHITE,
                unlit: true,
                alpha: Alpha::Multiply,
                fog: false,
                ..Pbr::default()
            }),
            rubber,
            rubber_cpu: t(ctx, dim(0x1c1c1e, 0.6), glow(hexc(0xffd34a), 1.5)),
            handle: t(ctx, dim(0xc9a06b, 0.6), dim(0x3a3050, 0.6)),
            bot_shell: t(
                ctx,
                Pbr {
                    base: hexc(0xf2e6cf),
                    roughness: 0.35,
                    reflectance: 0.6,
                    ..Pbr::default()
                },
                Pbr {
                    base: hexc(0xd8d2ff),
                    emissive: lin(hexc(0x9b7cff), 0.6),
                    roughness: 0.3,
                    ..Pbr::default()
                },
            ),
            bot_trim: t(
                ctx,
                Pbr {
                    base: hexc(0x18a3a0),
                    roughness: 0.4,
                    metallic: 0.2,
                    ..Pbr::default()
                },
                glow(cyan, 2.0),
            ),
            bot_face: t(
                ctx,
                Pbr {
                    base: hexc(0x2a2018),
                    emissive: lin(hexc(0xffd34a), 2.0),
                    roughness: 0.3,
                    ..Pbr::default()
                },
                Pbr {
                    base: hexc(0x0a0818),
                    emissive: lin(cyan, 3.0),
                    ..Pbr::default()
                },
            ),
        };
        // A glow mural on the back wall over the pins (night only): a ringed
        // planet and stars, by emission (no lights).
        let planet = t(
            ctx,
            dim(0x000000, 1.0),
            Pbr {
                base: hexc(0x2a1460),
                emissive: lin(hexc(0xb06aff), 1.6),
                ..Pbr::default()
            },
        );
        let ring_m = t(
            ctx,
            dim(0x000000, 1.0),
            Pbr {
                base: hexc(0xffd34a),
                emissive: lin(hexc(0xffd34a), 5.0),
                unlit: true,
                ..Pbr::default()
            },
        );
        let themes = th;

        let w = Color::WHITE;
        // ---- the alley ---------------------------------------------------
        let mut lanes = Mesh3::new();
        let mut decks = Mesh3::new();
        let mut approach = Mesh3::new();
        let mut darkw = Mesh3::new();
        let mut gut = Mesh3::new();
        let mut pits = Mesh3::new();
        let mut house_pins = Mesh3::new();
        let pin_m = mesh::pin();
        let lane_w = LANE_HALF * 2.0;
        let pitch = WALL * 2.0;
        for (k, &cx) in LANE_X.iter().chain(HOUSE_X.iter()).enumerate() {
            let house = k >= 2;
            // The lane bed and the pin deck (maple), the approach behind the
            // foul line, the foul line itself.
            let deck_from = HEAD_PIN - 0.45;
            lanes.extend(
                &slab(
                    Vec3::new(lane_w, 0.06, deck_from),
                    Vec2::new(1.0 / lane_w, 0.5),
                    w,
                ),
                &Tf3::at(cx, -0.03, -deck_from * 0.5),
            );
            let deck = DECK_END - deck_from;
            let target = if house { &mut lanes } else { &mut decks };
            target.extend(
                &slab(
                    Vec3::new(lane_w, 0.06, deck),
                    Vec2::new(1.0 / lane_w, 0.5),
                    w,
                ),
                &Tf3::at(cx, -0.03, -(deck_from + deck * 0.5)),
            );
            approach.extend(
                &slab(
                    Vec3::new(pitch, 0.06, APPROACH),
                    Vec2::new(1.0 / pitch, 0.6),
                    w,
                ),
                &Tf3::at(cx, -0.03, APPROACH * 0.5),
            );
            darkw.extend(
                &slab(Vec3::new(lane_w, 0.004, 0.03), Vec2::ONE, w),
                &Tf3::at(cx, 0.001, 0.0),
            );
            // The range-finder arrows, inlaid 15 ft down.
            for i in 0..7 {
                let x = (i as f32 - 3.0) * 0.127;
                let d = 4.6 + (3.0 - (i as f32 - 3.0).abs()) * 0.3;
                darkw.extend(&arrow(), &Tf3::at(cx + x, 0.002, -d));
            }
            // Gutters, cappings, kickbacks by the pins.
            for s in [-1.0f32, 1.0] {
                gut.extend(
                    &slab(Vec3::new(GUTTER, 0.02, DECK_END), Vec2::ONE, w),
                    &Tf3::at(cx + s * (LANE_HALF + GUTTER * 0.5), -0.09, -DECK_END * 0.5),
                );
                darkw.extend(
                    &slab(Vec3::new(0.06, 0.09, DECK_END + 0.3), Vec2::ONE, w),
                    &Tf3::at(cx + s * (WALL - 0.03), -0.035, -(DECK_END + 0.3) * 0.5),
                );
                darkw.extend(
                    &block(Vec3::new(0.08, 0.55, 2.8), Vec2::ONE, w),
                    &Tf3::at(cx + s * (WALL + 0.04), -0.1, -(HEAD_PIN + 0.9)),
                );
            }
            // The pit behind the deck, and its dark curtain.
            pits.extend(
                &slab(Vec3::new(pitch, 0.4, 1.2), Vec2::ONE, w),
                &Tf3::at(cx, -0.25, -(DECK_END + 0.6)),
            );
            pits.extend(
                &block(Vec3::new(pitch, 1.0, 0.1), Vec2::ONE, w),
                &Tf3::at(cx, -0.1, -(DECK_END + 1.2)),
            );
            if house {
                for i in 0..10 {
                    let p = spot(i);
                    house_pins.extend(&pin_m, &Tf3::at(cx + p.x, 0.0, -p.y));
                }
            }
        }
        // Between the pairs, and beside the outer lanes: the capping runs on
        // as a low wooden divider; the walls beyond.
        for x in [0.0f32, -2.27, 2.27] {
            let wide = if x == 0.0 { 1.06 } else { 0.2 };
            darkw.extend(
                &slab(Vec3::new(wide, 0.1, DECK_END + 0.3), Vec2::ONE, w),
                &Tf3::at(x, -0.03, -(DECK_END + 0.3) * 0.5),
            );
        }
        // The ball return between the lanes in play: a console and its hood.
        darkw.extend(
            &block(Vec3::new(0.8, 0.55, 2.0), Vec2::ONE, w),
            &Tf3::at(0.0, 0.0, 1.9),
        );
        darkw.extend(
            &block(Vec3::new(0.6, 0.32, 0.5), Vec2::ONE, w),
            &Tf3::at(0.0, 0.55, 2.6),
        );
        let mut chrome_m = Mesh3::new();
        for s in [-1.0f32, 1.0] {
            chrome_m.extend(
                &tint(Mesh3::cylinder(0.018, 1.5, 8), w),
                &Tf3::at(s * 0.24, 0.6, 1.95)
                    .rotated(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            );
        }
        // The room: carpet, walnut walls, ceiling; the masking unit over the
        // pins with its starbursts; a red vinyl settee behind the approach.
        let mut floor = Mesh3::new();
        floor.extend(
            &slab(
                Vec3::new(ALLEY_HALF_W * 2.0, 0.02, 34.0),
                Vec2::splat(0.7),
                w,
            ),
            &Tf3::at(0.0, -0.13, -8.0),
        );
        let mut walls = Mesh3::new();
        let len = 30.0;
        for s in [-1.0f32, 1.0] {
            walls.extend(
                &slab(Vec3::new(0.2, CEILING + 0.2, len), Vec2::new(0.5, 0.5), w),
                &Tf3::at(s * ALLEY_HALF_W, CEILING * 0.5 - 0.12, 9.0 - len * 0.5),
            );
        }
        walls.extend(
            &slab(
                Vec3::new(ALLEY_HALF_W * 2.0, CEILING + 0.2, 0.2),
                Vec2::new(0.5, 0.5),
                w,
            ),
            &Tf3::at(0.0, CEILING * 0.5 - 0.12, -(DECK_END + 1.5)),
        );
        walls.extend(
            &slab(
                Vec3::new(ALLEY_HALF_W * 2.0, CEILING + 0.2, 0.2),
                Vec2::new(0.5, 0.5),
                w,
            ),
            &Tf3::at(0.0, CEILING * 0.5 - 0.12, 9.0),
        );
        let mut ceil = Mesh3::new();
        ceil.extend(
            &slab(Vec3::new(ALLEY_HALF_W * 2.0, 0.2, len), Vec2::ONE, w),
            &Tf3::at(0.0, CEILING, 9.0 - len * 0.5),
        );
        let mut mask = Mesh3::new();
        mask.extend(
            &slab(
                Vec3::new(ALLEY_HALF_W * 2.0, 1.5, 0.2),
                Vec2::new(0.25, 0.66),
                w,
            ),
            &Tf3::at(0.0, 1.75, MASK_Z),
        );
        walls.extend(
            &slab(
                Vec3::new(ALLEY_HALF_W * 2.0, 1.4, 0.2),
                Vec2::new(0.5, 0.5),
                w,
            ),
            &Tf3::at(0.0, 3.25, MASK_Z - 0.3),
        );
        let mut stars = Mesh3::new();
        for k in 0..7 {
            let x = (k as f32 - 3.0) * 1.25;
            stars.extend(
                &mesh::starburst(0.26, 8, w),
                &Tf3::at(x, 2.0, MASK_Z + 0.11),
            );
        }
        let mut seats = Mesh3::new();
        seats.extend(
            &block(Vec3::new(4.2, 0.45, 0.8), Vec2::ONE, w),
            &Tf3::at(0.0, -0.12, 6.4),
        );
        seats.extend(
            &block(Vec3::new(4.2, 0.75, 0.2), Vec2::ONE, w),
            &Tf3::at(0.0, -0.12, 6.85),
        );
        let mut shades = Mesh3::new();
        let mut bulbs = Mesh3::new();
        let bulb_m = tint(Mesh3::sphere(0.1, 12, 8), w);
        for z in [2.0f32, -3.5, -9.0, -14.5] {
            for x in [-2.6f32, 0.0, 2.6] {
                let y = 2.95;
                shades.extend(
                    &mesh::lamp_shade(0.32, 0.3, CEILING - y - 0.3),
                    &Tf3::at(x, y, z),
                );
                bulbs.extend(&bulb_m, &Tf3::at(x, y + 0.02, z));
            }
        }

        // ---- the rec room (table tennis) -------------------------------------
        let o = Vec3::new(TT_X, 0.0, 0.0);
        let at = |x: f32, y: f32, z: f32| Tf3::at_v(o + Vec3::new(x, y, z));
        floor.extend(
            &slab(Vec3::new(9.0, 0.02, 12.0), Vec2::splat(0.7), w),
            &at(0.0, -0.01, 0.0),
        );
        let room_h = 3.6;
        for s in [-1.0f32, 1.0] {
            walls.extend(
                &slab(Vec3::new(0.2, room_h, 12.0), Vec2::new(0.5, 0.5), w),
                &at(s * 4.4, room_h * 0.5, 0.0),
            );
            walls.extend(
                &slab(Vec3::new(9.0, room_h, 0.2), Vec2::new(0.5, 0.5), w),
                &at(0.0, room_h * 0.5, s * 6.0),
            );
            seats.extend(
                &block(Vec3::new(0.8, 0.45, 2.6), Vec2::ONE, w),
                &at(s * 3.7, 0.0, 0.0),
            );
            seats.extend(
                &block(Vec3::new(0.2, 0.75, 2.6), Vec2::ONE, w),
                &at(s * 4.15, 0.0, 0.0),
            );
        }
        ceil.extend(
            &slab(Vec3::new(9.0, 0.2, 12.0), Vec2::ONE, w),
            &at(0.0, room_h, 0.0),
        );
        for z in [-0.75f32, 0.75] {
            let y = 2.45;
            shades.extend(
                &mesh::lamp_shade(0.36, 0.32, room_h - y - 0.32),
                &at(0.0, y, z),
            );
            bulbs.extend(&bulb_m, &at(0.0, y + 0.02, z));
        }
        // The table: green top, white lines, net and posts, steel legs.
        let mut table = Mesh3::new();
        table.extend(
            &slab(Vec3::new(1.525, 0.03, 2.74), Vec2::ONE, w),
            &at(0.0, TABLE_TOP - 0.015, 0.0),
        );
        let mut lines = Mesh3::new();
        let ly = TABLE_TOP + 0.001;
        for s in [-1.0f32, 1.0] {
            lines.extend(
                &slab(Vec3::new(1.525, 0.002, 0.02), Vec2::ONE, w),
                &at(0.0, ly, s * 1.36),
            );
            lines.extend(
                &slab(Vec3::new(0.02, 0.002, 2.74), Vec2::ONE, w),
                &at(s * 0.752, ly, 0.0),
            );
        }
        lines.extend(
            &slab(Vec3::new(0.006, 0.002, 2.74), Vec2::ONE, w),
            &at(0.0, ly, 0.0),
        );
        lines.extend(
            &slab(Vec3::new(1.83, 0.012, 0.012), Vec2::ONE, w),
            &at(0.0, TABLE_TOP + 0.1525, 0.0),
        );
        let mut legs = Mesh3::new();
        for (x, z) in [(-0.62f32, -1.1f32), (0.62, -1.1), (-0.62, 1.1), (0.62, 1.1)] {
            legs.extend(
                &block(Vec3::new(0.05, TABLE_TOP - 0.03, 0.05), Vec2::ONE, w),
                &at(x, 0.0, z),
            );
        }
        for s in [-1.0f32, 1.0] {
            legs.extend(
                &block(Vec3::new(0.025, 0.17, 0.025), Vec2::ONE, w),
                &at(s * 0.9, TABLE_TOP - 0.02, 0.0),
            );
        }
        legs.extend(
            &slab(Vec3::new(1.3, 0.04, 0.04), Vec2::ONE, w),
            &at(0.0, TABLE_TOP - 0.06, 1.1),
        );
        legs.extend(
            &slab(Vec3::new(1.3, 0.04, 0.04), Vec2::ONE, w),
            &at(0.0, TABLE_TOP - 0.06, -1.1),
        );
        let mut net_m = Mesh3::new();
        net_m.extend(
            &tint(Mesh3::quad(1.83, 0.1525), w),
            &at(0.0, TABLE_TOP + 0.076, 0.0),
        );
        // On the walls: a dartboard at each end, a striped poster each side.
        let mut darts = Mesh3::new();
        let mut rings = Mesh3::new();
        let mut posters = Mesh3::new();
        for s in [-1.0f32, 1.0] {
            let face = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 * -s);
            darts.extend(
                &tint(Mesh3::cylinder(0.24, 0.04, 24), w),
                &at(s * 2.6, 1.75, s * -5.88).rotated(face),
            );
            rings.extend(
                &tint(Mesh3::cylinder(0.16, 0.045, 24), w),
                &at(s * 2.6, 1.75, s * -5.88).rotated(face),
            );
            posters.extend(
                &slab(Vec3::new(0.9, 1.25, 0.02), Vec2::new(1.0, 0.8), w),
                &at(s * -2.4, 1.5, s * -5.89),
            );
        }

        // ---- upload, one draw per material -------------------------------------
        let put = |ctx: &mut Ctx, m: &Mesh3, mat: MaterialId| {
            if !m.idx.is_empty() {
                let id = ctx.mesh3d(m);
                ctx.spawn3d(Some(id), Some(mat), None, Tf3::IDENTITY);
            }
        };
        put(ctx, &lanes, lane_mat);
        put(ctx, &decks, deck_mat);
        put(ctx, &approach, approach_mat);
        put(ctx, &darkw, dark_wood);
        put(ctx, &gut, gutter);
        put(ctx, &pits, pit);
        put(ctx, &house_pins, house_pin);
        put(ctx, &chrome_m, chrome);
        put(ctx, &floor, carpet_mat);
        put(ctx, &walls, wall_mat);
        put(ctx, &ceil, ceiling);
        put(ctx, &mask, mask_mat);
        put(ctx, &stars, star);
        put(ctx, &seats, vinyl);
        put(ctx, &shades, shade_mat);
        put(ctx, &bulbs, bulb);
        put(ctx, &table, felt);
        put(ctx, &lines, chalk);
        put(ctx, &legs, steel);
        put(ctx, &net_m, net);
        put(ctx, &darts, dart);
        put(ctx, &rings, dart_ring);
        put(ctx, &posters, poster);
        // The ball return's rack: the house balls (not a player's colour).
        let ball_mesh = ctx.mesh3d(&mesh::ball(crate::physics::BALL_R));
        for (k, c) in [0x2a8c8a, 0xd9822b, 0x6b4a8a].into_iter().enumerate() {
            let m = ctx.material3d(&Pbr {
                base: hexc(c),
                roughness: 0.15,
                reflectance: 0.75,
                ..Pbr::default()
            });
            ctx.spawn3d(
                Some(ball_mesh),
                Some(m),
                None,
                Tf3::at(0.0, 0.66, 1.15 + k as f32 * 0.23),
            );
        }
        let pin_mesh = ctx.mesh3d(&pin_m);
        // The night's mural over the masking unit: a ringed planet.
        let planet_mesh = ctx.mesh3d(&tint(Mesh3::sphere(1.0, 28, 18), w));
        let ring_mesh = ctx.mesh3d(&tint(Mesh3::cylinder(1.5, 0.03, 48), w));
        let at = Vec3::new(-2.6, 3.25, MASK_Z - 0.15);
        let mural = vec![
            ctx.spawn3d(
                Some(planet_mesh),
                Some(planet),
                None,
                Tf3 {
                    pos: at,
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(0.62, 0.62, 0.08),
                },
            ),
            ctx.spawn3d(
                Some(ring_mesh),
                Some(ring_m),
                None,
                Tf3 {
                    pos: at,
                    rot: Quat::from_rotation_x(1.25) * Quat::from_rotation_z(0.3),
                    scale: Vec3::new(1.0, 1.0, 0.04),
                },
            ),
        ];
        for &n in &mural {
            ctx.set_visible(n, false);
        }

        let kit = Kit {
            walls: wall_mat,
            carpet: carpet_mat,
            boards: approach_mat,
            band: mask_mat,
            star,
            shade: shade_mat,
            bulb,
            vinyl,
            dark_wood,
            chrome,
            ceiling,
            felt,
            chalk,
            steel,
            planet: (planet_mesh, planet),
            planet_ring: (ring_mesh, ring_m),
        };
        let mut world = World {
            mats,
            pin_mesh,
            ball_mesh,
            sun: None,
            points: Vec::new(),
            place: Place::Alley,
            themes,
            mural,
            night: false,
            kit,
            gym_spots: [Vec3::ZERO; 2],
            golf_spots: [Vec3::ZERO; 2],
        };
        world.apply_tier(ctx, tier);
        world
    }

    /// A material with a day look and a Glow Night look (it follows the
    /// lights chip with the rest of the lounge).
    pub fn themed(&mut self, ctx: &mut Ctx, day: Pbr, night: Pbr) -> MaterialId {
        let id = ctx.material3d(if self.night { &night } else { &day });
        self.themes.push((id, day, night));
        id
    }

    /// A night-only glow (the rooms' murals): seen only with the lights
    /// down.
    pub fn night_only(&mut self, ctx: &mut Ctx, n: Node) {
        ctx.set_visible(n, self.night);
        self.mural.push(n);
    }

    /// Where the lamps' point lights hang in the gym or the putting room
    /// (their games move them with the camera).
    pub fn set_spots(&mut self, ctx: &mut Ctx, place: Place, spots: [Vec3; 2]) {
        match place {
            Place::Gym => self.gym_spots = spots,
            Place::Golf => self.golf_spots = spots,
            _ => return,
        }
        if self.place == place {
            for (k, &n) in self.points.iter().enumerate() {
                ctx.set_transform3d(n, Tf3::at_v(spots[k % 2]));
            }
        }
    }

    /// The lights down (Cosmic Glow) or up: every material's look, the
    /// mural, the ambient light, fog, grade, sun and lamps. Phone-safe: no
    /// lights are added; the night glows by emission (and bloom).
    pub fn set_night(&mut self, ctx: &mut Ctx, on: bool, tier: &Tier) {
        self.night = on;
        for (id, day, night) in &self.themes {
            ctx.set_material3d(*id, if on { night } else { day });
        }
        for &n in &self.mural {
            ctx.set_visible(n, on);
        }
        self.apply_tier(ctx, tier);
    }

    /// The quality tier's settings: the scene's resolution and MSAA, post,
    /// the sun's shadow and the lamps' point lights.
    pub fn apply_tier(&mut self, ctx: &mut Ctx, t: &Tier) {
        let night = self.night;
        if night {
            ctx.scene3d(&Scene3d {
                msaa: t.msaa,
                render_scale: t.render_scale,
                sharpen: 0.3,
                clear: hexc(0x05020c),
            });
            ctx.post3d(&Post {
                tonemap: op::TONEMAP_TONY,
                exposure_ev: 0.6,
                bloom: t.bloom + 0.14,
                bloom_boost: 0.8,
                ..Post::default()
            });
            ctx.ambient3d(hexc(0x5a48c0), 110.0);
            ctx.fog3d(
                &Fog::Exp {
                    color: hexc(0x12062a),
                    density: 0.018,
                },
                None,
            );
            ctx.grade3d(&Grade {
                contrast: 1.15,
                saturation: 1.3,
                vignette: 0.5,
                ..Grade::default()
            });
        } else {
            ctx.scene3d(&Scene3d {
                msaa: t.msaa,
                render_scale: t.render_scale,
                sharpen: 0.3,
                clear: hexc(0x1a120c),
            });
            ctx.post3d(&Post {
                tonemap: op::TONEMAP_TONY,
                exposure_ev: 0.9,
                bloom: t.bloom,
                ..Post::default()
            });
            ctx.ambient3d(hexc(0xffe6c8), 480.0);
            ctx.fog3d(
                &Fog::Exp {
                    color: hexc(0x3a2a1e),
                    density: 0.012,
                },
                None,
            );
            ctx.grade3d(&Grade {
                gain: Vec3::new(1.04, 1.0, 0.94),
                contrast: 1.08,
                saturation: 1.12,
                vignette: 0.38,
                tint: lin(hexc(0xfff0dc), 1.0),
                ..Grade::default()
            });
        }
        if let Some(s) = self.sun.take() {
            ctx.despawn(s);
        }
        let mut sun = if night {
            Light::sun(hexc(0x9b8cff), 260.0, t.shadows)
        } else {
            Light::sun(hexc(0xffe2c0), 1800.0, t.shadows)
        };
        sun.shadow_distance = t.shadow_distance.max(1.0);
        self.sun = Some(ctx.light3d(&sun, None, Tf3::looking_dir(Vec3::new(0.1, -1.0, -0.2))));
        for p in self.points.drain(..) {
            ctx.despawn(p);
        }
        for _ in 0..t.points {
            let n = if night {
                ctx.light3d(
                    &Light::point(hexc(0xa080ff), 1.2e5, 10.0),
                    None,
                    Tf3::IDENTITY,
                )
            } else {
                ctx.light3d(
                    &Light::point(hexc(0xffbf7a), 2.2e5, 12.0),
                    None,
                    Tf3::IDENTITY,
                )
            };
            self.points.push(n);
        }
        let place = self.place;
        self.place = if place == Place::Alley {
            Place::Table
        } else {
            Place::Alley
        };
        self.go(ctx, place);
    }

    /// The camera's room: the lamps' point lights hang there.
    pub fn go(&mut self, ctx: &mut Ctx, place: Place) {
        if self.place == place {
            return;
        }
        self.place = place;
        let spots: [Vec3; 2] = match place {
            // Down the lanes, not over the bowlers (their sheen on the oiled
            // boards would sit at the bowler's feet).
            Place::Alley => [Vec3::new(0.0, 3.2, -6.0), Vec3::new(0.0, 3.2, -15.0)],
            Place::Table => [Vec3::new(TT_X, 2.4, 0.0), Vec3::new(TT_X, 2.6, 3.5)],
            Place::Gym => self.gym_spots,
            Place::Golf => self.golf_spots,
        };
        for (k, &n) in self.points.iter().enumerate() {
            ctx.set_transform3d(n, Tf3::at_v(spots[k % 2]));
        }
    }
}

/// An inlaid range-finder arrow on the lane (pointing down it).
fn arrow() -> Mesh3 {
    let mut m = Mesh3::new();
    let c = Color::WHITE;
    let a = m.vertex(
        Vec3::new(0.0, 0.0, -0.09),
        Vec3::Y,
        Some(Vec2::ZERO),
        Some(c),
    );
    let b = m.vertex(
        Vec3::new(-0.03, 0.0, 0.05),
        Vec3::Y,
        Some(Vec2::ZERO),
        Some(c),
    );
    let d = m.vertex(
        Vec3::new(0.03, 0.0, 0.05),
        Vec3::Y,
        Some(Vec2::ZERO),
        Some(c),
    );
    m.tri(a, b, d);
    m
}

/// The cameras.
pub mod cams {
    use super::*;

    /// One lane full screen, from behind and above its bowler (the style
    /// still's solo framing): `side`'s lane in the middle.
    pub fn solo(side: usize) -> Camera3 {
        let x = LANE_X[side];
        Camera3 {
            fov_y_deg: 36.0,
            ..Camera3::looking_at(
                Vec3::new(x - 0.3, 2.75, 6.7),
                Vec3::new(x + 0.05, 0.3, -14.0),
            )
        }
    }

    /// Both lanes, the camera between them: each bowler over their own
    /// lane, centred in their half of the screen.
    pub fn duo() -> Camera3 {
        Camera3 {
            fov_y_deg: 40.0,
            ..Camera3::looking_at(Vec3::new(0.0, 2.5, 4.6), Vec3::new(0.0, 0.25, -14.0))
        }
    }

    /// Both lanes, pushed `k` of the way down the middle towards the pins
    /// (straight ahead only: the picture stays centred).
    pub fn duo_pushed(k: f32) -> Camera3 {
        let a = duo();
        if k <= 0.001 {
            return a;
        }
        let k = k * k * (3.0 - 2.0 * k);
        let b = Camera3::looking_at(
            Vec3::new(0.0, 1.8, -7.0),
            Vec3::new(0.0, 0.2, -(HEAD_PIN + 0.4)),
        );
        Camera3 {
            pos: a.pos.lerp(b.pos, k),
            rot: a.rot.slerp(b.rot, k),
            ..a
        }
    }

    /// One lane, pushed `k` (0..1) of the way down towards the pins (the
    /// ball rolling): from behind the bowler to low over the lane's far end.
    pub fn pushed(side: usize, k: f32) -> Camera3 {
        let a = solo(side);
        if k <= 0.001 {
            return a;
        }
        let x = LANE_X[side];
        let b = Camera3 {
            fov_y_deg: 34.0,
            ..Camera3::looking_at(
                Vec3::new(x - 0.1, 1.55, -7.5),
                Vec3::new(x, 0.15, -(HEAD_PIN + 0.4)),
            )
        };
        let k = k * k * (3.0 - 2.0 * k);
        // A little up on the way, over the bowler's head and under the lamps
        // (their shades hang from 2.95 m): never through either.
        let arc = Vec3::new(0.0, 0.32, 0.0) * (k * std::f32::consts::PI).sin();
        Camera3 {
            pos: a.pos.lerp(b.pos, k) + arc,
            rot: a.rot.slerp(b.rot, k),
            fov_y_deg: a.fov_y_deg + (b.fov_y_deg - a.fov_y_deg) * k,
            ..a
        }
    }

    /// The close-up of the pin action: low beside the deck, looking at the
    /// rack.
    pub fn pins(side: usize) -> Camera3 {
        let x = LANE_X[side];
        Camera3 {
            fov_y_deg: 30.0,
            ..Camera3::looking_at(
                Vec3::new(x + 0.3, 0.62, -(HEAD_PIN - 1.9)),
                Vec3::new(x, 0.12, -(HEAD_PIN + 0.35)),
            )
        }
    }

    /// The pack's menu: down the alley from behind the settee, drifting.
    pub fn menu(t: f32) -> Camera3 {
        let sway = (t * 0.12).sin();
        Camera3 {
            fov_y_deg: 42.0,
            ..Camera3::looking_at(
                Vec3::new(sway * 1.2, 2.4, 8.2),
                Vec3::new(sway * 0.4, 0.9, -18.0),
            )
        }
    }
}
