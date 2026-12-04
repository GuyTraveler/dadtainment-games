//! The temple's inside on screen: rooms and halls of the region's stone,
//! lit by torches, built on the title screen with the rest of the level.
//!
//! - Every room and hall is its own node, drawn only within reach of the
//!   group (the fog takes the rest), and only the torches nearest the
//!   group are lit (the quality tier says how many).
//! - The guide light: a glowing wisp in the doorway that leads on (and it
//!   floats ahead along a hall); glowing footprints show the way when the
//!   exploration says so (temple.rs `hint`).
//! - Secret doors rise; the treasure chest's lid opens; discoveries in the
//!   dead ends (an animal stone, a cache, a mural, a map) wake slowly
//!   when found, each its own way (reveal.rs stages the light): the
//!   animal stone's gem eyes open and it stirs in character, the mural's tiles unfold, the map unrolls and light
//!   traces its paths, the cache's relics rise in a ring; a cracked wall's
//!   cracks glow before it sinks; a room's carvings light along the frieze;
//!   the treasure wakes in a shaft of light.
//! - The region's dress: roots and moss in the jungle, gold hieroglyph
//!   bands in the desert, icicles in the ice monastery.

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::art::{self, Mb, Palette};
use crate::course::Rand;
use crate::quality::Tier;
use crate::region::Region;
use crate::reveal::{self, Glint, Show, Stages, ease};
use crate::temple::{
    At, DOOR_AT, DOOR_SECS, Explore, Find, GATE_LEAD, Gate, HALL_HALF, Maze, PASSAGE_SECS, Party,
    RoomKind, TREASURE_SECS, dir_vec, relic_d,
};
use crate::world::{Mats, particle};

/// A cracked wall over a hidden doorway (its cracks' glow is a child: it
/// sinks with it): its hall, the wall, where it stands, its turn, seconds
/// since the torch found it.
struct Cracked {
    hall: usize,
    wall: Node,
    pos: Vec3,
    rot: Quat,
    t: f32,
}

/// The animal stone (`Find::Idol` in the rules): a carved animal in the
/// region's own stone that wakes in character. Its body (the root), its
/// eyes (inlaid gems: they open), its moving parts with their rest
/// transforms (the parrot's head and wings; the fox's head and ears; the
/// owl's head), where it stands, its turn, and which animal.
struct Idol {
    node: Node,
    eyes: Node,
    eyes_rest: Tf3,
    parts: Vec<(Node, Tf3)>,
    pos: Vec3,
    rot: Quat,
    region: Region,
}

/// The old map: the sheet (scaled along as it unrolls), the roll at its
/// edge, the sheet's left edge, its turn, its length, and the path drawn
/// on it (sheet-local x 0..1, y across).
struct MapProp {
    sheet: Node,
    roll: Node,
    edge: Vec3,
    rot: Quat,
    len: f32,
    path: Vec<Vec2>,
}

/// The treasure: its room, the chest's foot, its turn, the gem (it rises
/// out of the chest), its spin.
struct Treasure {
    room: usize,
    base: Vec3,
    gem: Node,
    spin: f32,
}

/// The mirror statue at the treasure's door: the statue (it turns), the
/// sunbeam in from the ceiling, the beam it sends on, and the door's gem.
struct Mirror {
    hall: usize,
    statue: Node,
    pos: Vec3,
    /// The plan direction from the mirror to the gem (angle 0 + target).
    to_gem: f32,
    gem_dist: f32,
    beam: Node,
    gem_mat: MaterialId,
    target: f32,
}

/// Where the temple's floor plan sits in the world: away from the run
/// (which is hidden while inside), below and behind it, but near the
/// origin: the stone shader's noise loses precision far out (streaks at
/// x = 4000).
pub const ORIGIN: Vec3 = Vec3::new(0.0, -200.0, 300.0);
const ROOM_H: f32 = 5.0;
const HALL_H: f32 = 3.8;
const WALL: f32 = 0.4;
/// Rooms and halls further than this from the group are not drawn.
const DRAW: f32 = 42.0;

/// A point on the plan, `y` up, in the world.
pub fn world(p: Vec2, y: f32) -> Vec3 {
    ORIGIN + Vec3::new(p.x, y, p.y)
}

/// The plan direction as a world direction (flat).
pub fn world_dir(d: Vec2) -> Vec3 {
    Vec3::new(d.x, 0.0, d.y)
}

/// The yaw that turns a body facing -Z (an avatar seen from behind) to
/// face along plan direction `d`.
pub fn yaw_of(d: Vec2) -> f32 {
    (-d.x).atan2(-d.y)
}

struct Piece {
    centre: Vec3,
    nodes: Vec<(Node, usize)>,
    shown: bool,
}

pub struct Temple3d {
    pieces: Vec<Piece>,
    torches: Vec<(Vec3, Node)>,
    lit: Vec<bool>,
    /// Puzzle doors: hall, slab, where it stands, its turn.
    doors: Vec<(usize, Node, Vec3, Quat)>,
    /// The torch door's hidden switch: hall, dark plate, lit plate.
    switches: Vec<(usize, Node, Node)>,
    mirror: Option<Mirror>,
    /// The switch's place and the way it faces (by hall).
    switch_at: Vec<(usize, Vec3, Vec3)>,
    cracked: Vec<Cracked>,
    /// The discoveries' light (reveal.rs).
    stages: Stages,
    idol: Option<Idol>,
    /// The mural: its room, its tiles (per colour: the group, their places).
    mural: Option<(usize, Vec<(Node, Vec<Tf3>)>)>,
    map: Option<MapProp>,
    /// The secret cache: its room, its relics (they rise), the pile.
    cache: Option<(usize, Node, Vec3)>,
    treasure: Option<Treasure>,
    /// The glyphs round each junction's frieze (lit by torchlight).
    friezes: Vec<(usize, Vec<Glint>)>,
    /// Seconds each room has been lit (its corners' relics rise).
    lit_t: Vec<f32>,
    /// The animal stone's eyes and the cracks' glow (their brightness changes).
    eye_mat: MaterialId,
    crack_mat: MaterialId,
    /// Relics in a junction's dark corners: room, instances, their places.
    corners: Vec<(usize, Node, Vec<Tf3>)>,
    /// The finds' and the treasure's reveal times last posed (idol, mural,
    /// map, cache, treasure).
    posed: [f32; 5],
    bats: Node,
    bats_t: f32,
    /// Hall relics: hall, instances, their transforms.
    relics: Vec<(usize, Node, Vec<Tf3>)>,
    /// The guide light, one per party.
    wisps: [(Node, Node); 2],
    wisp_pos: [Vec3; 2],
    steps_mesh: MeshId,
    /// The footprints per party: the hall they show, their node.
    steps: [Option<(usize, Node)>; 2],
    lid: Node,
    lid_base: Vec3,
    lid_rot: Quat,
    treasure_light: Node,
    sparkle: Node,
    gem: MeshId,
    /// Golden twinkles (a caught relic, a discovery): node, age, where.
    bursts: Vec<(Node, f32, Vec3)>,
    /// The bat flock's flight past the camera: from, to, the camera.
    flight: Option<(Vec3, Vec3, Vec3)>,
    /// Where the cameras are this frame (lib.rs): the guide light fades
    /// away near one, never a glaring disc across the lens.
    cams: Vec<Vec3>,
    relic_mat: MaterialId,
    glow_mat: MaterialId,
    finds: Vec<(usize, Vec3)>,
    all: Vec<Node>,
    region: Region,
    pub tris: usize,
}

impl Temple3d {
    pub fn new(ctx: &mut Ctx, maze: &Maze, mats: &Mats, pal: &Palette) -> Temple3d {
        let region = maze.region;
        // The inside's own stone: weathered grey-green, sandstone, blue.
        let inner = interior(pal, region);
        let pal = &inner;
        let mut t = Temple3d {
            pieces: Vec::new(),
            torches: Vec::new(),
            lit: Vec::new(),
            doors: Vec::new(),
            switches: Vec::new(),
            mirror: None,
            switch_at: Vec::new(),
            cracked: Vec::new(),
            stages: Stages::new(ctx, region, 3, 3.0e5),
            idol: None,
            mural: None,
            map: None,
            cache: None,
            treasure: None,
            friezes: Vec::new(),
            lit_t: vec![0.0; maze.rooms.len()],
            eye_mat: ctx.material3d(&Pbr {
                base: Color::linear_rgba(0.0, 0.0, 0.0, 1.0),
                unlit: true,
                double_sided: true,
                ..Pbr::default()
            }),
            crack_mat: ctx.material3d(&Pbr {
                base: Color::linear_rgba(0.0, 0.0, 0.0, 1.0),
                unlit: true,
                double_sided: true,
                ..Pbr::default()
            }),
            corners: Vec::new(),
            posed: [-1.0; 5],
            bats: Node(0),
            bats_t: -1.0,
            relics: Vec::new(),
            wisps: [(Node(0), Node(0)); 2],
            wisp_pos: [ORIGIN; 2],
            steps_mesh: MeshId(0),
            steps: [None, None],
            lid: Node(0),
            lid_base: ORIGIN,
            lid_rot: Quat::IDENTITY,
            treasure_light: Node(0),
            sparkle: Node(0),
            gem: ctx.mesh3d(&art::gem().m),
            bursts: Vec::new(),
            flight: None,
            cams: Vec::new(),
            relic_mat: mats.relic,
            glow_mat: mats.glow,
            finds: Vec::new(),
            all: Vec::new(),
            region,
            tris: 0,
        };
        let mut r = Rand(region.index() as u32 * 31 + 5);
        let flame = Vec3::new(6.0, 2.8, 0.7);
        // Warm torchlight everywhere (against the cool shadow: apply_air).
        let torch_col = match region {
            Region::Snow => Color::srgb(1.0, 0.78, 0.55),
            _ => Color::srgb(1.0, 0.68, 0.38),
        };
        let carve = pal.stone[2] * 1.15;
        let deep = pal.stone[1] * 0.45;
        // ---- rooms ----
        for (ri, room) in maze.rooms.iter().enumerate() {
            let c = room.pos();
            let h = room.half();
            let height = if room.kind == RoomKind::Treasure {
                ROOM_H + 1.5
            } else {
                ROOM_H
            };
            let (mut stone, mut gold, mut glow, mut ice, mut leaves) =
                (Mb::new(), Mb::new(), Mb::new(), Mb::new(), Mb::new());
            stone.seg = 2.0;
            let at = |x: f32, y: f32, z: f32| world(c, 0.0) + Vec3::new(x, y, z);
            // The floor (flagstones) and the ceiling.
            for i in 0..4 {
                for j in 0..4 {
                    let q = h / 2.0;
                    let (x, z) = (-h + q * (2 * i + 1) as f32, -h + q * (2 * j + 1) as f32);
                    stone.plain_box(
                        at(x, -0.2, z),
                        Vec3::new(q - 0.03, 0.2, q - 0.03),
                        Quat::IDENTITY,
                        pal.stone[(i + j) % 3] * 0.8,
                        Some(pal.moss),
                    );
                }
            }
            stone.plain_box(
                at(0.0, height + 0.3, 0.0),
                Vec3::new(h + WALL, 0.3, h + WALL),
                Quat::IDENTITY,
                pal.stone[1] * 0.6,
                None,
            );
            // The glyphs round a junction's frieze that wake by torchlight.
            let mut frieze: Vec<Glint> = Vec::new();
            // The walls, with a doorway on each side a hall leaves from.
            let mut sides_open = [false; 4];
            for &e in room.exits.iter().chain(room.parent.iter()) {
                let d = if room.parent == Some(e) {
                    (maze.hall_dir(e) + 2) % 4
                } else {
                    maze.hall_dir(e)
                };
                sides_open[d] = true;
            }
            for (d, open) in sides_open.iter().enumerate() {
                let n = dir_vec(d);
                let along = Vec2::new(-n.y, n.x);
                let wc = n * (h + WALL * 0.5);
                let wall_at = |u: f32, y: f32| at(wc.x + along.x * u, y, wc.y + along.y * u);
                let half = |len: f32, hy: f32| {
                    if n.x != 0.0 {
                        Vec3::new(WALL * 0.5, hy, len)
                    } else {
                        Vec3::new(len, hy, WALL * 0.5)
                    }
                };
                if *open {
                    let side = (h - HALL_HALF) * 0.5;
                    for s in [-1.0f32, 1.0] {
                        stone.block(
                            wall_at(s * (HALL_HALF + side), height * 0.5),
                            half(side + WALL * 0.5, height * 0.5),
                            Quat::IDENTITY,
                            pal.stone[0],
                            Some(pal.moss),
                            0.6,
                        );
                    }
                    stone.block(
                        wall_at(0.0, (HALL_H + height) * 0.5),
                        half(HALL_HALF + 0.05, (height - HALL_H) * 0.5),
                        Quat::IDENTITY,
                        pal.stone[2],
                        None,
                        0.6,
                    );
                    // A gold (or stone) lintel over the doorway.
                    let lintel = wall_at(0.0, HALL_H + 0.25) - world_dir(n) * 0.05;
                    if pal.golden {
                        gold.block(
                            lintel,
                            half(HALL_HALF + 0.3, 0.2) + Vec3::splat(0.04),
                            Quat::IDENTITY,
                            pal.gold,
                            None,
                            0.1,
                        );
                    }
                } else {
                    stone.block(
                        wall_at(0.0, height * 0.5),
                        half(h + WALL, height * 0.5),
                        Quat::IDENTITY,
                        pal.stone[0],
                        Some(pal.moss),
                        0.6,
                    );
                    // A torch on a closed wall, and the region's dress.
                    if room.kind != RoomKind::DeadEnd(Find::Mural) || d != maze.room_dir(ri) {
                        // (Beside the relief, lighting it from the side.)
                        let p = wall_at(h - 0.55, 2.3) - world_dir(n) * 0.35;
                        stone.tube(
                            p - Vec3::Y * 0.5,
                            p,
                            0.06,
                            0.09,
                            5,
                            pal.wood,
                            pal.wood,
                            0.0,
                            0.0,
                        );
                        glow_flame(&mut glow, p + Vec3::Y * 0.15, flame);
                    }
                    match region {
                        Region::Desert if pal.golden => {
                            // A band of gold glyphs along the wall.
                            for k in 0..((h * 2.0 / 0.9) as i32) {
                                let u = -h + 0.45 + k as f32 * 0.9;
                                let g = wall_at(u, 3.4) - world_dir(n) * 0.22;
                                gold.block(
                                    g,
                                    Vec3::splat(0.16),
                                    Quat::from_rotation_y(yaw_of(n))
                                        * Quat::from_rotation_z(if k % 2 == 0 {
                                            PI / 4.0
                                        } else {
                                            0.0
                                        }),
                                    pal.gold,
                                    None,
                                    0.1,
                                );
                            }
                        }
                        Region::Jungle => {
                            // Roots and creepers down the wall.
                            for k in 0..4 {
                                let u = r.r(-h + 0.4, h - 0.4);
                                let top = wall_at(u, height - 0.1) - world_dir(n) * 0.25;
                                leaves.leaf(
                                    top,
                                    world_dir(n) * -0.01 + Vec3::new(0.0, 0.0, 0.001),
                                    r.r(1.5, 3.5),
                                    0.12,
                                    -1.0,
                                    0.0,
                                    5,
                                    pal.leaf_dark,
                                    pal.leaf_light,
                                    0.05,
                                    0.4,
                                    0.0,
                                    true,
                                );
                                let _ = k;
                            }
                        }
                        _ => {}
                    }
                    // A carved relief: a framed sun-face (gold in the
                    // desert), deep-cut so the torchlight models it.
                    let inward = -world_dir(n);
                    let hx = |hu: f32, hy: f32, hd: f32| {
                        if n.x != 0.0 {
                            Vec3::new(hd, hy, hu)
                        } else {
                            Vec3::new(hu, hy, hd)
                        }
                    };
                    let on = |u: f32, y: f32, d: f32| wall_at(u, y) + inward * (WALL * 0.5 + d);
                    let spin = |a: f32| Quat::from_axis_angle(world_dir(n), a);
                    let pw = (h * 0.55).min(1.3);
                    let mural =
                        room.kind == RoomKind::DeadEnd(Find::Mural) && d == maze.room_dir(ri);
                    if !mural {
                        stone.plain_box(
                            on(0.0, 1.95, 0.02),
                            hx(pw, 0.95, 0.03),
                            Quat::IDENTITY,
                            deep,
                            None,
                        );
                        for (u, y, hu, hy) in [
                            (0.0, 2.95, pw + 0.08, 0.08),
                            (0.0, 0.95, pw + 0.08, 0.08),
                            (-pw, 1.95, 0.08, 1.0),
                            (pw, 1.95, 0.08, 1.0),
                        ] {
                            stone.plain_box(
                                on(u, y, 0.07),
                                hx(hu, hy, 0.07),
                                Quat::IDENTITY,
                                carve,
                                None,
                            );
                        }
                        let disc = on(0.0, 1.95, 0.09);
                        if region == Region::Desert {
                            gold.plain_box(
                                disc,
                                hx(0.36, 0.36, 0.05),
                                spin(PI / 4.0),
                                pal.gold,
                                None,
                            );
                        } else {
                            stone.plain_box(
                                disc,
                                hx(0.36, 0.36, 0.05),
                                spin(PI / 4.0),
                                carve,
                                None,
                            );
                        }
                        for k in 0..8 {
                            let a = k as f32 / 8.0 * TAU;
                            let (du, dy) = (a.cos() * 0.66, a.sin() * 0.66);
                            stone.plain_box(
                                on(du, 1.95 + dy, 0.06),
                                hx(0.13, 0.04, 0.04),
                                spin(a),
                                carve,
                                None,
                            );
                        }
                        for (u, y, hu, hy) in [
                            (-0.13, 2.03, 0.06, 0.05),
                            (0.13, 2.03, 0.06, 0.05),
                            (0.0, 1.8, 0.14, 0.03),
                        ] {
                            stone.plain_box(
                                on(u, y, 0.15),
                                hx(hu, hy, 0.03),
                                Quat::IDENTITY,
                                deep,
                                None,
                            );
                        }
                    }
                    // A glyph frieze near the top.
                    let mut u = -h + 0.35;
                    let mut k = 0;
                    while u < h - 0.3 {
                        stone.plain_box(
                            on(u, height - 0.75, 0.04),
                            hx(0.15, 0.15, 0.04),
                            spin(if k % 2 == 0 { PI / 4.0 } else { 0.0 }),
                            if k % 3 == 0 {
                                carve
                            } else {
                                pal.stone[0] * 0.8
                            },
                            None,
                        );
                        if room.kind == RoomKind::Junction && k % 2 == 0 {
                            frieze.push(Glint {
                                pos: on(u, height - 0.75, 0.1),
                                face: inward,
                                size: 0.3,
                                at: 0.0,
                            });
                        }
                        u += 0.55;
                        k += 1;
                    }
                    stone.plain_box(
                        on(0.0, height - 0.45, 0.03),
                        hx(h, 0.05, 0.05),
                        Quat::IDENTITY,
                        carve,
                        None,
                    );
                    stone.plain_box(
                        on(0.0, height - 1.05, 0.03),
                        hx(h, 0.05, 0.05),
                        Quat::IDENTITY,
                        carve,
                        None,
                    );
                    match region {
                        Region::Jungle => {
                            // Great roots forcing down through the wall.
                            for k in 0..2 {
                                let u0 = r.r(-h + 0.5, h - 0.5);
                                let mut prev = on(u0, height, 0.1);
                                for s in 1..=5 {
                                    let y = height - s as f32 * height / 5.0;
                                    let next = on(
                                        u0 + (s as f32 * 1.3 + k as f32).sin() * 0.45,
                                        y.max(0.0),
                                        0.12 + 0.1 * (s as f32 * 0.9).sin().abs(),
                                    );
                                    stone.tube(
                                        prev,
                                        next,
                                        0.16 - s as f32 * 0.02,
                                        0.14 - s as f32 * 0.02,
                                        5,
                                        pal.wood * 0.7,
                                        pal.wood * 0.85,
                                        0.0,
                                        0.0,
                                    );
                                    prev = next;
                                }
                            }
                        }
                        Region::Snow => {
                            // Ice crystals grown up the foot of the wall.
                            for _ in 0..4 {
                                let b = on(r.r(-h + 0.4, h - 0.4), 0.0, 0.2);
                                let tip = b
                                    + Vec3::Y * r.r(0.5, 1.1)
                                    + inward * r.r(0.1, 0.35)
                                    + Vec3::new(r.r(-0.15, 0.15), 0.0, r.r(-0.15, 0.15));
                                ice.tube(
                                    b,
                                    tip,
                                    r.r(0.1, 0.16),
                                    0.01,
                                    5,
                                    Vec3::new(0.6, 0.8, 1.0),
                                    Vec3::new(0.9, 0.97, 1.0),
                                    0.0,
                                    0.0,
                                );
                            }
                        }
                        Region::Desert => {}
                    }
                }
            }
            // A stepped ceiling: two inset tiers.
            for (k, inset) in [(0, 0.0f32), (1, 0.7)] {
                let y = height - 0.12 - k as f32 * 0.22;
                let w = h - inset;
                for (dx, dz, hx, hz) in [
                    (0.0, -w, w, 0.25),
                    (0.0, w, w, 0.25),
                    (-w, 0.0, 0.25, w),
                    (w, 0.0, 0.25, w),
                ] {
                    stone.plain_box(
                        at(dx, y, dz),
                        Vec3::new(hx, 0.12, hz),
                        Quat::IDENTITY,
                        pal.stone[1] * 0.75,
                        None,
                    );
                }
            }
            // Pillars in the corners, with bases and capitals (gold in
            // golden looks); roots wind round them in the jungle.
            if !matches!(room.kind, RoomKind::DeadEnd(_)) {
                for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let p = at(sx * (h - 0.55), 0.0, sz * (h - 0.55));
                    stone.block(
                        p + Vec3::Y * height * 0.5,
                        Vec3::new(0.34, height * 0.5, 0.34),
                        Quat::IDENTITY,
                        pal.stone[2],
                        Some(pal.moss),
                        0.8,
                    );
                    stone.plain_box(
                        p + Vec3::Y * 0.15,
                        Vec3::new(0.48, 0.15, 0.48),
                        Quat::IDENTITY,
                        carve,
                        None,
                    );
                    for k in 0..3 {
                        stone.plain_box(
                            p + Vec3::Y * (0.9 + k as f32 * 1.1),
                            Vec3::new(0.37, 0.05, 0.37),
                            Quat::IDENTITY,
                            deep,
                            None,
                        );
                    }
                    if pal.golden {
                        gold.block(
                            p + Vec3::Y * (height - 0.35),
                            Vec3::new(0.5, 0.18, 0.5),
                            Quat::IDENTITY,
                            pal.gold,
                            None,
                            0.1,
                        );
                    } else {
                        stone.plain_box(
                            p + Vec3::Y * (height - 0.35),
                            Vec3::new(0.5, 0.18, 0.5),
                            Quat::IDENTITY,
                            carve,
                            None,
                        );
                    }
                    if region == Region::Jungle {
                        let mut prev = p + Vec3::new(0.0, height, 0.0);
                        for s in 1..=8 {
                            let a = s as f32 * 1.1 + sx;
                            let next = p + Vec3::new(
                                a.cos() * 0.4,
                                height - s as f32 * height / 8.0,
                                a.sin() * 0.4,
                            );
                            stone.tube(
                                prev,
                                next,
                                0.09,
                                0.08,
                                4,
                                pal.wood * 0.7,
                                pal.wood * 0.8,
                                0.0,
                                0.0,
                            );
                            prev = next;
                        }
                    }
                }
            }
            // Icicles from the ice monastery's ceilings.
            if region == Region::Snow {
                for _ in 0..10 {
                    let p = at(r.r(-h + 0.5, h - 0.5), height, r.r(-h + 0.5, h - 0.5));
                    let len = r.r(0.5, 1.3);
                    ice.tube(
                        p,
                        p - Vec3::Y * len,
                        r.r(0.06, 0.12),
                        0.01,
                        5,
                        Vec3::new(0.7, 0.85, 1.0),
                        Vec3::new(0.85, 0.95, 1.0),
                        0.0,
                        0.0,
                    );
                }
            }
            // A cracked wall over a hidden doorway (the torch finds it).
            for &e in &room.exits {
                if maze.halls[e].gate != Gate::Hidden {
                    continue;
                }
                let n = dir_vec(maze.hall_dir(e));
                let pos = world(c + n * (h + WALL * 0.5), 0.0);
                let rot = Quat::from_rotation_y(yaw_of(n));
                let mut m = Mb::new();
                let mut cr = Rand(e as u32 * 13 + 1);
                for i in 0..5 {
                    for j in 0..5 {
                        let x = -HALL_HALF + 0.34 + i as f32 * 0.68;
                        m.block(
                            Vec3::new(x, 0.38 + j as f32 * 0.76, 0.0),
                            Vec3::new(0.33, 0.37, WALL * 0.5),
                            Quat::from_rotation_z(cr.r(-0.04, 0.04)),
                            pal.stone[(i + j) % 3] * cr.r(0.7, 0.9),
                            Some(pal.moss),
                            0.8,
                        );
                    }
                }
                for j in 0..6 {
                    m.block(
                        Vec3::new(
                            if j % 2 == 0 { 0.1 } else { -0.1 },
                            0.35 + j as f32 * 0.6,
                            -WALL * 0.5 - 0.01,
                        ),
                        Vec3::new(0.025, 0.3, 0.02),
                        Quat::from_rotation_z(if j % 2 == 0 { 0.45 } else { -0.45 }),
                        Vec3::splat(0.02),
                        None,
                        0.0,
                    );
                }
                let id = ctx.mesh3d(&m.m);
                let wall = ctx.spawn3d_with(
                    Some(id),
                    Some(mats.stone),
                    None,
                    Tf3 {
                        pos,
                        rot,
                        scale: Vec3::ONE,
                    },
                    op::NODEF_DEFAULT,
                    1,
                );
                // Its cracks, on both faces: dark, until they glow with
                // the region's light as it gives way.
                let mut g = Mb::new();
                let mut cr = Rand(e as u32 * 17 + 3);
                for face in [-1.0f32, 1.0] {
                    let z = face * (WALL * 0.5 + 0.015);
                    let mut p = Vec3::new(cr.r(-0.2, 0.2), 0.1, z);
                    for j in 0..9 {
                        let q = Vec3::new(
                            (p.x + cr.r(-0.35, 0.35)).clamp(-HALL_HALF + 0.3, HALL_HALF - 0.3),
                            p.y + cr.r(0.32, 0.48),
                            z,
                        );
                        crack_seg(&mut g, p, q, 0.035);
                        if j % 3 == 1 {
                            let b = Vec3::new(q.x + cr.r(-0.6, 0.6), q.y + cr.r(-0.2, 0.3), z);
                            crack_seg(&mut g, q, b, 0.022);
                        }
                        p = q;
                    }
                }
                let gid = ctx.mesh3d(&g.m);
                let glow = ctx.spawn3d_with(
                    Some(gid),
                    Some(t.crack_mat),
                    Some(wall),
                    Tf3::IDENTITY,
                    op::NODEF_VISIBLE,
                    1,
                );
                t.all.extend([wall, glow]);
                t.cracked.push(Cracked {
                    hall: e,
                    wall,
                    pos,
                    rot,
                    t: 0.0,
                });
            }
            // Relics in a junction's dark corners (seen by torchlight).
            if room.kind == RoomKind::Junction {
                let items: Vec<Tf3> = [(-1.0f32, 1.0f32), (1.0, -1.0)]
                    .iter()
                    .map(|&(sx, sz)| Tf3 {
                        pos: at(sx * (h - 0.6), 0.3, sz * (h - 0.6)),
                        rot: Quat::IDENTITY,
                        scale: Vec3::splat(0.8),
                    })
                    .collect();
                let node = ctx.instances3d(
                    t.gem,
                    mats.relic,
                    None,
                    &items,
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    1,
                );
                ctx.set_visible(node, false);
                t.all.push(node);
                t.corners.push((ri, node, items));
            }
            if ri == maze.bat_room {
                // The bats: dark silhouettes, wings spread nearly a metre,
                // a small flock (instances, flapped by squashing them).
                let mut bat = Mb::new();
                let dark = Vec3::new(0.035, 0.025, 0.03);
                bat.block(
                    Vec3::ZERO,
                    Vec3::new(0.06, 0.05, 0.13),
                    Quat::IDENTITY,
                    dark,
                    None,
                    0.0,
                );
                for s in [-1.0f32, 1.0] {
                    let (root_f, root_b) = (
                        Vec3::new(s * 0.05, 0.0, -0.1),
                        Vec3::new(s * 0.05, 0.0, 0.12),
                    );
                    let (tip, mid) = (
                        Vec3::new(s * 0.48, 0.06, -0.02),
                        Vec3::new(s * 0.3, 0.0, 0.16),
                    );
                    bat.quad(root_f, tip, mid, root_b, dark, 0.0);
                }
                let id = ctx.mesh3d(&bat.m);
                let mat = ctx.material3d(&Pbr {
                    base: Color::srgb(0.05, 0.04, 0.045),
                    roughness: 1.0,
                    double_sided: true,
                    ..Pbr::default()
                });
                // (Spawned real-sized in the room, under the floor, until
                // they fly: a group of all-empty items may never draw.)
                let items = vec![Tf3::at_v(at(0.0, -3.0, 0.0)); 9];
                // (No culling: the group's bounds are where they start, not
                // where they fly.)
                t.bats = ctx.instances3d(
                    id,
                    mat,
                    None,
                    &items,
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    1,
                );
                ctx.set_visible(t.bats, false);
                t.all.push(t.bats);
            }
            // What the room holds.
            let ahead = dir_vec(maze.room_dir(ri));
            let back_wall = c + ahead * (h - 0.9);
            // The finds' moving parts (drawn with the room).
            let mut movers: Vec<(Node, usize)> = Vec::new();
            match room.kind {
                RoomKind::DeadEnd(f) => {
                    t.finds.push((
                        ri,
                        world(back_wall, if f == Find::Idol { 1.2 } else { 1.4 }),
                    ));
                    let base = world(back_wall, 0.0);
                    let across = world_dir(Vec2::new(-ahead.y, ahead.x));
                    // Facing the family (they come in along `ahead`).
                    let turn = Quat::from_rotation_y(yaw_of(-ahead));
                    match f {
                        Find::Idol => {
                            // A low carved rock to sit on (not an altar),
                            // and the region's animal on it, in the room's
                            // own stone (no gold).
                            let (col, top) = animal_stone_colours(region);
                            art::pebble(
                                &mut stone,
                                base + Vec3::Y * 0.2,
                                Vec3::new(0.55, 0.32, 0.5),
                                Quat::IDENTITY,
                                col * 0.8,
                                top * 0.85,
                                9.0,
                                14,
                            );
                            stone.block(
                                base + Vec3::Y * 0.47,
                                Vec3::new(0.42, 0.05, 0.38),
                                Quat::IDENTITY,
                                col * 0.72,
                                Some(top),
                                0.6,
                            );
                            let pos = base + Vec3::Y * 0.5;
                            let (idol, tris) = animal_stone(
                                ctx,
                                region,
                                mats.carved,
                                t.eye_mat,
                                pos,
                                turn,
                                &mut t.all,
                            );
                            movers.push((idol.node, tris));
                            t.idol = Some(idol);
                        }
                        Find::Cache => {
                            // A heap of gold (wider: it's the secret one),
                            // and its relics resting in it, which rise.
                            for k in 0..24 {
                                let a = k as f32 * 2.4;
                                let rad = 0.15 + (k as f32 * 0.37) % 0.7;
                                gold.block(
                                    base + Vec3::new(
                                        a.cos() * rad,
                                        0.1 + (k % 3) as f32 * 0.1 * (1.0 - rad),
                                        a.sin() * rad,
                                    ),
                                    Vec3::new(0.14, 0.06, 0.1),
                                    Quat::from_rotation_y(a),
                                    pal.gold,
                                    None,
                                    0.1,
                                );
                            }
                            let items: Vec<Tf3> = (0..8)
                                .map(|k| Tf3 {
                                    pos: base + cache_rest(k),
                                    rot: Quat::IDENTITY,
                                    scale: Vec3::splat(0.55),
                                })
                                .collect();
                            let node = ctx.instances3d(
                                t.gem,
                                mats.relic,
                                None,
                                &items,
                                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                                1,
                            );
                            movers.push((node, 8 * 32));
                            t.cache = Some((ri, node, base));
                        }
                        Find::Mural => {
                            // A faded painting on the back wall; its tiles
                            // unfold in light over it, one by one.
                            let wall = world(c + ahead * (h - 0.05), 0.0);
                            let into = -world_dir(ahead);
                            let cols = [
                                Vec3::new(2.4, 0.5, 0.2),
                                Vec3::new(0.3, 1.6, 1.4),
                                Vec3::new(2.2, 1.6, 0.3),
                                Vec3::new(0.6, 0.4, 2.0),
                            ];
                            let mut groups = Vec::new();
                            for (ci, col) in cols.iter().enumerate() {
                                let mut tile = Mb::new();
                                let q = |x: f32, y: f32| Vec3::new(x, y, 0.0);
                                tile.quad(
                                    q(-0.5, -0.5),
                                    q(0.5, -0.5),
                                    q(0.5, 0.5),
                                    q(-0.5, 0.5),
                                    *col * 0.6,
                                    1.0,
                                );
                                let g = [
                                    Vec3::new(0.0, -0.3, 0.01),
                                    Vec3::new(0.22, 0.0, 0.01),
                                    Vec3::new(0.0, 0.3, 0.01),
                                    Vec3::new(-0.22, 0.0, 0.01),
                                ];
                                tile.quad(g[0], g[1], g[2], g[3], *col * 0.15, 1.0);
                                let id = ctx.mesh3d(&tile.m);
                                let items: Vec<Tf3> = (0..12)
                                    .filter(|k| k % 4 == ci)
                                    .map(|k| {
                                        let (u, v) = ((k % 4) as f32 - 1.5, (k / 4) as f32);
                                        let p = wall
                                            + across * u * 0.7
                                            + Vec3::Y * (1.3 + v * 0.7)
                                            + into * 0.03;
                                        // The faded tile under it.
                                        stone.quad(
                                            p - into * 0.01 - across * 0.3 - Vec3::Y * 0.3,
                                            p - into * 0.01 + across * 0.3 - Vec3::Y * 0.3,
                                            p - into * 0.01 + across * 0.3 + Vec3::Y * 0.3,
                                            p - into * 0.01 - across * 0.3 + Vec3::Y * 0.3,
                                            (*col * 0.05).min(Vec3::splat(0.12))
                                                + pal.stone[0] * 0.55,
                                            0.0,
                                        );
                                        Tf3 {
                                            pos: p,
                                            rot: reveal::facing(into),
                                            scale: Vec3::new(0.6, 0.6, 1.0),
                                        }
                                    })
                                    .collect();
                                let node = ctx.instances3d(
                                    id,
                                    mats.glow,
                                    None,
                                    &items,
                                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                                    1,
                                );
                                movers.push((node, tile.tris() * items.len()));
                                groups.push((node, items));
                            }
                            t.mural = Some((ri, groups));
                        }
                        Find::Map => {
                            stone.block(
                                base + Vec3::Y * 0.45,
                                Vec3::new(0.5, 0.45, 0.35),
                                Quat::IDENTITY,
                                pal.stone[2],
                                None,
                                0.5,
                            );
                            // A scroll on a lectern, tilted to the family; it
                            // unrolls to the right, the roll at its edge.
                            let len = 1.3;
                            let face = (Vec3::Y * 0.62 - world_dir(ahead) * 0.78).normalize();
                            let rot = reveal::facing(face);
                            let edge = base + Vec3::Y * 0.98 - across * (len * 0.5);
                            let mut sheet = Mb::new();
                            let parch = Vec3::new(0.55, 0.45, 0.28);
                            let q = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
                            sheet.quad(
                                q(0.0, -0.42, 0.0),
                                q(1.0, -0.42, 0.0),
                                q(1.0, 0.42, 0.0),
                                q(0.0, 0.42, 0.0),
                                parch,
                                1.0,
                            );
                            let path = vec![
                                Vec2::new(0.08, -0.28),
                                Vec2::new(0.22, -0.07),
                                Vec2::new(0.35, -0.2),
                                Vec2::new(0.5, 0.07),
                                Vec2::new(0.62, 0.0),
                                Vec2::new(0.75, 0.22),
                                Vec2::new(0.9, 0.16),
                            ];
                            for w in path.windows(2) {
                                let (a, b) = (
                                    Vec3::new(w[0].x, w[0].y, 0.004),
                                    Vec3::new(w[1].x, w[1].y, 0.004),
                                );
                                crack_seg(&mut sheet, a, b, 0.02);
                            }
                            // (The ink: the cracks' strip, darker.)
                            let ink_from = sheet.m.col.len() - (path.len() - 1) * 8;
                            for c in &mut sheet.m.col[ink_from..] {
                                *c = [0.12, 0.08, 0.04, 1.0];
                            }
                            let mut roll = Mb::new();
                            roll.tube(
                                Vec3::new(0.0, -0.44, 0.0),
                                Vec3::new(0.0, 0.44, 0.0),
                                0.055,
                                0.055,
                                8,
                                parch * 0.8,
                                parch * 0.8,
                                1.0,
                                1.0,
                            );
                            let (sid, rid) = (ctx.mesh3d(&sheet.m), ctx.mesh3d(&roll.m));
                            let sheet_node = ctx.spawn3d_with(
                                Some(sid),
                                Some(mats.glow),
                                None,
                                Tf3 {
                                    pos: edge,
                                    rot,
                                    scale: Vec3::new(len * 0.05, 1.0, 1.0),
                                },
                                op::NODEF_VISIBLE,
                                1,
                            );
                            let roll_node = ctx.spawn3d_with(
                                Some(rid),
                                Some(mats.glow),
                                None,
                                Tf3 {
                                    pos: edge,
                                    rot,
                                    scale: Vec3::ONE,
                                },
                                op::NODEF_VISIBLE,
                                1,
                            );
                            movers.push((sheet_node, sheet.tris()));
                            movers.push((roll_node, roll.tris()));
                            t.map = Some(MapProp {
                                sheet: sheet_node,
                                roll: roll_node,
                                edge,
                                rot,
                                len,
                                path,
                            });
                        }
                    }
                }
                RoomKind::Treasure => {
                    // The chest at the back, gold heaped round it, and the
                    // treasure itself floating over it.
                    let base = world(c + ahead * (h - 1.6), 0.0);
                    let rot = Quat::from_rotation_y(yaw_of(-ahead));
                    let (mut cm, mut cg) = (Mb::new(), Mb::new());
                    art::chest(&mut cm, &mut cg, pal);
                    stone.m.extend(
                        &cm.m,
                        &Tf3 {
                            pos: base,
                            rot,
                            scale: Vec3::ONE,
                        },
                    );
                    gold.m.extend(
                        &cg.m,
                        &Tf3 {
                            pos: base,
                            rot,
                            scale: Vec3::ONE,
                        },
                    );
                    for k in 0..40 {
                        let a = k as f32 * 2.399;
                        let rad = 1.0 + (k as f32 * 0.618).fract() * 1.6;
                        let p = base
                            + Vec3::new(a.cos() * rad, 0.06 + (k % 4) as f32 * 0.05, a.sin() * rad);
                        gold.block(
                            p,
                            Vec3::new(0.16, 0.05, 0.12),
                            Quat::from_rotation_y(a),
                            pal.gold,
                            None,
                            0.1,
                        );
                    }
                    let (mut lm, mut lg) = (Mb::new(), Mb::new());
                    art::chest_lid(&mut lm, &mut lg, pal);
                    let hinge = base + Vec3::Y * 0.8 + rot * Vec3::new(0.0, 0.0, -0.5);
                    let lm_id = ctx.mesh3d(&lm.m);
                    let lg_id = ctx.mesh3d(&lg.m);
                    t.lid = ctx.spawn3d_with(
                        Some(lm_id),
                        Some(mats.stone),
                        None,
                        Tf3 {
                            pos: hinge,
                            rot,
                            scale: Vec3::ONE,
                        },
                        op::NODEF_DEFAULT,
                        1,
                    );
                    let lid_gold = ctx.spawn3d_with(
                        Some(lg_id),
                        Some(mats.gold),
                        Some(t.lid),
                        Tf3::IDENTITY,
                        op::NODEF_DEFAULT,
                        1,
                    );
                    t.all.extend([t.lid, lid_gold]);
                    t.lid_base = hinge;
                    t.lid_rot = rot;
                    // The treasure: a big glowing gem in the region's colour.
                    let col = match region {
                        Region::Jungle => Vec3::new(0.3, 3.0, 1.2),
                        Region::Desert => Vec3::new(3.2, 2.2, 0.4),
                        Region::Snow => Vec3::new(1.6, 2.4, 3.4),
                    };
                    let gem_mat = ctx.material3d(&Pbr {
                        base: Color::linear_rgba(col.x * 0.3, col.y * 0.3, col.z * 0.3, 1.0),
                        emissive: col,
                        metallic: 0.3,
                        roughness: 0.15,
                        ..Pbr::default()
                    });
                    // (In the chest, unseen, until it rises out of it.)
                    let gem = ctx.spawn3d_with(
                        Some(t.gem),
                        Some(gem_mat),
                        None,
                        Tf3 {
                            pos: base + Vec3::Y * 0.8,
                            rot: Quat::IDENTITY,
                            scale: Vec3::ZERO,
                        },
                        op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                        1,
                    );
                    t.all.push(gem);
                    t.treasure = Some(Treasure {
                        room: ri,
                        base,
                        gem,
                        spin: 0.0,
                    });
                    let light = ctx.light3d(
                        &Light::point(Color::linear_rgba(col.x, col.y, col.z, 1.0), 2.5e5, 10.0),
                        None,
                        Tf3::at_v(base + Vec3::Y * 2.0),
                    );
                    ctx.set_visible(light, false);
                    t.treasure_light = light;
                    let mist = ctx.mesh3d(&art::particles(60, 1.0, &[Vec3::ONE]).m);
                    let sm = ctx.shader_material(&particle(
                        Alpha::Add,
                        &[
                            [1.2, 2.5, 1.2, 1.0],
                            [0.025, 2.0, 0.0, 0.0],
                            [col.x * 0.5, col.y * 0.5, col.z * 0.5, 1.0],
                        ],
                    ));
                    t.sparkle = ctx.spawn3d_with(
                        Some(mist),
                        Some(sm),
                        None,
                        Tf3::at_v(base + Vec3::Y * 0.6),
                        op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                        1,
                    );
                    ctx.set_visible(t.sparkle, false);
                    t.all.extend([light, t.sparkle]);
                }
                _ => {}
            }
            // The room's torchlight: lower, a warm pool on the floor and the
            // reliefs, the corners left in cool shadow.
            let light_at = world(c, height - 1.9);
            let light = ctx.light3d(
                &Light::point(torch_col, 1.1e6, 11.0),
                None,
                Tf3::at_v(light_at),
            );
            ctx.set_visible(light, false);
            t.torches.push((light_at, light));
            t.lit.push(false);
            let mut nodes = Vec::new();
            put(ctx, &mut nodes, stone, mats.stone, op::NODEF_DEFAULT);
            put(ctx, &mut nodes, gold, mats.gold, op::NODEF_DEFAULT);
            put(ctx, &mut nodes, glow, mats.glow, op::NODEF_VISIBLE);
            put(ctx, &mut nodes, ice, mats.ice, op::NODEF_DEFAULT);
            put(
                ctx,
                &mut nodes,
                leaves,
                mats.foliage,
                op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            );
            nodes.extend(movers);
            t.pieces.push(Piece {
                centre: world(c, 2.0),
                nodes,
                shown: true,
            });
            if !frieze.is_empty() {
                // Waking one after the other round the room.
                for (k, g) in frieze.iter_mut().enumerate() {
                    g.at = 0.15 + k as f32 * 0.09;
                }
                frieze.truncate(reveal::GLINTS);
                t.friezes.push((ri, frieze));
            }
        }
        // ---- halls ----
        for (hi, hall) in maze.halls.iter().enumerate() {
            let (a, b) = (&maze.rooms[hall.from], &maze.rooms[hall.to]);
            let dir = dir_vec(maze.hall_dir(hi));
            let side = Vec2::new(-dir.y, dir.x);
            let (p0, p1) = (a.pos() + dir * a.half(), b.pos() - dir * b.half());
            let len = p0.distance(p1);
            let mid = (p0 + p1) * 0.5;
            let (mut stone, mut gold, mut glow, mut ice) =
                (Mb::new(), Mb::new(), Mb::new(), Mb::new());
            stone.seg = 2.0;
            let half = |along: f32, hy: f32, across: f32| {
                if dir.x != 0.0 {
                    Vec3::new(along, hy, across)
                } else {
                    Vec3::new(across, hy, along)
                }
            };
            stone.plain_box(
                world(mid, -0.2),
                half(len * 0.5 + WALL, 0.2, HALL_HALF + WALL),
                Quat::IDENTITY,
                pal.stone[1] * 0.75,
                Some(pal.moss),
            );
            stone.plain_box(
                world(mid, HALL_H + 0.3),
                half(len * 0.5, 0.3, HALL_HALF + WALL),
                Quat::IDENTITY,
                pal.stone[1] * 0.55,
                None,
            );
            // Ceiling beams and a carved band along the hall.
            let beams = (len / 3.0) as i32;
            for k in 0..beams {
                let u = (k as f32 + 0.5) / beams as f32 - 0.5;
                stone.plain_box(
                    world(mid + dir * u * len, HALL_H - 0.12),
                    half(0.18, 0.14, HALL_HALF),
                    Quat::IDENTITY,
                    pal.stone[2] * 0.8,
                    None,
                );
            }
            for s in [-1.0f32, 1.0] {
                stone.plain_box(
                    world(mid + side * s * (HALL_HALF - 0.03), 3.0),
                    half(len * 0.5, 0.05, 0.05),
                    Quat::IDENTITY,
                    pal.stone[2] * 1.1,
                    None,
                );
                // Pilasters under the beams, and between them a recessed
                // panel with a carved glyph (gold in the desert); roots
                // down the walls in the jungle.
                for k in 0..beams {
                    let u = (k as f32 + 0.5) / beams as f32 - 0.5;
                    let p = mid + dir * u * len + side * s * (HALL_HALF - 0.09);
                    stone.plain_box(
                        world(p, HALL_H * 0.5),
                        half(0.16, HALL_H * 0.5, 0.09),
                        Quat::IDENTITY,
                        pal.stone[2] * 0.85,
                        None,
                    );
                    if k + 1 < beams {
                        let q = mid
                            + dir * (u + 0.5 / beams as f32) * len
                            + side * s * (HALL_HALF - 0.02);
                        stone.plain_box(
                            world(q, 1.75),
                            half(0.85, 0.75, 0.03),
                            Quat::IDENTITY,
                            pal.stone[1] * 0.5,
                            None,
                        );
                        let g = world(q - side * s * 0.04, 1.75);
                        let rot = Quat::from_axis_angle(world_dir(side), PI / 4.0);
                        if region == Region::Desert {
                            gold.plain_box(g, Vec3::splat(0.2), rot, pal.gold, None);
                        } else {
                            stone.plain_box(g, Vec3::splat(0.2), rot, pal.stone[2] * 1.15, None);
                        }
                        if region == Region::Jungle && k % 2 == 0 {
                            let mut prev = world(q - side * s * 0.12, HALL_H);
                            for st in 1..=4 {
                                let next = world(
                                    q - side * s * (0.12 + 0.08 * (st as f32).sin().abs())
                                        + dir * (st as f32 * 1.7).sin() * 0.35,
                                    HALL_H - st as f32 * HALL_H / 4.0,
                                );
                                stone.tube(
                                    prev,
                                    next,
                                    0.13 - st as f32 * 0.02,
                                    0.11 - st as f32 * 0.02,
                                    5,
                                    pal.wood * 0.7,
                                    pal.wood * 0.85,
                                    0.0,
                                    0.0,
                                );
                                prev = next;
                            }
                        }
                    }
                }
            }
            for s in [-1.0f32, 1.0] {
                let wc = mid + side * s * (HALL_HALF + WALL * 0.5);
                stone.block(
                    world(wc, HALL_H * 0.5),
                    half(len * 0.5, HALL_H * 0.5, WALL * 0.5),
                    Quat::IDENTITY,
                    pal.stone[0] * 0.95,
                    Some(pal.moss),
                    0.6,
                );
                // Carved niches with small flames every few metres.
                let n = (len / 4.0) as i32;
                for k in 0..n {
                    let u = (k as f32 + 0.5) / n as f32 - 0.5;
                    let p = mid + dir * u * len + side * s * (HALL_HALF - 0.05);
                    if (k + if s > 0.0 { 1 } else { 0 }) % 2 == 0 {
                        glow_flame(&mut glow, world(p, 2.2), flame * 0.8);
                    } else if pal.golden {
                        gold.block(
                            world(p, 2.6),
                            Vec3::splat(0.12),
                            Quat::from_rotation_y(PI / 4.0),
                            pal.gold,
                            None,
                            0.1,
                        );
                    }
                }
                if region == Region::Snow {
                    for _ in 0..3 {
                        let p = mid + dir * r.r(-len * 0.45, len * 0.45) + side * s * r.r(0.4, 1.4);
                        ice.tube(
                            world(p, HALL_H),
                            world(p, HALL_H - r.r(0.4, 0.9)),
                            0.08,
                            0.01,
                            5,
                            Vec3::new(0.7, 0.85, 1.0),
                            Vec3::ONE,
                            0.0,
                            0.0,
                        );
                    }
                }
            }
            // A puzzle door half-way: a slab with a carved glyph.
            if matches!(hall.gate, Gate::Torch | Gate::Mirror) {
                let full = maze.hall_len(hi);
                let door_p = a.pos() + dir * full * DOOR_AT;
                let mut slab = Mb::new();
                slab.block(
                    Vec3::new(0.0, HALL_H * 0.5, 0.0),
                    Vec3::new(HALL_HALF + 0.1, HALL_H * 0.5, 0.25),
                    Quat::IDENTITY,
                    pal.stone[2],
                    Some(pal.moss),
                    0.8,
                );
                let mut g = Mb::new();
                g.block(
                    Vec3::new(-1.0, 2.0, 0.28),
                    Vec3::new(0.18, 0.18, 0.05),
                    Quat::IDENTITY,
                    Vec3::ONE,
                    None,
                    0.0,
                );
                g.block(
                    Vec3::new(1.0, 2.0, 0.28),
                    Vec3::new(0.18, 0.18, 0.05),
                    Quat::IDENTITY,
                    Vec3::ONE,
                    None,
                    0.0,
                );
                let (sm, gm) = (ctx.mesh3d(&slab.m), ctx.mesh3d(&g.m));
                let pos = world(door_p, 0.0);
                // The carved face looks back down the hall at the family.
                let rot = Quat::from_rotation_y(yaw_of(dir) + PI);
                let node = ctx.spawn3d_with(
                    Some(sm),
                    Some(mats.stone),
                    None,
                    Tf3 {
                        pos,
                        rot,
                        scale: Vec3::ONE,
                    },
                    op::NODEF_DEFAULT,
                    1,
                );
                let glyph = ctx.spawn3d_with(
                    Some(gm),
                    Some(mats.glyph),
                    Some(node),
                    Tf3::IDENTITY,
                    op::NODEF_DEFAULT,
                    1,
                );
                t.all.extend([node, glyph]);
                t.doors.push((hi, node, pos, rot));
                let back = -dir;
                let across = side;
                match hall.gate {
                    Gate::Torch => {
                        // The switch: a carved plate low on the wall, hidden
                        // in the dark beside the door, glowing once found.
                        let p = door_p + back * 1.6 + across * (HALL_HALF - 0.05);
                        let rot = Quat::from_rotation_y(yaw_of(-across));
                        let mut plate = Mb::new();
                        plate.block(
                            Vec3::ZERO,
                            Vec3::new(0.28, 0.28, 0.05),
                            Quat::from_rotation_z(PI / 4.0),
                            pal.stone[0] * 0.6,
                            None,
                            0.5,
                        );
                        let id = ctx.mesh3d(&plate.m);
                        let at = Tf3 {
                            pos: world(p, 0.9),
                            rot,
                            scale: Vec3::ONE,
                        };
                        let dim = ctx.spawn3d_with(
                            Some(id),
                            Some(mats.stone),
                            None,
                            at,
                            op::NODEF_DEFAULT,
                            1,
                        );
                        let lit = ctx.spawn3d_with(
                            Some(id),
                            Some(mats.glyph),
                            None,
                            Tf3 {
                                scale: Vec3::splat(1.08),
                                ..at
                            },
                            op::NODEF_VISIBLE,
                            1,
                        );
                        ctx.set_visible(lit, false);
                        t.all.extend([dim, lit]);
                        t.switches.push((hi, dim, lit));
                        t.switch_at.push((hi, world(p, 0.9), world_dir(-across)));
                    }
                    Gate::Mirror => {
                        // The statue holding a mirror, by the wall before the
                        // door; the sunbeam drops onto it from a hole above.
                        let mp = door_p + back * 2.4 + across * -(HALL_HALF - 0.6);
                        let mut st = Mb::new();
                        st.block(
                            Vec3::new(0.0, 0.5, 0.0),
                            Vec3::new(0.35, 0.5, 0.35),
                            Quat::IDENTITY,
                            pal.stone[2],
                            Some(pal.moss),
                            0.6,
                        );
                        st.block(
                            Vec3::new(0.0, 1.25, 0.0),
                            Vec3::new(0.22, 0.3, 0.18),
                            Quat::IDENTITY,
                            pal.stone[0],
                            None,
                            0.6,
                        );
                        st.block(
                            Vec3::new(0.0, 1.95, -0.05),
                            Vec3::new(0.42, 0.42, 0.04),
                            Quat::IDENTITY,
                            pal.gold,
                            None,
                            0.1,
                        );
                        let mut face = Mb::new();
                        face.block(
                            Vec3::new(0.0, 1.95, -0.1),
                            Vec3::new(0.36, 0.36, 0.02),
                            Quat::IDENTITY,
                            Vec3::new(2.5, 2.4, 2.2),
                            None,
                            0.0,
                        );
                        let (sid, fid) = (ctx.mesh3d(&st.m), ctx.mesh3d(&face.m));
                        let statue = ctx.spawn3d_with(
                            Some(sid),
                            Some(mats.stone),
                            None,
                            Tf3::at_v(world(mp, 0.0)),
                            op::NODEF_DEFAULT,
                            1,
                        );
                        let mface = ctx.spawn3d_with(
                            Some(fid),
                            Some(mats.glow),
                            Some(statue),
                            Tf3::IDENTITY,
                            op::NODEF_VISIBLE,
                            1,
                        );
                        // The sunbeam from the ceiling onto the mirror.
                        // A soft shaft of light (additive, its edges fading,
                        // a brighter core in a wider glow): not a solid bar.
                        let beam_params = [[1.0, 0.86, 0.55, 0.9], [2.6, 40.0, 0.0, 0.0]];
                        let beam_mat = ctx.shader_material(&ShaderMat {
                            alpha: Alpha::Add,
                            double_sided: true,
                            depth_write: false,
                            fog: false,
                            params: &beam_params,
                            ..ShaderMat::new(ShaderSrc::Asset("shaders/shaft.wgsl"))
                        });
                        let bm = beam_tube();
                        let bid = ctx.mesh3d(&bm.m);
                        let top = world(mp, HALL_H + 0.3) + world_dir(across) * 0.0;
                        let mirror_c = world(mp, 1.95);
                        let d_in = mirror_c - top;
                        let beam_in = ctx.spawn3d_with(
                            Some(bid),
                            Some(beam_mat),
                            None,
                            Tf3 {
                                pos: top,
                                rot: look_rotation(d_in, Vec3::X),
                                scale: Vec3::new(1.0, 1.0, d_in.length()),
                            },
                            op::NODEF_VISIBLE,
                            1,
                        );
                        let beam = ctx.spawn3d_with(
                            Some(bid),
                            Some(beam_mat),
                            None,
                            Tf3::at_v(mirror_c),
                            op::NODEF_VISIBLE,
                            1,
                        );
                        // The gem on the door's face.
                        let gem_mat = ctx.material3d(&Pbr {
                            base: Color::srgb(0.9, 0.7, 0.3),
                            emissive: Vec3::ZERO,
                            metallic: 0.4,
                            roughness: 0.2,
                            ..Pbr::default()
                        });
                        let gem = ctx.spawn3d_with(
                            Some(t.gem),
                            Some(gem_mat),
                            Some(node),
                            Tf3 {
                                pos: Vec3::new(0.0, 2.0, 0.32),
                                rot: Quat::IDENTITY,
                                scale: Vec3::splat(1.6),
                            },
                            op::NODEF_VISIBLE,
                            1,
                        );
                        let gem_w = door_p + back * 0.25;
                        let to = gem_w - mp;
                        let target = maze.mirror_target();
                        t.all.extend([statue, mface, beam_in, beam, gem]);
                        t.mirror = Some(Mirror {
                            hall: hi,
                            statue,
                            pos: mirror_c,
                            to_gem: (-to.x).atan2(-to.y),
                            gem_dist: to.length(),
                            beam,
                            gem_mat,
                            target,
                        });
                    }
                    _ => {}
                }
            }
            // The hall's relics, floating along the middle.
            let full = maze.hall_len(hi);
            let items: Vec<Tf3> = (0..hall.relics)
                .map(|j| {
                    let d = relic_d(full, hall.relics, j);
                    Tf3 {
                        pos: world(a.pos() + dir * d, 1.15),
                        rot: Quat::from_rotation_y(j as f32 * 0.9),
                        scale: Vec3::ONE,
                    }
                })
                .collect();
            if !items.is_empty() {
                let node = ctx.instances3d(t.gem, mats.relic, None, &items, op::NODEF_VISIBLE, 1);
                t.all.push(node);
                t.relics.push((hi, node, items));
            }
            let mut nodes = Vec::new();
            put(ctx, &mut nodes, stone, mats.stone, op::NODEF_DEFAULT);
            put(ctx, &mut nodes, gold, mats.gold, op::NODEF_DEFAULT);
            put(ctx, &mut nodes, glow, mats.glow, op::NODEF_VISIBLE);
            put(ctx, &mut nodes, ice, mats.ice, op::NODEF_DEFAULT);
            t.pieces.push(Piece {
                centre: world(mid, 2.0),
                nodes,
                shown: true,
            });
        }
        // ---- the guide light and the footprints ----
        let wisp_mesh = ctx.mesh3d(&Mesh3::sphere(0.14, 12, 8));
        let wisp_mat = ctx.material3d(&Pbr {
            base: Color::linear_rgba(8.0, 6.5, 3.0, 1.0),
            emissive: Vec3::new(8.0, 6.5, 3.0),
            unlit: true,
            fog: false,
            ..Pbr::default()
        });
        for i in 0..2 {
            let w = ctx.spawn3d_with(
                Some(wisp_mesh),
                Some(wisp_mat),
                None,
                Tf3::at_v(ORIGIN),
                op::NODEF_VISIBLE,
                1,
            );
            let l = ctx.light3d(
                &Light::point(Color::srgb(1.0, 0.9, 0.6), 2.5e5, 8.0),
                Some(w),
                Tf3::IDENTITY,
            );
            t.wisps[i] = (w, l);
            t.all.extend([w, l]);
        }
        let mut fp = Mb::new();
        for (k, s) in [(0, -1.0f32), (1, 1.0)] {
            let o = Vec3::new(s * 0.14, 0.02, k as f32 * -0.45);
            let c = Vec3::new(2.6, 2.0, 0.9);
            fp.quad(
                o + Vec3::new(-0.07, 0.0, 0.13),
                o + Vec3::new(0.07, 0.0, 0.13),
                o + Vec3::new(0.06, 0.0, -0.13),
                o + Vec3::new(-0.06, 0.0, -0.13),
                c,
                1.0,
            );
        }
        t.steps_mesh = ctx.mesh3d(&fp.m);
        for p in &t.pieces {
            t.all.extend(p.nodes.iter().map(|n| n.0));
        }
        t.all.extend(t.torches.iter().map(|x| x.1));
        t.set_shown(ctx, false);
        t
    }

    /// Everything in or out of sight (outdoors: all hidden).
    pub fn set_shown(&mut self, ctx: &mut Ctx, on: bool) {
        for p in &mut self.pieces {
            p.shown = on;
            for (n, _) in &p.nodes {
                ctx.set_visible(*n, on);
            }
        }
        for (i, (_, l)) in self.torches.iter().enumerate() {
            ctx.set_visible(*l, false);
            self.lit[i] = false;
        }
        for &(_, n, _, _) in &self.doors {
            ctx.set_visible(n, on);
        }
        for (_, n, _) in &self.relics {
            ctx.set_visible(*n, on);
        }
        for &(w, l) in &self.wisps {
            ctx.set_visible(w, on);
            ctx.set_visible(l, on);
        }
        for &(_, dim, lit) in &self.switches {
            ctx.set_visible(dim, on);
            ctx.set_visible(lit, false);
        }
        for c in &self.cracked {
            ctx.set_visible(c.wall, on);
        }
        for (_, n, _) in &self.corners {
            ctx.set_visible(*n, false);
        }
        ctx.set_visible(self.bats, false);
        ctx.set_visible(self.lid, on);
        if let Some(tr) = &self.treasure {
            ctx.set_visible(tr.gem, on);
        }
        ctx.set_visible(self.treasure_light, false);
        ctx.set_visible(self.sparkle, false);
        self.stages.stop(ctx);
        self.clear_steps(ctx);
    }

    fn clear_steps(&mut self, ctx: &mut Ctx) {
        for s in &mut self.steps {
            if let Some((_, n)) = s.take() {
                ctx.despawn(n);
            }
        }
    }

    /// A new round: doors shut, relics back, the lid closed, the walls
    /// whole.
    pub fn reset(&mut self, ctx: &mut Ctx) {
        for &(_, n, pos, rot) in &self.doors {
            ctx.set_transform3d(
                n,
                Tf3 {
                    pos,
                    rot,
                    scale: Vec3::ONE,
                },
            );
        }
        for c in &mut self.cracked {
            c.t = 0.0;
            ctx.set_transform3d(
                c.wall,
                Tf3 {
                    pos: c.pos,
                    rot: c.rot,
                    scale: Vec3::ONE,
                },
            );
        }
        self.bats_t = -1.0;
        for (_, node, items) in &mut self.relics {
            for t in items.iter_mut() {
                t.scale = Vec3::ONE;
            }
            ctx.set_instances3d(*node, 0, items);
        }
        ctx.set_transform3d(
            self.lid,
            Tf3 {
                pos: self.lid_base,
                rot: self.lid_rot,
                scale: Vec3::ONE,
            },
        );
        // The finds asleep again.
        self.lit_t.iter_mut().for_each(|t| *t = 0.0);
        self.stages.stop(ctx);
        self.pose_finds(ctx, &[0.0; 4]);
        self.pose_treasure(ctx, 0.0);
        if let Some(tr) = self.treasure.as_mut() {
            tr.spin = 0.0;
        }
    }

    /// The inside's light and air: cool shadow (a blue-green, dusky violet
    /// or icy blue ambient) against the torches' warm pools.
    pub fn apply_air(&self, ctx: &mut Ctx, tier: &Tier) {
        let (amb, fog) = match self.region {
            Region::Jungle => (Color::srgb(0.38, 0.55, 0.62), Color::srgb(0.03, 0.05, 0.06)),
            Region::Desert => (Color::srgb(0.55, 0.5, 0.7), Color::srgb(0.05, 0.04, 0.06)),
            Region::Snow => (Color::srgb(0.45, 0.6, 1.0), Color::srgb(0.03, 0.05, 0.1)),
        };
        ctx.scene3d(&Scene3d {
            msaa: tier.msaa,
            render_scale: tier.render_scale,
            sharpen: 0.4,
            clear: fog,
        });
        // Dim: the torches carry the light.
        ctx.ambient3d(amb, 150.0);
        ctx.fog3d(
            &Fog::Exp {
                color: fog,
                density: 0.035,
            },
            None,
        );
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_ACES,
            exposure_ev: 0.3,
            bloom: 0.25,
            ..Post::default()
        });
        ctx.grade3d(&Grade {
            contrast: 1.1,
            saturation: 1.1,
            vignette: 0.5,
            ..Grade::default()
        });
    }

    /// One frame: draw what's near any party, light the nearest torches,
    /// move each party's guide light and footprints, the doors, the
    /// mirror, the cracked walls, the corners' relics, the bats, the chest.
    pub fn update(&mut self, ctx: &mut Ctx, e: &Explore, groups: &[Vec3], tier: &Tier) {
        let m = &e.maze;
        let near_any = |p: Vec3, d: f32| groups.iter().any(|g| g.distance(p) < d);
        self.tris = 0;
        for p in &mut self.pieces {
            let near = near_any(p.centre, DRAW);
            if near != p.shown {
                p.shown = near;
                for (n, _) in &p.nodes {
                    ctx.set_visible(*n, near);
                }
            }
            if near {
                self.tris += p.nodes.iter().map(|n| n.1).sum::<usize>() * groups.len().max(1);
            }
        }
        // The nearest torches lit (the nearest to anyone).
        let mut order: Vec<(f32, usize)> = self
            .torches
            .iter()
            .enumerate()
            .map(|(i, (p, _))| {
                (
                    groups
                        .iter()
                        .map(|g| p.distance(*g))
                        .fold(f32::MAX, f32::min),
                    i,
                )
            })
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let want: Vec<usize> = order.iter().take(tier.torches).map(|x| x.1).collect();
        for i in 0..self.torches.len() {
            let on = want.contains(&i);
            if on != self.lit[i] {
                self.lit[i] = on;
                ctx.set_visible(self.torches[i].1, on);
            }
        }
        let t = ctx.time();
        let dt = ctx.dt();
        // Each party's guide light: in the doorway that leads on, or ahead
        // along a hall; at the treasure, over the chest.
        for i in 0..2 {
            let (w, l) = self.wisps[i];
            let Some(p) = e.parties.get(i) else {
                ctx.set_visible(w, false);
                ctx.set_visible(l, false);
                if let Some((_, n)) = self.steps[i].take() {
                    ctx.despawn(n);
                }
                continue;
            };
            ctx.set_visible(w, true);
            ctx.set_visible(l, true);
            let target = match &p.at {
                At::Room { room, .. } => m.way_on(*room).map(|h| {
                    world(
                        m.rooms[*room].pos()
                            + dir_vec(m.hall_dir(h)) * (m.rooms[*room].half() - 0.6),
                        2.0,
                    )
                }),
                At::Hall { hall, d, back } => {
                    let dir = dir_vec(m.hall_dir(*hall));
                    let a = m.rooms[m.halls[*hall].from].pos();
                    let ahead = if *back { d - 3.5 } else { d + 3.5 };
                    Some(world(a + dir * ahead.clamp(0.0, m.hall_len(*hall)), 2.1))
                }
                At::Gate { hall, .. } => {
                    let a = m.rooms[m.halls[*hall].from].pos();
                    Some(world(
                        a + dir_vec(m.hall_dir(*hall)) * (m.hall_len(*hall) * DOOR_AT - 0.6),
                        2.9,
                    ))
                }
                At::Find { room, .. } => self
                    .finds
                    .iter()
                    .find(|f| f.0 == *room)
                    .map(|f| f.1 + Vec3::Y * 0.8),
                // Turning round: it waits in the doorway behind them, the
                // way back, so they see it as they turn.
                At::Turn { room, .. } => Some(world(
                    m.rooms[*room].pos()
                        - dir_vec(m.room_dir(*room)) * (m.rooms[*room].half() - 0.6),
                    2.0,
                )),
                At::Wait { .. } | At::Treasure { .. } => Some(self.lid_base + Vec3::Y * 1.6),
            };
            if let Some(target) = target {
                let k = 1.0 - (-dt * 2.5).exp();
                self.wisp_pos[i] = self.wisp_pos[i].lerp(target, k);
                if self.wisp_pos[i].distance(target) > 30.0 {
                    self.wisp_pos[i] = target;
                }
            }
            let bob = Vec3::new(
                (t * 1.3 + i as f32).sin() * 0.12,
                (t * 2.1).sin() * 0.15,
                (t * 1.7).cos() * 0.12,
            );
            // It fades away near a camera (closer than 1.5 m it's gone),
            // and steps aside while a find wakes or the treasure rises:
            // the find has the light then.
            let pos = self.wisp_pos[i] + bob;
            let near = self
                .cams
                .iter()
                .map(|c| c.distance(pos))
                .fold(f32::MAX, f32::min);
            let busy = matches!(p.at, At::Find { .. } | At::Treasure { .. });
            let k = wisp_scale(near, busy);
            ctx.set_transform3d(
                w,
                Tf3 {
                    pos,
                    rot: Quat::IDENTITY,
                    scale: Vec3::splat(k.max(0.001)),
                },
            );
            ctx.set_visible(w, k > 0.01);
            ctx.set_visible(l, k > 0.01);
            // The footprints along the way on.
            let hint = e.hint(p);
            if self.steps[i].map(|s| s.0) != hint {
                if let Some((_, n)) = self.steps[i].take() {
                    ctx.despawn(n);
                }
                self.steps[i] = hint.map(|h| {
                    let dir = dir_vec(m.hall_dir(h));
                    let a = m.rooms[m.halls[h].from].pos();
                    let len = m.hall_len(h);
                    let items: Vec<Tf3> = (0..((len - 1.0) / 0.9) as usize)
                        .map(|k| Tf3 {
                            pos: world(a + dir * (0.9 + k as f32 * 0.9), 0.0),
                            rot: Quat::from_rotation_y(yaw_of(dir)),
                            scale: Vec3::ONE,
                        })
                        .collect();
                    (
                        h,
                        ctx.instances3d(
                            self.steps_mesh,
                            self.glow_mat,
                            None,
                            &items,
                            op::NODEF_VISIBLE,
                            1,
                        ),
                    )
                });
            }
        }
        // Puzzle doors rise once solved (and stay up).
        let gate = |h: usize| {
            e.parties.iter().find_map(|p| {
                if let At::Gate {
                    hall, puzzle, open, ..
                } = &p.at
                {
                    (*hall == h).then_some((puzzle.clone(), *open))
                } else {
                    None
                }
            })
        };
        for &(h, n, pos, rot) in &self.doors {
            let open = if e.opened[h] {
                1.0
            } else {
                gate(h).map_or(0.0, |g| g.1)
            };
            let ease = open * open * (3.0 - 2.0 * open);
            let shake = if open > 0.0 && open < 1.0 {
                (t * 37.0).sin() * 0.02
            } else {
                0.0
            };
            ctx.set_transform3d(
                n,
                Tf3 {
                    pos: pos + Vec3::new(shake, ease * (HALL_H + 0.2), 0.0),
                    rot,
                    scale: Vec3::ONE,
                },
            );
        }
        // The switch shows in the torchlight, and glows once found.
        for &(h, _, lit) in &self.switches {
            let found = e.opened[h] || gate(h).is_some_and(|g| g.0.progress() > 0.5 || g.0.solved);
            ctx.set_visible(lit, found);
        }
        // The mirror turns with the players; its beam sweeps to the gem.
        if let Some(mi) = &self.mirror {
            let angle = if e.opened[mi.hall] {
                mi.target
            } else {
                gate(mi.hall).map_or(0.0, |g| g.0.angle)
            };
            let yaw = mi.to_gem - (angle - mi.target).to_radians();
            ctx.set_transform3d(
                mi.statue,
                Tf3 {
                    pos: mi.pos - Vec3::Y * 1.95,
                    rot: Quat::from_rotation_y(yaw),
                    scale: Vec3::ONE,
                },
            );
            let dir = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            ctx.set_transform3d(
                mi.beam,
                Tf3 {
                    pos: mi.pos,
                    rot: look_rotation(dir, Vec3::Y),
                    scale: Vec3::new(1.0, 1.0, mi.gem_dist),
                },
            );
            let on = (angle - mi.target).abs() < crate::puzzle::MIRROR_TOL;
            let g = if on { 4.0 } else { 0.0 };
            ctx.set_params(mi.gem_mat, 1, &[[g, g * 0.75, g * 0.3, 0.0]]);
        }
        // Cracked walls: the cracks glow, then it sinks slowly into the
        // floor (no shaking).
        for c in &mut self.cracked {
            if e.revealed[c.hall] && c.t < PASSAGE_SECS {
                c.t += dt;
                let glow = ease(c.t, 0.0, 0.9)
                    * (1.0 - ease(c.t, 2.3, 3.2))
                    * (0.85 + 0.15 * (c.t * 5.0).sin());
                let g = reveal::tint(self.region) * 4.0 * glow;
                ctx.set_params(self.crack_mat, 0, &[[g.x, g.y, g.z, 1.0]]);
                let sink = ease(c.t, 0.9, 3.0);
                ctx.set_transform3d(
                    c.wall,
                    Tf3 {
                        pos: c.pos - Vec3::Y * sink * 4.0,
                        rot: c.rot,
                        scale: Vec3::ONE,
                    },
                );
                if sink >= 1.0 {
                    ctx.set_visible(c.wall, false);
                }
            }
        }
        // A room's corner relics rise into the torchlight.
        for (room, n, items) in &self.corners {
            let lit = e.lit[*room];
            ctx.set_visible(*n, lit);
            if lit && self.lit_t[*room] < 2.0 {
                self.lit_t[*room] += dt;
                let k = ease(self.lit_t[*room], 0.3, 1.4);
                let moved: Vec<Tf3> = items
                    .iter()
                    .map(|it| Tf3 {
                        pos: it.pos - Vec3::Y * 0.35 * (1.0 - k),
                        rot: Quat::from_rotation_y(k * 2.0),
                        scale: it.scale * k,
                    })
                    .collect();
                ctx.set_instances3d(*n, 0, &moved);
            }
        }
        self.fly_bats(ctx, dt);
        // The finds wake (idol, mural, map, cache), each its own way.
        let order = [Find::Idol, Find::Mural, Find::Map, Find::Cache];
        let mut times = [0.0f32; 4];
        for (i, f) in order.iter().enumerate() {
            if e.finds.contains(f) {
                times[i] = 99.0;
            }
        }
        for p in &e.parties {
            if let At::Find { room, t } = p.at {
                if let RoomKind::DeadEnd(f) = m.rooms[room].kind {
                    times[order.iter().position(|x| *x == f).unwrap_or(0)] = t;
                }
            }
        }
        self.pose_finds(ctx, &times);
        // The treasure wakes: the lid lifts, it rises out of the chest.
        if let Some(At::Treasure { t: tt }) = e.parties.first().map(|p| &p.at) {
            let tt = *tt;
            if let Some(tr) = self.treasure.as_mut() {
                tr.spin += dt * 0.6 * ease(tt, 2.6, 4.0);
            }
            self.pose_treasure(ctx, tt);
        }
        self.stages.update(ctx, dt);
        self.tris += self.stages.tris() * groups.len().max(1);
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

    /// The bats flutter past the camera: out of the room's lit far side,
    /// over the family's heads, close by the camera and away behind it
    /// (about 1.6 s), each on its own wavering line, wings beating.
    fn fly_bats(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some((from, to, cam)) = self.flight else {
            return;
        };
        self.bats_t += dt;
        let t = self.bats_t;
        const FLIGHT: f32 = 1.6;
        let n = 9;
        let side = (to - from).cross(Vec3::Y).normalize_or_zero();
        let items: Vec<Tf3> = (0..n)
            .map(|k| {
                let kf = k as f32;
                let u = ((t - kf * 0.07) / FLIGHT).clamp(0.0, 1.0);
                let spread = side * ((kf * 2.3).sin() * 0.9) + Vec3::Y * ((kf * 1.7).cos() * 0.35);
                let wave = side * (t * 7.0 + kf).sin() * 0.25
                    + Vec3::Y * (t * 9.0 + kf * 2.0).sin() * 0.15;
                let pos = from.lerp(to, u) + spread + wave;
                // (Never filling the lens: small as they pass close.)
                let near = 0.1 + 0.9 * smooth01((pos.distance(cam) - 1.6) / 1.8);
                let flap = 0.35 + 0.65 * (t * 26.0 + kf * 1.3).sin().abs();
                let on = u > 0.0 && u < 1.0;
                let dir = (to - from).normalize_or(Vec3::NEG_Z);
                // Pitched up and banking, so the wings face the camera as
                // they come at it (flat wings seen edge-on vanish).
                let bank = (t * 5.0 + kf).sin() * 0.5;
                let rot = look_rotation(dir, Vec3::Y)
                    * Quat::from_rotation_x(1.15)
                    * Quat::from_rotation_z(bank);
                Tf3 {
                    pos,
                    rot,
                    scale: if on {
                        Vec3::new(flap, 1.0, 1.0) * 1.6 * near
                    } else {
                        Vec3::ZERO
                    },
                }
            })
            .collect();
        ctx.set_instances3d(self.bats, 0, &items);
        if t > FLIGHT + n as f32 * 0.07 {
            self.flight = None;
            ctx.set_visible(self.bats, false);
        }
    }

    /// The cameras this frame (one, or two split).
    pub fn set_cameras(&mut self, cams: &[Vec3]) {
        self.cams.clear();
        self.cams.extend_from_slice(cams);
    }

    /// The bats in their room, startled by the first torchlight.
    pub fn bats(&mut self, ctx: &mut Ctx, cam: &Camera3) {
        let fwd = cam.rot * Vec3::NEG_Z;
        let flat = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::NEG_Z);
        let side = flat.cross(Vec3::Y);
        // Out from high on the torch-lit wall to one side (silhouettes
        // against the light, not the dark doorway), across the room and
        // up and away past the camera's other side, well clear of the
        // lens (they used to cross it, a black shape over the view).
        let from = cam.pos + flat * 5.5 - side * 2.2 + Vec3::Y * 0.2;
        let to = cam.pos + flat * 1.2 + side * 3.6 + Vec3::Y * 2.0;
        self.flight = Some((from, to, cam.pos));
        self.bats_t = 0.0;
        ctx.set_visible(self.bats, true);
    }

    /// The chest wide open at once (the celebration).
    pub fn open_chest(&mut self, ctx: &mut Ctx) {
        self.stages.stop(ctx);
        self.posed[4] = -1.0;
        self.pose_treasure(ctx, TREASURE_SECS);
    }

    /// The chest and its treasure `t` seconds into its reveal: the lid
    /// lifts slowly, the treasure rises out of the chest turning slowly,
    /// its light comes down onto it (as the reveal's light goes) and its
    /// sparkle wakes.
    fn pose_treasure(&mut self, ctx: &mut Ctx, t: f32) {
        let Some(tr) = &self.treasure else { return };
        let k = ease(t, 2.6, 5.2);
        let size = 2.2 * ease(t, 2.3, 3.2);
        ctx.set_transform3d(
            tr.gem,
            Tf3 {
                pos: tr.base + Vec3::Y * (0.85 + 1.15 * k),
                rot: Quat::from_rotation_y(tr.spin),
                scale: Vec3::splat(size),
            },
        );
        if self.posed[4] == t {
            return;
        }
        self.posed[4] = t;
        let lid = ease(t, 1.6, 4.0);
        ctx.set_transform3d(
            self.lid,
            Tf3 {
                pos: self.lid_base,
                rot: self.lid_rot * Quat::from_rotation_x(-lid * 1.9),
                scale: Vec3::ONE,
            },
        );
        ctx.set_visible(self.sparkle, t > 3.0);
        let down = ease(t, 4.0, 6.2);
        ctx.set_visible(self.treasure_light, t > 4.0);
        ctx.set_transform3d(
            self.treasure_light,
            Tf3::at_v(tr.base + Vec3::Y * (2.0 + 11.0 * (1.0 - down))),
        );
    }

    /// The finds `times` seconds into their reveals (idol, mural, map,
    /// cache; 0 asleep, 99 long awake).
    fn pose_finds(&mut self, ctx: &mut Ctx, times: &[f32; 4]) {
        let tint = reveal::tint(self.region);
        if let Some(idol) = &self.idol {
            let u = times[0];
            if self.posed[0] != u {
                // It wakes in character (animal_wake), its gem eyes
                // opening with the region's light.
                let rests: Vec<Tf3> = idol.parts.iter().map(|p| p.1).collect();
                let (lift, open, poses) = animal_wake(idol.region, u, &rests);
                ctx.set_transform3d(
                    idol.node,
                    Tf3 {
                        pos: idol.pos + Vec3::Y * lift,
                        rot: idol.rot,
                        scale: Vec3::splat(ANIMAL_SCALE),
                    },
                );
                for ((n, _), tf) in idol.parts.iter().zip(poses) {
                    ctx.set_transform3d(*n, tf);
                }
                ctx.set_transform3d(
                    idol.eyes,
                    Tf3 {
                        scale: Vec3::new(1.0, open.max(0.05), 1.0),
                        ..idol.eyes_rest
                    },
                );
                let g = tint * (open * (6.0 - 3.5 * ease(u, 3.4, 4.4)));
                ctx.set_params(self.eye_mat, 0, &[[g.x, g.y, g.z, 1.0]]);
            }
        }
        if let Some((_, groups)) = &self.mural {
            let u = times[1];
            if self.posed[1] != u {
                // The tiles unfold left to right, the top row first.
                for (ci, (node, items)) in groups.iter().enumerate() {
                    let tiles: Vec<Tf3> = items
                        .iter()
                        .enumerate()
                        .map(|(j, it)| {
                            let at = 1.1 + ci as f32 * 0.24 + (2 - j as i32).max(0) as f32 * 0.12;
                            let k = ease(u, at, at + 0.55);
                            Tf3 {
                                scale: Vec3::new(0.6 * k, 0.6, 1.0),
                                ..*it
                            }
                        })
                        .collect();
                    ctx.set_instances3d(*node, 0, &tiles);
                }
            }
        }
        if let Some(mp) = &self.map {
            let u = times[2];
            if self.posed[2] != u {
                // It unrolls to the right, the roll travelling along.
                let k = ease(u, 1.3, 2.4).max(0.05);
                ctx.set_transform3d(
                    mp.sheet,
                    Tf3 {
                        pos: mp.edge,
                        rot: mp.rot,
                        scale: Vec3::new(mp.len * k, 1.0, 1.0),
                    },
                );
                ctx.set_transform3d(
                    mp.roll,
                    Tf3 {
                        pos: mp.edge + mp.rot * Vec3::new(mp.len * k, 0.0, 0.045),
                        rot: mp.rot,
                        scale: Vec3::ONE,
                    },
                );
            }
        }
        if let Some((_, node, base)) = &self.cache {
            let u = times[3];
            if self.posed[3] != u {
                // Its relics rise one by one into a slow ring of light,
                // then drift up and fade away (to the family's count).
                let gone = ease(u, 4.0, 4.9);
                let items: Vec<Tf3> = (0..8)
                    .map(|i| {
                        let at = 1.4 + i as f32 * 0.18;
                        let k = ease(u, at, at + 0.9);
                        let a = i as f32 / 8.0 * TAU + 0.35 * u.min(10.0);
                        let ring = Vec3::new(
                            a.cos() * 0.6,
                            0.45 + 0.65 * k + 0.05 * (u * 2.0 + i as f32).sin(),
                            a.sin() * 0.6,
                        );
                        let p = *base + cache_rest(i).lerp(ring, k) + Vec3::Y * 0.6 * gone;
                        Tf3 {
                            pos: p,
                            rot: Quat::from_rotation_y(u * 0.8 + i as f32),
                            scale: Vec3::splat((0.55 + 0.1 * k) * (1.0 - gone)),
                        }
                    })
                    .collect();
                ctx.set_instances3d(*node, 0, &items);
            }
        }
        self.posed[..4].copy_from_slice(times);
    }

    /// A discovery at a dead end wakes (its own way: pose_finds), in a
    /// shaft of light with dust hanging in it, glyphs running along the
    /// walls towards it, a glow inside it, motes rising.
    pub fn reveal_find(&mut self, ctx: &mut Ctx, m: &Maze, room: usize) {
        let RoomKind::DeadEnd(f) = m.rooms[room].kind else {
            return;
        };
        let Some(&(_, focus)) = self.finds.iter().find(|x| x.0 == room) else {
            return;
        };
        let secret = m.rooms[room]
            .parent
            .is_some_and(|h| m.halls[h].gate == Gate::Hidden);
        let secs = f.reveal_secs(secret);
        let (c, a, r, h) = frame(m, room);
        let back = world(c + a * (h - 0.03), 0.0);
        let (across, into) = (world_dir(r), -world_dir(a));
        let mut s = Show::new(secs, focus);
        s.glints = side_runs(
            c,
            a,
            r,
            h,
            3.4,
            2.9,
            if secret { 8 } else { 6 },
            0.22,
            0.3,
            0.11,
        );
        s.shaft = Some((3.4, 0.0, secs));
        s.dust = Some((focus + Vec3::Y * 3.4, 0.45, 3.4, 0.0, secs - 0.2));
        s.light = Some((0.15, secs));
        s.motes = Some((0.5, 2.2, 1.9, secs));
        match f {
            Find::Idol => {
                // The animal stone wakes by its own eyes' light and the
                // glyphs round it (no shaft from above: not a shrine).
                s.shaft = None;
                s.glints.extend(reveal::arc(
                    back + Vec3::Y * 1.85,
                    across,
                    into,
                    1.3,
                    4,
                    0.2,
                    1.0,
                    0.1,
                ));
                s.halo = Some((0.45, 1.6, secs));
            }
            Find::Mural => {
                // Light along the top of the painting, from both sides.
                for side in [-1.0f32, 1.0] {
                    s.glints.extend(reveal::run(
                        back + Vec3::Y * 3.2 + across * side * 1.5,
                        back + Vec3::Y * 3.2 + across * side * 0.2,
                        into,
                        4,
                        0.2,
                        1.0,
                        0.1,
                    ));
                }
                s.motes = Some((1.0, 2.4, 2.2, secs));
            }
            Find::Map => {
                // The light traces the paths drawn on it.
                if let Some(mp) = &self.map {
                    let face = mp.rot * Vec3::Z;
                    let pts: Vec<Vec3> = mp
                        .path
                        .windows(2)
                        .flat_map(|w| [0.0, 0.5].map(|q| w[0].lerp(w[1], q)))
                        .chain(mp.path.last().copied())
                        .map(|p| mp.edge + mp.rot * Vec3::new(p.x * mp.len, p.y, 0.012))
                        .collect();
                    let n = pts.len();
                    for (i, p) in pts.into_iter().enumerate() {
                        s.glints.push(Glint {
                            pos: p,
                            face,
                            size: if i + 1 == n { 0.16 } else { 0.08 },
                            at: 2.2 + i as f32 * 0.1,
                        });
                    }
                }
                s.halo = Some((0.45, 2.0, secs));
            }
            Find::Cache => {
                s.glints.extend(reveal::arc(
                    back + Vec3::Y * 1.6,
                    across,
                    into,
                    1.5,
                    4,
                    0.22,
                    1.1,
                    0.1,
                ));
                s.halo = Some((0.8, 1.2, secs));
                s.motes = Some((0.8, 2.6, 1.6, secs));
            }
        }
        self.stages.play(ctx, s);
    }

    /// A cracked wall gives way (its sinking: update): light runs up
    /// round the doorway, the passage breathes light, dust sifts down.
    pub fn reveal_passage(&mut self, ctx: &mut Ctx, m: &Maze, hall: usize) {
        let room = m.halls[hall].from;
        let (c, h) = (m.rooms[room].pos(), m.rooms[room].half());
        let n = dir_vec(m.hall_dir(hall));
        let side = Vec2::new(-n.y, n.x);
        let face = -world_dir(n);
        let wall = c + n * (h - 0.03);
        let mut s = Show::new(PASSAGE_SECS, world(c + n * (h - 0.5), 1.9));
        for sd in [-1.0f32, 1.0] {
            let jamb = wall + side * sd * (HALL_HALF + 0.3);
            s.glints.extend(reveal::run(
                world(jamb, 0.4),
                world(jamb, 3.6),
                face,
                6,
                0.2,
                0.1,
                0.09,
            ));
            s.glints.extend(reveal::run(
                world(jamb, 4.15),
                world(wall + side * sd * 0.3, 4.15),
                face,
                3,
                0.2,
                0.65,
                0.09,
            ));
        }
        s.halo = Some((1.0, 1.4, PASSAGE_SECS));
        s.motes = Some((1.0, 2.0, 1.8, PASSAGE_SECS));
        s.dust = Some((
            world(c + n * (h + 0.2), HALL_H - 0.1),
            1.3,
            3.6,
            0.8,
            PASSAGE_SECS - 0.2,
        ));
        s.light = Some((1.2, PASSAGE_SECS));
        self.stages.play(ctx, s);
    }

    /// The torch lights a room's hidden carvings: the frieze's glyphs wake
    /// one after the other round the room (its corner relics rise:
    /// update).
    pub fn reveal_carvings(&mut self, ctx: &mut Ctx, m: &Maze, room: usize) {
        let Some((_, frieze)) = self.friezes.iter().find(|f| f.0 == room) else {
            return;
        };
        let mut s = Show::new(3.4, world(m.rooms[room].pos(), 2.0));
        s.glints = frieze.clone();
        self.stages.play(ctx, s);
    }

    /// A puzzle door solved: light runs to it (from the switch, or as the
    /// gem blooms), up its frame and over it; then dust sifts down as it
    /// grinds up.
    pub fn reveal_gate(&mut self, ctx: &mut Ctx, m: &Maze, hall: usize) {
        let a = m.rooms[m.halls[hall].from].pos();
        let dir = dir_vec(m.hall_dir(hall));
        let side = Vec2::new(-dir.y, dir.x);
        let door = a + dir * m.hall_len(hall) * DOOR_AT;
        let secs = GATE_LEAD + DOOR_SECS + 0.3;
        let mut s = Show::new(secs, world(door - dir * 0.6, 1.4));
        let mut t0 = 0.0;
        if let Some(&(_, at, face)) = self.switch_at.iter().find(|x| x.0 == hall) {
            // From the switch along the wall to the door.
            let to = world(door - dir * 0.35, 0.9)
                + (at - world(door, 0.9)).project_onto(world_dir(side));
            s.glints
                .extend(reveal::run(at, to, face, 5, 0.18, 0.0, 0.08));
            s.halo_at = Some(at);
            s.halo = Some((0.4, 0.0, GATE_LEAD + 0.8));
            t0 = 0.4;
        } else {
            // The gem on the door blooms with the sunbeam.
            s.halo_at = Some(world(door - dir * 0.32, 2.0));
            s.halo = Some((0.7, 0.0, GATE_LEAD + 0.25));
        }
        for sd in [-1.0f32, 1.0] {
            let jamb = door - dir * 0.35 + side * sd * (HALL_HALF - 0.03);
            s.glints.extend(reveal::run(
                world(jamb, 0.3),
                world(jamb, 3.5),
                world_dir(-side * sd),
                6,
                0.2,
                t0,
                0.08,
            ));
            s.glints.extend(reveal::run(
                world(
                    door - dir * 0.35 + side * sd * (HALL_HALF - 0.35),
                    HALL_H - 0.03,
                ),
                world(door - dir * 0.35, HALL_H - 0.03),
                -Vec3::Y,
                3,
                0.2,
                t0 + 0.5,
                0.08,
            ));
        }
        s.dust = Some((world(door, HALL_H - 0.05), 1.4, 3.6, GATE_LEAD, secs));
        s.motes = Some((0.9, 1.8, GATE_LEAD + 0.6, secs));
        s.light = Some((0.1, secs));
        self.stages.play(ctx, s);
    }

    /// The treasure's reveal, the biggest: a shaft of light comes down
    /// onto the chest, dust hanging in it; glyphs run along both walls and
    /// arch over it; the lid lifts, a glow wakes inside, and the treasure
    /// rises out turning slowly, motes spiralling round it (its motion:
    /// pose_treasure).
    pub fn reveal_treasure(&mut self, ctx: &mut Ctx, m: &Maze) {
        let Some(tr) = &self.treasure else { return };
        let (c, a, r, h) = frame(m, tr.room);
        let focus = tr.base + Vec3::Y * 1.0;
        let mut s = Show::new(TREASURE_SECS, focus);
        s.glints = side_runs(c, a, r, h, 3.6, 3.2, 8, 0.26, 0.3, 0.12);
        s.glints.extend(reveal::arc(
            world(c + a * (h - 0.03), 2.4),
            world_dir(r),
            -world_dir(a),
            2.0,
            6,
            0.26,
            1.3,
            0.12,
        ));
        s.shaft = Some((5.3, 0.0, TREASURE_SECS));
        s.dust = Some((focus + Vec3::Y * 5.3, 0.6, 5.0, 0.0, TREASURE_SECS - 0.3));
        // (Its own light comes down as this one goes: pose_treasure.)
        s.light = Some((0.0, 6.3));
        s.halo = Some((1.1, 1.8, TREASURE_SECS));
        s.motes = Some((0.9, 3.2, 3.0, TREASURE_SECS));
        self.stages.play(ctx, s);
    }

    /// Where the camera should look during a party's reveal, and how much
    /// (0..1, eased in and out): a find, a cracked wall, a door.
    pub fn focus(&self, e: &Explore, p: &Party) -> Option<(Vec3, f32)> {
        let m = &e.maze;
        match &p.at {
            At::Find { room, t } => {
                let RoomKind::DeadEnd(f) = m.rooms[*room].kind else {
                    return None;
                };
                let secs = f.reveal_secs(
                    m.rooms[*room]
                        .parent
                        .is_some_and(|h| m.halls[h].gate == Gate::Hidden),
                );
                let at = self.finds.iter().find(|x| x.0 == *room)?.1;
                Some((at, ease(*t, 0.0, 1.3) * (1.0 - ease(*t, secs - 1.3, secs))))
            }
            At::Gate { hall, since, .. } if *since > 0.0 => {
                let a = m.rooms[m.halls[*hall].from].pos();
                let door = a + dir_vec(m.hall_dir(*hall)) * m.hall_len(*hall) * DOOR_AT;
                let end = GATE_LEAD + DOOR_SECS;
                Some((
                    world(door, 1.9),
                    ease(*since, 0.0, 1.2) * (1.0 - ease(*since, end - 1.2, end)),
                ))
            }
            At::Room { .. } => p.reveal.map(|(h, s)| {
                let room = m.halls[h].from;
                let at = m.rooms[room].pos() + dir_vec(m.hall_dir(h)) * m.rooms[room].half();
                (
                    world(at, 1.9),
                    ease(s, 0.0, 1.1) * (1.0 - ease(s, PASSAGE_SECS - 1.1, PASSAGE_SECS)),
                )
            }),
            _ => None,
        }
    }

    /// The treasure chamber's chest (its foot) and the room's way in.
    pub fn chest(&self) -> Option<Vec3> {
        self.treasure.as_ref().map(|t| t.base)
    }

    /// A hall relic taken: hidden, with a little burst.
    pub fn relic_taken(&mut self, ctx: &mut Ctx, hall: usize, j: u32) {
        if let Some((_, node, items)) = self.relics.iter_mut().find(|x| x.0 == hall) {
            if let Some(t) = items.get_mut(j as usize) {
                let pos = t.pos;
                t.scale = Vec3::ZERO;
                ctx.set_instances3d(*node, j as usize, &[*t]);
                self.twinkle(ctx, pos);
            }
        }
    }

    fn twinkle(&mut self, ctx: &mut Ctx, at: Vec3) {
        let b = ctx.spawn3d_with(
            Some(self.gem),
            Some(self.relic_mat),
            None,
            art::twinkle(at, 0.0).unwrap_or(Tf3::at_v(at)),
            op::NODEF_VISIBLE,
            1,
        );
        self.bursts.push((b, 0.0, at));
    }

    pub fn destroy(mut self, ctx: &mut Ctx) {
        for n in self.all.drain(..) {
            ctx.despawn(n);
        }
        self.clear_steps(ctx);
        for (n, ..) in self.bursts.drain(..) {
            ctx.despawn(n);
        }
        self.stages.destroy(ctx);
    }

    /// All the triangles in the temple (the budget test).
    #[cfg(test)]
    fn total(&self) -> usize {
        self.pieces
            .iter()
            .map(|p| p.nodes.iter().map(|n| n.1).sum::<usize>())
            .sum()
    }
}

fn put(ctx: &mut Ctx, nodes: &mut Vec<(Node, usize)>, m: Mb, mat: MaterialId, flags: u8) {
    if m.m.idx.is_empty() {
        return;
    }
    let tris = m.tris();
    let id = ctx.mesh3d(&m.m);
    nodes.push((
        ctx.spawn3d_with(Some(id), Some(mat), None, Tf3::IDENTITY, flags, 1),
        tris,
    ));
}

/// The temple's inside in its own stone (the outside palette's jade, red
/// rock or snow would read as flat coloured boxes in torchlight):
/// weathered grey-green stone in the jungle, sandstone in the desert, blue
/// stone in the ice monastery.
fn interior(p: &Palette, region: Region) -> Palette {
    let mut q = *p;
    q.stone = match region {
        Region::Jungle => [
            art::lin(0.30, 0.32, 0.25),
            art::lin(0.24, 0.26, 0.20),
            art::lin(0.40, 0.40, 0.31),
        ],
        Region::Desert => [
            art::lin(0.66, 0.46, 0.28),
            art::lin(0.55, 0.37, 0.22),
            art::lin(0.78, 0.58, 0.37),
        ],
        Region::Snow => [
            art::lin(0.38, 0.45, 0.58),
            art::lin(0.30, 0.36, 0.48),
            art::lin(0.50, 0.58, 0.72),
        ],
    };
    if region == Region::Jungle {
        q.moss = art::lin(0.20, 0.32, 0.16);
    }
    q
}

/// A torch flame: two crossed glowing diamonds (HDR colour: blooms).
fn glow_flame(m: &mut Mb, p: Vec3, c: Vec3) {
    for a in [0.0f32, PI / 2.0] {
        let d = Vec3::new(a.cos(), 0.0, a.sin()) * 0.11;
        let i = [
            m.v(p - d, Vec3::Y, Vec2::ZERO, c * 0.6, 1.0),
            m.v(p + Vec3::Y * 0.32, Vec3::Y, Vec2::ZERO, c, 1.0),
            m.v(p + d, Vec3::Y, Vec2::ZERO, c * 0.6, 1.0),
            m.v(p - Vec3::Y * 0.08, Vec3::Y, Vec2::ZERO, c * 0.8, 1.0),
        ];
        m.t(i[0], i[1], i[2]);
        m.t(i[0], i[2], i[3]);
        m.t(i[0], i[2], i[1]);
        m.t(i[0], i[3], i[2]);
    }
}

/// A thin strip from a to b in a flat plane (z fixed), seen from both
/// sides: a crack, a line of ink. Eight vertices.
fn crack_seg(m: &mut Mb, a: Vec3, b: Vec3, w: f32) {
    let d = (b - a).normalize_or(Vec3::Y);
    let n = Vec3::new(-d.y, d.x, 0.0) * w * 0.5;
    let col = Vec3::ONE;
    m.quad(a - n, a + n, b + n, b - n, col, 1.0);
    m.quad(a - n, b - n, b + n, a + n, col, 1.0);
}

/// A room on the plan: its centre, the way in (ahead), its right, its half
/// size.
fn frame(m: &Maze, room: usize) -> (Vec2, Vec2, Vec2, f32) {
    let a = dir_vec(m.room_dir(room));
    (
        m.rooms[room].pos(),
        a,
        Vec2::new(-a.y, a.x),
        m.rooms[room].half(),
    )
}

/// Glints running along both side walls from the way in towards the back
/// wall (and the find), from height y0 to y1.
#[allow(clippy::too_many_arguments)]
fn side_runs(
    c: Vec2,
    a: Vec2,
    r: Vec2,
    h: f32,
    y0: f32,
    y1: f32,
    n: usize,
    size: f32,
    t0: f32,
    step: f32,
) -> Vec<Glint> {
    let mut out = Vec::new();
    for s in [-1.0f32, 1.0] {
        let wall = c + r * s * (h - 0.03);
        out.extend(reveal::run(
            world(wall - a * (h * 0.8), y0),
            world(wall + a * (h * 0.75), y1),
            world_dir(-r * s),
            n,
            size,
            t0,
            step,
        ));
    }
    out
}

/// The animal stones' size: a little under 1.3 m tall on their rock.
const ANIMAL_SCALE: f32 = 1.35;

/// The guide light's size: gone within 2 m of a camera, full beyond
/// 3.6 m, and away while a find wakes or the treasure rises.
fn wisp_scale(near: f32, busy: bool) -> f32 {
    if busy {
        return 0.0;
    }
    smooth01((near - 2.0) / 1.6)
}

fn smooth01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A light beam along -Z from 0 to -1 (scaled to its length): an open
/// glow tube and a thin core inside it, uv.y running into the shaft
/// shader's bright band so it is even along its length, soft only at the
/// very ends.
fn beam_tube() -> Mb {
    let mut m = Mb::new();
    let rows = [(0.0f32, 0.05f32), (0.04, 0.32), (0.96, 0.52), (1.0, 0.9)];
    for r in [0.14f32, 0.05] {
        let sides = 12;
        let base = m.m.pos.len() as u32;
        for &(z, v) in &rows {
            for k in 0..=sides {
                let a = k as f32 / sides as f32 * TAU;
                let d = Vec3::new(a.cos(), a.sin(), 0.0);
                m.v(
                    d * r - Vec3::Z * z,
                    d,
                    Vec2::new(k as f32 / sides as f32, v),
                    Vec3::ONE,
                    0.0,
                );
            }
        }
        let row = sides as u32 + 1;
        for j in 0..rows.len() as u32 - 1 {
            for k in 0..sides as u32 {
                let a = base + j * row + k;
                m.t(a, a + row, a + 1);
                m.t(a + 1, a + row, a + row + 1);
            }
        }
    }
    m
}

/// An animal stone's stone and its top (moss, sand, frost): grey-green
/// in the jungle, sandstone in the desert, blue stone in the snow.
fn animal_stone_colours(region: Region) -> (Vec3, Vec3) {
    match region {
        Region::Jungle => (art::lin(0.36, 0.45, 0.35), art::lin(0.28, 0.44, 0.16)),
        Region::Desert => (art::lin(0.8, 0.6, 0.4), art::lin(0.92, 0.78, 0.55)),
        Region::Snow => (art::lin(0.5, 0.6, 0.74), art::lin(0.92, 0.95, 1.0)),
    }
}

/// The region's animal stone, its front -Z, its foot at `pos`: the
/// Parrot Stone on a carved perch (jungle), the Fox Stone curled up
/// (desert), the Owl Stone (snow). Rounded carved forms, inlaid gem eyes
/// (closed until they wake). Returns it and its triangles.
fn animal_stone(
    ctx: &mut Ctx,
    region: Region,
    mat: MaterialId,
    eye_mat: MaterialId,
    pos: Vec3,
    rot: Quat,
    all: &mut Vec<Node>,
) -> (Idol, usize) {
    let (col, top) = animal_stone_colours(region);
    let dark = col * 0.45;
    let light = col * 1.15;
    let mut body = Mb::new();
    // Parts: (mesh, its pivot (rest), its parent: None the body, Some(i)
    // part i).
    let mut parts: Vec<(Mb, Vec3, Option<usize>)> = Vec::new();
    // The eyes' place on the head (part 0 is always the head).
    let eyes_at;
    let peb = |m: &mut Mb, c: Vec3, r: Vec3, q: Quat, cc: Vec3, seed: f32, n: u32| {
        art::pebble(m, c, r, q, cc, top, seed, n)
    };
    match region {
        Region::Jungle => {
            // The perch: a carved branch on two stubby posts.
            for x in [-0.22f32, 0.22] {
                body.tube(
                    Vec3::new(x, 0.0, 0.0),
                    Vec3::new(x, 0.13, 0.0),
                    0.06,
                    0.05,
                    8,
                    col * 0.7,
                    col * 0.8,
                    0.0,
                    0.0,
                );
            }
            body.tube(
                Vec3::new(-0.42, 0.15, 0.0),
                Vec3::new(0.42, 0.17, 0.0),
                0.055,
                0.045,
                10,
                col * 0.75,
                col * 0.85,
                0.0,
                0.0,
            );
            // Feet gripping it, the body leaning forward a little, a pale
            // belly, the long tail feathers down the back.
            for x in [-0.07f32, 0.07] {
                peb(
                    &mut body,
                    Vec3::new(x, 0.2, -0.04),
                    Vec3::new(0.045, 0.035, 0.06),
                    Quat::IDENTITY,
                    dark * 1.3,
                    1.0,
                    8,
                );
            }
            peb(
                &mut body,
                Vec3::new(0.0, 0.45, 0.0),
                Vec3::new(0.16, 0.27, 0.16),
                Quat::from_rotation_x(0.08),
                col,
                2.0,
                16,
            );
            peb(
                &mut body,
                Vec3::new(0.0, 0.4, -0.08),
                Vec3::new(0.11, 0.2, 0.09),
                Quat::from_rotation_x(0.08),
                light,
                3.0,
                12,
            );
            // The long tail feathers, hanging down behind the perch.
            for (k, x) in [(0, -0.035f32), (1, 0.035), (2, 0.0)] {
                body.tube(
                    Vec3::new(x, 0.26, 0.1),
                    Vec3::new(x * 1.8, -0.42 - k as f32 * 0.06, 0.2 + k as f32 * 0.02),
                    0.075,
                    0.02,
                    8,
                    col * 0.9,
                    col * 0.75,
                    0.0,
                    0.0,
                );
            }
            // The head: round, a hooked beak, a small crest; side gem eyes.
            let mut head = Mb::new();
            peb(
                &mut head,
                Vec3::new(0.0, 0.08, 0.0),
                Vec3::new(0.13, 0.13, 0.13),
                Quat::IDENTITY,
                col * 1.05,
                4.0,
                14,
            );
            peb(
                &mut head,
                Vec3::new(0.0, 0.07, -0.08),
                Vec3::new(0.09, 0.08, 0.07),
                Quat::IDENTITY,
                light,
                5.0,
                10,
            );
            // A deep, hooked parrot's beak: curving down from a wide base,
            // a small lower beak tucked under it.
            peb(
                &mut head,
                Vec3::new(0.0, 0.06, -0.12),
                Vec3::new(0.055, 0.065, 0.055),
                Quat::IDENTITY,
                dark * 1.5,
                6.0,
                10,
            );
            head.tube(
                Vec3::new(0.0, 0.07, -0.15),
                Vec3::new(0.0, 0.03, -0.2),
                0.042,
                0.03,
                10,
                dark * 1.5,
                dark * 1.4,
                0.0,
                0.0,
            );
            head.tube(
                Vec3::new(0.0, 0.03, -0.2),
                Vec3::new(0.0, -0.04, -0.19),
                0.03,
                0.008,
                10,
                dark * 1.4,
                dark * 1.2,
                0.0,
                0.0,
            );
            peb(
                &mut head,
                Vec3::new(0.0, 0.0, -0.13),
                Vec3::new(0.035, 0.025, 0.035),
                Quat::IDENTITY,
                dark * 1.2,
                6.5,
                8,
            );
            for (k, a) in [(0, -0.3f32), (1, 0.0), (2, 0.3)] {
                head.tube(
                    Vec3::new(a * 0.1, 0.18, 0.02),
                    Vec3::new(a * 0.25, 0.3 - k as f32 * 0.0, 0.1),
                    0.03,
                    0.005,
                    6,
                    col,
                    light,
                    0.0,
                    0.0,
                );
            }
            parts.push((head, Vec3::new(0.0, 0.7, -0.02), None));
            eyes_at = Vec3::new(0.0, 0.1, -0.1);
            // The wings, folded at its sides (they lift as it wakes).
            for s in [-1.0f32, 1.0] {
                let mut w = Mb::new();
                peb(
                    &mut w,
                    Vec3::new(s * -0.01, -0.16, 0.04),
                    Vec3::new(0.045, 0.22, 0.13),
                    Quat::from_rotation_x(0.15),
                    col * 0.9,
                    7.0 + s,
                    12,
                );
                for k in 0..3 {
                    w.tube(
                        Vec3::new(s * 0.03, -0.22 - k as f32 * 0.04, 0.08 + k as f32 * 0.03),
                        Vec3::new(s * 0.035, -0.4 - k as f32 * 0.03, 0.16 + k as f32 * 0.03),
                        0.03,
                        0.006,
                        6,
                        col * 0.85,
                        col * 0.7,
                        0.0,
                        0.0,
                    );
                }
                parts.push((w, Vec3::new(s * 0.16, 0.62, 0.0), None));
            }
        }
        Region::Desert => {
            // A fennec fox curled up: a round body lying down, its bushy
            // tail wrapped round its front, paws tucked; its head resting
            // on its paws (it lifts as it wakes), its big ears.
            peb(
                &mut body,
                Vec3::new(0.02, 0.17, 0.06),
                Vec3::new(0.34, 0.18, 0.24),
                Quat::from_rotation_y(0.2),
                col,
                2.0,
                18,
            );
            peb(
                &mut body,
                Vec3::new(0.18, 0.22, 0.12),
                Vec3::new(0.16, 0.14, 0.15),
                Quat::IDENTITY,
                col * 1.02,
                3.0,
                12,
            );
            let tail = [
                Vec3::new(0.32, 0.1, 0.14),
                Vec3::new(0.34, 0.1, -0.08),
                Vec3::new(0.2, 0.09, -0.24),
                Vec3::new(0.0, 0.08, -0.3),
            ];
            for (k, c) in tail.iter().enumerate() {
                let r = 0.11 - k as f32 * 0.012;
                peb(
                    &mut body,
                    *c,
                    Vec3::new(r, r * 0.8, r * 1.1),
                    Quat::from_rotation_y(k as f32 * 0.6),
                    if k == 3 { light * 1.1 } else { col * 0.95 },
                    4.0 + k as f32,
                    10,
                );
            }
            for x in [-0.16f32, -0.04] {
                peb(
                    &mut body,
                    Vec3::new(x, 0.05, -0.27),
                    Vec3::new(0.05, 0.04, 0.08),
                    Quat::IDENTITY,
                    light,
                    9.0,
                    8,
                );
            }
            let mut head = Mb::new();
            peb(
                &mut head,
                Vec3::new(0.0, 0.05, -0.04),
                Vec3::new(0.13, 0.11, 0.12),
                Quat::IDENTITY,
                col * 1.04,
                5.0,
                14,
            );
            // A short, pointed fox's muzzle, a dark nose, pale cheek ruffs.
            head.tube(
                Vec3::new(0.0, 0.03, -0.11),
                Vec3::new(0.0, 0.01, -0.21),
                0.06,
                0.022,
                10,
                light,
                light,
                0.0,
                0.0,
            );
            peb(
                &mut head,
                Vec3::new(0.0, 0.015, -0.215),
                Vec3::new(0.022, 0.018, 0.018),
                Quat::IDENTITY,
                dark * 0.6,
                6.0,
                8,
            );
            for s in [-1.0f32, 1.0] {
                peb(
                    &mut head,
                    Vec3::new(s * 0.09, -0.01, -0.07),
                    Vec3::new(0.06, 0.05, 0.06),
                    Quat::IDENTITY,
                    light * 1.1,
                    7.0 + s,
                    10,
                );
            }
            parts.push((head, Vec3::new(-0.1, 0.2, -0.2), None));
            eyes_at = Vec3::new(0.0, 0.08, -0.15);
            // The ears: big fennec ears, each its own (they twitch).
            for s in [-1.0f32, 1.0] {
                let mut e = Mb::new();
                // Broad, splayed fennec ears (wide at the base, out to the
                // sides: a fox's, not a rabbit's), dark inside.
                let tilt = Quat::from_rotation_z(-s * 0.75);
                peb(
                    &mut e,
                    tilt * Vec3::new(0.0, 0.12, 0.0),
                    Vec3::new(0.095, 0.13, 0.025),
                    tilt,
                    col,
                    8.0 + s,
                    12,
                );
                peb(
                    &mut e,
                    tilt * Vec3::new(0.0, 0.11, -0.018),
                    Vec3::new(0.065, 0.095, 0.012),
                    tilt,
                    dark * 1.4,
                    8.5 + s,
                    10,
                );
                parts.push((e, Vec3::new(s * 0.08, 0.1, 0.0), Some(0)));
            }
        }
        Region::Snow => {
            // A snowy owl standing tall: an egg-shaped body, folded wings,
            // feet; the head turns and the eyes blink.
            peb(
                &mut body,
                Vec3::new(0.0, 0.4, 0.0),
                Vec3::new(0.25, 0.38, 0.23),
                Quat::IDENTITY,
                col,
                2.0,
                18,
            );
            peb(
                &mut body,
                Vec3::new(0.0, 0.36, -0.1),
                Vec3::new(0.17, 0.27, 0.13),
                Quat::IDENTITY,
                light,
                3.0,
                12,
            );
            for s in [-1.0f32, 1.0] {
                peb(
                    &mut body,
                    Vec3::new(s * 0.2, 0.42, 0.03),
                    Vec3::new(0.07, 0.3, 0.18),
                    Quat::from_rotation_z(s * 0.12),
                    col * 0.88,
                    4.0 + s,
                    12,
                );
                for k in 0..3 {
                    let x = s * 0.06 + (k as f32 - 1.0) * 0.025;
                    peb(
                        &mut body,
                        Vec3::new(x, 0.03, -0.12),
                        Vec3::new(0.02, 0.02, 0.05),
                        Quat::IDENTITY,
                        dark * 1.3,
                        5.0,
                        6,
                    );
                }
            }
            // Speckles carved into its breast.
            for k in 0..7 {
                let (x, y) = (
                    ((k * 37) % 5) as f32 * 0.06 - 0.12,
                    0.25 + (k % 4) as f32 * 0.1,
                );
                peb(
                    &mut body,
                    Vec3::new(x, y, -0.22),
                    Vec3::new(0.025, 0.015, 0.01),
                    Quat::IDENTITY,
                    col * 0.7,
                    6.0,
                    6,
                );
            }
            let mut head = Mb::new();
            peb(
                &mut head,
                Vec3::new(0.0, 0.1, 0.0),
                Vec3::new(0.23, 0.19, 0.2),
                Quat::IDENTITY,
                col * 1.04,
                7.0,
                16,
            );
            for s in [-1.0f32, 1.0] {
                peb(
                    &mut head,
                    Vec3::new(s * 0.09, 0.11, -0.16),
                    Vec3::new(0.095, 0.095, 0.03),
                    Quat::IDENTITY,
                    light * 1.1,
                    8.0,
                    12,
                );
                head.tube(
                    Vec3::new(s * 0.13, 0.24, -0.02),
                    Vec3::new(s * 0.2, 0.34, 0.0),
                    0.04,
                    0.006,
                    6,
                    col,
                    col * 0.9,
                    0.0,
                    0.0,
                );
            }
            head.tube(
                Vec3::new(0.0, 0.08, -0.18),
                Vec3::new(0.0, 0.0, -0.21),
                0.03,
                0.006,
                8,
                dark * 1.4,
                dark,
                0.0,
                0.0,
            );
            parts.push((head, Vec3::new(0.0, 0.76, 0.0), None));
            eyes_at = Vec3::new(0.0, 0.11, -0.19);
        }
    }
    let mut tris = body.tris();
    let bid = ctx.mesh3d(&body.m);
    let node = ctx.spawn3d_with(
        Some(bid),
        Some(mat),
        None,
        Tf3 {
            pos,
            rot,
            scale: Vec3::splat(ANIMAL_SCALE),
        },
        op::NODEF_DEFAULT,
        1,
    );
    let mut nodes: Vec<(Node, Tf3)> = Vec::new();
    for (m, pivot, parent) in &parts {
        tris += m.tris();
        let id = ctx.mesh3d(&m.m);
        let rest = Tf3::at_v(*pivot);
        let parent_node = parent.map_or(node, |i| nodes[i].0);
        let n = ctx.spawn3d_with(
            Some(id),
            Some(mat),
            Some(parent_node),
            rest,
            op::NODEF_DEFAULT,
            1,
        );
        all.push(n);
        nodes.push((n, rest));
    }
    // The gem eyes: two round inlays on the head, closed (squashed) until
    // they wake. (The owl's are bigger.)
    let er = if region == Region::Snow { 0.05 } else { 0.035 };
    let gap = if region == Region::Snow { 0.09 } else { 0.07 };
    let mut eyes = Mb::new();
    for s in [-1.0f32, 1.0] {
        art::pebble(
            &mut eyes,
            Vec3::new(s * gap, 0.0, 0.0),
            Vec3::new(er, er, er * 0.5),
            Quat::IDENTITY,
            Vec3::ONE,
            Vec3::ONE,
            0.0,
            10,
        );
    }
    tris += eyes.tris();
    let eid = ctx.mesh3d(&eyes.m);
    let eyes_rest = Tf3::at_v(eyes_at);
    let eyes_node = ctx.spawn3d_with(
        Some(eid),
        Some(eye_mat),
        Some(nodes[0].0),
        Tf3 {
            scale: Vec3::new(1.0, 0.05, 1.0),
            ..eyes_rest
        },
        op::NODEF_VISIBLE,
        1,
    );
    all.push(eyes_node);
    (
        Idol {
            node,
            eyes: eyes_node,
            eyes_rest,
            parts: nodes,
            pos,
            rot,
            region,
        },
        tris,
    )
}

/// How an animal stone wakes, `u` seconds into its reveal: the root's
/// lift and the moving parts' transforms (head first), and how open its
/// eyes are. The parrot ruffles and lifts its wings a little; the fox
/// lifts its head off its paws and its ears twitch; the owl turns its
/// head to one side and back, and blinks.
fn animal_wake(region: Region, u: f32, rests: &[Tf3]) -> (f32, f32, Vec<Tf3>) {
    let open = ease(u, 1.5, 2.1);
    let mut out: Vec<Tf3> = rests.to_vec();
    match region {
        Region::Jungle => {
            // A ruffle (a quick shiver of the body), the head cocks, the
            // wings lift out a little and settle half-way.
            let ruffle = (u * 38.0).sin() * 0.04 * (ease(u, 1.9, 2.1) - ease(u, 2.4, 2.8));
            let lift = 0.7 * ease(u, 2.0, 2.8) * (1.0 - 0.55 * ease(u, 3.2, 4.2));
            let cock = 0.3 * (PI * ease(u, 1.6, 4.0)).sin();
            out[0].rot = Quat::from_rotation_z(cock) * Quat::from_rotation_y(-cock * 0.6);
            for (i, s) in [(1usize, -1.0f32), (2, 1.0)] {
                out[i].rot = Quat::from_rotation_z(s * (0.75 * lift + ruffle))
                    * Quat::from_rotation_x(-0.2 * lift);
            }
            (ruffle * 0.2, open, out)
        }
        Region::Desert => {
            // The head rises off the paws and looks up a little; the ears
            // twitch twice.
            let up = ease(u, 1.4, 2.8);
            out[0].rot = Quat::from_rotation_x(
                0.45 * (1.0 - up) - 0.12 * up * (PI * ease(u, 2.8, 4.3)).sin(),
            ) * Quat::from_rotation_y(0.25 * (PI * ease(u, 2.6, 4.2)).sin());
            out[0].pos = rests[0].pos + Vec3::new(0.0, 0.06 * up, -0.03 * up);
            let twitch = |a: f32| (((u - a) / 0.18).clamp(0.0, 1.0) * PI).sin();
            for (i, s) in [(1usize, -1.0f32), (2, 1.0)] {
                let tw = twitch(if s < 0.0 { 2.9 } else { 3.3 }) + twitch(3.7) * 0.7;
                out[i].rot =
                    Quat::from_rotation_z(s * 0.3 * tw) * Quat::from_rotation_x(-0.15 * tw);
            }
            (0.0, open, out)
        }
        Region::Snow => {
            // The head turns to one side and back (owls turn far), and
            // the eyes blink twice once open.
            let turn = 0.9 * (PI * ease(u, 1.9, 4.1)).sin();
            out[0].rot = Quat::from_rotation_y(turn);
            let blink = |a: f32| 1.0 - (((u - a) / 0.16).clamp(0.0, 1.0) * PI).sin();
            (0.0, open * blink(2.5) * blink(3.6), out)
        }
    }
}

/// Where the secret cache's relics rest in its heap (from its foot).
fn cache_rest(i: usize) -> Vec3 {
    let a = i as f32 * 2.1 + 0.4;
    let r = 0.15 + (i as f32 * 0.29) % 0.4;
    Vec3::new(a.cos() * r, 0.2 + (i % 2) as f32 * 0.08, a.sin() * r)
}

/// Everyone's torch: a flame in the hand (it follows the avatar's wrist).
/// Inside, it lights the dark round them; lifted (a hand raised over the
/// head), brighter and further.
pub struct Torches {
    flames: Vec<Node>,
    low: Vec<Node>,
    high: Vec<Node>,
    /// The wrist each is attached to (true: the right), per slot.
    hand: Vec<Option<bool>>,
}

/// One player's torch this frame: slot, lifted, in the right hand.
#[derive(Clone, Copy, Debug)]
pub struct TorchState {
    pub slot: usize,
    pub up: bool,
    pub right: bool,
}

impl Torches {
    pub fn new(ctx: &mut Ctx, glow: MaterialId, region: Region) -> Torches {
        let mut m = Mb::new();
        let flame = Vec3::new(6.0, 2.8, 0.7);
        glow_flame(&mut m, Vec3::new(0.0, 0.12, 0.0), flame);
        let mut stick = Mb::new();
        stick.tube(
            Vec3::new(0.0, 0.14, 0.0),
            Vec3::new(0.0, -0.3, 0.0),
            0.04,
            0.03,
            5,
            Vec3::new(0.35, 0.2, 0.1),
            Vec3::new(0.3, 0.17, 0.08),
            0.0,
            0.0,
        );
        let (fm, sm) = (ctx.mesh3d(&m.m), ctx.mesh3d(&stick.m));
        let col = if region == Region::Snow {
            Color::srgb(0.8, 0.88, 1.0)
        } else {
            Color::srgb(1.0, 0.7, 0.4)
        };
        let mut t = Torches {
            flames: Vec::new(),
            low: Vec::new(),
            high: Vec::new(),
            hand: vec![None; 4],
        };
        for _ in 0..4 {
            let f = ctx.spawn3d_with(
                Some(fm),
                Some(glow),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            );
            ctx.spawn3d_with(
                Some(sm),
                Some(glow),
                Some(f),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            );
            let lo = ctx.light3d(
                &Light::point(col, 1.6e5, 6.0),
                Some(f),
                Tf3::at(0.0, 0.3, 0.0),
            );
            let hi = ctx.light3d(
                &Light::point(col, 7.0e5, 13.0),
                Some(f),
                Tf3::at(0.0, 0.3, 0.0),
            );
            for n in [f, lo, hi] {
                ctx.set_visible(n, false);
            }
            t.flames.push(f);
            t.low.push(lo);
            t.high.push(hi);
        }
        t
    }

    /// Who holds a torch now (an empty list: all put away), and whether
    /// they light anything (inside).
    pub fn update(&mut self, ctx: &mut Ctx, who: &[TorchState], inside: bool) {
        for s in 0..4 {
            let Some(me) = who.iter().find(|w| w.slot == s) else {
                if self.hand[s].take().is_some() {
                    ctx.detach3d(self.flames[s]);
                }
                ctx.set_visible(self.flames[s], false);
                ctx.set_visible(self.low[s], false);
                ctx.set_visible(self.high[s], false);
                continue;
            };
            if self.hand[s] != Some(me.right) {
                self.hand[s] = Some(me.right);
                let joint = if me.right {
                    op::JOINT_RIGHT_WRIST
                } else {
                    op::JOINT_LEFT_WRIST
                };
                ctx.attach3d(self.flames[s], s, joint, Vec3::new(0.0, 0.08, 0.0), false);
            }
            // (Outside in daylight the flame shows only when lifted: a
            // bright flame at the hip would bloom into a blob.)
            ctx.set_visible(self.flames[s], inside || me.up);
            ctx.set_visible(self.low[s], inside && !me.up);
            ctx.set_visible(self.high[s], inside && me.up);
            if inside {
                // A flame's flicker: the light shifts a little (its shadows
                // and pools move; the brightness stays steady).
                let t = ctx.time() + s as f32 * 1.7;
                let j = Vec3::new(
                    (t * 13.0).sin() * 0.03,
                    0.3 + (t * 17.0).sin() * (t * 5.3).cos() * 0.04,
                    (t * 11.0).cos() * 0.03,
                );
                let l = if me.up { self.high[s] } else { self.low[s] };
                ctx.set_transform3d(l, Tf3::at_v(j));
            }
        }
    }

    pub fn destroy(self, ctx: &mut Ctx) {
        for n in self.flames.into_iter().chain(self.low).chain(self.high) {
            ctx.despawn(n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::Course;
    use crate::quality::TIERS;
    use crate::temple::autopilot;
    use crate::trail::Intent;
    use crate::world::{LookKind, World};

    /// Walks the temple (one party, or two apart) and returns the most
    /// triangles drawn in a frame.
    fn walk(
        region: Region,
        slots: &[usize],
        tier: crate::quality::Tier,
        apart: bool,
    ) -> (usize, Temple3d) {
        let mut ctx = Ctx::new();
        let w = World::new(
            &mut ctx,
            LookKind::for_region(region, false),
            Course::new(region, 0),
            tier,
        );
        let maze = Maze::new(region);
        let mut t = Temple3d::new(&mut ctx, &maze, &w.mats, &w.look.pal);
        assert!(
            t.total() < 400_000,
            "{region:?}: {} triangles in all",
            t.total()
        );
        let mut e = Explore::new(maze, slots);
        if apart {
            // Blue a hall behind Red all the way.
            let mut q = e.parties[0].clone();
            q.slots = vec![slots[1]];
            e.parties[0].slots = vec![slots[0]];
            e.parties.push(q);
        }
        let mut worst = 0;
        let mut cues = Vec::new();
        for f in 0..(300.0 * 30.0) as usize {
            let mut intents = vec![Intent::default(); 4];
            for (pi, p) in e.parties.iter().enumerate() {
                for &s in &p.slots {
                    intents[s] = if pi == 1 && f < 300 {
                        Intent::default()
                    } else {
                        autopilot(&e, pi)
                    };
                }
            }
            e.step(&intents, 1.0 / 30.0, &mut cues);
            let groups: Vec<Vec3> = e.parties.iter().map(|p| world(e.place(p).0, 0.0)).collect();
            t.update(&mut ctx, &e, &groups, &tier);
            worst = worst.max(t.tris);
            if e.finished() {
                break;
            }
            crate::world::tests::next_frame(&mut ctx);
        }
        assert!(e.finished(), "{region:?}");
        (worst, t)
    }

    #[test]
    fn the_temple_fits_the_phone_budget_in_every_region() {
        for region in Region::ALL {
            let (worst, t) = walk(region, &[0, 1], TIERS[0], false);
            assert!(
                worst < 160_000,
                "{region:?}: {worst} triangles drawn at worst"
            );
            assert!(t.lit.iter().filter(|l| **l).count() <= TIERS[0].torches);
            // Two apart, two views (at the split tier).
            let (worst, _) = walk(region, &[0, 1], TIERS[3], true);
            assert!(
                worst < 200_000,
                "{region:?}: {worst} triangles drawn at worst, apart"
            );
        }
    }

    /// A frame of 1/30 s (the reveals run on the frame's time).
    fn timed_frame(ctx: &mut Ctx, time: f32) {
        use dadtainment_sdk::protocol::{Input, Writer};
        let mut w = Writer::default();
        Input {
            time,
            dt: 1.0 / 30.0,
            ..Input::default()
        }
        .encode(&mut w);
        assert!(ctx.begin_frame(&w.buf));
    }

    /// Exploring everything (every dead end first, the torch up in every
    /// room), with two players: every kind of reveal plays, each ends on
    /// its own and play goes on, never more than three at once, and the
    /// budget holds while they play.
    #[test]
    fn every_reveal_ends_on_its_own_within_the_budget() {
        use crate::temple::Cue;
        for region in Region::ALL {
            let mut ctx = Ctx::new();
            let tier = TIERS[0];
            let w = World::new(
                &mut ctx,
                LookKind::for_region(region, false),
                Course::new(region, 0),
                tier,
            );
            let maze = Maze::new(region);
            let mut t = Temple3d::new(&mut ctx, &maze, &w.mats, &w.look.pal);
            let mut e = Explore::new(maze, &[0, 1]);
            let (mut worst, mut kinds) = (0, Vec::new());
            let mut find_for = 0.0f32;
            let mut longest = 0.0f32;
            let dt = 1.0 / 30.0;
            for _ in 0..(400.0 * 30.0) as usize {
                let mut intents = vec![Intent::default(); 4];
                for (pi, p) in e.parties.iter().enumerate() {
                    let mut i = autopilot(&e, pi);
                    if let At::Room { room, t: rt, .. } = p.at {
                        let way = e.maze.way_on(room);
                        i.torch = rt < 1.5;
                        i.turn = e
                            .options(room)
                            .into_iter()
                            .find(|&h| Some(h) != way)
                            .or(way)
                            .map_or(0.0, |h| e.maze.side_of(room, h) * 0.8);
                    }
                    for &s in &p.slots {
                        intents[s] = i;
                    }
                }
                let mut cues = Vec::new();
                e.step(&intents, dt, &mut cues);
                for c in cues {
                    let m = e.maze.clone();
                    match c {
                        Cue::Found(room, _) => t.reveal_find(&mut ctx, &m, room),
                        Cue::Revealed(h) => t.reveal_passage(&mut ctx, &m, h),
                        Cue::Lit(room) if m.rooms[room].kind == RoomKind::Junction => {
                            t.reveal_carvings(&mut ctx, &m, room)
                        }
                        Cue::Puzzle(h, crate::puzzle::Cue::Solved) => {
                            t.reveal_gate(&mut ctx, &m, h)
                        }
                        Cue::Treasure => t.reveal_treasure(&mut ctx, &m),
                        _ => continue,
                    }
                    kinds.push(std::mem::discriminant(&c));
                }
                // Nobody waits at a find longer than its reveal.
                find_for = if e.parties.iter().any(|p| matches!(p.at, At::Find { .. })) {
                    find_for + dt
                } else {
                    0.0
                };
                longest = longest.max(find_for);
                let groups: Vec<Vec3> =
                    e.parties.iter().map(|p| world(e.place(p).0, 0.0)).collect();
                t.update(&mut ctx, &e, &groups, &tier);
                worst = worst.max(t.tris);
                if e.finished() {
                    break;
                }
                timed_frame(&mut ctx, e.clock);
            }
            assert!(e.finished(), "{region:?}: stuck at {:?}", e.parties[0].at);
            assert_eq!(
                e.finds.len(),
                4,
                "{region:?}: every dead end ({:?}, walks {:?}, revealed {:?})",
                e.finds,
                e.parties[0].walks,
                e.revealed
            );
            assert!(
                longest <= 5.0 + dt * 2.0,
                "{region:?}: held {longest} s at a find"
            );
            assert!(
                worst < 160_000,
                "{region:?}: {worst} triangles drawn at worst"
            );
            for c in [
                Cue::Found(0, Find::Idol),
                Cue::Revealed(0),
                Cue::Lit(0),
                Cue::Puzzle(0, crate::puzzle::Cue::Solved),
                Cue::Treasure,
            ] {
                assert!(
                    kinds.contains(&std::mem::discriminant(&c)),
                    "{region:?}: no {c:?}"
                );
            }
            // The treasure's reveal ends on its own, too.
            for k in 0..(TREASURE_SECS * 30.0) as usize + 10 {
                timed_frame(&mut ctx, e.clock + k as f32 / 30.0);
                t.update(&mut ctx, &e, &[world(e.place(&e.parties[0]).0, 0.0)], &tier);
            }
            assert_eq!(t.stages.tris(), 0, "{region:?}: a reveal still playing");
        }
    }

    #[test]
    fn facing_turns_a_body_from_behind_to_the_way() {
        // An avatar faces -Z: yaw 0 faces north on the plan.
        assert!(yaw_of(Vec2::new(0.0, -1.0)).abs() < 1e-5);
        let east = Quat::from_rotation_y(yaw_of(Vec2::new(1.0, 0.0))) * Vec3::NEG_Z;
        assert!((east - Vec3::X).length() < 1e-4, "{east:?}");
    }
}
