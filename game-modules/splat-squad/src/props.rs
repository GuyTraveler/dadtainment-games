//! Pieces the new levels share: rings, battlements, round towers, barrels
//! and crates, timber sheds, little boats, umbrellas, a slide's chute,
//! water. All plain geometry on a `Builder`, in the town's material (a
//! colour, a kind, a landmark, a paint surface).

use std::f32::consts::{FRAC_PI_2, TAU};

use dadtainment_sdk::scene3d::{Quat, Vec3};

use crate::build::*;
use crate::paint::Surface;
use crate::town::*;

/// A quad with its winding turned to face `out`.
pub fn quad(b: &mut Builder, q: [Vec3; 4], out: Vec3, m: Paint3) {
    let n = (q[1] - q[0]).cross(q[2] - q[0]);
    if n.dot(out) < 0.0 {
        b.poly(&[q[3], q[2], q[1], q[0]], m);
    } else {
        b.poly(&q, m);
    }
}

/// Both sides of a thin sheet (a flag, a sail, a curtain).
pub fn sheet(b: &mut Builder, v: &[Vec3], m: Paint3) {
    b.poly(v, m);
    let r: Vec<Vec3> = v.iter().rev().copied().collect();
    b.poly(&r, m.tint(0.85));
}

/// A ring (a lifebuoy, a target's bands) round `axis` through `c`: radius
/// `rr`, tube `r`, its segments in turn in `cols`.
pub fn ring(b: &mut Builder, c: Vec3, axis: Vec3, rr: f32, r: f32, seg: u32, cols: &[Paint3]) {
    let rot = Quat::from_rotation_arc(Vec3::Y, axis.normalize());
    let tube = 6;
    let p = |i: u32, j: u32| {
        let (a, t) = (i as f32 / seg as f32 * TAU, j as f32 / tube as f32 * TAU);
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        (
            c + rot * (d * (rr + r * t.cos()) + Vec3::Y * r * t.sin()),
            rot * (d * t.cos() + Vec3::Y * t.sin()),
        )
    };
    for i in 0..seg {
        let m = cols[(i as usize * cols.len() / seg as usize) % cols.len()];
        for j in 0..tube {
            let (a, na) = p(i, j);
            let (bb, _) = p(i + 1, j);
            let (cc, _) = p(i + 1, j + 1);
            let (d, _) = p(i, j + 1);
            quad(b, [a, bb, cc, d], na, m);
        }
    }
}

/// Battlements along a wall's top: merlons `w` wide with gaps `gap`, from
/// x0 to x1 at height y, `h` tall and `depth` thick.
#[allow(clippy::too_many_arguments)]
pub fn merlons(
    b: &mut Builder,
    w: &Wall,
    x0: f32,
    x1: f32,
    y: f32,
    mw: f32,
    gap: f32,
    h: f32,
    depth: f32,
    m: Paint3,
) {
    let n = (((x1 - x0) + gap) / (mw + gap)).floor().max(1.0) as i32;
    let used = n as f32 * mw + (n - 1) as f32 * gap;
    let start = x0 + ((x1 - x0) - used) * 0.5;
    for k in 0..n {
        let x = start + mw * 0.5 + k as f32 * (mw + gap);
        blk(
            b,
            w,
            x,
            y + h * 0.5,
            mw * 0.5,
            h * 0.5,
            depth,
            -depth * 0.5,
            0.04,
            m,
        );
    }
}

/// A round tower: a lathed shaft, a corbelled parapet and a conical roof
/// (or battlements).
pub fn round_tower(b: &mut Builder, c: Vec3, r: f32, h: f32, wall: Paint3, roof: Option<Paint3>) {
    b.ink = true;
    b.lathe(
        c,
        &[
            (r * 1.08, 0.0),
            (r * 1.04, 0.5),
            (r, 0.8),
            (r, h - 0.6),
            (r * 1.15, h - 0.3),
            (r * 1.15, h),
        ],
        20,
        wall,
    );
    match roof {
        Some(roof) => {
            b.lathe(
                c + Vec3::Y * h,
                &[
                    (r * 1.25, 0.0),
                    (r * 1.25, 0.08),
                    (r * 0.5, r * 1.6),
                    (0.0, r * 2.6),
                ],
                20,
                roof,
            );
        }
        None => {
            for k in 0..8 {
                let a = k as f32 / 8.0 * TAU;
                let d = Vec3::new(a.cos(), 0.0, a.sin());
                b.cuboid(
                    c + d * r * 1.05 + Vec3::Y * (h + 0.35),
                    Vec3::new(0.3, 0.35, 0.3),
                    Quat::from_rotation_y(-a),
                    wall,
                );
            }
        }
    }
    b.ink = false;
}

/// A barrel (lathed, with iron hoops).
pub fn barrel(b: &mut Builder, c: Vec3, s: f32, wood: Paint3, iron: Paint3) {
    b.lathe(
        c,
        &[
            (0.0, 0.0),
            (0.27 * s, 0.0),
            (0.33 * s, 0.4 * s),
            (0.27 * s, 0.8 * s),
            (0.0, 0.8 * s),
        ],
        10,
        wood,
    );
    for y in [0.15, 0.65] {
        b.lathe(
            c + Vec3::Y * y * s,
            &[(0.31 * s, 0.0), (0.335 * s, 0.03 * s), (0.31 * s, 0.06 * s)],
            10,
            iron,
        );
    }
}

/// A wooden crate with slats.
pub fn crate_box(b: &mut Builder, c: Vec3, s: f32, yaw: f32, wood: Paint3) {
    let rot = Quat::from_rotation_y(yaw);
    b.bevel(c + Vec3::Y * 0.4 * s, Vec3::splat(0.4 * s), rot, 0.03, wood);
    for sz in [-1.0f32, 1.0] {
        b.cuboid(
            c + rot * Vec3::new(0.0, 0.4 * s, sz * 0.41 * s),
            Vec3::new(0.42 * s, 0.05 * s, 0.015),
            rot * Quat::from_rotation_z(0.75),
            wood.tint(0.8),
        );
    }
}

/// A café umbrella over a little round table.
pub fn umbrella(b: &mut Builder, c: Vec3, cloth: Paint3, iron: Paint3, top: Paint3) {
    b.lathe(
        c,
        &[
            (0.0, 0.0),
            (0.22, 0.0),
            (0.22, 0.04),
            (0.04, 0.08),
            (0.03, 2.5),
            (0.0, 2.55),
        ],
        8,
        iron,
    );
    b.ink = true;
    b.lathe(
        c + Vec3::Y * 1.95,
        &[
            (0.0, 0.62),
            (0.4, 0.5),
            (0.9, 0.3),
            (1.35, 0.06),
            (1.42, -0.02),
            (1.42, -0.1),
        ],
        12,
        cloth,
    );
    b.ink = false;
    b.lathe(
        c + Vec3::Y * 1.95,
        &[
            (1.42, -0.1),
            (1.42, -0.02),
            (1.35, 0.06),
            (0.9, 0.3),
            (0.4, 0.5),
            (0.0, 0.6),
        ],
        12,
        cloth.tint(0.7),
    );
    b.lathe(
        c,
        &[
            (0.0, 0.72),
            (0.5, 0.72),
            (0.52, 0.76),
            (0.5, 0.78),
            (0.0, 0.78),
        ],
        12,
        top,
    );
}

/// A plain flat sheet of water at height y over a rectangle.
pub fn water(b: &mut Builder, x0: f32, x1: f32, z0: f32, z1: f32, y: f32, m: Paint3) {
    b.poly(
        &[
            Vec3::new(x0, y, z1),
            Vec3::new(x1, y, z1),
            Vec3::new(x1, y, z0),
            Vec3::new(x0, y, z0),
        ],
        m,
    );
}

/// A flat rectangle of ground at height y (grass, a path, a far quay).
pub fn ground_rect(b: &mut Builder, x0: f32, x1: f32, z0: f32, z1: f32, y: f32, m: Paint3) {
    water(b, x0, x1, z0, z1, y, m);
}

/// A timber building facing the players with its gable end: a box, a
/// steep tiled roof with its ridge running back, the front a paint
/// surface (walls `h`, the gable `rise` more). Returns the front's frame
/// and its surface.
#[allow(clippy::too_many_arguments)]
pub fn gable_shed(
    b: &mut Builder,
    surfaces: &mut Vec<Surface>,
    name: &'static str,
    c: Vec3,
    yaw: f32,
    w: f32,
    d: f32,
    h: f32,
    rise: f32,
    wall: Vec3,
    kind: u32,
    pal: &Pal,
    lm: u32,
) -> (Wall, i32) {
    let rot = Quat::from_rotation_y(yaw);
    let n = rot * Vec3::Z;
    surfaces.push(
        Surface::new(
            name,
            c + rot * Vec3::new(-w * 0.5, h + rise, d * 0.5),
            rot * Vec3::X,
            -Vec3::Y,
            n,
            w,
            h + rise,
            36.0,
            true,
        )
        .gabled(rise),
    );
    let surf = surfaces.len() as i32 - 1;
    let wallp = p3(wall, kind, lm, -1);
    b.ink = true;
    b.cuboid_faces(
        c + Vec3::Y * h * 0.5,
        Vec3::new(w * 0.5, h * 0.5, d * 0.5),
        rot,
        [wallp, wallp, wallp, wallp, wallp.on(surf), wallp],
    );
    b.ink = false;
    let trim = p3(pal.trim, K_WOOD, lm, surf);
    tiled_roof(
        b,
        c + Vec3::Y * h,
        d * 0.5 + 0.35,
        w * 0.5 + 0.35,
        rise,
        rot * Quat::from_rotation_y(FRAC_PI_2),
        p3(pal.roof, K_ROOF, lm, -1),
        wallp.on(surf),
        0.42,
        trim,
        [-1, -1],
    );
    let fw = Wall {
        o: c + rot * Vec3::new(0.0, 0.0, d * 0.5),
        rot,
    };
    // Corner posts and a sill beam.
    for s in [-1.0f32, 1.0] {
        blk(
            b,
            &fw,
            s * (w * 0.5 - 0.12),
            h * 0.5,
            0.12,
            h * 0.5,
            0.16,
            0.0,
            0.03,
            trim,
        );
    }
    blk(
        b,
        &fw,
        0.0,
        0.2,
        w * 0.5,
        0.2,
        0.12,
        0.0,
        0.03,
        p3(pal.stone, K_STONE, lm, surf),
    );
    (fw, surf)
}

/// A little boat moored broadside to the players (bow to +x), floating at
/// `c` (the waterline): its side towards them is a paint surface. A mover.
pub fn boat(
    surfaces: &mut Vec<Surface>,
    name: &'static str,
    c: Vec3,
    len: f32,
    beam: f32,
    hull: Vec3,
    pal: &Pal,
    lm: u32,
    seed: f32,
) -> Mover {
    let mut b = Builder::default();
    let (x0, x1, tip) = (c.x - len * 0.5, c.x + len * 0.5 - 1.1, c.x + len * 0.5);
    let (zf, zb, top, bot) = (c.z + beam * 0.5, c.z - beam * 0.5, c.y + 0.9, c.y - 0.5);
    surfaces.push(Surface::new(
        name,
        Vec3::new(x0, top, zf),
        Vec3::X,
        -Vec3::Y,
        Vec3::Z,
        len,
        top - bot,
        36.0,
        false,
    ));
    let surf = surfaces.len() as i32 - 1;
    let h = p3(hull, K_WOOD, lm, surf);
    let hb = p3(hull, K_WOOD, lm, -1);
    b.ink = true;
    quad(
        &mut b,
        [
            Vec3::new(x0, bot, zf),
            Vec3::new(x1, bot, zf),
            Vec3::new(x1, top, zf),
            Vec3::new(x0, top, zf),
        ],
        Vec3::Z,
        h,
    );
    quad(
        &mut b,
        [
            Vec3::new(x1, bot, zf),
            Vec3::new(tip, bot, c.z),
            Vec3::new(tip, top, c.z),
            Vec3::new(x1, top, zf),
        ],
        Vec3::new(1.0, 0.0, 1.0),
        h,
    );
    quad(
        &mut b,
        [
            Vec3::new(x0, bot, zb),
            Vec3::new(x1, bot, zb),
            Vec3::new(x1, top, zb),
            Vec3::new(x0, top, zb),
        ],
        -Vec3::Z,
        hb,
    );
    quad(
        &mut b,
        [
            Vec3::new(x1, bot, zb),
            Vec3::new(tip, bot, c.z),
            Vec3::new(tip, top, c.z),
            Vec3::new(x1, top, zb),
        ],
        Vec3::new(1.0, 0.0, -1.0),
        hb,
    );
    quad(
        &mut b,
        [
            Vec3::new(x0, bot, zb),
            Vec3::new(x0, bot, zf),
            Vec3::new(x0, top, zf),
            Vec3::new(x0, top, zb),
        ],
        -Vec3::X,
        hb,
    );
    b.ink = false;
    let deck = p3(pal.trunk * 1.3, K_WOOD, lm, -1);
    b.poly(
        &[
            Vec3::new(x0, top - 0.1, zf),
            Vec3::new(x1, top - 0.1, zf),
            Vec3::new(tip, top - 0.1, c.z),
            Vec3::new(x1, top - 0.1, zb),
            Vec3::new(x0, top - 0.1, zb),
        ],
        deck,
    );
    // A white stripe and the gunwale.
    let white = p3(pal.trim, K_WOOD, lm, surf);
    b.cuboid(
        Vec3::new((x0 + x1) * 0.5, top - 0.3, zf + 0.03),
        Vec3::new((x1 - x0) * 0.5, 0.08, 0.03),
        Quat::IDENTITY,
        white,
    );
    b.cuboid(
        Vec3::new((x0 + x1) * 0.5, top + 0.04, zf),
        Vec3::new((x1 - x0) * 0.5 + 0.05, 0.05, 0.07),
        Quat::IDENTITY,
        white,
    );
    // The wheelhouse, the mast and a little flag.
    let cab = Vec3::new(x0 + len * 0.3, top, c.z);
    b.ink = true;
    b.bevel(
        cab + Vec3::Y * 0.6,
        Vec3::new(0.65, 0.6, beam * 0.32),
        Quat::IDENTITY,
        0.05,
        p3(pal.trim, K_PLASTER, lm, -1),
    );
    b.ink = false;
    b.cuboid(
        cab + Vec3::new(0.0, 0.75, beam * 0.32 + 0.01),
        Vec3::new(0.45, 0.2, 0.01),
        Quat::IDENTITY,
        p3(pal.glass, K_GLASS, 0, -1),
    );
    b.cuboid(
        cab + Vec3::Y * 1.25,
        Vec3::new(0.75, 0.06, beam * 0.38),
        Quat::IDENTITY,
        p3(hull * 0.8, K_ROOF, lm, -1),
    );
    let mast = Vec3::new(c.x + len * 0.1, top, c.z);
    b.cylinder(mast, 0.06, 3.6, 6, p3(pal.trim, K_WOOD, lm, -1));
    let f = mast + Vec3::Y * 3.6;
    sheet(
        &mut b,
        &[
            f,
            f + Vec3::new(0.0, -0.5, 0.0),
            f + Vec3::new(0.75, -0.25, 0.0),
        ],
        p3(pal.flowers[(seed as usize) % 4], K_PLASTER, lm, -1),
    );
    // Fenders along its side.
    for k in 0..3 {
        let x = x0 + 0.8 + k as f32 * (x1 - x0 - 1.0) / 2.0;
        b.cylinder_axis(
            Vec3::new(x, top - 0.55, zf + 0.1),
            Vec3::Y,
            0.11,
            0.11,
            0.45,
            6,
            p3(pal.flowers[k % 4], K_PLASTER, lm, -1),
            true,
        );
    }
    Mover {
        lm,
        b,
        pivot: c,
        motion: Motion::Bob {
            amp: 0.09,
            freq: 0.32,
            phase: seed,
        },
        appear: false,
    }
}

/// A slide's chute along `path` (a U channel `w` wide).
pub fn chute(b: &mut Builder, path: &[Vec3], w: f32, m: Paint3) {
    for k in 0..path.len() - 1 {
        let (a, c) = (path[k], path[k + 1]);
        let along = (c - a).normalize();
        let side = Vec3::Y.cross(along).normalize() * w * 0.5;
        let up = along.cross(side).normalize();
        let up = if up.y < 0.0 { -up } else { up };
        quad(b, [a - side, c - side, c + side, a + side], up, m);
        for s in [-1.0f32, 1.0] {
            let o = side * s;
            quad(
                b,
                [a + o, c + o, c + o + up * 0.3, a + o + up * 0.3],
                -o,
                m.tint(0.9),
            );
            quad(
                b,
                [a + o, c + o, c + o + up * 0.3, a + o + up * 0.3],
                o,
                m.tint(1.05),
            );
        }
        quad(
            b,
            [a - side, c - side, c + side, a + side],
            -up,
            m.tint(0.8),
        );
    }
}

/// A flag on its pole that climbs to the top as its landmark wakes: the
/// pole goes in `b`, the flag is a mover.
pub fn flag_up(
    b: &mut Builder,
    base: Vec3,
    h: f32,
    cloth: Paint3,
    pole: Paint3,
    facing: f32,
) -> Mover {
    b.cylinder(base, 0.05, h, 6, pole);
    b.sphere(base + Vec3::Y * (h + 0.05), Vec3::splat(0.09), 3, 6, pole);
    let mut f = Builder::default();
    let rot = Quat::from_rotation_y(facing);
    let at = base + Vec3::Y * 0.9;
    let p = |x: f32, y: f32| at + rot * Vec3::new(x, y, 0.0);
    sheet(
        &mut f,
        &[p(0.05, 0.0), p(1.3, 0.08), p(1.3, 0.78), p(0.05, 0.85)],
        cloth,
    );
    Mover {
        lm: cloth.lm,
        b: f,
        pivot: at,
        motion: Motion::Rise {
            lift: Vec3::Y * (h - 1.9),
        },
        appear: false,
    }
}
