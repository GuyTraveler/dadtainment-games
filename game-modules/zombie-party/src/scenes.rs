//! The creatures' own places, built in code when picked (the zombies keep
//! the town square, the skeletons the plaza in the town re-painted):
//! - the ghosts' moonlit manor garden: striped lawns and gravel walks
//!   between tall clipped hedges, topiaries (balls, cones, spirals), the
//!   tall hedges with a topiary ball at each spot the ghosts hide behind,
//!   stone lanterns, the lily pond, a glass gazebo glowing at the far
//!   spot, the manor with its portico beyond (the town's trees stay);
//! - the mummies' tomb: an interior - a great hall opening into a hall of
//!   pillars, sandstone walls painted with friezes of glyphs, a ceiling of
//!   gold stars on deep blue, painted columns, standing torches,
//!   sarcophagi, treasure (chests, jars, gold), sand drifted into the
//!   corners, and at the end the great sealed door; at each spot two
//!   glyph steles (their tiles light the poses to strike), a standing
//!   sarcophagus each side whose lid swings open and a chest whose lid
//!   lifts as the spot wakes;
//! - the monsters' castle ballroom: an interior - panelled walls hung
//!   with damask, tall arched windows on a stormy moonlit night (their
//!   glass its own mesh, for the lightning) with heavy velvet curtains,
//!   gilded portraits of monster ancestors, pilasters with candle sconces,
//!   a coffered ceiling, great crystal chandeliers with garlands between,
//!   marble columns, a double staircase up to a gallery with the pipe
//!   organ and banners, the band stage with its candelabras, cobwebs and
//!   bats in the rafters, a checkered marble floor with an inlaid border.
//!
//! The interiors' walls and ceilings are the WALLS shader's (uv: metres
//! along and up a wall; uv1.x: 0 a wall, 1 the ceiling); everything else
//! is the props shader's classes.

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Vec3};

use crate::art::{Mb, class, lin};
use crate::party::HIDE_HEDGE;
use crate::party::Rand;
use crate::town::{BANDSTAND, PARK_NEAR, SQUARE_FAR};

fn rgba(c: Vec3, a: f32) -> [f32; 4] {
    [c.x, c.y, c.z, a]
}

/// The interiors' plan: the great hall (the square's spot) wide, then
/// narrower on down to the end wall.
pub const HALL_NEAR: f32 = 14.0;
pub const HALL_WIDE: f32 = 16.0;
pub const HALL_STEP: f32 = SQUARE_FAR;
pub const HALL_NARROW: f32 = 11.0;
pub const HALL_END: f32 = -104.0;

/// A wall (facing `n`) from `a` to `b` along the floor, `h` high.
fn wall(m: &mut Mb, a: Vec3, b: Vec3, h: f32, n: Vec3) {
    let len = a.distance(b);
    m.quad(
        [a, b, b + Vec3::Y * h, a + Vec3::Y * h],
        n,
        [
            Vec2::new(0.0, 0.0),
            Vec2::new(len, 0.0),
            Vec2::new(len, h),
            Vec2::new(0.0, h),
        ],
        Vec2::new(0.0, 0.0),
        [1.0; 4],
    );
}

/// The interior's shell, for the WALLS shader: its walls (facing in) and
/// its ceiling at `h`.
pub fn hall(h: f32) -> Mesh3 {
    let mut m = Mb::new();
    let (w, n, near, step, end) = (HALL_WIDE, HALL_NARROW, HALL_NEAR, HALL_STEP, HALL_END);
    for s in [-1.0f32, 1.0] {
        wall(
            &mut m,
            Vec3::new(s * w, 0.0, near),
            Vec3::new(s * w, 0.0, step),
            h,
            Vec3::X * -s,
        );
        wall(
            &mut m,
            Vec3::new(s * w, 0.0, step),
            Vec3::new(s * n, 0.0, step),
            h,
            Vec3::Z * -1.0,
        );
        wall(
            &mut m,
            Vec3::new(s * n, 0.0, step),
            Vec3::new(s * n, 0.0, end),
            h,
            Vec3::X * -s,
        );
    }
    wall(
        &mut m,
        Vec3::new(-w, 0.0, near),
        Vec3::new(w, 0.0, near),
        h,
        -Vec3::Z,
    );
    wall(
        &mut m,
        Vec3::new(-n, 0.0, end),
        Vec3::new(n, 0.0, end),
        h,
        Vec3::Z,
    );
    // The ceiling (uv1.x 1), facing down.
    let c = [1.0; 4];
    for (x0, x1, z0, z1) in [(-w, w, step, near), (-n, n, end, step)] {
        let ia = m.v(
            Vec3::new(x0, h, z1),
            -Vec3::Y,
            Vec2::new(x0, z1),
            Vec2::new(1.0, 0.0),
            c,
        );
        let ib = m.v(
            Vec3::new(x1, h, z1),
            -Vec3::Y,
            Vec2::new(x1, z1),
            Vec2::new(1.0, 0.0),
            c,
        );
        let ic = m.v(
            Vec3::new(x1, h, z0),
            -Vec3::Y,
            Vec2::new(x1, z0),
            Vec2::new(1.0, 0.0),
            c,
        );
        let id = m.v(
            Vec3::new(x0, h, z0),
            -Vec3::Y,
            Vec2::new(x0, z0),
            Vec2::new(1.0, 0.0),
            c,
        );
        m.tri_out(ia, ib, ic);
        m.tri_out(ia, ic, id);
    }
    m.m
}

/// The ballroom's plan: narrower than the tomb (its walls, windows and
/// portraits in view from the players' camera), and three salons, one for
/// each spot, through grand arches in the walls between them (not one long
/// corridor).
pub const BALL_W: f32 = 9.0;
pub const SALONS: [f32; 2] = [-18.0, -54.0];
/// The salons' arches: half width, and where they spring (their crowns
/// reach 11 m).
pub const ARCH_HALF: f32 = 4.5;
pub const ARCH_SPRING: f32 = 6.5;

/// The ballroom's shell, for the WALLS shader: its side walls, the near and
/// end walls, the walls between the salons round their arches (drawn both
/// sides), and the ceiling at `h`.
pub fn ballroom_hall(h: f32) -> Mesh3 {
    let mut m = Mb::new();
    let (w, near, end) = (BALL_W, HALL_NEAR, HALL_END);
    for s in [-1.0f32, 1.0] {
        wall(
            &mut m,
            Vec3::new(s * w, 0.0, near),
            Vec3::new(s * w, 0.0, end),
            h,
            Vec3::X * -s,
        );
    }
    wall(
        &mut m,
        Vec3::new(-w, 0.0, near),
        Vec3::new(w, 0.0, near),
        h,
        -Vec3::Z,
    );
    wall(
        &mut m,
        Vec3::new(-w, 0.0, end),
        Vec3::new(w, 0.0, end),
        h,
        Vec3::Z,
    );
    let c = [1.0; 4];
    for &z in &SALONS {
        // The piers either side of the arch.
        for s in [-1.0f32, 1.0] {
            wall(
                &mut m,
                Vec3::new(s * w, 0.0, z),
                Vec3::new(s * ARCH_HALF, 0.0, z),
                h,
                Vec3::Z,
            );
        }
        // Over the arch: between its curve and the ceiling.
        let n = 16;
        for k in 0..n {
            let (a0, a1) = (
                PI - k as f32 / n as f32 * PI,
                PI - (k + 1) as f32 / n as f32 * PI,
            );
            let p0 = Vec3::new(a0.cos() * ARCH_HALF, ARCH_SPRING + a0.sin() * ARCH_HALF, z);
            let p1 = Vec3::new(a1.cos() * ARCH_HALF, ARCH_SPRING + a1.sin() * ARCH_HALF, z);
            let (t0, t1) = (Vec3::new(p0.x, h, z), Vec3::new(p1.x, h, z));
            let uv = |p: Vec3| Vec2::new(p.x + w, p.y);
            m.quad(
                [p0, p1, t1, t0],
                Vec3::Z,
                [uv(p0), uv(p1), uv(t1), uv(t0)],
                Vec2::ZERO,
                c,
            );
        }
    }
    // The ceiling (uv1.x 1), facing down.
    let ia = m.v(
        Vec3::new(-w, h, near),
        -Vec3::Y,
        Vec2::new(-w, near),
        Vec2::new(1.0, 0.0),
        c,
    );
    let ib = m.v(
        Vec3::new(w, h, near),
        -Vec3::Y,
        Vec2::new(w, near),
        Vec2::new(1.0, 0.0),
        c,
    );
    let ic = m.v(
        Vec3::new(w, h, end),
        -Vec3::Y,
        Vec2::new(w, end),
        Vec2::new(1.0, 0.0),
        c,
    );
    let id = m.v(
        Vec3::new(-w, h, end),
        -Vec3::Y,
        Vec2::new(-w, end),
        Vec2::new(1.0, 0.0),
        c,
    );
    m.tri_out(ia, ib, ic);
    m.tri_out(ia, ic, id);
    m.m
}

/// A flame (the props' glass glows), on a standing torch.
fn torch(m: &mut Mb, at: Vec3) {
    let iron = rgba(lin(0.12, 0.09, 0.06), class::IRON);
    m.lathe(
        at,
        &[(0.2, 0.0), (0.05, 0.1), (0.04, 1.7), (0.08, 1.75)],
        8,
        iron,
    );
    m.lathe(
        at + Vec3::Y * 1.75,
        &[(0.06, 0.0), (0.17, 0.2), (0.18, 0.26)],
        8,
        iron,
    );
    let glow = rgba(lin(1.0, 0.58, 0.18), class::GLASS);
    m.blob(
        at + Vec3::Y * 2.12,
        Vec3::new(0.1, 0.2, 0.1),
        Quat::IDENTITY,
        6,
        4,
        &move |_, _| glow,
    );
}

/// A painted column: a base, a shaft, a lotus-bud capital in bands.
fn column(m: &mut Mb, at: Vec3, h: f32) {
    let sand = rgba(lin(0.74, 0.6, 0.4), class::STONE);
    let paint = [
        lin(0.1, 0.28, 0.6),
        lin(0.68, 0.22, 0.1),
        lin(0.86, 0.66, 0.2),
        lin(0.12, 0.45, 0.35),
    ];
    m.lathe(
        at,
        &[
            (0.7, 0.0),
            (0.7, 0.3),
            (0.52, 0.35),
            (0.56, h * 0.3),
            (0.5, h * 0.82),
            (0.66, h * 0.88),
            (0.74, h * 0.94),
            (0.5, h),
        ],
        14,
        sand,
    );
    for k in 0..4 {
        let y = h * 0.62 + k as f32 * 0.22;
        let r = 0.522 - (y / h - 0.3) * 0.11;
        m.lathe(
            at + Vec3::Y * y,
            &[(r + 0.008, 0.0), (r + 0.008, 0.16)],
            14,
            rgba(paint[k], class::PAINT),
        );
    }
    m.cuboid(
        at + Vec3::new(-0.75, h, -0.75),
        at + Vec3::new(0.75, h + 0.4, 0.75),
        Vec2::ZERO,
        sand,
    );
}

/// A sarcophagus lying along `dir`: its painted case, a gold mask on
/// the lid, blue and gold bands.
fn sarcophagus(m: &mut Mb, at: Vec3, dir: Vec3) {
    let side = dir.cross(Vec3::Y);
    let mut s = Mb::new();
    let gold = rgba(lin(0.9, 0.68, 0.22), class::BRASS);
    let blue = rgba(lin(0.1, 0.22, 0.6), class::PAINT);
    let case = rgba(lin(0.5, 0.28, 0.14), class::WOOD);
    s.cuboid(
        Vec3::new(-0.38, 0.0, -1.0),
        Vec3::new(0.38, 0.55, 1.0),
        Vec2::ZERO,
        case,
    );
    s.blob(
        Vec3::new(0.0, 0.55, 0.0),
        Vec3::new(0.4, 0.2, 1.02),
        Quat::IDENTITY,
        14,
        6,
        &move |_, _| case,
    );
    s.blob(
        Vec3::new(0.0, 0.66, 0.78),
        Vec3::new(0.24, 0.14, 0.2),
        Quat::IDENTITY,
        12,
        8,
        &move |_, _| gold,
    );
    for k in 0..5 {
        let z = -0.6 + k as f32 * 0.25;
        let c = if k % 2 == 0 { blue } else { gold };
        s.cuboid(
            Vec3::new(-0.4, 0.5, z - 0.05),
            Vec3::new(0.4, 0.73, z + 0.05),
            Vec2::ZERO,
            c,
        );
    }
    for v in s.m.pos.iter_mut() {
        let p = Vec3::from(*v);
        *v = (at + side * p.x + Vec3::Y * p.y + dir * p.z).to_array();
    }
    for n in s.m.nrm.iter_mut() {
        let p = Vec3::from(*n);
        *n = (side * p.x + Vec3::Y * p.y + dir * p.z).to_array();
    }
    m.append(&s);
}

/// A heap of treasure: a chest, jars, gold coins in a mound.
fn treasure(m: &mut Mb, r: &mut Rand, at: Vec3) {
    let gold = rgba(lin(0.95, 0.72, 0.22), class::BRASS);
    let wood = rgba(lin(0.4, 0.22, 0.1), class::WOOD);
    m.blob(
        at + Vec3::Y * 0.05,
        Vec3::new(0.9, 0.3, 0.7),
        Quat::IDENTITY,
        14,
        6,
        &move |_, _| gold,
    );
    for _ in 0..14 {
        let p = at + Vec3::new(r.range(-0.8, 0.8), r.range(0.1, 0.3), r.range(-0.6, 0.6));
        m.blob(
            p,
            Vec3::new(0.06, 0.012, 0.06),
            Quat::from_rotation_x(r.range(-0.6, 0.6)),
            8,
            2,
            &move |_, _| gold,
        );
    }
    let c = at + Vec3::new(0.6, 0.0, -0.3);
    m.cuboid(
        c - Vec3::new(0.35, 0.0, 0.25),
        c + Vec3::new(0.35, 0.42, 0.25),
        Vec2::ZERO,
        wood,
    );
    m.blob(
        c + Vec3::Y * 0.42,
        Vec3::new(0.35, 0.14, 0.25),
        Quat::IDENTITY,
        10,
        4,
        &move |_, _| wood,
    );
    m.cuboid(
        c + Vec3::new(-0.36, 0.0, -0.05),
        c + Vec3::new(0.36, 0.5, 0.05),
        Vec2::ZERO,
        gold,
    );
    for k in 0..3 {
        let j = at + Vec3::new(-0.8 + k as f32 * 0.35, 0.0, 0.55);
        let col = rgba(
            [
                lin(0.1, 0.3, 0.6),
                lin(0.7, 0.32, 0.15),
                lin(0.85, 0.7, 0.4),
            ][k],
            class::PAINT,
        );
        m.lathe(
            j,
            &[
                (0.0, 0.0),
                (0.14, 0.02),
                (0.2, 0.25),
                (0.12, 0.5),
                (0.08, 0.56),
                (0.1, 0.6),
            ],
            10,
            col,
        );
    }
}

/// (And apart, the pieces by the procession's way round the far hall: its
/// columns, torches, sarcophagi and treasure there.)
pub fn tomb() -> (Mesh3, Vec<Mesh3>) {
    let mut m = Mb::new();
    let mut kept: Vec<(Mb, f32)> = Vec::new();
    let mut r = Rand::new(53);
    let sand = rgba(lin(0.78, 0.64, 0.44), class::STONE);
    // Rows of painted columns down both sides.
    for s in [-1.0f32, 1.0] {
        let mut z = 10.0;
        while z > HALL_END + 6.0 {
            let x = if z > HALL_STEP {
                HALL_WIDE - 2.6
            } else {
                HALL_NARROW - 2.4
            };
            let mut p = Mb::new();
            column(&mut p, Vec3::new(s * x, 0.0, z), 7.6);
            kept.push((p, z));
            z -= 7.5;
        }
    }
    // Standing torches where the lamps' lights are.
    for p in crate::town::lamps() {
        let mut t = Mb::new();
        torch(&mut t, p);
        kept.push((t, p.z));
    }
    // Sarcophagi along the walls, treasure, sand drifted in the corners.
    for (p, d) in [
        (Vec3::new(-13.2, 0.0, -2.0), Vec3::Z),
        (Vec3::new(13.2, 0.0, -9.0), Vec3::Z),
        (Vec3::new(-8.6, 0.0, -38.0), Vec3::Z),
        (Vec3::new(8.6, 0.0, -46.0), Vec3::Z),
        (Vec3::new(-8.6, 0.0, -82.0), Vec3::Z),
        (Vec3::new(8.6, 0.0, -94.0), Vec3::Z),
    ] {
        let mut q = Mb::new();
        sarcophagus(&mut q, p, d);
        kept.push((q, p.z));
    }
    for p in [
        Vec3::new(12.5, 0.0, 4.0),
        Vec3::new(-12.5, 0.0, -14.0),
        Vec3::new(-8.8, 0.0, -28.0),
        Vec3::new(8.8, 0.0, -66.0),
        Vec3::new(-8.0, 0.0, -100.0),
        Vec3::new(8.0, 0.0, -100.0),
    ] {
        let mut q = Mb::new();
        treasure(&mut q, &mut r, p);
        kept.push((q, p.z));
    }
    for k in 0..30 {
        let s = if k % 2 == 0 { -1.0 } else { 1.0 };
        let z = HALL_NEAR - 2.0 - k as f32 * 3.9;
        let x = if z > HALL_STEP {
            HALL_WIDE
        } else {
            HALL_NARROW
        } - 0.3;
        m.blob(
            Vec3::new(s * x, 0.0, z + r.range(-1.0, 1.0)),
            Vec3::new(r.range(0.8, 1.6), r.range(0.15, 0.35), r.range(1.0, 2.0)),
            Quat::IDENTITY,
            10,
            4,
            &move |_, _| sand,
        );
    }
    // The great sealed door at the end: its stone frame (the two painted
    // leaves are their own nodes, so they swing open in the finale:
    // `door_leaf`).
    let z = DOOR_Z;
    let stone = rgba(lin(0.66, 0.54, 0.38), class::STONE);
    m.cuboid(
        Vec3::new(-4.4, 0.0, z),
        Vec3::new(4.4, 8.2, z + 0.6),
        Vec2::ZERO,
        stone,
    );
    let mut near = Vec::new();
    sort_near_at(&mut m, &mut near, kept, TOMB_NEAR_FROM);
    (m.m, near)
}

/// Beyond this (z) the tomb's pieces are kept apart.
const TOMB_NEAR_FROM: f32 = -64.0;

/// The great door's foot (the frame's face is 0.6 m in front of it).
pub const DOOR_Z: f32 = HALL_END + 0.05;
/// How wide each leaf is, from its hinge at the frame's outer edge to the
/// middle, and how tall.
const LEAF_W: f32 = 3.36;
const LEAF_H: f32 = 6.8;

/// A door leaf's hinge (on its outer edge, `side` -1 left, 1 right).
pub fn door_hinge(side: f32) -> Vec3 {
    Vec3::new(side * (LEAF_W + 0.04), 0.0, DOOR_Z + 0.6)
}

/// A leaf of the great door, from its hinge (`door_hinge`): painted wood
/// with blue bands, its half of the gold seal and of the blue ring round
/// it. It swings into the hall about its hinge (world.rs).
pub fn door_leaf(side: f32) -> Mesh3 {
    let mut m = Mb::new();
    let h = door_hinge(side);
    let wood = rgba(lin(0.45, 0.32, 0.18), class::WOOD);
    let blue = rgba(lin(0.12, 0.3, 0.62), class::PAINT);
    let seal = rgba(lin(0.95, 0.72, 0.2), class::BRASS);
    let ring = rgba(lin(0.1, 0.25, 0.6), class::PAINT);
    // (World positions as the closed door had them, made local to the hinge.)
    let local = |p: Vec3| p - h;
    let boxed = |m: &mut Mb, a: Vec3, b: Vec3, col: [f32; 4]| {
        m.cuboid(local(a.min(b)), local(a.max(b)), Vec2::ZERO, col)
    };
    let z = DOOR_Z + 0.6;
    boxed(
        &mut m,
        Vec3::new(side * 0.04, 0.0, z),
        Vec3::new(side * (LEAF_W + 0.04), LEAF_H, z + 0.15),
        wood,
    );
    for k in 0..4 {
        let y = 1.0 + k as f32 * 1.4;
        boxed(
            &mut m,
            Vec3::new(side * 0.4, y, z + 0.15),
            Vec3::new(side * 3.0, y + 0.2, z + 0.2),
            blue,
        );
    }
    m.blob(
        local(Vec3::new(side * 0.32, 3.6, z + 0.2)),
        Vec3::new(0.38, 0.72, 0.1),
        Quat::IDENTITY,
        14,
        8,
        &move |_, _| seal,
    );
    let arc: Vec<Vec3> = (0..=8)
        .map(|k| {
            let a = -PI * 0.5 + k as f32 / 8.0 * PI;
            local(Vec3::new(
                side * a.cos() * 0.7,
                3.6 + a.sin() * 0.7,
                z + 0.32,
            ))
        })
        .collect();
    for w in arc.windows(2) {
        m.tube(w[0], w[1], 0.04, 0.04, 5, ring);
    }
    m.m
}

/// The light beyond the great door, shown as it opens: a warm gold glow
/// filling the doorway (its own emissive material, world.rs).
pub fn door_glow() -> Mesh3 {
    let mut m = Mb::new();
    let glow = [1.0; 4];
    // (Clear of the frame's face, so the two never fight for depth.)
    let (w, z) = (LEAF_W + 0.04, DOOR_Z + 0.63);
    m.quad(
        [
            Vec3::new(-w, 0.0, z),
            Vec3::new(w, 0.0, z),
            Vec3::new(w, LEAF_H, z),
            Vec3::new(-w, LEAF_H, z),
        ],
        Vec3::Z,
        [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ],
        Vec2::ZERO,
        glow,
    );
    m.m
}

/// A great crystal chandelier hanging at `at` (its lowest ring) from the
/// ceiling at `top`: a gilded stem with knops, three tiers of candle arms
/// (14, 9 and 6 candles), a swag of crystal beads under every arm of the
/// widest tier, a basket of crystal drops below and a big drop at the
/// foot. Its glow is the halos' (world.rs, `ballroom_flames`).
fn chandelier(m: &mut Mb, at: Vec3, top: f32, size: f32) {
    let brass = rgba(lin(0.9, 0.7, 0.3), class::BRASS);
    let wax = rgba(lin(0.97, 0.94, 0.86), class::PAINT);
    let glow = rgba(lin(1.0, 0.72, 0.38), class::GLASS);
    let crystal = rgba(lin(0.88, 0.93, 1.0), class::GLASS);
    m.rod(
        Vec3::new(at.x, top, at.z),
        at + Vec3::Y * 1.5 * size,
        0.035,
        0.035,
        5,
        brass,
    );
    m.lathe(
        at,
        &[
            (0.0, -0.55 * size),
            (0.2 * size, -0.4 * size),
            (0.32 * size, -0.12 * size),
            (0.14 * size, 0.1 * size),
            (0.08 * size, 0.6 * size),
            (0.18 * size, 0.75 * size),
            (0.07 * size, 0.95 * size),
            (0.12 * size, 1.25 * size),
            (0.04 * size, 1.5 * size),
        ],
        10,
        brass,
    );
    for (n, r, y) in [
        (14usize, 1.7 * size, 0.0),
        (9, 1.15 * size, 0.55 * size),
        (6, 0.62 * size, 1.05 * size),
    ] {
        // The tier's gilded ring.
        let ring: Vec<Vec3> = (0..=n)
            .map(|k| {
                let a = k as f32 / n as f32 * TAU;
                at + Vec3::new(a.cos() * r, y, a.sin() * r)
            })
            .collect();
        for w in ring.windows(2) {
            m.rod(w[0], w[1], 0.022, 0.022, 3, brass);
        }
        for k in 0..n {
            let p = ring[k];
            m.rod(at + Vec3::Y * (y - 0.08 * size), p, 0.018, 0.018, 3, brass);
            m.rod(p, p + Vec3::Y * 0.22, 0.024, 0.022, 4, wax);
            m.blob(
                p + Vec3::Y * 0.29,
                Vec3::new(0.03, 0.065, 0.03),
                Quat::IDENTITY,
                4,
                2,
                &move |_, _| glow,
            );
            if n == 14 {
                // A swag of crystal beads to the next arm, and a drop.
                let q = ring[k + 1];
                for j in 1..3 {
                    let t = j as f32 / 3.0;
                    let b = p.lerp(q, t) - Vec3::Y * (0.28 * size * (t * PI).sin() + 0.04);
                    m.blob(b, Vec3::splat(0.03), Quat::IDENTITY, 4, 2, &move |_, _| {
                        crystal
                    });
                }
                m.blob(
                    p - Vec3::Y * 0.16,
                    Vec3::new(0.03, 0.09, 0.03),
                    Quat::IDENTITY,
                    4,
                    2,
                    &move |_, _| crystal,
                );
            }
        }
    }
    // The basket of drops and the big drop at the foot.
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let p = at + Vec3::new(a.cos() * 0.75 * size, -0.35 * size, a.sin() * 0.75 * size);
        m.rod(at + Vec3::Y * -0.1, p, 0.008, 0.008, 3, crystal);
        m.blob(
            p - Vec3::Y * 0.1,
            Vec3::new(0.035, 0.11, 0.035),
            Quat::IDENTITY,
            4,
            2,
            &move |_, _| crystal,
        );
    }
    m.blob(
        at - Vec3::Y * 0.78 * size,
        Vec3::new(0.09, 0.2, 0.09),
        Quat::IDENTITY,
        6,
        3,
        &move |_, _| crystal,
    );
}

/// The ballroom's great chandeliers, in pairs either side of the middle
/// (the camera glides down the middle between them): their lowest ring's
/// height (low, on long chains, so they hang big in the upper picture
/// either side of the bubbles), how far out, and where each pair hangs
/// (z): about 13 m ahead of each spot's camera, and one pair in the middle
/// salon's far half (seen through the arch).
pub const CHANDELIER_Y: f32 = 4.6;
pub const CHANDELIER_X: f32 = 4.5;
pub const CHANDELIERS: [f32; 4] = [-9.0, -29.0, -45.0, -81.0];
pub const CHANDELIER_SIZE: f32 = 1.35;

/// Every chandelier's lowest ring's middle.
pub fn chandelier_spots() -> Vec<Vec3> {
    CHANDELIERS
        .iter()
        .flat_map(|&z| [-1.0f32, 1.0].map(|s| Vec3::new(s * CHANDELIER_X, CHANDELIER_Y, z)))
        .collect()
}

/// Where the ballroom's lamp lights are (world.rs places them 3.45 m
/// above these): under the chandeliers, so the light comes from them.
pub fn ballroom_lights() -> Vec<Vec3> {
    chandelier_spots()
        .into_iter()
        .map(|p| p - Vec3::Y * 3.7)
        .collect()
}

/// The far end: the gallery (balcony) across the end wall, the two
/// flights of the staircase up to it along the side walls, the stage.
const GALLERY_Y: f32 = 3.75;
const GALLERY_FRONT: f32 = HALL_END + 3.5;
const FLIGHT_FOOT: f32 = -86.0;
const FLIGHT_IN: f32 = BALL_W - 3.0;
const STAGE: (f32, f32, f32) = (5.0, -98.5, -92.0);
const STAGE_Y: f32 = 0.6;

/// Whether `z` is clear of the salons' walls by `gap`.
fn clear_of_salons(z: f32, gap: f32) -> bool {
    SALONS.iter().all(|&s| (z - s).abs() > gap)
}

/// The tall windows and the portraits down both walls (side, z, a window
/// or not), every 6 m, a window and a portrait in turn (the same on both
/// sides); none by the salons' walls or the staircase.
pub fn ballroom_bays() -> Vec<(f32, f32, bool)> {
    let mut v = Vec::new();
    for s in [-1.0f32, 1.0] {
        let mut z = 6.0;
        let mut k = 0;
        while z > FLIGHT_FOOT + 2.5 {
            if clear_of_salons(z, 2.4) {
                v.push((s, z, k % 2 == 0));
                k += 1;
            }
            z -= 6.0;
        }
    }
    v
}

/// The side wall's line (x, unsigned) at `z`.
fn wall_x(_z: f32) -> f32 {
    BALL_W
}

/// The marble half-columns between the bays (side, z): each carries a
/// sconce.
fn pilasters() -> Vec<(f32, f32)> {
    let bays = ballroom_bays();
    let mut v = Vec::new();
    for w in bays.windows(2) {
        let ((s, a, _), (t, b, _)) = (w[0], w[1]);
        let z = (a + b) * 0.5;
        if s == t && (a - b).abs() < 7.0 && clear_of_salons(z, 1.2) {
            v.push((s, z));
        }
    }
    v
}

/// The floor candelabras' feet: the stage's corners.
fn candelabras() -> [Vec3; 4] {
    let (w, back, front) = STAGE;
    [
        Vec3::new(-w + 0.6, STAGE_Y, front - 0.6),
        Vec3::new(w - 0.6, STAGE_Y, front - 0.6),
        Vec3::new(-w + 0.6, STAGE_Y, back + 0.6),
        Vec3::new(w - 0.6, STAGE_Y, back + 0.6),
    ]
}

/// Every candle flame's place in the ballroom that gets a halo (world.rs),
/// with its halo's size: the chandeliers (one big glow each), the wall
/// sconces' candles, the candelabras' candles.
pub fn ballroom_flames() -> Vec<(Vec3, f32)> {
    let mut v: Vec<(Vec3, f32)> = chandelier_spots()
        .into_iter()
        .map(|p| (p + Vec3::Y * 0.5, 2.6))
        .collect();
    for (s, z) in pilasters() {
        let face = Vec3::new(s * (wall_x(z) - SCONCE_OUT), 0.0, z);
        for k in [-1.0f32, 1.0] {
            v.push((
                face + Vec3::new(-s * 0.36, SCONCE_Y + 0.62, k * 0.3),
                SCONCE_HALO,
            ));
        }
    }
    for c in candelabras() {
        for p in candelabra_flames(c) {
            v.push((p, 0.42));
        }
    }
    v
}

/// The halo size of a wall sconce's candle (`ballroom_flames`).
pub const SCONCE_HALO: f32 = 0.55;

/// The Monster Ball's candles that light as each spot wakes (the fiesta's
/// candles role): the wall sconces nearest each spot, nearest first.
pub fn ballroom_candles() -> [Vec<Vec3>; 3] {
    std::array::from_fn(|k| {
        let o = crate::town::spot(k).origin;
        let mut v: Vec<Vec3> = ballroom_flames()
            .into_iter()
            .filter(|&(p, s)| s == SCONCE_HALO && (p.z - o.z).abs() < 15.0)
            .map(|(p, _)| p)
            .collect();
        v.sort_by(|a, b| a.distance(o).total_cmp(&b.distance(o)));
        v
    })
}
const SCONCE_Y: f32 = 3.5;
/// A sconce's plate stands this far out from the wall (on a half-column).
const SCONCE_OUT: f32 = 0.38;

/// A floor candelabra's five flames (its foot at `c`).
fn candelabra_flames(c: Vec3) -> [Vec3; 5] {
    let t = c + Vec3::Y * 1.95;
    [
        t + Vec3::Y * 0.25,
        t + Vec3::new(-0.42, 0.0, 0.0),
        t + Vec3::new(0.42, 0.0, 0.0),
        t + Vec3::new(-0.22, 0.12, 0.0),
        t + Vec3::new(0.22, 0.12, 0.0),
    ]
}

/// `s` (x across, y up, z out) turned to face `face` at `at` (`place`, the
/// side worked out).
fn put(m: &mut Mb, s: &Mb, at: Vec3, face: Vec3) {
    let side = Vec3::Y.cross(face);
    place(m, s, at, side, face);
}

/// Heavy velvet curtains at a window (`c` its middle at the foot of the
/// wall, `n` into the room, `w` its half width, `top` the rod's height): a
/// panel each side, deep folds, tied back a third of the way up, a
/// swagged valance across the top and a gilded rod.
fn curtains(m: &mut Mb, c: Vec3, n: Vec3, w: f32, top: f32, velvet: Vec3) {
    let along = Vec3::Z;
    let (cols, rows) = (12u32, 8u32);
    for side in [-1.0f32, 1.0] {
        let base = m.m.pos.len() as u32;
        let (inner, outer) = (w - 0.3, w + 0.85);
        for j in 0..=rows {
            let v = j as f32 / rows as f32;
            let y = 0.02 + v * (top - 0.3);
            let tie = 0.3;
            let pinch = if v < tie {
                0.62 - (tie - v) / tie * 0.4
            } else {
                0.62 * (1.0 - (v - tie) / (1.0 - tie)).powf(1.5)
            };
            let e_in = inner + (outer - inner) * pinch;
            for i in 0..=cols {
                let u = i as f32 / cols as f32;
                let a = e_in + (outer - e_in) * u;
                let ph = u * TAU * 3.0;
                let amp = 0.08 * (1.0 + pinch);
                let p = c + along * (side * a) + Vec3::Y * y + n * (0.22 + amp * ph.sin());
                let slope = amp * ph.cos() * TAU * 3.0 / (outer - e_in).max(0.2);
                let nrm = (n - along * side * slope * 0.5).normalize_or(n);
                let col = velvet * (0.72 + 0.28 * ph.sin()) * (0.85 + 0.15 * v);
                m.v(p, nrm, Vec2::new(u, v), Vec2::ZERO, rgba(col, class::CLOTH));
            }
        }
        m.grid(base, cols + 1, rows + 1);
    }
    // The valance: a swag sagging across the top.
    let base = m.m.pos.len() as u32;
    let span = w + 0.95;
    for j in 0..=2u32 {
        for i in 0..=14u32 {
            let u = i as f32 / 14.0;
            let sag = 0.3 + 0.55 * (u * PI).sin();
            let y = top - 0.05 - sag * j as f32 / 2.0;
            let p = c
                + along * (-span + 2.0 * span * u)
                + Vec3::Y * y
                + n * (0.36 + 0.06 * (u * TAU * 4.0).sin() + 0.08 * j as f32 / 2.0);
            m.v(
                p,
                (n + Vec3::Y * 0.2 * j as f32).normalize(),
                Vec2::new(u, 0.0),
                Vec2::ZERO,
                rgba(velvet * (0.8 + 0.2 * (u * TAU * 4.0).sin()), class::CLOTH),
            );
        }
    }
    m.grid(base, 15, 3);
    let brass = rgba(lin(0.9, 0.7, 0.3), class::BRASS);
    m.rod(
        c + along * -(span + 0.15) + Vec3::Y * top + n * 0.38,
        c + along * (span + 0.15) + Vec3::Y * top + n * 0.38,
        0.045,
        0.045,
        5,
        brass,
    );
    for k in [-1.0f32, 1.0] {
        m.blob(
            c + along * k * (span + 0.2) + Vec3::Y * top + n * 0.38,
            Vec3::splat(0.09),
            Quat::IDENTITY,
            6,
            3,
            &move |_, _| brass,
        );
    }
}

/// A sconce on a pilaster (`face` its face at the foot, `n` into the
/// room): a gilded back plate, two curled arms, two candles.
fn sconce(m: &mut Mb, face: Vec3, n: Vec3) {
    let brass = rgba(lin(0.9, 0.7, 0.3), class::BRASS);
    let wax = rgba(lin(0.97, 0.94, 0.86), class::PAINT);
    let glow = rgba(lin(1.0, 0.72, 0.38), class::GLASS);
    let mut s = Mb::new();
    s.cuboid(
        Vec3::new(-0.16, SCONCE_Y - 0.3, 0.0),
        Vec3::new(0.16, SCONCE_Y + 0.35, 0.05),
        Vec2::ZERO,
        brass,
    );
    s.blob(
        Vec3::new(0.0, SCONCE_Y + 0.42, 0.04),
        Vec3::new(0.09, 0.09, 0.04),
        Quat::IDENTITY,
        6,
        3,
        &move |_, _| brass,
    );
    for k in [-1.0f32, 1.0] {
        let cup = Vec3::new(k * 0.3, SCONCE_Y + 0.25, 0.36);
        s.rod(
            Vec3::new(0.0, SCONCE_Y - 0.05, 0.05),
            Vec3::new(k * 0.18, SCONCE_Y - 0.12, 0.25),
            0.025,
            0.025,
            4,
            brass,
        );
        s.rod(
            Vec3::new(k * 0.18, SCONCE_Y - 0.12, 0.25),
            cup,
            0.025,
            0.025,
            4,
            brass,
        );
        s.lathe(cup, &[(0.0, 0.0), (0.08, 0.03), (0.07, 0.07)], 5, brass);
        s.rod(
            cup + Vec3::Y * 0.05,
            cup + Vec3::Y * 0.3,
            0.028,
            0.028,
            5,
            wax,
        );
        s.blob(
            cup + Vec3::Y * 0.37,
            Vec3::new(0.035, 0.07, 0.035),
            Quat::IDENTITY,
            4,
            2,
            &move |_, _| glow,
        );
    }
    put(m, &s, face, n);
}

/// A floor candelabra, its foot at `c`: a gilded stand, five candles.
fn candelabra(m: &mut Mb, c: Vec3) {
    let brass = rgba(lin(0.9, 0.7, 0.3), class::BRASS);
    let wax = rgba(lin(0.97, 0.94, 0.86), class::PAINT);
    let glow = rgba(lin(1.0, 0.72, 0.38), class::GLASS);
    m.lathe(
        c,
        &[
            (0.3, 0.0),
            (0.3, 0.06),
            (0.12, 0.14),
            (0.06, 0.3),
            (0.1, 0.6),
            (0.045, 0.9),
            (0.045, 1.6),
            (0.1, 1.75),
            (0.05, 1.85),
        ],
        8,
        brass,
    );
    let t = c + Vec3::Y * 1.75;
    for (k, f) in candelabra_flames(c).into_iter().enumerate() {
        let cup = f - Vec3::Y * 0.37;
        if k > 0 {
            m.rod(
                t,
                cup + Vec3::new((t.x - cup.x) * 0.25, -0.12, 0.0),
                0.022,
                0.022,
                4,
                brass,
            );
            m.rod(
                cup + Vec3::new((t.x - cup.x) * 0.25, -0.12, 0.0),
                cup,
                0.022,
                0.022,
                4,
                brass,
            );
        }
        m.lathe(cup, &[(0.0, 0.0), (0.08, 0.03), (0.07, 0.07)], 5, brass);
        m.rod(
            cup + Vec3::Y * 0.05,
            cup + Vec3::Y * 0.3,
            0.028,
            0.028,
            5,
            wax,
        );
        m.blob(
            f,
            Vec3::new(0.035, 0.07, 0.035),
            Quat::IDENTITY,
            4,
            2,
            &move |_, _| glow,
        );
    }
}

/// A gilded portrait of one of the family's monster ancestors on the wall
/// (`at` the wall at its foot below the picture, `n` into the room): a
/// heavy gold frame, a dark ground, the ancestor's head and shoulders
/// (four looks: the patchwork giant, the vampire, the wolf, the witchy
/// aunt in purple), and a cobweb in one corner.
fn portrait(m: &mut Mb, at: Vec3, n: Vec3, look: usize) {
    let gold = rgba(lin(0.92, 0.7, 0.28), class::BRASS);
    let mut s = Mb::new();
    let (cy, hw, hh) = (5.4, 1.0, 1.35);
    // The frame: four thick gilded bars, an inner bead.
    for (lo, hi) in [
        ((-hw - 0.2, cy - hh - 0.2), (hw + 0.2, cy - hh)),
        ((-hw - 0.2, cy + hh), (hw + 0.2, cy + hh + 0.2)),
        ((-hw - 0.2, cy - hh), (-hw, cy + hh)),
        ((hw, cy - hh), (hw + 0.2, cy + hh)),
    ] {
        s.cuboid(
            Vec3::new(lo.0, lo.1, 0.0),
            Vec3::new(hi.0, hi.1, 0.16),
            Vec2::ZERO,
            gold,
        );
    }
    let ground = [
        lin(0.1, 0.16, 0.14),
        lin(0.2, 0.06, 0.08),
        lin(0.16, 0.12, 0.08),
        lin(0.12, 0.08, 0.18),
    ][look % 4];
    s.quad(
        [
            Vec3::new(-hw, cy - hh, 0.04),
            Vec3::new(hw, cy - hh, 0.04),
            Vec3::new(hw, cy + hh, 0.04),
            Vec3::new(-hw, cy + hh, 0.04),
        ],
        Vec3::Z,
        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
        Vec2::ZERO,
        rgba(ground, class::PAINT),
    );
    let (skin, coat) = [
        (lin(0.5, 0.66, 0.42), lin(0.12, 0.12, 0.14)),
        (lin(0.88, 0.85, 0.9), lin(0.08, 0.06, 0.1)),
        (lin(0.45, 0.32, 0.22), lin(0.35, 0.15, 0.1)),
        (lin(0.62, 0.72, 0.5), lin(0.36, 0.14, 0.5)),
    ][look % 4];
    let flat = |c: Vec3| move |_: Vec3, _: Vec3| rgba(c, class::PAINT);
    s.blob(
        Vec3::new(0.0, cy - hh + 0.25, 0.06),
        Vec3::new(0.78, 0.5, 0.02),
        Quat::IDENTITY,
        12,
        4,
        &flat(coat),
    );
    s.blob(
        Vec3::new(0.0, cy + 0.15, 0.08),
        Vec3::new(0.36, 0.48, 0.02),
        Quat::IDENTITY,
        12,
        6,
        &flat(skin),
    );
    for k in [-1.0f32, 1.0] {
        s.blob(
            Vec3::new(k * 0.14, cy + 0.25, 0.1),
            Vec3::new(0.06, 0.04, 0.01),
            Quat::IDENTITY,
            6,
            3,
            &flat(lin(1.0, 0.85, 0.3)),
        );
    }
    s.blob(
        Vec3::new(0.0, cy + 0.0, 0.1),
        Vec3::new(0.12, 0.03, 0.01),
        Quat::IDENTITY,
        6,
        3,
        &flat(lin(0.15, 0.05, 0.05)),
    );
    match look % 4 {
        0 => {
            // Flat-topped hair and two bolts.
            s.cuboid(
                Vec3::new(-0.36, cy + 0.5, 0.07),
                Vec3::new(0.36, cy + 0.66, 0.1),
                Vec2::ZERO,
                rgba(lin(0.05, 0.05, 0.05), class::PAINT),
            );
            for k in [-1.0f32, 1.0] {
                s.cuboid(
                    Vec3::new(k * 0.36, cy + 0.0, 0.07),
                    Vec3::new(k * 0.46, cy + 0.08, 0.1),
                    Vec2::ZERO,
                    rgba(lin(0.6, 0.6, 0.62), class::PAINT),
                );
            }
        }
        1 => {
            // A widow's peak and a high red collar.
            s.blob(
                Vec3::new(0.0, cy + 0.55, 0.09),
                Vec3::new(0.36, 0.14, 0.01),
                Quat::IDENTITY,
                10,
                3,
                &flat(lin(0.04, 0.03, 0.05)),
            );
            for k in [-1.0f32, 1.0] {
                s.blob(
                    Vec3::new(k * 0.45, cy - 0.5, 0.09),
                    Vec3::new(0.2, 0.3, 0.01),
                    Quat::from_rotation_z(k * 0.4),
                    8,
                    3,
                    &flat(lin(0.6, 0.04, 0.08)),
                );
            }
        }
        2 => {
            // Pointed ears.
            for k in [-1.0f32, 1.0] {
                s.blob(
                    Vec3::new(k * 0.3, cy + 0.6, 0.09),
                    Vec3::new(0.09, 0.2, 0.01),
                    Quat::from_rotation_z(-k * 0.3),
                    6,
                    3,
                    &flat(lin(0.38, 0.26, 0.18)),
                );
            }
        }
        _ => {
            // A tall pointed hat.
            s.blob(
                Vec3::new(0.0, cy + 0.6, 0.09),
                Vec3::new(0.55, 0.06, 0.01),
                Quat::IDENTITY,
                10,
                3,
                &flat(lin(0.1, 0.05, 0.14)),
            );
            s.blob(
                Vec3::new(0.0, cy + 0.95, 0.09),
                Vec3::new(0.18, 0.38, 0.01),
                Quat::IDENTITY,
                8,
                4,
                &flat(lin(0.1, 0.05, 0.14)),
            );
        }
    }
    cobweb(
        &mut s,
        Vec3::new(hw + 0.2, cy + hh + 0.2, 0.18),
        -Vec3::X,
        -Vec3::Y,
        0.7,
    );
    put(m, &s, at, n);
}

/// A cobweb in a corner: threads fanning out from `corner` between the
/// directions `a` and `b`, rings of thread across them, sagging a little.
fn cobweb(m: &mut Mb, corner: Vec3, a: Vec3, b: Vec3, size: f32) {
    let silk = rgba(lin(0.82, 0.82, 0.86), class::PAINT);
    let dirs: Vec<Vec3> = (0..5)
        .map(|k| {
            let t = k as f32 / 4.0 * PI * 0.5;
            (a * t.cos() + b * t.sin()).normalize()
        })
        .collect();
    for d in &dirs {
        m.rod(corner, corner + *d * size, 0.01, 0.006, 3, silk);
    }
    for r in [0.3f32, 0.55, 0.8, 1.0] {
        for w in dirs.windows(2) {
            let (p, q) = (corner + w[0] * size * r, corner + w[1] * size * r);
            // (Each strand sags a little towards the corner.)
            let mid = (p + q) * 0.5 + (corner - (p + q) * 0.5) * 0.12;
            m.rod(p, mid, 0.006, 0.006, 3, silk);
            m.rod(mid, q, 0.006, 0.006, 3, silk);
        }
    }
}

/// A bat hanging upside down by its feet from `at`, wings folded.
fn hanging_bat(m: &mut Mb, at: Vec3, turn: f32) {
    let fur = rgba(lin(0.12, 0.07, 0.14), class::PAINT);
    let paint = move |_: Vec3, _: Vec3| fur;
    let rot = Quat::from_rotation_y(turn);
    m.tube(at, at - Vec3::Y * 0.06, 0.012, 0.012, 3, fur);
    m.blob(
        at - Vec3::Y * 0.2,
        Vec3::new(0.07, 0.13, 0.06),
        rot,
        6,
        4,
        &paint,
    );
    m.blob(
        at - Vec3::Y * 0.36,
        Vec3::new(0.06, 0.055, 0.055),
        rot,
        6,
        3,
        &paint,
    );
    for k in [-1.0f32, 1.0] {
        m.blob(
            at + rot * Vec3::new(k * 0.075, -0.2, 0.0),
            Vec3::new(0.035, 0.15, 0.05),
            rot * Quat::from_rotation_z(k * 0.12),
            5,
            3,
            &paint,
        );
        m.tube(
            at + rot * Vec3::new(k * 0.03, -0.4, 0.0),
            at + rot * Vec3::new(k * 0.05, -0.48, 0.0),
            0.014,
            0.004,
            3,
            fur,
        );
    }
}

/// A swag of party beads from `a` to `b`, sagging `sag`, in purple,
/// orange and green.
fn garland(m: &mut Mb, a: Vec3, b: Vec3, sag: f32, beads: usize) {
    let cols = [
        lin(0.5, 0.15, 0.7),
        lin(1.0, 0.5, 0.08),
        lin(0.3, 0.75, 0.25),
    ];
    for k in 0..=beads {
        let t = k as f32 / beads as f32;
        let p = a.lerp(b, t) - Vec3::Y * sag * (t * PI).sin();
        let c = rgba(cols[k % 3], class::PAINT);
        m.blob(p, Vec3::splat(0.08), Quat::IDENTITY, 4, 2, &move |_, _| c);
    }
}

/// The ballroom's window glass alone (the lightning flashes in it).
pub fn ballroom_windows(h: f32) -> Mesh3 {
    let mut m = Mb::new();
    let glass = rgba(lin(0.6, 0.72, 1.0), class::GLASS);
    for (s, z, window) in ballroom_bays() {
        if !window {
            continue;
        }
        let x = wall_x(z) - 0.04;
        let n = Vec3::X * -s;
        let c = Vec3::new(s * x, 0.0, z);
        let (w, y0, y1) = (1.1, 1.8, h - 3.0);
        m.quad(
            [
                c + Vec3::new(0.0, y0, w),
                c + Vec3::new(0.0, y0, -w),
                c + Vec3::new(0.0, y1, -w),
                c + Vec3::new(0.0, y1, w),
            ],
            n,
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ],
            Vec2::ZERO,
            glass,
        );
        let top = c + Vec3::Y * y1;
        let mid = m.v(top, n, Vec2::splat(0.5), Vec2::ZERO, glass);
        let ring: Vec<u32> = (0..=10)
            .map(|k| {
                let a = k as f32 / 10.0 * PI;
                m.v(
                    top + Vec3::new(0.0, a.sin() * w, a.cos() * w),
                    n,
                    Vec2::new(0.5, 1.0),
                    Vec2::ZERO,
                    glass,
                )
            })
            .collect();
        for k in 0..10 {
            m.tri_out(mid, ring[k], ring[k + 1]);
        }
    }
    m.m
}

/// The ballroom's walls' dressing: the tall arched windows (gilded frames,
/// glazing bars) with heavy velvet curtains, the gilded portraits in the
/// other bays, the pilasters between with their candle sconces, and the
/// portraits on the step's walls facing down the hall. (No lamps, nothing
/// from outdoors: the light is the chandeliers', sconces' and
/// candelabras'.)
/// (And apart, the pieces in the last salon, where the grand promenade
/// goes round: world.rs hides any near the camera.)
pub fn ballroom(h: f32) -> (Mesh3, Vec<Mesh3>) {
    let mut m = Mb::new();
    let mut near: Vec<Mesh3> = Vec::new();
    let gold = rgba(lin(0.88, 0.68, 0.28), class::BRASS);
    let iron = rgba(lin(0.08, 0.06, 0.08), class::IRON);
    let marble = rgba(lin(0.86, 0.82, 0.76), class::STONE);
    let velvet = [lin(0.46, 0.04, 0.1), lin(0.3, 0.07, 0.42)];
    let mut look = 0;
    for (k, (s, z, window)) in ballroom_bays().into_iter().enumerate() {
        let x = wall_x(z) - 0.04;
        let n = Vec3::X * -s;
        let c = Vec3::new(s * x, 0.0, z);
        if !window {
            portrait(&mut m, c, n, look);
            look += 1;
            continue;
        }
        let (w, y0, y1) = (1.1, 1.8, h - 3.0);
        let top = c + Vec3::Y * y1;
        // The frame: its sides, the arch, the glazing bars, the sill.
        for zz in [-w, w] {
            m.rod(
                c + Vec3::new(0.0, y0, zz) + n * 0.05,
                c + Vec3::new(0.0, y1, zz) + n * 0.05,
                0.07,
                0.07,
                5,
                gold,
            );
        }
        let arc: Vec<Vec3> = (0..=8)
            .map(|k| {
                let a = k as f32 / 8.0 * PI;
                top + Vec3::new(0.0, a.sin() * w, a.cos() * w) + n * 0.05
            })
            .collect();
        for wpair in arc.windows(2) {
            m.rod(wpair[0], wpair[1], 0.07, 0.07, 4, gold);
        }
        m.rod(
            c + Vec3::new(0.0, y0, 0.0) + n * 0.06,
            top + Vec3::Y * w + n * 0.06,
            0.03,
            0.03,
            3,
            iron,
        );
        for k in 1..5 {
            let y = y0 + (y1 - y0) * k as f32 / 5.0;
            m.rod(
                c + Vec3::new(0.0, y, -w) + n * 0.06,
                c + Vec3::new(0.0, y, w) + n * 0.06,
                0.025,
                0.025,
                3,
                iron,
            );
        }
        m.cuboid(
            c + Vec3::new(-0.15, y0 - 0.2, -w - 0.2),
            c + Vec3::new(0.15, y0, w + 0.2),
            Vec2::ZERO,
            gold,
        );
        curtains(&mut m, c, n, w, y1 + w + 0.6, velvet[k % 2]);
    }
    // Marble half-columns between the bays (gilded capitals and bases),
    // each with a sconce.
    let mut kept: Vec<(Mb, f32)> = Vec::new();
    for (s, z) in pilasters() {
        let mut piece = Mb::new();
        let m = &mut piece;
        let p = Vec3::new(s * wall_x(z), 0.0, z);
        m.cuboid(
            p + Vec3::new(-0.6, 0.0, -0.6),
            p + Vec3::new(0.6, 0.4, 0.6),
            Vec2::ZERO,
            marble,
        );
        m.lathe(
            p + Vec3::Y * 0.4,
            &[
                (0.52, 0.0),
                (0.52, 0.12),
                (0.42, 0.25),
                (0.4, 0.45),
                (0.34, h - 2.0),
                (0.4, h - 1.8),
                (0.0, h - 1.8),
            ],
            12,
            marble,
        );
        m.lathe(
            p + Vec3::Y * (h - 1.6),
            &[(0.35, 0.0), (0.48, 0.25), (0.55, 0.45), (0.0, 0.45)],
            12,
            gold,
        );
        m.cuboid(
            p + Vec3::new(-0.65, h - 1.15, -0.65),
            p + Vec3::new(0.65, h - 0.6, 0.65),
            Vec2::ZERO,
            gold,
        );
        sconce(
            m,
            Vec3::new(s * (wall_x(z) - SCONCE_OUT), 0.0, z),
            Vec3::X * -s,
        );
        kept.push((piece, z));
    }
    // The salons' arches: gilded mouldings round them, marble columns
    // either side (both faces), portraits on the piers facing each salon.
    for (j, &z) in SALONS.iter().enumerate() {
        let n = 16;
        for face in [-1.0f32, 1.0] {
            let arc: Vec<Vec3> = (0..=n)
                .map(|k| {
                    let a = PI - k as f32 / n as f32 * PI;
                    Vec3::new(
                        a.cos() * ARCH_HALF,
                        ARCH_SPRING + a.sin() * ARCH_HALF,
                        z + face * 0.08,
                    )
                })
                .collect();
            for w in arc.windows(2) {
                m.rod(w[0], w[1], 0.14, 0.14, 5, gold);
            }
            for s in [-1.0f32, 1.0] {
                let mut c = Mb::new();
                let p = Vec3::new(s * (ARCH_HALF + 0.35), 0.0, z + face * 0.45);
                c.cuboid(
                    p - Vec3::new(0.5, 0.0, 0.5),
                    p + Vec3::new(0.5, 0.4, 0.5),
                    Vec2::ZERO,
                    marble,
                );
                c.lathe(
                    p + Vec3::Y * 0.4,
                    &[
                        (0.4, 0.0),
                        (0.4, 0.12),
                        (0.32, 0.25),
                        (0.3, ARCH_SPRING - 1.0),
                        (0.42, ARCH_SPRING - 0.6),
                        (0.0, ARCH_SPRING - 0.6),
                    ],
                    12,
                    marble,
                );
                c.cuboid(
                    p + Vec3::new(-0.5, ARCH_SPRING - 0.6, -0.5),
                    p + Vec3::new(0.5, ARCH_SPRING, 0.5),
                    Vec2::ZERO,
                    gold,
                );
                kept.push((c, p.z));
            }
        }
        for s in [-1.0f32, 1.0] {
            portrait(
                &mut m,
                Vec3::new(s * (BALL_W + ARCH_HALF) * 0.5, 0.0, z + 0.02),
                Vec3::Z,
                look + j * 2,
            );
        }
    }
    let _ = look;
    sort_near(&mut m, &mut near, kept);
    (m.m, near)
}

/// Beyond this (z) the ballroom's pieces are kept apart (the last salon,
/// the grand promenade's): the rest go into the main mesh.
const NEAR_FROM: f32 = SALONS[1] + 1.0;

/// Each piece into the main mesh, or apart if in the last salon.
fn sort_near(m: &mut Mb, near: &mut Vec<Mesh3>, kept: Vec<(Mb, f32)>) {
    sort_near_at(m, near, kept, NEAR_FROM);
}

fn sort_near_at(m: &mut Mb, near: &mut Vec<Mesh3>, kept: Vec<(Mb, f32)>, from: f32) {
    for (piece, z) in kept {
        if z < from {
            near.push(piece.m);
        } else {
            m.append(&piece);
        }
    }
}

/// The ballroom's middle and far end: the great crystal chandeliers down
/// the middle with garlands of party beads swagged between them, marble
/// columns at the hall's step and at the staircase's foot, the double
/// staircase up both side walls to the gallery across the end wall, the
/// pipe organ in the gallery, banners hung from its balustrade, the
/// raised band stage below with its candelabras, a few cobwebs, and bats
/// hanging in the rafters and under the gallery.
pub fn ballroom_end(h: f32) -> (Mesh3, Vec<Mesh3>) {
    let mut m = Mb::new();
    let mut kept: Vec<(Mb, f32)> = Vec::new();
    let wood = rgba(lin(0.3, 0.16, 0.08), class::WOOD);
    let dark = rgba(lin(0.2, 0.1, 0.06), class::WOOD);
    let gold = rgba(lin(0.88, 0.68, 0.28), class::BRASS);
    let marble = rgba(lin(0.86, 0.82, 0.76), class::STONE);
    let carpet = rgba(lin(0.5, 0.05, 0.1), class::CLOTH);
    let iron = rgba(lin(0.06, 0.05, 0.06), class::IRON);
    // The chandeliers and the garlands between them.
    for p in chandelier_spots() {
        let mut c = Mb::new();
        chandelier(&mut c, p, h, CHANDELIER_SIZE);
        kept.push((c, p.z));
    }
    // Garlands swagged across the hall between each pair (over the
    // camera's way: 5.1 m at the lowest), and on along each row.
    for (k, &z) in CHANDELIERS.iter().enumerate() {
        let y = CHANDELIER_Y + 1.4;
        garland(
            &mut m,
            Vec3::new(-CHANDELIER_X + 0.4, y, z),
            Vec3::new(CHANDELIER_X - 0.4, y, z),
            0.9,
            24,
        );
        if let Some(&next) = CHANDELIERS.get(k + 1) {
            // (Not through a salon's wall.)
            if (next - z).abs() < 25.0 && SALONS.iter().all(|&s| !(s < z && s > next)) {
                for s in [-1.0f32, 1.0] {
                    garland(
                        &mut m,
                        Vec3::new(s * CHANDELIER_X, y + 0.6, z - 0.4),
                        Vec3::new(s * CHANDELIER_X, y + 0.6, next + 0.4),
                        1.4,
                        22,
                    );
                }
            }
        }
    }
    // Marble columns at the staircase's foot.
    for (x, z) in [(FLIGHT_IN - 0.7, FLIGHT_FOOT + 0.4)] {
        for s in [-1.0f32, 1.0] {
            let p = Vec3::new(s * x, 0.0, z);
            let mut c = Mb::new();
            c.cuboid(
                p - Vec3::new(0.7, 0.0, 0.7),
                p + Vec3::new(0.7, 0.45, 0.7),
                Vec2::ZERO,
                marble,
            );
            c.lathe(
                p + Vec3::Y * 0.45,
                &[
                    (0.6, 0.0),
                    (0.6, 0.15),
                    (0.48, 0.3),
                    (0.44, 0.5),
                    (0.38, h - 1.8),
                    (0.46, h - 1.6),
                    (0.62, h - 1.25),
                    (0.0, h - 1.25),
                ],
                14,
                marble,
            );
            c.lathe(
                p + Vec3::Y * (h - 1.75),
                &[(0.39, 0.0), (0.47, 0.18), (0.47, 0.3)],
                14,
                gold,
            );
            c.cuboid(
                p + Vec3::new(-0.75, h - 0.8, -0.75),
                p + Vec3::new(0.75, h, 0.75),
                Vec2::ZERO,
                gold,
            );
            kept.push((c, z));
        }
    }
    // The double staircase: a flight up each side wall to the gallery,
    // a red runner, a gilded balustrade on its open side.
    let steps = 16;
    let tread = (FLIGHT_FOOT - GALLERY_FRONT) / steps as f32;
    let rise = GALLERY_Y / steps as f32;
    for s in [-1.0f32, 1.0] {
        let (xi, xo) = (s * FLIGHT_IN, s * (BALL_W - 0.3));
        for k in 0..steps {
            let zf = FLIGHT_FOOT - k as f32 * tread;
            let y = (k + 1) as f32 * rise;
            m.cuboid(
                Vec3::new(xi.min(xo), 0.0, zf - tread),
                Vec3::new(xi.max(xo), y, zf),
                Vec2::ZERO,
                marble,
            );
            let (ri, ro) = (s * (FLIGHT_IN + 0.5), s * (BALL_W - 0.8));
            m.cuboid(
                Vec3::new(ri.min(ro), y, zf - tread),
                Vec3::new(ri.max(ro), y + 0.015, zf),
                Vec2::ZERO,
                carpet,
            );
        }
        let a = Vec3::new(s * (FLIGHT_IN + 0.08), 1.05, FLIGHT_FOOT);
        let b = Vec3::new(s * (FLIGHT_IN + 0.08), GALLERY_Y + 1.05, GALLERY_FRONT);
        m.tube(a, b, 0.07, 0.07, 6, wood);
        for k in 0..=steps / 2 {
            let t = k as f32 / (steps / 2) as f32;
            let p = a.lerp(b, t);
            m.rod(p - Vec3::Y * 1.0, p, 0.03, 0.03, 4, gold);
        }
        // The newel post at the foot.
        m.cuboid(
            a - Vec3::new(0.16, 1.05, 0.16),
            a + Vec3::new(0.16, 0.05, 0.16),
            Vec2::ZERO,
            wood,
        );
        m.blob(
            a + Vec3::Y * 0.18,
            Vec3::splat(0.14),
            Quat::IDENTITY,
            8,
            4,
            &move |_, _| gold,
        );
    }
    // The gallery across the end wall: its floor, a gilded fascia, the
    // balustrade, two columns under its front.
    m.cuboid(
        Vec3::new(-BALL_W, GALLERY_Y - 0.35, HALL_END),
        Vec3::new(BALL_W, GALLERY_Y, GALLERY_FRONT),
        Vec2::ZERO,
        dark,
    );
    m.cuboid(
        Vec3::new(-BALL_W, GALLERY_Y - 0.42, GALLERY_FRONT - 0.02),
        Vec3::new(BALL_W, GALLERY_Y - 0.2, GALLERY_FRONT + 0.06),
        Vec2::ZERO,
        gold,
    );
    let (ra, rb) = (
        Vec3::new(-FLIGHT_IN, GALLERY_Y + 1.05, GALLERY_FRONT - 0.1),
        Vec3::new(FLIGHT_IN, GALLERY_Y + 1.05, GALLERY_FRONT - 0.1),
    );
    m.tube(ra, rb, 0.07, 0.07, 6, wood);
    for k in 0..=36 {
        let p = ra.lerp(rb, k as f32 / 36.0);
        m.rod(p - Vec3::Y * 1.0, p, 0.03, 0.03, 4, gold);
    }
    for x in [-3.6f32, 3.6] {
        let mut c = Mb::new();
        c.lathe(
            Vec3::new(x, 0.0, GALLERY_FRONT - 0.4),
            &[
                (0.36, 0.0),
                (0.36, 0.25),
                (0.26, 0.4),
                (0.24, GALLERY_Y - 0.6),
                (0.34, GALLERY_Y - 0.35),
                (0.0, GALLERY_Y - 0.35),
            ],
            10,
            marble,
        );
        kept.push((c, GALLERY_FRONT));
    }
    // The pipe organ in the gallery: its case, the pipes (tallest in the
    // middle) with their mouths, the console.
    let oz = HALL_END + 0.6;
    m.cuboid(
        Vec3::new(-5.4, GALLERY_Y, HALL_END),
        Vec3::new(5.4, GALLERY_Y + 2.0, oz),
        Vec2::ZERO,
        dark,
    );
    m.cuboid(
        Vec3::new(-5.5, GALLERY_Y + 2.0, HALL_END),
        Vec3::new(5.5, GALLERY_Y + 2.2, oz + 0.15),
        Vec2::ZERO,
        gold,
    );
    for k in 0..19 {
        let x = (k as f32 - 9.0) * 0.56;
        let hh = 2.8 + 4.2 * (1.0 - (x / 5.3).abs().powf(1.3));
        let p = Vec3::new(x, GALLERY_Y + 2.2, oz + 0.25);
        m.rod(p, p + Vec3::Y * hh, 0.18, 0.18, 8, gold);
        m.cuboid(
            p + Vec3::new(-0.08, 0.5, 0.12),
            p + Vec3::new(0.08, 0.62, 0.2),
            Vec2::ZERO,
            iron,
        );
    }
    m.cuboid(
        Vec3::new(-1.0, GALLERY_Y, oz + 0.8),
        Vec3::new(1.0, GALLERY_Y + 1.0, oz + 1.5),
        Vec2::ZERO,
        wood,
    );
    m.cuboid(
        Vec3::new(-0.95, GALLERY_Y + 0.8, oz + 1.5),
        Vec3::new(0.95, GALLERY_Y + 0.86, oz + 1.75),
        Vec2::ZERO,
        rgba(lin(0.95, 0.93, 0.88), class::PAINT),
    );
    // Banners hung from the gallery's rail, purple and orange, each with
    // a gold rod and a notched foot.
    for (k, x) in [-5.6f32, -2.0, 2.0, 5.6].into_iter().enumerate() {
        let col = rgba(
            if k % 2 == 0 {
                lin(0.36, 0.08, 0.5)
            } else {
                lin(0.95, 0.42, 0.06)
            },
            class::CLOTH,
        );
        let z = GALLERY_FRONT + 0.1;
        let (top, foot, notch, w) = (GALLERY_Y + 0.95, GALLERY_Y - 2.3, GALLERY_Y - 1.9, 0.55);
        let i = [
            m.v(
                Vec3::new(x - w, top, z),
                Vec3::Z,
                Vec2::ZERO,
                Vec2::ZERO,
                col,
            ),
            m.v(
                Vec3::new(x + w, top, z),
                Vec3::Z,
                Vec2::ZERO,
                Vec2::ZERO,
                col,
            ),
            m.v(
                Vec3::new(x + w, foot, z),
                Vec3::Z,
                Vec2::ZERO,
                Vec2::ZERO,
                col,
            ),
            m.v(Vec3::new(x, notch, z), Vec3::Z, Vec2::ZERO, Vec2::ZERO, col),
            m.v(
                Vec3::new(x - w, foot, z),
                Vec3::Z,
                Vec2::ZERO,
                Vec2::ZERO,
                col,
            ),
        ];
        m.tri_out(i[0], i[1], i[2]);
        m.tri_out(i[0], i[2], i[3]);
        m.tri_out(i[0], i[3], i[4]);
        m.cuboid(
            Vec3::new(x - w, top - 0.45, z + 0.005),
            Vec3::new(x + w, top - 0.35, z + 0.02),
            Vec2::ZERO,
            gold,
        );
        m.rod(
            Vec3::new(x - w - 0.1, top + 0.02, z + 0.02),
            Vec3::new(x + w + 0.1, top + 0.02, z + 0.02),
            0.03,
            0.03,
            4,
            gold,
        );
    }
    // Garlands along the gallery's front.
    for k in 0..4 {
        let x0 = -FLIGHT_IN + k as f32 * FLIGHT_IN * 0.5;
        garland(
            &mut m,
            Vec3::new(x0, GALLERY_Y + 1.05, GALLERY_FRONT + 0.05),
            Vec3::new(x0 + FLIGHT_IN * 0.5, GALLERY_Y + 1.05, GALLERY_FRONT + 0.05),
            0.45,
            10,
        );
    }
    // The band stage: a raised platform, a gilded edge, a purple skirt,
    // steps up at the front, a candelabra at each corner.
    let (sw, sback, sfront) = STAGE;
    m.cuboid(
        Vec3::new(-sw, 0.0, sback),
        Vec3::new(sw, STAGE_Y, sfront),
        Vec2::ZERO,
        wood,
    );
    m.cuboid(
        Vec3::new(-sw - 0.05, STAGE_Y - 0.08, sfront - 0.05),
        Vec3::new(sw + 0.05, STAGE_Y + 0.04, sfront + 0.08),
        Vec2::ZERO,
        gold,
    );
    m.cuboid(
        Vec3::new(-sw, 0.03, sfront + 0.02),
        Vec3::new(sw, STAGE_Y - 0.1, sfront + 0.06),
        Vec2::ZERO,
        rgba(lin(0.32, 0.07, 0.45), class::CLOTH),
    );
    for k in 0..2 {
        let d = 0.35 * (2 - k) as f32;
        m.cuboid(
            Vec3::new(-1.4, 0.0, sfront),
            Vec3::new(1.4, STAGE_Y * (k + 1) as f32 / 3.0, sfront + d),
            Vec2::ZERO,
            marble,
        );
    }
    for c in candelabras() {
        candelabra(&mut m, c);
    }
    // Cobwebs: in the gallery's corners and under its front.
    for s in [-1.0f32, 1.0] {
        cobweb(
            &mut m,
            Vec3::new(s * (BALL_W - 0.05), h - 0.05, HALL_END + 0.05),
            -Vec3::X * s,
            -Vec3::Y,
            1.6,
        );
        cobweb(
            &mut m,
            Vec3::new(s * 3.6, GALLERY_Y - 0.36, GALLERY_FRONT - 0.3),
            -Vec3::X * s,
            -Vec3::Y,
            0.9,
        );
        cobweb(
            &mut m,
            Vec3::new(s * (BALL_W - 0.05), h - 0.05, SALONS[0] + 0.05),
            -Vec3::X * s,
            -Vec3::Y,
            1.4,
        );
        // And in the arch's corner where it meets the pier, low enough to
        // see from the first spot.
        cobweb(
            &mut m,
            Vec3::new(s * (ARCH_HALF + 0.1), ARCH_SPRING + 0.4, SALONS[0] + 0.12),
            Vec3::X * -s,
            -Vec3::Y,
            0.9,
        );
    }
    // Bats hanging in the rafters (from the cornice over the windows),
    // from the chandeliers' rings and under the gallery.
    for (k, (s, z, _)) in ballroom_bays()
        .into_iter()
        .enumerate()
        .filter(|(k, _)| k % 3 == 1)
    {
        let mut b = Mb::new();
        hanging_bat(
            &mut b,
            Vec3::new(s * (wall_x(z) - 0.6), h - 0.6, z + 1.6),
            k as f32,
        );
        kept.push((b, z + 1.6));
    }
    for (k, &z) in CHANDELIERS.iter().enumerate().skip(1).step_by(2) {
        let s = if k % 4 == 1 { 1.0 } else { -1.0 };
        let mut b = Mb::new();
        hanging_bat(
            &mut b,
            Vec3::new(s * (CHANDELIER_X - 1.6), CHANDELIER_Y, z + 0.1),
            k as f32 * 1.3,
        );
        kept.push((b, z));
    }
    for x in [-5.0f32, -1.2, 2.6, 6.2] {
        let mut b = Mb::new();
        hanging_bat(
            &mut b,
            Vec3::new(x, GALLERY_Y - 0.36, GALLERY_FRONT - 0.6),
            x,
        );
        kept.push((b, GALLERY_FRONT));
    }
    let mut near = Vec::new();
    sort_near(&mut m, &mut near, kept);
    (m.m, near)
}

/// The ghosts' garden: hedges along the walks, topiaries, stone
/// lanterns, the glass gazebo at the far spot.
/// (And apart, the last spot's hiding hedges, by the lantern walk: world.rs
/// hides any near the camera.)
pub fn garden() -> (Mesh3, Vec<Mesh3>) {
    let mut near = Vec::new();
    let mut m = Mb::new();
    let mut r = Rand::new(59);
    let hedge = rgba(lin(0.07, 0.17, 0.08), class::LEAF);
    let stone = rgba(lin(0.62, 0.62, 0.6), class::STONE);
    let glass = rgba(lin(0.7, 0.85, 1.0), class::GLASS);
    // Tall clipped hedges either side of the walks (a maze's edges, with
    // gaps), round the lawn of the first spot.
    let runs: [(Vec3, Vec3); 6] = [
        (Vec3::new(-15.0, 0.0, 12.0), Vec3::new(-15.0, 0.0, -18.0)),
        (Vec3::new(15.0, 0.0, 12.0), Vec3::new(15.0, 0.0, -18.0)),
        (Vec3::new(-7.0, 0.0, -20.0), Vec3::new(-7.0, 0.0, PARK_NEAR)),
        (Vec3::new(7.0, 0.0, -20.0), Vec3::new(7.0, 0.0, PARK_NEAR)),
        (Vec3::new(-15.0, 0.0, -18.0), Vec3::new(-7.0, 0.0, -20.0)),
        (Vec3::new(15.0, 0.0, -18.0), Vec3::new(7.0, 0.0, -20.0)),
    ];
    for (a, b) in runs {
        let n = (a.distance(b) / 2.4) as usize;
        for k in 0..n {
            if k % 5 == 3 {
                continue;
            }
            let (p, q) = (
                a.lerp(b, k as f32 / n as f32),
                a.lerp(b, (k + 1) as f32 / n as f32),
            );
            let c = (p + q) * 0.5;
            let along = (q - p).normalize();
            let side = along.cross(Vec3::Y);
            let half = along * (p.distance(q) * 0.5 + 0.02) + side * 0.55;
            m.cuboid(
                c - Vec3::new(half.x.abs(), 0.0, half.z.abs()),
                c + Vec3::new(half.x.abs(), 2.1, half.z.abs()),
                Vec2::ZERO,
                hedge,
            );
            m.blob(
                c + Vec3::Y * 2.1,
                Vec3::new(half.x.abs(), 0.18, half.z.abs()),
                Quat::IDENTITY,
                8,
                3,
                &move |_, _| hedge,
            );
        }
    }
    // Topiaries: balls, cones, spirals; stone lanterns between.
    let spots = [
        Vec3::new(-11.0, 0.0, 6.0),
        Vec3::new(11.0, 0.0, 4.0),
        Vec3::new(-12.5, 0.0, -15.0),
        Vec3::new(11.0, 0.0, -14.0),
        Vec3::new(-5.0, 0.0, -30.0),
        Vec3::new(5.0, 0.0, -36.0),
        Vec3::new(-5.0, 0.0, -48.0),
        Vec3::new(5.0, 0.0, -54.0),
    ];
    for (k, &p) in spots.iter().enumerate() {
        m.lathe(p, &[(0.35, 0.0), (0.3, 0.45), (0.36, 0.5)], 10, stone);
        match k % 3 {
            0 => m.blob(
                p + Vec3::Y * 1.2,
                Vec3::splat(0.75),
                Quat::IDENTITY,
                12,
                8,
                &move |_, _| hedge,
            ),
            1 => m.lathe(
                p + Vec3::Y * 0.5,
                &[(0.7, 0.0), (0.45, 1.0), (0.2, 1.8), (0.0, 2.3)],
                12,
                hedge,
            ),
            _ => {
                for j in 0..5 {
                    let y = 0.7 + j as f32 * 0.42;
                    m.blob(
                        p + Vec3::new(((j as f32) * 1.3).sin() * 0.1, y, 0.0),
                        Vec3::new(0.55 - j as f32 * 0.08, 0.2, 0.55 - j as f32 * 0.08),
                        Quat::IDENTITY,
                        10,
                        4,
                        &move |_, _| hedge,
                    );
                }
            }
        }
    }
    for (k, x) in [-3.6f32, 3.6].into_iter().enumerate() {
        for z in [-24.0, -42.0, -60.0] {
            let at = Vec3::new(x, 0.0, z - k as f32 * 3.0);
            m.lathe(
                at,
                &[
                    (0.22, 0.0),
                    (0.16, 0.15),
                    (0.09, 0.25),
                    (0.08, 0.95),
                    (0.2, 1.0),
                    (0.2, 1.08),
                ],
                8,
                stone,
            );
            m.lathe(at + Vec3::Y * 1.08, &[(0.14, 0.0), (0.14, 0.26)], 8, glass);
            m.lathe(
                at + Vec3::Y * 1.34,
                &[(0.26, 0.0), (0.14, 0.12), (0.0, 0.24)],
                8,
                stone,
            );
        }
    }
    // The glass gazebo at the far spot: an open octagon of slender iron
    // posts and rails (no walls of panes: the lantern walk round it sees the
    // band through it), a glowing domed glass roof, a finial. Each side's
    // post and rails apart, so the walk's camera can hide one near it.
    let c = BANDSTAND;
    let iron = rgba(lin(0.12, 0.14, 0.13), class::IRON);
    let rr = 4.0;
    let pt = |k: usize, y: f32| {
        c + Vec3::new(
            ((k as f32 + 0.5) / 8.0 * TAU).cos() * rr,
            y,
            ((k as f32 + 0.5) / 8.0 * TAU).sin() * rr,
        )
    };
    for k in 0..8 {
        let (a, b) = (pt(k, 0.6), pt(k + 1, 0.6));
        let front = ((a + b) * 0.5 - c).z > rr * 0.7;
        let n = ((a + b) * 0.5 - c).with_y(0.0).normalize();
        let _ = (front, n);
        let mut side = Mb::new();
        side.tube(a, a + Vec3::Y * 3.0, 0.07, 0.07, 6, iron);
        side.tube(a + Vec3::Y * 3.0, b + Vec3::Y * 3.0, 0.06, 0.06, 6, iron);
        side.tube(a + Vec3::Y * 1.0, b + Vec3::Y * 1.0, 0.04, 0.04, 4, iron);
        near.push(side.m);
    }
    m.lathe(c, &[(rr + 0.3, 0.0), (rr + 0.3, 0.6), (0.0, 0.6)], 8, stone);
    m.lathe(
        c + Vec3::Y * 3.6,
        &[
            (rr + 0.2, 0.0),
            (rr * 0.8, 0.9),
            (rr * 0.4, 1.6),
            (0.0, 1.85),
        ],
        8,
        glass,
    );
    m.lathe(
        c + Vec3::Y * 3.6,
        &[(rr + 0.25, -0.05), (rr + 0.25, 0.05)],
        8,
        iron,
    );
    m.lathe(
        c + Vec3::Y * 5.4,
        &[(0.12, 0.0), (0.2, 0.3), (0.05, 0.8), (0.0, 0.9)],
        8,
        iron,
    );
    // The ghosts' hiding places at each spot, the pond, the manor.
    for spot in 0..3 {
        let o = crate::town::spot(spot).origin;
        for s in [-1.0f32, 1.0] {
            if spot == 2 {
                let mut h = Mb::new();
                hiding_hedge(&mut h, o + Vec3::new(s * HIDE_HEDGE.0, 0.0, HIDE_HEDGE.1));
                near.push(h.m);
            } else {
                hiding_hedge(&mut m, o + Vec3::new(s * HIDE_HEDGE.0, 0.0, HIDE_HEDGE.1));
            }
        }
    }
    pond_and_manor(&mut m, &mut r);
    (m.m, near)
}

/// The ghosts' pond in the first lawn (the ground shader draws its water:
/// shaders.rs keeps the same ellipse).
/// The garden's stone lanterns' lights by spot (the fiesta's candles role:
/// they glow as each spot wakes), nearest first.
pub fn garden_lanterns() -> [Vec<Vec3>; 3] {
    std::array::from_fn(|k| {
        let o = crate::town::spot(k).origin;
        let mut v: Vec<Vec3> = Vec::new();
        for (j, x) in [-3.6f32, 3.6].into_iter().enumerate() {
            for z in [-24.0, -42.0, -60.0] {
                let at = Vec3::new(x, 1.2, z - j as f32 * 3.0);
                if (at.z - o.z).abs() < 15.0 {
                    v.push(at);
                }
            }
        }
        v.sort_by(|a, b| a.distance(o).total_cmp(&b.distance(o)));
        v
    })
}

pub const POND: (f32, f32, f32, f32) = (-9.6, -9.2, 3.2, 2.3);

/// The garden's still parts beyond the hedges: the pond's stone rim, its
/// lily pads and reeds, and the manor's portico, steps and chimneys.
fn pond_and_manor(m: &mut Mb, r: &mut Rand) {
    let stone = rgba(lin(0.66, 0.65, 0.62), class::STONE);
    let (cx, cz, rx, rz) = POND;
    let n = 34;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        let p = Vec3::new(cx + a.cos() * (rx + 0.2), 0.0, cz + a.sin() * (rz + 0.2));
        m.blob(
            p + Vec3::Y * 0.06,
            Vec3::new(r.range(0.34, 0.42), 0.13, 0.3),
            Quat::from_rotation_y(-a),
            8,
            4,
            &move |_, _| stone,
        );
    }
    let pad = rgba(lin(0.12, 0.34, 0.1), class::LEAF);
    let pink = rgba(lin(0.95, 0.55, 0.75), class::PAINT);
    for k in 0..7 {
        let a = k as f32 * 2.4 + 0.3;
        let d = 0.35 + 0.5 * ((k * 37 % 10) as f32 / 10.0);
        let p = Vec3::new(cx + a.cos() * rx * d, 0.02, cz + a.sin() * rz * d);
        m.blob(
            p,
            Vec3::new(0.32, 0.012, 0.32),
            Quat::IDENTITY,
            10,
            2,
            &move |_, _| pad,
        );
        if k % 3 == 0 {
            m.blob(
                p + Vec3::new(0.06, 0.06, 0.04),
                Vec3::new(0.08, 0.06, 0.08),
                Quat::IDENTITY,
                8,
                4,
                &move |_, _| pink,
            );
        }
    }
    let reed = rgba(lin(0.2, 0.32, 0.12), class::LEAF);
    for k in 0..14 {
        let a = 2.2 + k as f32 * 0.09;
        let p = Vec3::new(cx + a.cos() * (rx - 0.1), 0.0, cz + a.sin() * (rz - 0.1));
        m.tube(
            p,
            p + Vec3::new(r.range(-0.1, 0.1), r.range(0.8, 1.3), r.range(-0.1, 0.1)),
            0.02,
            0.008,
            4,
            reed,
        );
    }
    // The manor's portico: steps up to the door, four columns, a
    // pediment; chimneys on the roof; the door lit warm.
    let white = rgba(lin(0.86, 0.85, 0.8), class::STONE);
    let front = MANOR.1.1;
    for k in 0..4 {
        let z = front + 2.6 - k as f32 * 0.4;
        m.cuboid(
            Vec3::new(-5.2, 0.0, front),
            Vec3::new(5.2, 0.25 * (k + 1) as f32, z),
            Vec2::ZERO,
            white,
        );
    }
    for k in 0..4 {
        let x = -3.9 + k as f32 * 2.6;
        let p = Vec3::new(x, 1.0, front + 1.5);
        m.lathe(
            p,
            &[
                (0.42, 0.0),
                (0.42, 0.25),
                (0.3, 0.32),
                (0.27, 6.2),
                (0.38, 6.35),
                (0.38, 6.55),
            ],
            12,
            white,
        );
    }
    m.cuboid(
        Vec3::new(-4.8, 7.55, front),
        Vec3::new(4.8, 8.3, front + 2.1),
        Vec2::ZERO,
        white,
    );
    let (pa, pb, pc) = (
        Vec3::new(-4.9, 8.3, front + 2.1),
        Vec3::new(4.9, 8.3, front + 2.1),
        Vec3::new(0.0, 10.3, front + 2.1),
    );
    let ia = m.v(pa, Vec3::Z, Vec2::ZERO, Vec2::ZERO, white);
    let ib = m.v(pb, Vec3::Z, Vec2::ZERO, Vec2::ZERO, white);
    let ic = m.v(pc, Vec3::Z, Vec2::ZERO, Vec2::ZERO, white);
    m.tri_out(ia, ib, ic);
    let door = rgba(lin(1.0, 0.7, 0.38), class::GLASS);
    m.quad(
        [
            Vec3::new(-1.1, 1.0, front + 0.03),
            Vec3::new(1.1, 1.0, front + 0.03),
            Vec3::new(1.1, 4.2, front + 0.03),
            Vec3::new(-1.1, 4.2, front + 0.03),
        ],
        Vec3::Z,
        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
        Vec2::ZERO,
        door,
    );
    let brick = rgba(lin(0.4, 0.3, 0.27), class::STONE);
    for x in [-16.0f32, -6.0, 6.0, 16.0] {
        m.cuboid(
            Vec3::new(x - 0.6, MANOR.2 - 1.0, front - 7.6),
            Vec3::new(x + 0.6, MANOR.2 + 3.6, front - 6.4),
            Vec2::ZERO,
            brick,
        );
    }
}

/// The manor house beyond the gazebo: its footprint (x0, z0), (x1, z1),
/// its wall height.
pub const MANOR: ((f32, f32), (f32, f32), f32) = ((-26.0, -120.0), (26.0, -104.0), 15.0);

/// A hiding place at each spot, each side, the ghosts hide behind
/// (party.rs `HIDE`): a clipped yew in a low stone planter, a column in
/// three soft tiers under a dome. Its clipped surface is lumpy (small
/// bumps of foliage), a fresh mid green, lighter on top where the new
/// growth is and darker in the deep grooves between its tiers, its leaves
/// a fine dappling of light and dark, so it reads as a plant, not a dark
/// block. About 0.85 m wide and 2.65 m tall: enough to hide a ghost from
/// the camera (behind and above the players).
fn hiding_hedge(m: &mut Mb, at: Vec3) {
    let stone = rgba(lin(0.7, 0.69, 0.66), class::STONE);
    m.lathe(
        at,
        &[(0.5, 0.0), (0.5, 0.34), (0.45, 0.42), (0.0, 0.42)],
        14,
        stone,
    );
    // The outline: (height above the planter, radius): three tiers with
    // deep clipped grooves between them, a dome on top.
    const OUTLINE: [(f32, f32); 12] = [
        (0.0, 0.34),
        (0.08, 0.41),
        (0.6, 0.43),
        (0.72, 0.31),
        (0.84, 0.4),
        (1.36, 0.38),
        (1.47, 0.27),
        (1.6, 0.35),
        (1.92, 0.31),
        (2.06, 0.24),
        (2.17, 0.13),
        (2.23, 0.0),
    ];
    let radius = |y: f32| {
        let k = OUTLINE
            .iter()
            .position(|&(h, _)| h >= y)
            .unwrap_or(OUTLINE.len() - 1)
            .max(1);
        let ((y0, r0), (y1, r1)) = (OUTLINE[k - 1], OUTLINE[k]);
        r0 + (r1 - r0) * ((y - y0) / (y1 - y0).max(1e-4)).clamp(0.0, 1.0)
    };
    // Small bumps of clipped foliage (-1..1).
    let lump = |th: f32, y: f32| {
        ((th * 9.0 + y * 4.0).sin() * (y * 11.0 + th * 2.0).sin()
            + 0.6 * (th * 17.0 - y * 7.0).sin() * (y * 19.0).cos())
            / 1.6
    };
    // Leaf clusters: a finer dappling (-1..1).
    let leaves = |th: f32, y: f32| {
        ((th * 31.0 + y * 13.0).sin() * (y * 37.0 - th * 5.0).sin()
            + (th * 23.0 - y * 29.0).cos() * 0.5)
            / 1.5
    };
    let (seg, rows) = (32u32, 44u32);
    let base = at + Vec3::Y * 0.4;
    let point = |i: u32, j: u32| {
        let th = i as f32 / seg as f32 * TAU;
        let y = j as f32 / rows as f32 * OUTLINE[OUTLINE.len() - 1].0;
        let r = radius(y) * (1.0 + 0.06 * lump(th, y) + 0.025 * leaves(th, y));
        (base + Vec3::new(th.cos() * r, y, th.sin() * r), th, y)
    };
    let green = lin(0.38, 0.6, 0.28);
    let first = m.m.pos.len() as u32;
    for j in 0..=rows {
        for i in 0..=seg {
            let (p, th, y) = point(i, j);
            let (a, b) = (point((i + seg - 1) % seg, j).0, point((i + 1) % seg, j).0);
            let (c, d) = (
                point(i, j.saturating_sub(1)).0,
                point(i, (j + 1).min(rows)).0,
            );
            let out = (p - base).with_y(0.0);
            let mut n = (b - a).cross(d - c);
            if n.dot(out) < 0.0 {
                n = -n;
            }
            let n = if j == rows {
                Vec3::Y
            } else {
                n.normalize_or(Vec3::Y)
            };
            // Lighter on top and on the bumps, darker in the grooves (their
            // normals tip down) and lower down.
            let shade = (0.62 + 0.55 * n.y.max(0.0))
                * (0.86 + 0.16 * lump(th, y))
                * (0.84 + 0.2 * leaves(th, y))
                * (0.8 + 0.25 * (y / 2.23).min(1.0));
            // The new growth on top and on each tier's shoulder is a
            // fresher, yellower green.
            let fresh = (n.y.max(0.0) - 0.45).max(0.0) * 1.6;
            let col = green.lerp(lin(0.55, 0.72, 0.3), fresh.min(1.0)) * shade;
            m.v(
                p,
                n,
                Vec2::new(i as f32 / seg as f32, j as f32 / rows as f32),
                Vec2::ZERO,
                rgba(col, class::LEAF),
            );
        }
    }
    m.grid(first, seg + 1, rows + 1);
}

// ---------------------------------------------------------------- the tomb's set pieces

/// The glyph steles at each spot, one each side of the aisle (the left
/// lane's on the left): their foot's middle and the way they face.
pub fn stele(spot: usize, side: f32) -> (Vec3, Vec3) {
    let o = crate::town::spot(spot).origin;
    let at = o + Vec3::new(side * 4.6, 0.0, -11.5);
    let face = (Vec3::new(o.x, 0.0, o.z + 6.0) - at)
        .with_y(0.0)
        .normalize();
    (at, face)
}

/// Where a stele's glyph tile `k` (0 the top: the first pose) hangs, and
/// its size (m).
pub const TILE: f32 = 0.92;
pub fn tile(spot: usize, side: f32, k: usize) -> (Vec3, Vec3) {
    let (at, face) = stele(spot, side);
    (at + Vec3::Y * (4.05 - k as f32 * 1.05) + face * 0.3, face)
}

/// A stele: a tall sandstone slab on a plinth, a gold pyramidion, the
/// tiles' painted frames (the tiles are their own nodes, world.rs).
fn stele_mesh(m: &mut Mb, at: Vec3, face: Vec3) {
    let side = face.cross(Vec3::Y);
    let mut s = Mb::new();
    let sand = rgba(lin(0.78, 0.64, 0.44), class::STONE);
    let gold = rgba(lin(0.95, 0.72, 0.22), class::BRASS);
    let blue = rgba(lin(0.08, 0.22, 0.62), class::PAINT);
    s.cuboid(
        Vec3::new(-1.25, 0.0, -0.4),
        Vec3::new(1.25, 0.5, 0.4),
        Vec2::ZERO,
        sand,
    );
    s.cuboid(
        Vec3::new(-1.05, 0.5, -0.27),
        Vec3::new(1.05, 4.75, 0.27),
        Vec2::ZERO,
        sand,
    );
    let tip = [
        Vec3::new(-1.05, 4.75, 0.27),
        Vec3::new(1.05, 4.75, 0.27),
        Vec3::new(0.0, 5.55, 0.0),
        Vec3::new(1.05, 4.75, -0.27),
        Vec3::new(-1.05, 4.75, -0.27),
    ];
    for (a, b) in [(0, 1), (1, 3), (3, 4), (4, 0)] {
        let n = (tip[b] - tip[a]).cross(tip[2] - tip[a]).normalize();
        let i = [
            s.v(tip[a], n, Vec2::ZERO, Vec2::ZERO, gold),
            s.v(tip[b], n, Vec2::ZERO, Vec2::ZERO, gold),
            s.v(tip[2], n, Vec2::ZERO, Vec2::ZERO, gold),
        ];
        s.tri_out(i[0], i[1], i[2]);
    }
    for k in 0..3 {
        let y = 4.05 - k as f32 * 1.05;
        let h = TILE * 0.5 + 0.07;
        s.cuboid(
            Vec3::new(-h, y - h, 0.25),
            Vec3::new(h, y + h, 0.29),
            Vec2::ZERO,
            if k % 2 == 0 { blue } else { gold },
        );
    }
    s.cuboid(
        Vec3::new(-1.08, 0.5, 0.25),
        Vec3::new(1.08, 0.62, 0.3),
        Vec2::ZERO,
        gold,
    );
    place(m, &s, at, side, face);
}

/// `s` (x across, y up, z out) turned to face `face` at `at`.
fn place(m: &mut Mb, s: &Mb, at: Vec3, side: Vec3, face: Vec3) {
    let mut s = Mb { m: s.m.clone() };
    for v in s.m.pos.iter_mut() {
        let p = Vec3::from(*v);
        *v = (at + side * p.x + Vec3::Y * p.y + face * p.z).to_array();
    }
    for n in s.m.nrm.iter_mut() {
        let p = Vec3::from(*n);
        *n = (side * p.x + Vec3::Y * p.y + face * p.z).to_array();
    }
    m.append(&s);
}

/// What opens at a spot as the mummies wake: each side a sarcophagus
/// standing up (its painted lid swings open on its outer edge, gold
/// inside), and a treasure chest (its lid lifts, gold heaped in it).
#[derive(Clone, Copy, Debug)]
pub struct Lid {
    /// Its hinge, and the way the thing faces.
    pub hinge: Vec3,
    pub face: Vec3,
    /// A sarcophagus' lid (a door on the outer edge, `side` the way it
    /// swings), or a chest's (a flap at the back).
    pub case: bool,
    pub side: f32,
}

pub fn lids(spot: usize) -> [Lid; 4] {
    let o = crate::town::spot(spot).origin;
    std::array::from_fn(|k| {
        let s = if k % 2 == 0 { -1.0 } else { 1.0 };
        let case = k < 2;
        let at = if case {
            o + Vec3::new(s * 7.0, 0.0, -12.0)
        } else {
            o + Vec3::new(s * 6.1, 0.0, -9.2)
        };
        let face = (Vec3::new(o.x, 0.0, o.z + 6.0) - at)
            .with_y(0.0)
            .normalize();
        let side = Vec3::Y.cross(face);
        // (The hinge on the outer edge, away from the aisle.)
        let out = if side.x * s > 0.0 { 1.0 } else { -1.0 };
        let hinge = if case {
            at + side * (0.5 * out) + face * 0.32
        } else {
            at + Vec3::Y * 0.5 - face * 0.32
        };
        Lid {
            hinge,
            face,
            case,
            side: out,
        }
    })
}

/// The cases and chests themselves (still): a standing sarcophagus' back
/// half with its gold-lined inside, a chest's box with gold heaped in it.
fn cases(m: &mut Mb, r: &mut Rand, spot: usize) {
    let wood = rgba(lin(0.5, 0.28, 0.14), class::WOOD);
    let gold = rgba(lin(0.95, 0.74, 0.25), class::BRASS);
    let blue = rgba(lin(0.1, 0.22, 0.6), class::PAINT);
    for l in lids(spot) {
        let side = Vec3::Y.cross(l.face);
        let mut s = Mb::new();
        if l.case {
            let at = l.hinge - side * (0.5 * l.side) - l.face * 0.32;
            s.cuboid(
                Vec3::new(-0.5, 0.0, -0.3),
                Vec3::new(0.5, 2.15, 0.0),
                Vec2::ZERO,
                wood,
            );
            s.blob(
                Vec3::new(0.0, 2.15, -0.15),
                Vec3::new(0.5, 0.28, 0.15),
                Quat::IDENTITY,
                12,
                6,
                &move |_, _| wood,
            );
            s.cuboid(
                Vec3::new(-0.42, 0.08, -0.02),
                Vec3::new(0.42, 2.1, 0.01),
                Vec2::ZERO,
                gold,
            );
            s.cuboid(
                Vec3::new(-0.55, 0.0, -0.32),
                Vec3::new(0.55, 0.12, 0.34),
                Vec2::ZERO,
                blue,
            );
            place(m, &s, at, side, l.face);
        } else {
            let at = l.hinge - Vec3::Y * 0.5 + l.face * 0.32;
            s.cuboid(
                Vec3::new(-0.45, 0.0, -0.32),
                Vec3::new(0.45, 0.5, 0.32),
                Vec2::ZERO,
                wood,
            );
            for x in [-0.3f32, 0.3] {
                s.cuboid(
                    Vec3::new(x - 0.04, 0.0, -0.33),
                    Vec3::new(x + 0.04, 0.51, 0.33),
                    Vec2::ZERO,
                    gold,
                );
            }
            s.blob(
                Vec3::new(0.0, 0.46, 0.0),
                Vec3::new(0.4, 0.1, 0.27),
                Quat::IDENTITY,
                12,
                4,
                &move |_, _| gold,
            );
            for _ in 0..8 {
                let p = Vec3::new(r.range(-0.6, 0.6), 0.01, r.range(0.35, 0.8));
                s.blob(
                    p,
                    Vec3::new(0.05, 0.01, 0.05),
                    Quat::IDENTITY,
                    6,
                    2,
                    &move |_, _| gold,
                );
            }
            place(m, &s, at, side, l.face);
        }
    }
}

/// A sarcophagus' lid, from its hinge (on its outer edge, `x` towards the
/// middle by `-side`... built for side +1; world.rs mirrors it): the
/// painted front, a gold mask, crossed arms, bands of blue and gold.
pub fn case_lid(side: f32) -> Mesh3 {
    let mut m = Mb::new();
    let wood = rgba(lin(0.55, 0.32, 0.16), class::WOOD);
    let gold = rgba(lin(0.95, 0.74, 0.25), class::BRASS);
    let blue = rgba(lin(0.1, 0.22, 0.6), class::PAINT);
    let dark = rgba(lin(0.03, 0.03, 0.04), class::IRON);
    // Local: x from the hinge across the lid (towards -side), y up, z out.
    let x = |v: f32| -side * v;
    let c = |v: f32| -side * v;
    m.cuboid(
        Vec3::new(x(0.0).min(x(1.0)), 0.0, 0.0),
        Vec3::new(x(0.0).max(x(1.0)), 2.1, 0.12),
        Vec2::ZERO,
        wood,
    );
    m.blob(
        Vec3::new(c(0.5), 2.1, 0.06),
        Vec3::new(0.5, 0.3, 0.1),
        Quat::IDENTITY,
        12,
        6,
        &move |_, _| wood,
    );
    // The mask: a gold face with a striped headcloth, dark eyes.
    m.blob(
        Vec3::new(c(0.5), 1.78, 0.14),
        Vec3::new(0.22, 0.27, 0.1),
        Quat::IDENTITY,
        14,
        8,
        &move |_, _| gold,
    );
    m.blob(
        Vec3::new(c(0.5), 1.72, 0.2),
        Vec3::new(0.15, 0.17, 0.07),
        Quat::IDENTITY,
        12,
        8,
        &move |_, _| gold,
    );
    for s in [-1.0f32, 1.0] {
        m.blob(
            Vec3::new(c(0.5) + s * 0.06, 1.76, 0.26),
            Vec3::new(0.035, 0.018, 0.01),
            Quat::IDENTITY,
            6,
            4,
            &move |_, _| dark,
        );
    }
    for k in 0..4 {
        let y = 1.45 - k as f32 * 0.07;
        m.cuboid(
            Vec3::new(c(0.5) - 0.32, y - 0.03, 0.12),
            Vec3::new(c(0.5) + 0.32, y + 0.03, 0.16),
            Vec2::ZERO,
            if k % 2 == 0 { blue } else { gold },
        );
    }
    // Arms crossed on the chest, holding a crook and a flail.
    for s in [-1.0f32, 1.0] {
        m.tube(
            Vec3::new(c(0.5) + s * 0.3, 1.2, 0.14),
            Vec3::new(c(0.5) - s * 0.12, 1.0, 0.19),
            0.06,
            0.055,
            8,
            wood,
        );
    }
    m.tube(
        Vec3::new(c(0.5) - 0.05, 0.8, 0.22),
        Vec3::new(c(0.5) + 0.1, 1.35, 0.22),
        0.02,
        0.02,
        6,
        gold,
    );
    for k in 0..5 {
        let y = 0.25 + k as f32 * 0.16;
        m.cuboid(
            Vec3::new(c(0.5) - 0.42, y, 0.12),
            Vec3::new(c(0.5) + 0.42, y + 0.06, 0.15),
            Vec2::ZERO,
            if k % 2 == 0 { gold } else { blue },
        );
    }
    m.m
}

/// A chest's lid, from its hinge at the back: a rounded top with gold
/// straps.
pub fn chest_lid() -> Mesh3 {
    let mut m = Mb::new();
    let wood = rgba(lin(0.42, 0.22, 0.1), class::WOOD);
    let gold = rgba(lin(0.95, 0.74, 0.25), class::BRASS);
    m.blob(
        Vec3::new(0.0, 0.0, 0.32),
        Vec3::new(0.46, 0.16, 0.33),
        Quat::IDENTITY,
        14,
        6,
        &move |_, _| wood,
    );
    for x in [-0.3f32, 0.3] {
        m.blob(
            Vec3::new(x, 0.0, 0.32),
            Vec3::new(0.05, 0.17, 0.34),
            Quat::IDENTITY,
            8,
            6,
            &move |_, _| gold,
        );
    }
    m.blob(
        Vec3::new(0.0, -0.02, 0.65),
        Vec3::new(0.07, 0.07, 0.03),
        Quat::IDENTITY,
        8,
        4,
        &move |_, _| gold,
    );
    m.m
}

/// The tomb's set pieces at all three spots: the steles, the cases, the
/// chests (their lids apart, world.rs).
/// (And apart, the last spot's steles, by the procession's way: world.rs
/// hides any near the camera.)
pub fn tomb_pieces() -> (Mesh3, Vec<Mesh3>) {
    let mut m = Mb::new();
    let mut near = Vec::new();
    let mut r = Rand::new(71);
    for spot in 0..3 {
        for s in [-1.0f32, 1.0] {
            let (at, face) = stele(spot, s);
            if spot == 2 {
                let mut p = Mb::new();
                stele_mesh(&mut p, at, face);
                near.push(p.m);
            } else {
                stele_mesh(&mut m, at, face);
            }
        }
        cases(&mut m, &mut r, spot);
    }
    (m.m, near)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_build_within_budget() {
        for (name, m) in [
            ("hall", hall(9.0)),
            ("tomb", tomb().0),
            ("tomb's pieces", tomb_pieces().0),
            ("ballroom", ballroom(13.0).0),
            ("ballroom's end", ballroom_end(13.0).0),
            ("windows", ballroom_windows(12.0)),
            ("garden", garden().0),
            ("case lid", case_lid(1.0)),
            ("chest lid", chest_lid()),
            ("door leaf", door_leaf(-1.0)),
            ("door leaf", door_leaf(1.0)),
        ] {
            let tris = m.idx.len() / 3;
            println!("{name}: {tris} triangles");
            assert!(tris > 10 && tris < 70_000, "{name}: {tris}");
            assert!(
                m.pos.iter().all(|p| p.iter().all(|c| c.is_finite())),
                "{name}"
            );
        }
    }

    #[test]
    fn the_tomb_dressing_and_the_hiding_places_leave_the_ways_clear() {
        for spot in 0..3 {
            let o = crate::town::spot(spot).origin;
            // The glide's aisle down the middle stays open.
            for s in [-1.0f32, 1.0] {
                let (at, _) = stele(spot, s);
                assert!((at.x - o.x).abs() > 3.0);
            }
            for l in lids(spot) {
                assert!((l.hinge.x - o.x).abs() > 5.0, "{l:?}");
            }
            // The hiding hedges stand clear of the lanes' askers and queues.
            for s in [-1.0f32, 1.0] {
                let h = Vec3::new(s * HIDE_HEDGE.0, 0.0, HIDE_HEDGE.1);
                for x in [-1.2f32, 0.0, 1.2] {
                    assert!(h.distance(Vec3::new(x, 0.0, -2.4)) > 2.0);
                }
            }
        }
        // The pond is in the first lawn, clear of the dancers.
        for (x, z) in crate::party::DANCE_SPOTS {
            let (cx, cz, rx, rz) = POND;
            assert!(
                ((x - cx) / (rx + 0.6)).powi(2) + ((z - cz) / (rz + 0.6)).powi(2) > 1.0,
                "{x} {z}"
            );
        }
    }

    #[test]
    fn the_ballroom_end_stands_clear_of_the_last_spot() {
        // The staircase, the stage and the columns at its foot stay beyond
        // the last spot's dancers; the halos and the lights are the
        // ballroom's own, none at the town's lamp posts.
        let o = crate::town::spot(2).origin;
        for (_, z) in crate::party::DANCE_SPOTS {
            assert!(o.z + z > FLIGHT_FOOT + 2.0 && o.z + z > STAGE.2 + 2.0);
        }
        assert!(
            ballroom_lights()
                .iter()
                .all(|l| crate::town::lamps().iter().all(|p| p.distance(*l) > 1.0))
        );
        assert!(!ballroom_flames().is_empty());
        for (s, z) in pilasters() {
            assert!(z > FLIGHT_FOOT && clear_of_salons(z, 1.0), "{s} {z}");
        }
    }

    #[test]
    fn the_ballroom_holds_every_spot_and_its_arches_let_the_glide_through() {
        for spot in 0..3 {
            let o = crate::town::spot(spot).origin;
            // The dancers and the party lights inside its walls, clear of
            // the salons' walls.
            for (x, z) in crate::party::DANCE_SPOTS {
                assert!(x.abs() < BALL_W - 1.0, "{x}");
                assert!(clear_of_salons(o.z + z, 0.8), "{spot}: {z}");
            }
            for p in crate::town::party_lights(spot) {
                assert!(p.x.abs() < BALL_W - 0.5, "{p:?}");
            }
            // The players' and the askers' lanes.
            assert!(clear_of_salons(o.z, 3.0) && clear_of_salons(o.z - 2.4, 1.0));
        }
        // The camera glides through the arches down the middle (4.3 m up),
        // between the rows of chandeliers, under the garlands; their drops
        // hang over the dancers' heads.
        assert!(ARCH_HALF > 3.0 && ARCH_SPRING > 4.8);
        assert!(CHANDELIER_X - 1.7 * CHANDELIER_SIZE > 1.8);
        assert!(CHANDELIER_Y - 0.8 * CHANDELIER_SIZE > 3.2);
        assert!(CHANDELIER_Y + 1.4 - 0.9 > 4.8);
        for p in chandelier_spots() {
            assert!(clear_of_salons(p.z, 1.7 * CHANDELIER_SIZE + 0.5), "{p:?}");
        }
    }

    #[test]
    fn the_halls_hold_the_spots() {
        for k in 0..3 {
            let o = crate::town::spot(k).origin;
            let half = if o.z > HALL_STEP {
                HALL_WIDE
            } else {
                HALL_NARROW
            };
            assert!(
                o.z < HALL_NEAR - 6.0 && o.z > HALL_END + 10.0 && half > 8.0,
                "{o:?}"
            );
        }
    }
}
