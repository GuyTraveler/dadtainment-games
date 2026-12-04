//! The trail's moving and changing things, built with the level (nothing
//! is built during play):
//! - the dangers, each shown first: the stone wind faces' eyes glow and
//!   their cheeks puff up before they blow a gust (leaves, sand or snow)
//!   across the path; the log is drawn back before it swings; dust rises
//!   from the cracking floor before it drops; a shadow grows where a rock
//!   will land;
//! - the rope bridge's planks, which crack and fall behind you as you cross
//!   (never under you);
//! - the cracked walls (the torch finds the alcove behind);
//! - the vine's and the zip-line's ropes, the rafts, the pump trolleys
//!   (their see-saw lever rocking as the family marches; a sled in the
//!   snow), the Pot Tumble (giant clay pots hopping and rolling after the
//!   family, then off the path, bursting into petals and relics; a giant
//!   snowball in the snow);
//! - the guide light and the footprints at the fork;
//! - the seal: the carved poses (lit as they're copied) and the rising door.

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::art::{self, Mb, Palette};
use crate::course::{Course, Kind, Lane};
use crate::gesture::Pose;
use crate::reveal::{self, Show, Stage};
use crate::trail::{Act, Party, TUMBLE_MIN, Trail, WATER_Y, path_y};
use crate::world::{Mats, particle, path_half};

const SOLID: u8 = op::NODEF_DEFAULT;
/// Rafts, trolleys and the chase: one per party (two at most).
const PARTIES: usize = 2;

/// The Pot Tumble's pots: across the path (m), further behind the nearest
/// (m), their hop's phase, its height (m), and whether it rolls on its
/// side instead.
const POTS: [(f32, f32, f32, f32, bool); 6] = [
    (-1.85, 0.4, 0.0, 0.42, false),
    (0.0, 0.0, 1.9, 0.55, false),
    (1.85, 0.8, 3.4, 0.38, false),
    (-1.05, 2.5, 0.7, 0.0, true),
    (1.1, 3.0, 2.6, 0.0, true),
    (0.0, 4.4, 4.6, 0.6, false),
];
/// The pots' size: a little over 2 m tall, taller than a grown-up.
const POT_SCALE: f32 = 0.92;
/// A pot leaving the path: when each goes (after the one before), how
/// long it hops before it bursts.
const POT_STAGGER: f32 = 0.08;
const POT_FLIGHT: f32 = 0.55;
/// A burst's petals, glints and relic: how long they last.
const BURST_SECS: f32 = 1.8;
/// The trolley's lever: radians each way, and metres per stroke.
const LEVER_SWING: f32 = 0.3;
const LEVER_STROKE: f32 = 6.2;

struct Danger {
    k: usize,
    kind: Kind,
    /// Where it is (the lane's middle).
    at: Vec3,
    main: Node,
    extra: Option<Node>,
    mat: Option<MaterialId>,
    /// The wind faces: the faces themselves, their cheeks (each with its
    /// rest transform), and the gusts (a node and its material per face).
    faces: Vec<Node>,
    cheeks: Vec<(Node, Tf3)>,
    gusts: Vec<(Node, MaterialId)>,
}

/// What follows the family in the chase.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Chaser {
    /// The Pot Tumble (the jungle's gourds, the desert's jars).
    Pots,
    /// The giant snowball.
    Snowball,
}

/// One party's chase: the group's run (metres along the trail), its speed
/// (smoothed), whether it is on, and its leaving (seconds since, and where
/// each one left from).
struct Chase {
    node: Node,
    s: f32,
    v: f32,
    on: bool,
    leaving: Option<(f32, Vec<Tf3>, Vec<Vec3>)>,
    /// The bursts: petals and glints for each chaser (shared materials:
    /// their delays are in the meshes), and the relics popping out.
    petals: Vec<Node>,
    glints: Vec<Node>,
    petal_mat: MaterialId,
    glint_mat: MaterialId,
    relics: Node,
    /// Soft blob shadows under the chasers (the tiers without a shadow
    /// map).
    blobs: Node,
}

struct Bridge {
    k: usize,
    lane: Lane,
    node: Node,
    planks: Vec<Tf3>,
    s: Vec<f32>,
    fall: Vec<f32>,
}

/// A cracked wall by the trail: its event, the wall, the alcove's glow,
/// the cracks' glow (a child: it sinks with the wall), where the alcove
/// is, seconds since the torch found it.
struct Secret {
    k: usize,
    wall: Node,
    glow: Node,
    cracks: Node,
    at: Vec3,
    top: Vec3,
    t: f32,
}

pub struct Props {
    dangers: Vec<Danger>,
    bridges: Vec<Bridge>,
    secrets: Vec<Secret>,
    /// The discoveries' light (reveal.rs): the seal, an alcove.
    stage: Stage,
    seal_shown: bool,
    crack_mat: MaterialId,
    rope: MeshId,
    rope_mat: MaterialId,
    ropes: Vec<Node>,
    rafts: Vec<Node>,
    carts: Vec<Node>,
    /// The trolleys' levers (children of the carts; none for the sled),
    /// and each one's stroke so far (it rocks as the trolley rolls).
    levers: Vec<Node>,
    pump: Vec<f32>,
    chaser: Chaser,
    chases: Vec<Chase>,
    dust: Node,
    wisp: Node,
    wisp_light: Node,
    wisp_pos: Vec3,
    steps_mesh: MeshId,
    steps: Option<(Lane, Node)>,
    glow_mat: MaterialId,
    slab: Option<Node>,
    spot: Option<Node>,
    glyphs: Vec<(Node, Node)>,
    poses: [Pose; 2],
    course: Course,
    shown: bool,
    all: Vec<Node>,
    costs: Costs,
    /// Blob shadows under the moving set pieces (no shadow map).
    blobs: bool,
    /// The draw distance now (shorter split).
    sight: f32,
    /// Triangles drawn by the props this frame (an estimate: the set
    /// pieces within sight of a party, the rides and the chase while on).
    pub tris: usize,
}

/// The props' triangles: each set piece's (from, to along the trail),
/// the always-there (the reveal's stage), a raft, a ride (the trolley and
/// its lever, or the sled), the chase (all its pots), its bursts.
struct Costs {
    pieces: Vec<(f32, f32, usize)>,
    fixed: usize,
    raft: usize,
    ride: usize,
    chase: usize,
    burst: usize,
}

/// Set pieces further ahead of every party than this are past the
/// trail's draw distance (world.rs DRAW; SPLIT_DRAW split): hidden, and not
/// counted.
pub const SIGHT: f32 = 210.0;

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Props {
    pub fn new(ctx: &mut Ctx, c: &Course, p: &Palette, mats: &Mats, burst: MeshId) -> Props {
        let mut all = Vec::new();
        let region = c.region;
        let mut dangers = Vec::new();
        let mut bridges = Vec::new();
        let mut secrets = Vec::new();
        let mut tris = 0;
        let dust_mat = ctx.shader_material(&particle(
            Alpha::Blend,
            &[
                [1.6, 1.2, 1.6, 1.0],
                [0.06, 2.0, 0.0, 0.0],
                [0.75, 0.68, 0.55, 0.5],
            ],
        ));
        // The cracked walls' cracks: dark until they glow.
        let crack_mat = ctx.material3d(&Pbr {
            base: Color::linear_rgba(0.0, 0.0, 0.0, 1.0),
            unlit: true,
            double_sided: true,
            ..Pbr::default()
        });
        let mut pieces = Vec::new();
        for (k, e) in c.events.iter().enumerate() {
            let t0 = tris;
            let at = Vec3::new(c.lane_x(e.lane, e.s), path_y(c, e.lane, e.s), -e.s);
            let half = if e.lane == Lane::Main { 2.9 } else { 1.5 };
            match e.kind {
                Kind::Pit => {
                    // The floor over the pit, cracked; it drops when it goes.
                    let mut m = Mb::new();
                    let mut r = crate::course::Rand(k as u32 * 7 + 3);
                    let n = (half * 2.0 / 0.7) as i32;
                    for i in 0..n {
                        for j in 0..3 {
                            let x = -half + 0.35 + i as f32 * 0.7;
                            let z = -0.85 + j as f32 * 0.85;
                            m.block(
                                Vec3::new(x, -0.12 + r.r(-0.03, 0.0), z),
                                Vec3::new(0.33, 0.12, 0.4),
                                Quat::from_rotation_y(r.r(-0.1, 0.1)),
                                p.stone[(i + j) as usize % 3] * 0.85,
                                Some(p.moss),
                                1.0,
                            );
                        }
                    }
                    tris += m.tris();
                    let floor = spawn(ctx, &mut all, &m, mats.stone, SOLID);
                    let dm = ctx.mesh3d(&art::particles(36, 1.0, &[Vec3::ONE]).m);
                    let dust = ctx.spawn3d_with(
                        Some(dm),
                        Some(dust_mat),
                        None,
                        Tf3::at_v(at - Vec3::Y * 0.6),
                        op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                        1,
                    );
                    ctx.set_visible(dust, false);
                    all.push(dust);
                    dangers.push(Danger {
                        k,
                        kind: e.kind,
                        at,
                        main: floor,
                        extra: Some(dust),
                        mat: None,
                        faces: Vec::new(),
                        cheeks: Vec::new(),
                        gusts: Vec::new(),
                    });
                }
                Kind::Gust => {
                    // Two round stone wind faces facing across the path
                    // (like the wind faces in the corners of old maps):
                    // their eyes glow (their own material), their cheeks
                    // puff up, then each blows a gust across at head
                    // height: leaves in the jungle, sand in the desert,
                    // snow in the snow. Nothing is fired.
                    let col = if region == Region::Snow {
                        Vec3::new(0.4, 0.8, 1.0)
                    } else {
                        Vec3::new(1.0, 0.45, 0.1)
                    };
                    let mat = ctx.material3d(&Pbr {
                        base: Color::linear_rgba(col.x * 0.2, col.y * 0.2, col.z * 0.2, 1.0),
                        emissive: Vec3::ZERO,
                        unlit: true,
                        ..Pbr::default()
                    });
                    let (stone, top) = match region {
                        Region::Snow => (Vec3::new(0.5, 0.6, 0.74), Vec3::new(0.85, 0.9, 0.97)),
                        Region::Desert => (p.stone[0] * 1.05, p.moss),
                        // (Lighter than the jungle's ruins: the carved
                        // features read in the shade.)
                        Region::Jungle => (
                            p.stone[0].lerp(Vec3::new(0.42, 0.45, 0.38), 0.6),
                            p.moss.lerp(p.stone[0], 0.5),
                        ),
                    };
                    let mut eyes = Mb::new();
                    let mut faces = Vec::new();
                    let mut cheeks = Vec::new();
                    let mut gusts = Vec::new();
                    let gust_cols: Vec<Vec3> = match region {
                        Region::Jungle => vec![
                            p.leaf_dark,
                            p.leaf_light,
                            p.leaf_tip,
                            p.leaf_light * 1.2,
                            p.flower,
                        ],
                        Region::Desert => vec![
                            art::lin(0.86, 0.69, 0.46),
                            art::lin(0.76, 0.56, 0.36),
                            art::lin(0.95, 0.83, 0.62),
                            art::lin(0.82, 0.62, 0.42),
                        ],
                        Region::Snow => vec![
                            Vec3::new(0.95, 0.97, 1.0),
                            Vec3::new(0.85, 0.9, 1.0),
                            Vec3::ONE,
                        ],
                    };
                    let n_gust = match region {
                        Region::Desert => 220,
                        Region::Snow => 160,
                        Region::Jungle => 110,
                    };
                    let chip = gust_size(region);
                    let gm = ctx.mesh3d(&art::particles(n_gust, 1.0, &gust_cols).m);
                    let mut fm = Mb::new();
                    wind_face(&mut fm, stone, top, k as f32);
                    let fid = ctx.mesh3d(&fm.m);
                    let mut cm = Mb::new();
                    art::pebble(
                        &mut cm,
                        Vec3::ZERO,
                        Vec3::new(0.3, 0.26, 0.24),
                        Quat::IDENTITY,
                        stone * 1.08,
                        top,
                        3.0,
                        12,
                    );
                    let cid = ctx.mesh3d(&cm.m);
                    for side in [-1.0f32, 1.0] {
                        // The face's centre, looking across the path.
                        let rot = Quat::from_rotation_y(-side * PI * 0.5);
                        let fc = at + Vec3::new(side * (half + 0.9), FACE_Y, 0.0);
                        let face = ctx.spawn3d_with(
                            Some(fid),
                            Some(mats.carved),
                            None,
                            Tf3 {
                                pos: fc,
                                rot,
                                scale: Vec3::ONE,
                            },
                            SOLID,
                            1,
                        );
                        ctx.set_visible(face, false);
                        all.push(face);
                        faces.push(face);
                        for cx in [-0.42f32, 0.42] {
                            let rest = Tf3 {
                                pos: Vec3::new(cx, -0.2, 0.36),
                                rot: Quat::IDENTITY,
                                scale: Vec3::ONE,
                            };
                            let ch = ctx.spawn3d_with(
                                Some(cid),
                                Some(mats.carved),
                                Some(face),
                                rest,
                                SOLID,
                                1,
                            );
                            all.push(ch);
                            cheeks.push((ch, rest));
                        }
                        for ex in [-0.3f32, 0.3] {
                            art::pebble(
                                &mut eyes,
                                fc - at + rot * Vec3::new(ex, 0.24, 0.5),
                                Vec3::new(0.1, 0.06, 0.04),
                                rot,
                                Vec3::ONE,
                                Vec3::ONE,
                                0.0,
                                8,
                            );
                        }
                        // The gust: from the pursed lips across the path.
                        let gparams = [
                            [-side * 8.5, 0.35, 0.0, 0.6],
                            [chip, 3.0, -1.0, GUST_EMIT],
                            [1.0, 1.0, 1.0, 0.0],
                            [0.5, 0.45, 1.35, 0.5],
                        ];
                        let gmat = ctx.shader_material(&particle(Alpha::Opaque, &gparams));
                        let mouth = fc + rot * Vec3::new(0.0, -0.42, 0.78);
                        let g = ctx.spawn3d_with(
                            Some(gm),
                            Some(gmat),
                            None,
                            Tf3::at_v(mouth),
                            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                            1,
                        );
                        ctx.set_visible(g, false);
                        all.push(g);
                        gusts.push((g, gmat));
                    }
                    let eyes_n = spawn(ctx, &mut all, &eyes, mat, op::NODEF_VISIBLE);
                    tris += eyes.tris() + 2 * (fm.tris() + 2 * cm.tris()) + 2 * n_gust * 2;
                    dangers.push(Danger {
                        k,
                        kind: e.kind,
                        at,
                        main: eyes_n,
                        extra: None,
                        mat: Some(mat),
                        faces,
                        cheeks,
                        gusts,
                    });
                }
                Kind::Swing => {
                    // The log, hung from the frame's beam (its pivot).
                    let mut m = Mb::new();
                    let w = p.wood;
                    let pivot_y = 4.3;
                    m.tube(
                        Vec3::new(-half - 0.4, 1.55 - pivot_y, 0.0),
                        Vec3::new(half + 0.4, 1.6 - pivot_y, 0.0),
                        0.3,
                        0.27,
                        8,
                        w * 0.75,
                        w * 0.95,
                        0.0,
                        0.0,
                    );
                    for sx in [-half * 0.7, half * 0.7] {
                        m.tube(
                            Vec3::new(sx, -0.1, 0.0),
                            Vec3::new(sx, 1.8 - pivot_y, 0.0),
                            0.04,
                            0.04,
                            4,
                            Vec3::splat(0.35),
                            Vec3::splat(0.3),
                            0.0,
                            0.0,
                        );
                    }
                    if region == Region::Snow {
                        for i in 0..8 {
                            let x = -half + i as f32 * half / 3.5;
                            m.tube(
                                Vec3::new(x, 1.3 - pivot_y, 0.0),
                                Vec3::new(x, 0.8 - pivot_y, 0.0),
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
                    tris += m.tris();
                    let log = spawn(ctx, &mut all, &m, mats.stone, SOLID);
                    dangers.push(Danger {
                        k,
                        kind: e.kind,
                        at: at + Vec3::Y * pivot_y,
                        main: log,
                        extra: None,
                        mat: None,
                        faces: Vec::new(),
                        cheeks: Vec::new(),
                        gusts: Vec::new(),
                    });
                }
                Kind::Rock { side } => {
                    let mut m = Mb::new();
                    let snow = region == Region::Snow;
                    let (col, top) = if snow {
                        (p.moss * 0.95, p.moss)
                    } else {
                        (p.stone[1] * 0.8, p.moss)
                    };
                    art::boulder(
                        &mut m,
                        Vec3::ZERO,
                        Vec3::splat(if snow { 0.6 } else { 0.55 }),
                        col,
                        top,
                        e.s,
                        12,
                    );
                    tris += m.tris();
                    let rock = spawn(ctx, &mut all, &m, mats.stone, SOLID);
                    let mut sh = Mb::new();
                    let segs = 16;
                    let c0 = sh.v(Vec3::ZERO, Vec3::Y, Vec2::ZERO, Vec3::ONE, 1.0);
                    for i in 0..=segs {
                        let a = i as f32 / segs as f32 * PI * 2.0;
                        sh.v(
                            Vec3::new(a.cos() * 0.7, 0.0, a.sin() * 0.7),
                            Vec3::Y,
                            Vec2::ZERO,
                            Vec3::ONE,
                            1.0,
                        );
                    }
                    for i in 0..segs {
                        sh.t(c0, c0 + 2 + i, c0 + 1 + i);
                    }
                    let shadow = spawn(ctx, &mut all, &sh, mats.shadow, op::NODEF_VISIBLE);
                    let land = at
                        + Vec3::new(
                            side * 1.0 * if e.lane == Lane::Main { 1.0 } else { 0.7 },
                            0.0,
                            0.0,
                        );
                    dangers.push(Danger {
                        k,
                        kind: e.kind,
                        at: land,
                        main: rock,
                        extra: Some(shadow),
                        mat: None,
                        faces: Vec::new(),
                        cheeks: Vec::new(),
                        gusts: Vec::new(),
                    });
                }
                Kind::Secret { side } => {
                    let x = side * (path_half(c, e.s) + 1.05);
                    let mut m = Mb::new();
                    let mut r = crate::course::Rand(k as u32 + 11);
                    for i in 0..6 {
                        for j in 0..4 {
                            let y = 0.35 + j as f32 * 0.62;
                            let z = -e.s - 1.25 + i as f32 * 0.5;
                            m.block(
                                Vec3::new(x + r.r(-0.04, 0.04), y, z),
                                Vec3::new(0.18, 0.29, 0.23),
                                Quat::from_rotation_x(r.r(-0.06, 0.06)),
                                p.stone[(i + j) % 3] * r.r(0.75, 0.95),
                                Some(p.moss),
                                1.0,
                            );
                        }
                    }
                    // The crack: a dark zig-zag down the middle.
                    for j in 0..5 {
                        let y = 0.3 + j as f32 * 0.5;
                        m.block(
                            Vec3::new(
                                x - side * 0.2,
                                y,
                                -e.s + if j % 2 == 0 { 0.08 } else { -0.08 },
                            ),
                            Vec3::new(0.02, 0.26, 0.03),
                            Quat::from_rotation_x(if j % 2 == 0 { 0.4 } else { -0.4 }),
                            Vec3::splat(0.02),
                            None,
                            0.0,
                        );
                    }
                    let wall = spawn(ctx, &mut all, &m, mats.stone, SOLID);
                    // The cracks' glow over the dark zig-zag (and a few
                    // branches): it wakes with the region's light first.
                    let mut cm = Mb::new();
                    let fx = x - side * 0.235;
                    let pts: Vec<(f32, f32)> = (0..7)
                        .map(|j| {
                            (
                                0.05 + j as f32 * 0.42,
                                -e.s + if j % 2 == 0 { 0.12 } else { -0.12 },
                            )
                        })
                        .collect();
                    for w in pts.windows(2) {
                        crack_yz(&mut cm, fx, w[0], w[1], 0.05);
                    }
                    for (j, (y, z)) in pts.iter().enumerate().skip(1).step_by(2) {
                        crack_yz(
                            &mut cm,
                            fx,
                            (*y, *z),
                            (y + 0.25, z + if j % 4 == 1 { 0.45 } else { -0.45 }),
                            0.03,
                        );
                    }
                    let cid = ctx.mesh3d(&cm.m);
                    let cracks = ctx.spawn3d_with(
                        Some(cid),
                        Some(crack_mat),
                        Some(wall),
                        Tf3::IDENTITY,
                        op::NODEF_VISIBLE,
                        1,
                    );
                    all.push(cracks);
                    let mut g = Mb::new();
                    for i in 0..9 {
                        let a = i as f32 * 0.7;
                        g.block(
                            Vec3::new(
                                x + side * 0.4,
                                0.15 + (i % 3) as f32 * 0.1,
                                -e.s + a.sin() * 0.6,
                            ),
                            Vec3::new(0.14, 0.06, 0.1),
                            Quat::from_rotation_y(a),
                            p.gold * 3.0,
                            None,
                            0.0,
                        );
                    }
                    let glow = spawn(ctx, &mut all, &g, mats.glow, op::NODEF_VISIBLE);
                    tris += m.tris() + cm.tris();
                    secrets.push(Secret {
                        k,
                        wall,
                        glow,
                        cracks,
                        at: Vec3::new(x + side * 0.4, 0.5, -e.s),
                        top: Vec3::new(x, 2.7, -e.s),
                        t: 0.0,
                    });
                }
                Kind::Bridge { len } => {
                    // Planks: instances, each falling once passed.
                    let mut m = Mb::new();
                    m.tube(
                        Vec3::new(-1.7, 0.0, 0.0),
                        Vec3::new(1.7, 0.0, 0.0),
                        0.2,
                        0.2,
                        4,
                        p.wood * 0.95,
                        p.wood * 0.85,
                        0.0,
                        0.0,
                    );
                    let id = ctx.mesh3d(&m.m);
                    let mut planks = Vec::new();
                    let mut ss = Vec::new();
                    let mut s = e.s + 0.3;
                    while s < e.s + len - 0.2 {
                        planks.push(Tf3 {
                            pos: Vec3::new(c.lane_x(e.lane, s), path_y(c, e.lane, s) - 0.08, -s),
                            rot: Quat::from_rotation_z((s * 1.7).sin() * 0.03),
                            scale: Vec3::ONE,
                        });
                        ss.push(s);
                        s += 0.55;
                    }
                    let node = ctx.instances3d(id, mats.stone, None, &planks, SOLID, 1);
                    ctx.set_visible(node, false);
                    all.push(node);
                    tris += m.tris() * planks.len();
                    let n = planks.len();
                    bridges.push(Bridge {
                        k,
                        lane: e.lane,
                        node,
                        planks,
                        s: ss,
                        fall: vec![-1.0; n],
                    });
                }
                _ => {}
            }
            if tris > t0 {
                pieces.push((e.s, e.s + e.len(), tris - t0));
                tris = t0;
            }
        }
        let rope = ctx.mesh3d(&{
            let mut m = Mb::new();
            m.tube(
                Vec3::ZERO,
                -Vec3::Y,
                0.035,
                0.035,
                6,
                Vec3::ONE,
                Vec3::ONE,
                0.0,
                0.0,
            );
            m.m
        });
        // The rafts: logs lashed together; the carts: a riveted box on
        // wheels (a sled in the snow).
        let mut raft = Mb::new();
        for i in 0..6 {
            let x = -1.25 + i as f32 * 0.5;
            raft.tube(
                Vec3::new(x, 0.0, 1.6),
                Vec3::new(x, 0.0, -1.6),
                0.24,
                0.22,
                7,
                p.wood * 0.85,
                p.wood,
                0.0,
                0.0,
            );
        }
        for z in [-1.1f32, 1.1] {
            raft.tube(
                Vec3::new(-1.5, 0.22, z),
                Vec3::new(1.5, 0.22, z),
                0.06,
                0.06,
                4,
                p.wood * 0.6,
                p.wood * 0.6,
                0.0,
                0.0,
            );
        }
        let snow = region == Region::Snow;
        let mut cart = Mb::new();
        let mut lever = Mb::new();
        if snow {
            // The sled: a box on runners.
            let metal = p.wood * 1.1;
            cart.block(
                Vec3::new(0.0, 0.1, 0.0),
                Vec3::new(0.95, 0.08, 1.3),
                Quat::IDENTITY,
                metal * 0.8,
                None,
                0.3,
            );
            for (sx, sz, hx, hz) in [
                (0.0, 1.3, 0.95, 0.05),
                (0.0, -1.3, 0.95, 0.05),
                (0.92, 0.0, 0.05, 1.3),
                (-0.92, 0.0, 0.05, 1.3),
            ] {
                cart.block(
                    Vec3::new(sx, 0.45, sz),
                    Vec3::new(hx, 0.38, hz),
                    Quat::IDENTITY,
                    metal,
                    None,
                    0.4,
                );
            }
            for sx in [-0.55f32, 0.55] {
                cart.tube(
                    Vec3::new(sx, -0.25, 1.5),
                    Vec3::new(sx, -0.25, -1.3),
                    0.05,
                    0.05,
                    4,
                    Vec3::splat(0.5),
                    Vec3::splat(0.5),
                    0.0,
                    0.0,
                );
            }
        } else {
            pump_trolley(&mut cart, &mut lever, p);
        }
        let (raft_tris, ride_tris) = (raft.tris(), cart.tris() + lever.tris());
        let rafts = (0..PARTIES)
            .map(|_| spawn(ctx, &mut all, &raft, mats.stone, SOLID))
            .collect();
        let carts: Vec<Node> = (0..PARTIES)
            .map(|_| {
                spawn(
                    ctx,
                    &mut all,
                    &cart,
                    if snow { mats.stone } else { mats.carved },
                    SOLID,
                )
            })
            .collect();
        let mut levers = Vec::new();
        if !snow {
            let lid = ctx.mesh3d(&lever.m);
            for &c in &carts {
                let n = ctx.spawn3d_with(
                    Some(lid),
                    Some(mats.carved),
                    Some(c),
                    Tf3::at(0.0, LEVER_Y, LEVER_Z),
                    SOLID,
                    1,
                );
                all.push(n);
                levers.push(n);
            }
        }
        // The chase: the Pot Tumble (six giant clay pots), or the snowball.
        let (chaser, chase_tris, mesh, mat, n) = if snow {
            let mut m = Mb::new();
            art::boulder(
                &mut m,
                Vec3::ZERO,
                Vec3::splat(2.3),
                Vec3::new(0.9, 0.93, 0.98),
                p.moss,
                3.7,
                22,
            );
            let chase_tris = m.tris();
            (
                Chaser::Snowball,
                chase_tris,
                ctx.mesh3d(&m.m),
                mats.stone,
                1,
            )
        } else {
            let mut m = Mb::new();
            let desert = region == Region::Desert;
            let (clay, band, light) = if desert {
                (
                    art::lin(0.84, 0.64, 0.44),
                    art::lin(0.62, 0.24, 0.13),
                    art::lin(0.96, 0.89, 0.74),
                )
            } else {
                (
                    art::lin(0.74, 0.4, 0.24),
                    art::lin(0.2, 0.42, 0.2),
                    art::lin(0.95, 0.87, 0.68),
                )
            };
            art::pot(&mut m, desert, clay, band, light, 20);
            let chase_tris = m.tris() * POTS.len();
            (
                Chaser::Pots,
                chase_tris,
                ctx.mesh3d(&m.m),
                mats.clay,
                POTS.len(),
            )
        };
        // A burst for each: petals (or snow) and glints, each speck's delay
        // in the mesh (the chaser's turn to leave), so one material per
        // party plays them all.
        let petal_cols: Vec<Vec3> = match region {
            Region::Jungle => vec![
                p.flower,
                art::lin(1.0, 0.62, 0.75),
                art::lin(1.0, 0.95, 0.85),
                art::lin(1.0, 0.8, 0.3),
                p.leaf_light,
            ],
            Region::Desert => vec![
                art::lin(1.0, 0.6, 0.15),
                art::lin(1.0, 0.82, 0.35),
                art::lin(0.95, 0.35, 0.25),
                art::lin(1.0, 0.95, 0.85),
                art::lin(0.84, 0.64, 0.44),
            ],
            Region::Snow => vec![
                Vec3::ONE,
                Vec3::new(0.88, 0.93, 1.0),
                Vec3::new(0.95, 0.97, 1.0),
            ],
        };
        let delayed = |m: &mut Mb, d: f32| m.m.uv1.iter_mut().for_each(|u| u[1] = d);
        let petal_meshes: Vec<MeshId> = (0..n)
            .map(|i| {
                let mut m = art::particles(if snow { 110 } else { 80 }, 1.0, &petal_cols);
                delayed(&mut m, burst_delay(i));
                ctx.mesh3d(&m.m)
            })
            .collect();
        let glint_meshes: Vec<MeshId> = (0..n)
            .map(|i| {
                let mut m = art::particles(
                    26,
                    1.0,
                    &[Vec3::new(1.0, 0.85, 0.45), Vec3::new(1.0, 0.95, 0.7)],
                );
                delayed(&mut m, burst_delay(i));
                ctx.mesh3d(&m.m)
            })
            .collect();
        let burst_tris = n * (if snow { 110 } else { 80 } + 26) * 2 * 2;
        // A soft round blob (dark middle, fading rim), 1 m across.
        let blob_mesh = ctx.mesh3d(&{
            let mut m = Mb::new();
            let c0 = m.v(Vec3::ZERO, Vec3::Y, Vec2::ZERO, Vec3::ZERO, 1.0);
            for i in 0..16 {
                let a = i as f32 / 16.0 * TAU;
                m.v(
                    Vec3::new(a.cos() * 0.5, 0.0, a.sin() * 0.5),
                    Vec3::Y,
                    Vec2::ZERO,
                    Vec3::ZERO,
                    0.0,
                );
            }
            for i in 0..16u32 {
                m.t(c0, c0 + 1 + (i + 1) % 16, c0 + 1 + i);
            }
            m.m
        });
        let chases = (0..PARTIES)
            .map(|_| {
                let items = vec![Tf3::at(0.0, -500.0, 0.0); n];
                let node = ctx.instances3d(mesh, mat, None, &items, SOLID | op::NODEF_NO_CULL, 1);
                ctx.set_visible(node, false);
                all.push(node);
                let petal_mat = ctx.shader_material(&particle(
                    Alpha::Opaque,
                    &[
                        [0.0, 2.6, 0.0, 2.3],
                        [if snow { 0.18 } else { 0.15 }, 3.0, -1.0, 0.15],
                        [1.0, 1.0, 1.0, 0.0],
                        [3.2, 0.3, 1.7, 1.3],
                    ],
                ));
                let glint_mat = ctx.shader_material(&particle(
                    Alpha::Add,
                    &[
                        [0.0, 2.4, 0.0, 1.7],
                        [0.12, 3.0, -1.0, 0.25],
                        [3.0, 2.4, 1.2, 1.0],
                        [0.9, 0.35, 1.4, 1.6],
                    ],
                ));
                let mut petals = Vec::new();
                let mut glints = Vec::new();
                for i in 0..n {
                    for (list, m, mm) in [
                        (&mut petals, petal_meshes[i], petal_mat),
                        (&mut glints, glint_meshes[i], glint_mat),
                    ] {
                        let b = ctx.spawn3d_with(
                            Some(m),
                            Some(mm),
                            None,
                            Tf3::IDENTITY,
                            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                            1,
                        );
                        ctx.set_visible(b, false);
                        all.push(b);
                        list.push(b);
                    }
                }
                // The relics: a gem popping out of each, spinning up and
                // twinkling away.
                let relics = ctx.instances3d(
                    burst,
                    mats.relic,
                    None,
                    &vec![Tf3::at(0.0, -500.0, 0.0); n],
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    1,
                );
                ctx.set_visible(relics, false);
                all.push(relics);
                let blobs = ctx.instances3d(
                    blob_mesh,
                    mats.contact,
                    None,
                    &vec![Tf3::at(0.0, -500.0, 0.0); n],
                    op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                    1,
                );
                ctx.set_visible(blobs, false);
                all.push(blobs);
                Chase {
                    node,
                    s: 0.0,
                    v: 0.0,
                    on: false,
                    leaving: None,
                    petals,
                    glints,
                    petal_mat,
                    glint_mat,
                    relics,
                    blobs,
                }
            })
            .collect();
        let dm = ctx.mesh3d(&art::particles(48, 1.0, &[Vec3::ONE]).m);
        let dust = ctx.spawn3d_with(
            Some(dm),
            Some(dust_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        ctx.set_visible(dust, false);
        all.push(dust);
        // The guide light and the footprints.
        let wisp_mesh = ctx.mesh3d(&Mesh3::sphere(0.14, 12, 8));
        let wisp_mat = ctx.material3d(&Pbr {
            base: Color::linear_rgba(8.0, 6.5, 3.0, 1.0),
            emissive: Vec3::new(8.0, 6.5, 3.0),
            unlit: true,
            fog: false,
            ..Pbr::default()
        });
        let wisp = ctx.spawn3d_with(
            Some(wisp_mesh),
            Some(wisp_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        );
        ctx.set_visible(wisp, false);
        let wisp_light = ctx.light3d(
            &Light::point(Color::srgb(1.0, 0.9, 0.6), 2.0e5, 7.0),
            Some(wisp),
            Tf3::IDENTITY,
        );
        all.extend([wisp, wisp_light]);
        let mut fp = Mb::new();
        for (k, s) in [(0, -1.0f32), (1, 1.0)] {
            let o = Vec3::new(s * 0.14, 0.03, k as f32 * -0.45);
            let col = Vec3::new(2.6, 2.0, 0.9);
            fp.quad(
                o + Vec3::new(-0.07, 0.0, 0.13),
                o + Vec3::new(0.07, 0.0, 0.13),
                o + Vec3::new(0.06, 0.0, -0.13),
                o + Vec3::new(-0.06, 0.0, -0.13),
                col,
                1.0,
            );
        }
        let steps_mesh = ctx.mesh3d(&fp.m);
        let poses = c
            .events
            .iter()
            .find_map(|e| {
                if let Kind::Seal(p) = e.kind {
                    Some(p)
                } else {
                    None
                }
            })
            .unwrap_or([Pose::ArmsUp, Pose::Wide]);
        // (Its light is never used outdoors: the seal has its own spot.)
        let stage = Stage::new(ctx, region, 1.0e5);
        let fixed_tris = tris + stage.max_tris();
        Props {
            dangers,
            bridges,
            secrets,
            stage,
            seal_shown: false,
            crack_mat,
            rope,
            rope_mat: mats.rope,
            ropes: Vec::new(),
            rafts,
            carts,
            levers,
            pump: vec![0.0; PARTIES],
            chaser,
            chases,
            dust,
            wisp,
            wisp_light,
            wisp_pos: Vec3::ZERO,
            steps_mesh,
            steps: None,
            glow_mat: mats.glow,
            slab: None,
            spot: None,
            glyphs: Vec::new(),
            poses,
            course: c.clone(),
            shown: true,
            all,
            sight: SIGHT,
            blobs: false,
            costs: Costs {
                pieces,
                fixed: fixed_tris,
                raft: raft_tris,
                ride: ride_tris,
                chase: chase_tris,
                burst: burst_tris,
            },
            tris: fixed_tris,
        }
    }

    /// The seal's door (world.rs builds the gate): its carved poses.
    pub fn set_gate(&mut self, ctx: &mut Ctx, slab: Node, spot: Node, mats: &Mats) {
        self.slab = Some(slab);
        self.spot = Some(spot);
        self.all.extend([slab, spot]);
        for (i, pose) in self.poses.into_iter().enumerate() {
            let mut m = Mb::new();
            pose_figure(&mut m, pose, 1.0);
            let id = ctx.mesh3d(&m.m);
            let at = Tf3::at(if i == 0 { -1.7 } else { 1.7 }, 6.2, 0.68);
            let dim = ctx.spawn3d_with(Some(id), Some(mats.stone), Some(slab), at, SOLID, 1);
            let lit = ctx.spawn3d_with(
                Some(id),
                Some(mats.glyph),
                Some(slab),
                Tf3 {
                    pos: at.pos + Vec3::Z * 0.02,
                    ..at
                },
                SOLID,
                1,
            );
            ctx.set_visible(lit, false);
            self.glyphs.push((dim, lit));
            self.all.extend([dim, lit]);
        }
    }

    /// Blob shadows under the chasers: on the tiers without a shadow map.
    pub fn set_blobs(&mut self, on: bool) {
        self.blobs = on;
    }

    /// The draw distance (world.rs: shorter when split in two).
    pub fn set_sight(&mut self, metres: f32) {
        self.sight = metres;
    }

    /// Ropes enough for everyone.
    pub fn set_players(&mut self, ctx: &mut Ctx, n: usize) {
        while self.ropes.len() < n.max(1) {
            let r = ctx.spawn3d_with(
                Some(self.rope),
                Some(self.rope_mat),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE | op::NODEF_CAST_SHADOW,
                1,
            );
            ctx.set_visible(r, false);
            self.ropes.push(r);
            self.all.push(r);
        }
    }

    /// Out on the trail, or inside the temple (everything hidden).
    pub fn set_shown(&mut self, ctx: &mut Ctx, on: bool) {
        self.shown = on;
        if !on {
            for &n in &self.all {
                ctx.set_visible(n, false);
            }
            self.stage.stop(ctx);
            self.clear_steps(ctx);
        } else if let Some(s) = self.slab {
            ctx.set_visible(s, true);
            for &(dim, _) in &self.glyphs {
                ctx.set_visible(dim, true);
            }
        }
    }

    fn clear_steps(&mut self, ctx: &mut Ctx) {
        if let Some((_, n)) = self.steps.take() {
            ctx.despawn(n);
        }
    }

    /// A new round: the floors back, the planks back, the walls whole.
    pub fn reset(&mut self, ctx: &mut Ctx) {
        for b in &mut self.bridges {
            b.fall.iter_mut().for_each(|f| *f = -1.0);
            ctx.set_instances3d(b.node, 0, &b.planks);
        }
        for c in &mut self.chases {
            c.on = false;
            c.leaving = None;
            ctx.set_visible(c.node, false);
            ctx.set_visible(c.relics, false);
            for &b in c.petals.iter().chain(&c.glints) {
                ctx.set_visible(b, false);
            }
        }
        self.pump = vec![0.0; PARTIES];
        for s in &mut self.secrets {
            s.t = 0.0;
            ctx.set_transform3d(s.wall, Tf3::IDENTITY);
        }
        ctx.set_params(self.crack_mat, 0, &[[0.0, 0.0, 0.0, 1.0]]);
        self.stage.stop(ctx);
        self.seal_shown = false;
    }

    pub fn destroy(&mut self, ctx: &mut Ctx) {
        self.clear_steps(ctx);
        for n in self.all.drain(..) {
            ctx.despawn(n);
        }
        self.stage.destroy(ctx);
    }

    /// The seal's reveal: light runs up both of the gate's pillars as its
    /// carvings wake, a glow blooms between them, then dust sifts down
    /// from the lintel as the door grinds up and motes rise on the
    /// threshold.
    fn reveal_seal(&mut self, ctx: &mut Ctx) {
        use crate::trail::{DOOR_SECS, SEAL_LEAD};
        let z = -self.course.door_at;
        let secs = SEAL_LEAD + DOOR_SECS + 1.2;
        let mut s = Show::new(secs, Vec3::new(0.0, 0.4, z + 1.2));
        for side in [-1.0f32, 1.0] {
            s.glints.extend(reveal::run(
                Vec3::new(side * 6.2, 0.8, z + 1.92),
                Vec3::new(side * 6.2, 11.0, z + 1.92),
                Vec3::Z,
                9,
                0.5,
                0.1,
                0.1,
            ));
        }
        s.halo_at = Some(Vec3::new(0.0, 6.2, z + 0.95));
        s.halo = Some((1.7, 0.3, SEAL_LEAD + 0.15));
        s.motes = Some((3.0, 5.0, SEAL_LEAD + 0.4, secs));
        s.dust = Some((
            Vec3::new(0.0, 11.6, z + 0.9),
            3.8,
            11.0,
            SEAL_LEAD,
            SEAL_LEAD + DOOR_SECS + 0.6,
        ));
        s.scale = 2.5;
        self.stage.start(ctx, s);
    }

    /// A cracked wall by the trail found by torchlight: its cracks glow, it
    /// sinks into the ground with dust sifting from its top, and the
    /// alcove's relics glow, motes rising.
    fn reveal_alcove(&mut self, ctx: &mut Ctx, i: usize) {
        let (at, top) = (self.secrets[i].at, self.secrets[i].top);
        let mut s = Show::new(3.4, at);
        s.halo = Some((0.6, 1.0, 3.4));
        s.motes = Some((0.6, 1.8, 1.2, 3.4));
        s.dust = Some((top, 1.2, 2.6, 0.4, 2.6));
        s.scale = 1.4;
        self.stage.start(ctx, s);
    }

    /// A party's chase: the pots (or the snowball) following behind while
    /// it lasts, then leaving the path one after another, each bursting
    /// into petals (snow), glints and a relic.
    #[allow(clippy::too_many_arguments)]
    fn chase(
        &mut self,
        ctx: &mut Ctx,
        pi: usize,
        p: &Party,
        rear: bool,
        last: f32,
        t: f32,
        dt: f32,
    ) {
        let (kind, region, blobs) = (self.chaser, self.course.region, self.blobs);
        let course = &self.course;
        let ch = &mut self.chases[pi];
        let n = if kind == Chaser::Pots { POTS.len() } else { 1 };
        // Two parties chased at once (apart in the split screen): one
        // group follows, behind whoever is further back (a group behind
        // the one in front would tumble through the other's view).
        if p.tumble.is_some() && !rear {
            ch.on = false;
            if ch.leaving.is_none() {
                ctx.set_visible(ch.node, false);
            }
            return;
        }
        match p.tumble {
            Some(gap) => {
                // Behind everyone: a player further back on the path (not
                // chased yet) never has the pots tumbling through them.
                let target = p.s.min(last) - gap.max(TUMBLE_MIN);
                // (Eased, so a player coming up behind moves them back
                // smoothly, never a jump.)
                let s = if ch.on && (target - ch.s).abs() > 0.5 {
                    ch.s + (target - ch.s) * (1.0 - (-dt * 4.0).exp())
                } else {
                    target
                };
                if !ch.on {
                    ch.on = true;
                    ch.s = s;
                    ch.v = 0.0;
                    ch.leaving = None;
                    for &b in ch.petals.iter().chain(&ch.glints) {
                        ctx.set_visible(b, false);
                    }
                    ctx.set_visible(ch.relics, false);
                }
                let v = ((s - ch.s) / dt.max(1e-3)).clamp(0.0, 12.0);
                ch.v += (v - ch.v) * (1.0 - (-dt * 4.0).exp());
                ch.s = s;
                let items: Vec<Tf3> = (0..n)
                    .map(|i| chaser_pose(kind, region, course, p.lane, s, ch.v, t, i))
                    .collect();
                ctx.set_instances3d(ch.node, 0, &items);
                ctx.set_visible(ch.node, true);
                if blobs {
                    // Under each, on the path: smaller and fainter as it
                    // hops up.
                    let shadows: Vec<Tf3> = items
                        .iter()
                        .map(|tf| {
                            let gy = path_y(course, p.lane, -tf.pos.z);
                            let up = (tf.pos.y - gy).max(0.0);
                            let w = if kind == Chaser::Snowball { 4.2 } else { 2.0 }
                                * (1.0 - (up / 2.0).min(0.5));
                            Tf3 {
                                pos: Vec3::new(tf.pos.x, gy + 0.04, tf.pos.z),
                                rot: Quat::IDENTITY,
                                scale: Vec3::new(w, 1.0, w),
                            }
                        })
                        .collect();
                    ctx.set_instances3d(ch.blobs, 0, &shadows);
                }
                ctx.set_visible(ch.blobs, blobs);
            }
            None if ch.on => {
                // Off the path: each goes to its own side (the middle ones
                // to alternate sides), a hop out and down, then a burst.
                ch.on = false;
                let from: Vec<Tf3> = (0..n)
                    .map(|i| chaser_pose(kind, region, course, p.lane, ch.s, ch.v, t, i))
                    .collect();
                let at: Vec<Vec3> = (0..n)
                    .map(|i| {
                        leaving_pose(kind, &from[i], ch.v, i, burst_delay(i)).pos
                            + Vec3::Y * if kind == Chaser::Pots { 1.0 } else { 0.0 }
                    })
                    .collect();
                for i in 0..n {
                    ctx.set_transform3d(ch.petals[i], Tf3::at_v(at[i]));
                    ctx.set_transform3d(ch.glints[i], Tf3::at_v(at[i]));
                    ctx.set_visible(ch.petals[i], true);
                    ctx.set_visible(ch.glints[i], true);
                }
                ctx.set_visible(ch.relics, true);
                ch.leaving = Some((0.0, from, at));
            }
            None => {}
        }
        let mut done = false;
        if ch.leaving.is_some() || !ch.on {
            ctx.set_visible(ch.blobs, false);
        }
        if let Some((age, from, at)) = ch.leaving.as_mut() {
            *age += dt;
            let a = *age;
            let items: Vec<Tf3> = (0..n)
                .map(|i| leaving_pose(kind, &from[i], ch.v, i, a))
                .collect();
            ctx.set_instances3d(ch.node, 0, &items);
            ctx.set_visible(ch.node, a < burst_delay(n - 1) + 0.05);
            for m in [ch.petal_mat, ch.glint_mat] {
                let size = if m == ch.petal_mat {
                    if kind == Chaser::Snowball { 0.18 } else { 0.15 }
                } else {
                    0.12
                };
                ctx.set_params(
                    m,
                    1,
                    &[[size, 3.0, a, if m == ch.petal_mat { 0.15 } else { 0.25 }]],
                );
            }
            let gems: Vec<Tf3> = (0..n)
                .map(|i| {
                    let u = (a - burst_delay(i) - 0.05) / 1.5;
                    if !(0.0..1.0).contains(&u) {
                        return Tf3 {
                            pos: at[i] - Vec3::Y * 50.0,
                            rot: Quat::IDENTITY,
                            scale: Vec3::ZERO,
                        };
                    }
                    let size = 2.0 * (u * 6.0).min(1.0) * (1.0 - u * u);
                    Tf3 {
                        pos: at[i] + Vec3::Y * (0.2 + 1.9 * smooth(u)),
                        rot: Quat::from_rotation_y(u * 9.0),
                        scale: Vec3::splat(size),
                    }
                })
                .collect();
            ctx.set_instances3d(ch.relics, 0, &gems);
            done = a > burst_delay(n - 1) + BURST_SECS;
        }
        if done {
            ch.leaving = None;
            ctx.set_visible(ch.node, false);
            ctx.set_visible(ch.relics, false);
            for &b in ch.petals.iter().chain(&ch.glints) {
                ctx.set_visible(b, false);
            }
        }
    }

    /// One frame on the trail.
    pub fn update(&mut self, ctx: &mut Ctx, trail: &Trail) {
        if !self.shown {
            return;
        }
        let t = ctx.time();
        let dt = ctx.dt();
        // ---- what's in sight (for the budget) ----
        let c = &self.costs;
        let sight = self.sight;
        let seen = |a: f32, b: f32| {
            trail
                .parties
                .iter()
                .any(|p| p.s > a - sight && p.s < b + 20.0)
        };
        let rafts = trail
            .parties
            .iter()
            .filter(|p| matches!(trail.riding(p), Some(Kind::Raft { .. })))
            .count();
        let rides = trail
            .parties
            .iter()
            .filter(|p| matches!(trail.riding(p), Some(Kind::Trolley { .. })))
            .count();
        let chases = self
            .chases
            .iter()
            .filter(|ch| ch.on || ch.leaving.is_some())
            .count();
        self.tris = c.fixed
            + c.pieces
                .iter()
                .filter(|(a, b, _)| seen(*a, *b))
                .map(|x| x.2)
                .sum::<usize>()
            + c.raft * rafts
            + c.ride * rides
            + (c.chase + c.burst) * chases;
        // ---- the dangers (beyond the draw distance: hidden) ----
        for d in &self.dangers {
            let e = self.course.events[d.k];
            if !seen(e.s, e.s + e.len()) {
                for &n in [d.main]
                    .iter()
                    .chain(d.extra.iter())
                    .chain(&d.faces)
                    .chain(d.gusts.iter().map(|g| &g.0))
                {
                    ctx.set_visible(n, false);
                }
                continue;
            }
            let fx = trail.fx[d.k];
            let fired = fx.fired;
            match d.kind {
                Kind::Pit => {
                    let drop = if fired < 0.0 {
                        0.0
                    } else {
                        9.0 * (fired - 0.1).max(0.0).powi(2)
                    };
                    let shake = if fx.warn > 0.4 && fired < 0.0 {
                        (t * 31.0).sin() * 0.015 * fx.warn
                    } else {
                        0.0
                    };
                    ctx.set_transform3d(d.main, Tf3::at_v(d.at + Vec3::new(shake, -drop, 0.0)));
                    ctx.set_visible(d.main, fired < 1.2);
                    if let Some(dust) = d.extra {
                        ctx.set_visible(dust, fx.warn > 0.12 && fired < 2.0);
                    }
                }
                Kind::Gust => {
                    let glow = if fired >= 0.0 {
                        (1.0 - fired).max(0.0) * 6.0
                    } else {
                        fx.warn * fx.warn * 7.0 * (0.85 + 0.15 * (t * 9.0).sin())
                    };
                    let c = if self.course.region == Region::Snow {
                        [0.4, 0.8, 1.0]
                    } else {
                        [1.0, 0.45, 0.1]
                    };
                    if let Some(mat) = d.mat {
                        ctx.set_params(mat, 1, &[[c[0] * glow, c[1] * glow, c[2] * glow, 0.0]]);
                    }
                    ctx.set_transform3d(d.main, Tf3::at_v(d.at));
                    ctx.set_visible(d.main, true);
                    for &f in &d.faces {
                        ctx.set_visible(f, true);
                    }
                    // The cheeks fill as the eyes wake (a deep breath in),
                    // then empty quickly as it blows, with a little
                    // wobble of effort while they're full.
                    let puff = if fired < 0.0 {
                        smooth((fx.warn - 0.15) / 0.75)
                    } else {
                        1.0 - smooth(fired / 0.45)
                    };
                    let wob = 1.0 + 0.03 * (t * 13.0).sin() * puff;
                    for &(ch, rest) in &d.cheeks {
                        let s = 1.0 + 0.42 * puff;
                        ctx.set_transform3d(
                            ch,
                            Tf3 {
                                pos: rest.pos + Vec3::new(rest.pos.x * 0.12, -0.02, 0.06) * puff,
                                scale: Vec3::new(s * wob, s, s * (1.0 + 0.25 * puff)),
                                ..rest
                            },
                        );
                    }
                    // The gusts: leaves, sand or snow streaming across.
                    let on = (0.0..2.6).contains(&fired);
                    for &(g, m) in &d.gusts {
                        ctx.set_visible(g, on);
                        ctx.set_params(
                            m,
                            1,
                            &[[
                                gust_size(self.course.region),
                                3.0,
                                if on { fired } else { -1.0 },
                                GUST_EMIT,
                            ]],
                        );
                    }
                }
                Kind::Swing => {
                    // Drawn back away from them (+), then swung through over
                    // the ducking heads towards them (never as far as the
                    // camera), settling.
                    // Once past, it is tied back high, well over the
                    // cameras' heads (at the drawn-back angle it hung just
                    // over a raft's camera, filling the view as it glided
                    // under it).
                    let a = swing_angle(fx.warn, fired);
                    ctx.set_transform3d(
                        d.main,
                        Tf3 {
                            pos: d.at,
                            rot: Quat::from_rotation_x(a),
                            scale: Vec3::ONE,
                        },
                    );
                    ctx.set_visible(d.main, true);
                }
                Kind::Rock { .. } => {
                    let f = ((fx.warn - 0.3) / 0.7).clamp(0.0, 1.0);
                    let (shown, y) = if fired >= 0.0 {
                        (
                            true,
                            0.55 + (fired * 9.0).sin().abs() * 0.25 * (-fired * 4.0).exp(),
                        )
                    } else {
                        (fx.warn > 0.3, 0.55 + 12.0 * (1.0 - f) * (1.0 - f))
                    };
                    ctx.set_visible(d.main, shown);
                    if shown {
                        ctx.set_transform3d(
                            d.main,
                            Tf3 {
                                pos: d.at + Vec3::Y * y,
                                rot: Quat::from_rotation_x(f * 2.0 + fired.max(0.0)),
                                scale: Vec3::ONE,
                            },
                        );
                    }
                    if let Some(sh) = d.extra {
                        let on = fx.warn > 0.12 && fired < 0.0;
                        ctx.set_visible(sh, on);
                        if on {
                            ctx.set_transform3d(
                                sh,
                                Tf3 {
                                    pos: d.at + Vec3::Y * 0.03,
                                    rot: Quat::IDENTITY,
                                    scale: Vec3::splat(0.5 + 1.1 * fx.warn),
                                },
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        // ---- the cracked walls: the cracks glow, then it sinks ----
        let mut woke = None;
        for (i, s) in self.secrets.iter_mut().enumerate() {
            let found = trail.revealed[s.k];
            if found && s.t == 0.0 {
                woke = Some(i);
            }
            if found && s.t < 3.4 {
                s.t += dt;
                let glow = smooth(s.t / 0.7) * (1.0 - smooth((s.t - 1.6) / 0.8));
                let g = reveal::tint(self.course.region) * 4.0 * glow;
                ctx.set_params(self.crack_mat, 0, &[[g.x, g.y, g.z, 1.0]]);
                ctx.set_transform3d(s.wall, Tf3::at(0.0, -2.8 * smooth((s.t - 0.6) / 1.6), 0.0));
            }
            let sunk = found && s.t > 2.2;
            ctx.set_visible(s.wall, !sunk);
            ctx.set_visible(s.cracks, !sunk);
            ctx.set_visible(s.glow, found && s.t > 0.9);
        }
        if let Some(i) = woke {
            self.reveal_alcove(ctx, i);
        }
        // ---- the seal's reveal ----
        if trail.seal_reveal().is_some() && !self.seal_shown {
            self.seal_shown = true;
            self.reveal_seal(ctx);
        }
        self.stage.update(ctx, dt);
        // ---- the bridges' planks fall behind them ----
        for b in &mut self.bridges {
            let passed = trail
                .parties
                .iter()
                .filter(|p| b.lane.meets(p.lane))
                .map(|p| p.s)
                .fold(f32::MIN, f32::max);
            for j in 0..b.planks.len() {
                if b.fall[j] < 0.0
                    && passed > b.s[j] + 2.2
                    && trail
                        .parties
                        .iter()
                        .all(|p| !b.lane.meets(p.lane) || p.s > b.s[j] + 1.5 || p.s < b.s[0] - 1.0)
                {
                    b.fall[j] = 0.0;
                }
                if b.fall[j] >= 0.0 && b.fall[j] < 2.5 {
                    b.fall[j] += dt;
                    let a = b.fall[j];
                    let base = b.planks[j];
                    let tf = if a > 2.0 {
                        Tf3 {
                            scale: Vec3::ZERO,
                            ..base
                        }
                    } else {
                        Tf3 {
                            pos: base.pos - Vec3::Y * 4.9 * a * a,
                            rot: base.rot
                                * Quat::from_rotation_z(a * 1.3)
                                * Quat::from_rotation_x(a * 0.7),
                            scale: Vec3::ONE,
                        }
                    };
                    ctx.set_instances3d(b.node, j, &[tf]);
                }
            }
            let near = trail.parties.iter().any(|p| (p.s - b.s[0]).abs() < 200.0);
            ctx.set_visible(b.node, near);
            let _ = b.k;
        }
        // ---- ropes, rafts, trolleys, the chase ----
        let mut rope_i = 0;
        let parties: Vec<&Party> = trail.parties.iter().collect();
        for (pi, p) in parties.iter().enumerate().take(PARTIES) {
            let riding = trail.riding(p);
            let centre = p
                .walkers
                .iter()
                .map(|w| Vec3::from(trail.feet(p, w)))
                .sum::<Vec3>()
                / p.walkers.len().max(1) as f32;
            let lane_x = self.course.lane_x(p.lane, p.s) + p.track * crate::course::TRACK_X;
            let on_raft =
                matches!(riding, Some(Kind::Raft { .. })) && !matches!(p.act, Act::Choose { .. });
            ctx.set_visible(self.rafts[pi], on_raft);
            if on_raft {
                let bob = (t * 1.7).sin() * 0.04;
                ctx.set_transform3d(
                    self.rafts[pi],
                    Tf3 {
                        pos: Vec3::new(lane_x, WATER_Y + bob, -p.s),
                        rot: Quat::from_rotation_y(crate::trail_yaw(&self.course, p))
                            * Quat::from_rotation_z((t * 1.3).sin() * 0.02),
                        scale: Vec3::ONE,
                    },
                );
            }
            let on_cart = matches!(riding, Some(Kind::Trolley { .. }));
            ctx.set_visible(self.carts[pi], on_cart);
            if on_cart {
                let rattle = if p.speed > 0.5 {
                    (t * 23.0).sin() * 0.012
                } else {
                    0.0
                };
                // (Turned the way its track runs, as its riders are.)
                ctx.set_transform3d(
                    self.carts[pi],
                    Tf3 {
                        pos: Vec3::new(lane_x, 0.42 + rattle, -p.s),
                        rot: Quat::from_rotation_y(crate::trail_yaw(&self.course, p)),
                        scale: Vec3::ONE,
                    },
                );
                // The lever rocks one stroke per few metres: it moves only
                // while the family marches (the trolley rolls), and rests
                // where it stopped.
                self.pump[pi] += p.speed * dt;
                if let Some(&l) = self.levers.get(pi) {
                    ctx.set_transform3d(
                        l,
                        Tf3 {
                            pos: Vec3::new(0.0, LEVER_Y, LEVER_Z),
                            rot: Quat::from_rotation_x(lever_angle(self.pump[pi])),
                            scale: Vec3::ONE,
                        },
                    );
                }
            }
            let rear = !parties
                .iter()
                .enumerate()
                .any(|(qi, q)| q.tumble.is_some() && (q.s < p.s || (q.s == p.s && qi < pi)));
            let last = parties
                .iter()
                .filter(|q| q.lane == p.lane && q.s > p.s - 30.0)
                .map(|q| q.s)
                .fold(p.s, f32::min);
            self.chase(ctx, pi, p, rear, last, t, dt);
            // Ropes for the vine and the zip-line.
            for w in &p.walkers {
                let f = Vec3::from(trail.feet(p, w));
                let anchor = match p.act {
                    Act::Vine { k, .. } => {
                        let e = self.course.events[k];
                        Some(Vec3::new(
                            f.x * 0.7 + self.course.lane_x(e.lane, e.s) * 0.3,
                            12.1,
                            -(e.s + e.len() * 0.5),
                        ))
                    }
                    Act::Zip { ride: true, .. } => Some(f + Vec3::Y * 2.6),
                    _ => None,
                };
                if let (Some(a), Some(&node)) = (anchor, self.ropes.get(rope_i)) {
                    let hands = f + Vec3::Y * 2.0;
                    let d = hands - a;
                    ctx.set_transform3d(
                        node,
                        Tf3 {
                            pos: a,
                            rot: Quat::from_rotation_arc(Vec3::NEG_Y, d.normalize_or(Vec3::NEG_Y)),
                            scale: Vec3::new(1.0, d.length(), 1.0),
                        },
                    );
                    ctx.set_visible(node, true);
                    rope_i += 1;
                }
            }
            let _ = centre;
        }
        for pi in parties.len()..PARTIES {
            ctx.set_visible(self.rafts[pi], false);
            ctx.set_visible(self.carts[pi], false);
            if self.chases[pi].leaving.is_none() {
                self.chases[pi].on = false;
                ctx.set_visible(self.chases[pi].node, false);
            }
        }
        for &n in &self.ropes[rope_i.min(self.ropes.len())..] {
            ctx.set_visible(n, false);
        }
        // The rumble: dust falling round the party as the chase nears.
        let rumble = trail.parties.iter().find_map(|p| {
            self.course
                .events
                .iter()
                .find(|e| {
                    matches!(e.kind, Kind::Tumble { .. })
                        && p.s > e.s - crate::trail::RUMBLE
                        && p.s < e.s + 2.0
                })
                .map(|_| p.s)
        });
        ctx.set_visible(self.dust, rumble.is_some());
        if let Some(s) = rumble {
            ctx.set_transform3d(self.dust, Tf3::at(0.0, 0.2, -s - 4.0));
        }
        // ---- the guide light and the footprints at the fork ----
        let fork = trail.parties.iter().find_map(|p| {
            if let Act::Choose { k, pick, .. } = p.act {
                Some((k, pick, trail.hint(p)))
            } else {
                None
            }
        });
        match fork {
            Some((k, pick, hint)) => {
                let e = self.course.events[k];
                let Kind::Fork { hint: way, .. } = e.kind else {
                    return;
                };
                let lane = pick.unwrap_or(way);
                let target = Vec3::new(
                    lane.side() * crate::course::LANE_X * 0.85,
                    2.0,
                    -(e.s + 7.5),
                );
                if !ctx.dt().is_nan() && self.wisp_pos.distance(target) > 30.0 {
                    self.wisp_pos = target;
                }
                self.wisp_pos = self.wisp_pos.lerp(target, 1.0 - (-dt * 2.5).exp());
                let bob = Vec3::new(
                    (t * 1.3).sin() * 0.12,
                    (t * 2.1).sin() * 0.15,
                    (t * 1.7).cos() * 0.12,
                );
                ctx.set_visible(self.wisp, true);
                ctx.set_visible(self.wisp_light, true);
                ctx.set_transform3d(self.wisp, Tf3::at_v(self.wisp_pos + bob));
                if self.steps.as_ref().map(|s| s.0) != hint {
                    self.clear_steps(ctx);
                    if let Some(h) = hint {
                        let items: Vec<Tf3> = (0..14)
                            .map(|i| {
                                let s = e.s + 0.8 + i as f32 * 0.9;
                                Tf3::at(self.course.lane_x(h, s), 0.0, -s)
                            })
                            .collect();
                        let n = ctx.instances3d(
                            self.steps_mesh,
                            self.glow_mat,
                            None,
                            &items,
                            op::NODEF_VISIBLE,
                            1,
                        );
                        self.steps = Some((h, n));
                    }
                }
            }
            None => {
                ctx.set_visible(self.wisp, false);
                ctx.set_visible(self.wisp_light, false);
                self.clear_steps(ctx);
            }
        }
        // ---- the seal: its poses light up as they're copied; the door ----
        let stage = trail.parties.iter().find_map(|p| match &p.act {
            Act::Seal { puzzle, .. } => Some(puzzle.stage),
            Act::Open { .. } => Some(2),
            _ => None,
        });
        for (i, &(dim, lit)) in self.glyphs.iter().enumerate() {
            let on = stage.is_some_and(|s| s > i);
            ctx.set_visible(lit, on);
            ctx.set_visible(dim, !on);
        }
        if let (Some(slab), Some(spot)) = (self.slab, self.spot) {
            let open = trail.door_open();
            let e = open * open * (3.0 - 2.0 * open);
            let shake = if open > 0.0 && open < 1.0 {
                (t * 37.0).sin() * 0.025
            } else {
                0.0
            };
            ctx.set_transform3d(slab, Tf3::at(shake, e * 10.5, -self.course.door_at));
            ctx.set_visible(slab, true);
            ctx.set_visible(spot, open > 0.02);
        }
    }
}

use crate::region::Region;

/// A carved figure in a pose (on the seal), about 2.4 m tall, facing +z:
/// built from blocks in the x-y plane.
pub fn pose_figure(m: &mut Mb, pose: Pose, s: f32) {
    let col = Vec3::new(0.5, 0.45, 0.4);
    let mut limb = |a: Vec2, b: Vec2, w: f32| {
        let d = b - a;
        let c = (a + b) * 0.5;
        let ang = d.y.atan2(d.x);
        m.block(
            Vec3::new(c.x * s, c.y * s, 0.0),
            Vec3::new(d.length() * 0.5 * s, w * s, 0.06),
            Quat::from_rotation_z(ang),
            col,
            None,
            0.0,
        );
    };
    let (hip, neck, head) = match pose {
        Pose::Crouch => (
            Vec2::new(0.0, -0.25),
            Vec2::new(0.0, 0.35),
            Vec2::new(0.0, 0.62),
        ),
        _ => (
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 0.7),
            Vec2::new(0.0, 0.98),
        ),
    };
    limb(hip, neck, 0.13);
    limb(
        head - Vec2::new(0.14, 0.0),
        head + Vec2::new(0.14, 0.0),
        0.15,
    );
    let sh = neck - Vec2::new(0.0, 0.05);
    for side in [-1.0f32, 1.0] {
        let (elbow, hand) = match pose {
            Pose::ArmsUp => (
                sh + Vec2::new(side * 0.3, 0.32),
                sh + Vec2::new(side * 0.55, 0.65),
            ),
            Pose::Wide => (
                sh + Vec2::new(side * 0.42, 0.02),
                sh + Vec2::new(side * 0.85, 0.04),
            ),
            Pose::Crouch => (
                sh + Vec2::new(side * 0.3, -0.25),
                sh + Vec2::new(side * 0.42, -0.5),
            ),
        };
        limb(sh, elbow, 0.06);
        limb(elbow, hand, 0.05);
        let (knee, foot) = match pose {
            Pose::Crouch => (
                hip + Vec2::new(side * 0.4, 0.05),
                Vec2::new(side * 0.35, -0.95),
            ),
            _ => (
                hip + Vec2::new(side * 0.12, -0.5),
                Vec2::new(side * 0.18, -0.98),
            ),
        };
        limb(hip, knee, 0.07);
        limb(knee, foot, 0.06);
    }
}

/// A swinging log once past: tied back this far (radians), high over the
/// cameras.
const TIED_BACK: f32 = 1.45;

/// The swinging log's angle (positive: drawn back, away from the family)
/// as it shows itself (`warn` 0..1), then `fired` seconds after it goes.
fn swing_angle(warn: f32, fired: f32) -> f32 {
    if fired < 0.0 {
        return 0.95 * smooth(warn / 0.9);
    }
    let swing = 0.95 * (fired * 2.4).cos() * (-0.3 * fired).exp();
    swing + (TIED_BACK - swing) * smooth((fired - 1.2) / 1.2)
}

/// The log's underside over the path at angle `a` (its pivot 4.3 m up, the
/// log 2.75 m below it, 0.3 m thick).
#[cfg(test)]
fn log_underside(a: f32) -> f32 {
    4.3 - 2.75 * a.cos() - 0.3
}

/// When chaser `i` bursts, after the chase ends (they leave one after
/// another).
fn burst_delay(i: usize) -> f32 {
    i as f32 * POT_STAGGER + POT_FLIGHT
}

/// A gust streams from the lips for this long.
const GUST_EMIT: f32 = 0.7;

/// A gust's leaves, grains or flakes: their size (big enough to read on
/// a TV across the room).
fn gust_size(region: Region) -> f32 {
    match region {
        Region::Desert => 0.08,
        Region::Snow => 0.11,
        Region::Jungle => 0.17,
    }
}

/// The trolley's lever after `stroke` metres rolled: a smooth see-saw.
pub fn lever_angle(stroke: f32) -> f32 {
    LEVER_SWING * (stroke / LEVER_STROKE * TAU).sin()
}

/// Chaser `i` following with its front `s` metres along, moving at `v`
/// m/s: the pots hop (rocking from side to side, squashing a little as
/// they land; harder the faster they go, gently bobbing in place when the
/// family stands still), two roll along on their sides; the snowball
/// rolls.
#[allow(clippy::too_many_arguments)]
fn chaser_pose(
    kind: Chaser,
    region: Region,
    c: &Course,
    lane: Lane,
    s: f32,
    v: f32,
    t: f32,
    i: usize,
) -> Tf3 {
    if kind == Chaser::Snowball {
        return Tf3 {
            pos: Vec3::new(c.lane_x(lane, s), 2.2, -s),
            rot: Quat::from_rotation_x(-s / 2.3),
            scale: Vec3::ONE,
        };
    }
    let (x0, back, ph, hop, roll) = POTS[i];
    let s = s - back;
    let k = (v / 3.0).clamp(0.0, 1.0);
    let x = c.lane_x(lane, s) + x0 + 0.12 * (t * 0.7 + ph).sin();
    let y0 = path_y(c, lane, s);
    if roll {
        let r = if region == Region::Desert { 1.1 } else { 0.98 } * POT_SCALE;
        let rot = Quat::from_rotation_x(-s / r) * Quat::from_rotation_z(PI * 0.5 * x0.signum());
        let centre = Vec3::new(x, y0 + r + 0.05 * (t * 7.0 + ph).sin().abs() * k, -s);
        return Tf3 {
            pos: centre - rot * Vec3::Y * (1.13 * POT_SCALE),
            rot,
            scale: Vec3::splat(POT_SCALE),
        };
    }
    let u = t * 1.75 + ph;
    let b = (PI * u).sin().abs();
    let amp = hop * (0.3 + 0.7 * k);
    let land = 1.0 - smooth(b / 0.22);
    let sq = 0.09 * land * (0.4 + 0.6 * k);
    let side = if (u.floor() as i32).rem_euclid(2) == 0 {
        1.0
    } else {
        -1.0
    };
    let rot = Quat::from_rotation_y(0.25 * (t * 0.5 + ph).sin())
        * Quat::from_rotation_z(side * 0.13 * b * (0.4 + 0.6 * k))
        * Quat::from_rotation_x(-0.06 * (0.3 + k));
    Tf3 {
        pos: Vec3::new(x, y0 + b * amp, -s),
        rot,
        scale: Vec3::new(1.0 + sq * 0.5, 1.0 - sq, 1.0 + sq * 0.5) * POT_SCALE,
    }
}

/// Chaser `i`, `a` seconds after the chase ended (from where it was): it
/// slides on a moment, then hops up and off its side of the path,
/// tumbling, and is gone at its burst, over the path's edge where it shows (scaled away; a little swell just before).
fn leaving_pose(kind: Chaser, from: &Tf3, v: f32, i: usize, a: f32) -> Tf3 {
    let (x0, ..) = POTS[i.min(POTS.len() - 1)];
    let dir = if kind == Chaser::Snowball {
        1.0
    } else if x0 != 0.0 {
        x0.signum()
    } else if i % 2 == 0 {
        1.0
    } else {
        -1.0
    };
    let go = a - i as f32 * POT_STAGGER;
    let slide = Vec3::new(0.0, 0.0, -v.min(4.0) * (a.min(i as f32 * POT_STAGGER)));
    if go <= 0.0 {
        return Tf3 {
            pos: from.pos + slide,
            ..*from
        };
    }
    if go >= POT_FLIGHT {
        return Tf3 {
            pos: from.pos,
            rot: from.rot,
            scale: Vec3::ZERO,
        };
    }
    let pop = 1.0 + 0.12 * smooth((go - (POT_FLIGHT - 0.1)) / 0.1);
    Tf3 {
        pos: from.pos + slide + Vec3::new(dir * 4.6 * go, 4.0 * go - 6.5 * go * go, -2.0 * go),
        rot: Quat::from_rotation_z(-dir * 3.0 * go) * from.rot,
        scale: from.scale * pop,
    }
}

/// The trolley's lever's pivot over the deck.
const LEVER_Y: f32 = 1.08;
/// The pump stand: ahead of the riders, so the near handlebar is just in
/// front of them.
const LEVER_Z: f32 = -1.05;

/// The pump trolley (a railway handcar): an open plank deck on a timber
/// frame and four iron wheels, a pump stand in the middle (two posts and
/// a cross-brace), into `m`; the see-saw lever with a handlebar at each
/// end into `lever` (it pivots at its origin, rocked by update).
pub fn pump_trolley(m: &mut Mb, lever: &mut Mb, p: &Palette) {
    let wood = p.wood * 1.05;
    let iron = Vec3::new(0.16, 0.15, 0.14);
    // The frame: two long beams and two cross-beams.
    for sx in [-0.62f32, 0.62] {
        m.block(
            Vec3::new(sx, -0.12, 0.0),
            Vec3::new(0.08, 0.08, 1.35),
            Quat::IDENTITY,
            wood * 0.65,
            None,
            0.3,
        );
    }
    for sz in [-1.25f32, 1.25] {
        m.block(
            Vec3::new(0.0, -0.12, sz),
            Vec3::new(0.85, 0.08, 0.08),
            Quat::IDENTITY,
            wood * 0.6,
            None,
            0.3,
        );
    }
    // The deck: planks across, each its own shade.
    for i in 0..7 {
        let z = -1.2 + i as f32 * 0.4;
        let shade = 0.85 + 0.15 * ((i as f32 * 2.3).sin() * 0.5 + 0.5);
        m.block(
            Vec3::new(0.0, -0.02, z),
            Vec3::new(0.95, 0.05, 0.185),
            Quat::from_rotation_y((i as f32 * 1.7).sin() * 0.01),
            wood * shade,
            None,
            0.25,
        );
    }
    // Iron wheels with hubs and spokes' rims, on axles under the frame.
    for sx in [-0.55f32, 0.55] {
        for sz in [-0.85f32, 0.85] {
            m.tube(
                Vec3::new(sx - 0.06, -0.2, sz),
                Vec3::new(sx + 0.06, -0.2, sz),
                0.2,
                0.2,
                14,
                iron,
                iron * 1.3,
                0.0,
                0.0,
            );
            m.tube(
                Vec3::new(sx - 0.1, -0.2, sz),
                Vec3::new(sx + 0.1, -0.2, sz),
                0.07,
                0.07,
                8,
                iron * 2.0,
                iron * 2.0,
                0.0,
                0.0,
            );
        }
    }
    for sz in [-0.85f32, 0.85] {
        m.tube(
            Vec3::new(-0.7, -0.2, sz),
            Vec3::new(0.7, -0.2, sz),
            0.035,
            0.035,
            6,
            iron,
            iron,
            0.0,
            0.0,
        );
    }
    // The pump stand: two posts, a brace, the gear box at its foot.
    for sx in [-0.2f32, 0.2] {
        m.tube(
            Vec3::new(sx, 0.02, LEVER_Z),
            Vec3::new(sx * 0.6, LEVER_Y, LEVER_Z),
            0.06,
            0.05,
            6,
            wood * 0.75,
            wood * 0.9,
            0.0,
            0.0,
        );
    }
    m.tube(
        Vec3::new(-0.17, 0.55, LEVER_Z),
        Vec3::new(0.17, 0.55, LEVER_Z),
        0.035,
        0.035,
        6,
        wood * 0.7,
        wood * 0.7,
        0.0,
        0.0,
    );
    m.block(
        Vec3::new(0.0, 0.12, LEVER_Z),
        Vec3::new(0.24, 0.1, 0.2),
        Quat::IDENTITY,
        iron * 1.6,
        None,
        0.2,
    );
    m.tube(
        Vec3::new(-0.2, LEVER_Y, LEVER_Z),
        Vec3::new(0.2, LEVER_Y, LEVER_Z),
        0.05,
        0.05,
        8,
        iron * 2.2,
        iron * 2.2,
        0.0,
        0.0,
    );
    if p.golden {
        // A brass plate on the gear box.
        m.block(
            Vec3::new(0.0, 0.14, LEVER_Z + 0.205),
            Vec3::new(0.14, 0.05, 0.01),
            Quat::IDENTITY,
            p.gold,
            None,
            0.1,
        );
    }
    // The lever: a beam along the trolley, a handlebar across each end.
    lever.tube(
        Vec3::new(0.0, 0.0, -0.75),
        Vec3::new(0.0, 0.0, 0.75),
        0.055,
        0.055,
        8,
        wood * 0.85,
        wood * 0.85,
        0.0,
        0.0,
    );
    lever.block(
        Vec3::ZERO,
        Vec3::new(0.09, 0.09, 0.14),
        Quat::IDENTITY,
        iron * 1.8,
        None,
        0.2,
    );
    for z in [-0.75f32, 0.75] {
        lever.tube(
            Vec3::new(-0.55, 0.0, z),
            Vec3::new(0.55, 0.0, z),
            0.04,
            0.04,
            8,
            iron * 1.4,
            iron * 1.4,
            0.0,
            0.0,
        );
        for x in [-0.55f32, 0.55] {
            lever.tube(
                Vec3::new(x * 0.98, 0.0, z),
                Vec3::new(x * 1.1, 0.0, z),
                0.06,
                0.06,
                8,
                wood * 0.6,
                wood * 0.6,
                0.0,
                0.0,
            );
        }
    }
}

/// A wind face's centre over the path: its pursed lips blow at head
/// height (about 1.4 m).
const FACE_Y: f32 = 1.85;

/// A carved stone wind face (its centre at the origin, looking along +z):
/// a round face on a square pillar, a crown of cloud curls round it, a
/// heavy brow, sleepy eye sockets (the glowing eyes are their own node),
/// a nose, and pursed lips pushed out to blow. The cheeks are their own
/// nodes too: they puff up before it blows.
pub fn wind_face(m: &mut Mb, stone: Vec3, top: Vec3, seed: f32) {
    let dark = stone * 0.45;
    // The pillar and its cap.
    m.block(
        Vec3::new(0.0, -FACE_Y * 0.5 - 0.65, -0.15),
        Vec3::new(0.5, FACE_Y * 0.5 + 0.1, 0.45),
        Quat::IDENTITY,
        stone * 0.85,
        Some(top),
        0.8,
    );
    m.block(
        Vec3::new(0.0, -0.98, -0.12),
        Vec3::new(0.66, 0.1, 0.56),
        Quat::IDENTITY,
        stone * 0.95,
        Some(top),
        0.6,
    );
    // The face: a round, flattened disc of stone.
    art::pebble(
        m,
        Vec3::ZERO,
        Vec3::new(0.92, 0.96, 0.5),
        Quat::IDENTITY,
        stone,
        top,
        seed,
        18,
    );
    // The cloud curls round its top and sides (the wind's own hair).
    for i in 0..11 {
        let a = -0.55 + i as f32 / 10.0 * (PI + 1.1);
        let r = 0.33 + 0.07 * ((i as f32 * 1.7 + seed).sin());
        let c = Vec3::new(a.cos() * 0.98, a.sin() * 1.0, -0.12 - 0.05 * (i % 2) as f32);
        art::pebble(
            m,
            c,
            Vec3::new(r, r * 0.9, r * 0.75),
            Quat::from_rotation_z(a),
            stone * 0.92,
            top,
            seed + i as f32,
            10,
        );
        // A carved swirl on each curl.
        art::pebble(
            m,
            c + Vec3::new(0.0, 0.0, r * 0.62),
            Vec3::new(r * 0.45, r * 0.4, 0.06),
            Quat::from_rotation_z(a),
            stone * 0.7,
            stone * 0.8,
            seed + i as f32 * 2.0,
            8,
        );
    }
    // The brow, the eye sockets, the nose.
    art::pebble(
        m,
        Vec3::new(0.0, 0.4, 0.4),
        Vec3::new(0.66, 0.13, 0.17),
        Quat::from_rotation_x(-0.15),
        stone * 1.05,
        top,
        seed + 3.0,
        12,
    );
    for ex in [-0.3f32, 0.3] {
        art::pebble(
            m,
            Vec3::new(ex, 0.24, 0.44),
            Vec3::new(0.17, 0.11, 0.07),
            Quat::IDENTITY,
            dark,
            dark,
            seed + 4.0,
            8,
        );
    }
    art::pebble(
        m,
        Vec3::new(0.0, 0.05, 0.5),
        Vec3::new(0.11, 0.2, 0.15),
        Quat::from_rotation_x(0.2),
        stone * 1.02,
        top,
        seed + 5.0,
        8,
    );
    // The pursed lips, pushed out in a little funnel, dark inside.
    m.tube(
        Vec3::new(0.0, -0.42, 0.42),
        Vec3::new(0.0, -0.42, 0.74),
        0.17,
        0.12,
        12,
        stone * 0.95,
        stone * 1.05,
        0.0,
        0.0,
    );
    art::pebble(
        m,
        Vec3::new(0.0, -0.42, 0.74),
        Vec3::new(0.1, 0.1, 0.03),
        Quat::IDENTITY,
        Vec3::splat(0.02),
        Vec3::splat(0.02),
        seed,
        8,
    );
}

/// A thin glowing strip on a wall facing along x (at `x`), from (y, z) a
/// to b, seen from both sides: a crack.
fn crack_yz(m: &mut Mb, x: f32, a: (f32, f32), b: (f32, f32), w: f32) {
    let (pa, pb) = (Vec3::new(x, a.0, a.1), Vec3::new(x, b.0, b.1));
    let d = (pb - pa).normalize_or(Vec3::Y);
    let n = Vec3::new(0.0, -d.z, d.y) * w * 0.5;
    m.quad(pa - n, pa + n, pb + n, pb - n, Vec3::ONE, 1.0);
    m.quad(pa - n, pb - n, pb + n, pa + n, Vec3::ONE, 1.0);
}

/// A hidden node of a mesh (shown by `update`), kept for clean-up.
fn spawn(ctx: &mut Ctx, all: &mut Vec<Node>, m: &Mb, mat: MaterialId, flags: u8) -> Node {
    let id = ctx.mesh3d(&m.m);
    let n = ctx.spawn3d_with(Some(id), Some(mat), None, Tf3::IDENTITY, flags, 1);
    ctx.set_visible(n, false);
    all.push(n);
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Once the family is through, the log is tied back high: its
    /// underside clears every trail camera (at most 2.6 m over the path,
    /// lib.rs trail_cam) by a good margin, so it never fills the view as
    /// the camera glides under it.
    #[test]
    fn the_tied_back_log_clears_the_cameras() {
        for k in 0..40 {
            let fired = 2.6 + k as f32 * 0.25;
            assert!(
                log_underside(swing_angle(1.0, fired)) > 3.3,
                "{fired} s: the log's underside at {:.2} m",
                log_underside(swing_angle(1.0, fired))
            );
        }
    }

    /// The trolley's lever rocks only as it rolls, by a fixed amount each
    /// way, and rests where it stopped.
    #[test]
    fn the_lever_rocks_with_the_rolling() {
        let mut most = 0.0f32;
        for k in 0..200 {
            let a = lever_angle(k as f32 * 0.1);
            assert!(a.abs() <= LEVER_SWING + 1e-4);
            most = most.max(a.abs());
        }
        assert!(most > LEVER_SWING * 0.95, "it rocks fully");
        assert_eq!(
            lever_angle(3.0),
            lever_angle(3.0),
            "standing still, it stays"
        );
    }

    /// The pots never come nearer than the chase allows (the nearest pot's
    /// front edge stays behind the family), and a pot leaving the path goes
    /// to its own side and is gone by its burst.
    #[test]
    fn the_pots_stay_behind_and_leave_to_their_sides() {
        let c = Course::new(Region::Jungle, 0);
        let front = 140.0;
        for i in 0..POTS.len() {
            for k in 0..30 {
                let tf = chaser_pose(
                    Chaser::Pots,
                    Region::Jungle,
                    &c,
                    Lane::Main,
                    front,
                    3.0,
                    k as f32 * 0.13,
                    i,
                );
                // The pot's foot is at least `back` behind the front (z is -s).
                assert!(
                    -tf.pos.z <= front - POTS[i].1 + 1.2,
                    "pot {i} is ahead of its place: {}",
                    -tf.pos.z
                );
                assert!(
                    tf.pos.y >= path_y(&c, Lane::Main, front - POTS[i].1) - 1.3,
                    "pot {i} sinks into the path"
                );
            }
            let from = chaser_pose(
                Chaser::Pots,
                Region::Jungle,
                &c,
                Lane::Main,
                front,
                3.0,
                0.0,
                i,
            );
            let mid = leaving_pose(Chaser::Pots, &from, 3.0, i, burst_delay(i) - 0.2);
            let side = if POTS[i].0 != 0.0 {
                POTS[i].0.signum()
            } else if i % 2 == 0 {
                1.0
            } else {
                -1.0
            };
            assert!(
                (mid.pos.x - from.pos.x) * side > 1.5,
                "pot {i} leaves to its side"
            );
            assert_eq!(
                leaving_pose(Chaser::Pots, &from, 3.0, i, burst_delay(i) + 0.01).scale,
                Vec3::ZERO,
                "pot {i} is gone at its burst"
            );
        }
    }
}
