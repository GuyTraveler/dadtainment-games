//! The Day of the Dead's dressing of the town (the props shader's
//! classes, built once when the skeletons are picked), making it a
//! colonial plaza: arcades (portales) of rose stone round the square in
//! front of the low flat-roofed adobe houses, laurels clipped square with
//! whitewashed trunks, borders of cempasúchil (marigolds) along the
//! square, the street and the park's path, marigold arches over the way,
//! two ofrendas at each spot facing the players (tiered altars with their
//! cloths, candles, marigolds, sugar skulls, bread and framed pictures
//! with no one real in them, glass candle jars in front: the candles light
//! one by one as the players light them, world.rs), and the colonial
//! church's façade beyond the kiosk, with its two bell towers. The papel
//! picado is the bunting's (art.rs `wires`).

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Vec3};

use crate::art::{Mb, class, lin};
use crate::party::Rand;
use crate::town::{PARK_NEAR, SQUARE_FAR, SQUARE_HALF, SQUARE_NEAR, STREET_HALF};

fn rgba(c: Vec3, a: f32) -> [f32; 4] {
    [c.x, c.y, c.z, a]
}

/// The marigolds' oranges and golds (and a magenta now and then).
fn marigold(r: &mut Rand) -> Vec3 {
    let k = r.f();
    if k < 0.08 {
        lin(0.75, 0.08, 0.4)
    } else if k < 0.45 {
        lin(1.0, 0.5, 0.04)
    } else if k < 0.8 {
        lin(0.98, 0.38, 0.02)
    } else {
        lin(1.0, 0.68, 0.08)
    }
}

/// A clump of marigolds: a few round heads on a bed of leaves.
fn clump(m: &mut Mb, r: &mut Rand, at: Vec3, size: f32) {
    let leaf = rgba(lin(0.12, 0.26, 0.08), class::LEAF);
    m.blob(
        at + Vec3::Y * size * 0.25,
        Vec3::new(size * 1.1, size * 0.5, size * 1.1),
        Quat::IDENTITY,
        4,
        2,
        &move |_, _| leaf,
    );
    for _ in 0..2 {
        let c = rgba(marigold(r), class::LEAF);
        let p = at
            + Vec3::new(
                r.range(-0.6, 0.6) * size,
                size * r.range(0.55, 0.85),
                r.range(-0.6, 0.6) * size,
            );
        m.blob(
            p,
            Vec3::splat(size * r.range(0.5, 0.65)),
            Quat::IDENTITY,
            5,
            3,
            &move |_, n| {
                [
                    c[0] * (0.75 + 0.25 * n.y.max(0.0)),
                    c[1] * (0.75 + 0.25 * n.y.max(0.0)),
                    c[2],
                    c[3],
                ]
            },
        );
    }
}

/// A border of marigolds from `a` to `b` on the ground.
fn border(m: &mut Mb, r: &mut Rand, a: Vec3, b: Vec3) {
    let n = (a.distance(b) / 0.85) as usize;
    for k in 0..=n {
        let p = a.lerp(b, k as f32 / n.max(1) as f32)
            + Vec3::new(r.range(-0.08, 0.08), 0.0, r.range(-0.08, 0.08));
        clump(m, r, p, 0.13);
    }
}

/// An arch of marigolds over the way: two posts wound with flowers and a
/// round top, the clusters thick along it.
fn arch(m: &mut Mb, r: &mut Rand, centre: Vec3, half: f32, post: f32) {
    let wood = rgba(lin(0.3, 0.2, 0.12), class::WOOD);
    let mut path: Vec<Vec3> = Vec::new();
    for s in [-1.0f32, 1.0] {
        let base = centre + Vec3::X * s * half;
        m.tube(base, base + Vec3::Y * post, 0.07, 0.06, 6, wood);
        for k in 0..((post / 0.3) as usize) {
            path.push(base + Vec3::Y * (k as f32 * 0.3 + 0.2));
        }
    }
    let n = (PI * half / 0.28) as usize;
    for k in 0..=n {
        let a = k as f32 / n as f32 * PI;
        path.push(centre + Vec3::new(a.cos() * half, post + a.sin() * half * 0.6, 0.0));
    }
    for p in path {
        let c = rgba(marigold(r), class::LEAF);
        let q = p + Vec3::new(
            r.range(-0.06, 0.06),
            r.range(-0.05, 0.05),
            r.range(-0.06, 0.06),
        );
        m.blob(
            q,
            Vec3::splat(r.range(0.14, 0.18)),
            Quat::IDENTITY,
            5,
            3,
            &move |_, _| c,
        );
    }
}

/// An ofrenda against a wall at `at`, facing `face` (on the ground):
/// three cloth-covered tiers, a marigold arch over it, candles (their
/// flames glow, the props' glass), marigolds, sugar skulls, round loaves
/// with their crossed bones of dough, framed pictures (soft sepia
/// shapes, no one real), and paper flags along each tier's front.
fn ofrenda(m: &mut Mb, r: &mut Rand, at: Vec3, face: Vec3, flames: &mut Vec<Vec3>) {
    let side = face.cross(Vec3::Y);
    let mut local: Vec<Vec3> = Vec::new();
    let mut part = Mb::new();
    let cloth = rgba(lin(0.92, 0.88, 0.8), class::CLOTH);
    let flags = [
        lin(0.9, 0.1, 0.5),
        lin(1.0, 0.5, 0.05),
        lin(0.1, 0.6, 0.65),
        lin(0.55, 0.2, 0.85),
        lin(0.95, 0.85, 0.15),
    ];
    // The tiers (local: x along the wall, z out from it).
    let tiers = [(1.8, 0.55, 0.5), (1.4, 0.4, 0.95), (1.0, 0.26, 1.35)];
    for (t, &(w, d, h)) in tiers.iter().enumerate() {
        let z0 = 0.05 + t as f32 * 0.0;
        part.cuboid(
            Vec3::new(-w * 0.5, 0.0, z0),
            Vec3::new(w * 0.5, h, z0 + d),
            Vec2::ZERO,
            cloth,
        );
        // Paper flags hanging off its front edge.
        let n = (w / 0.16) as usize;
        for k in 0..n {
            let x = -w * 0.5 + (k as f32 + 0.5) * w / n as f32;
            let c = rgba(flags[(k + t) % flags.len()], class::CLOTH);
            part.quad(
                [
                    Vec3::new(x - 0.07, h - 0.01, z0 + d + 0.005),
                    Vec3::new(x + 0.07, h - 0.01, z0 + d + 0.005),
                    Vec3::new(x + 0.07, h - 0.17, z0 + d + 0.005),
                    Vec3::new(x - 0.07, h - 0.17, z0 + d + 0.005),
                ],
                Vec3::Z,
                [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                Vec2::ZERO,
                c,
            );
        }
        // On its top: candles, marigolds, sugar skulls, bread, pictures.
        let top = h;
        let zf = z0 + d * 0.7;
        let count = 3 + 2 * (2 - t);
        for k in 0..count {
            let x = -w * 0.42 + k as f32 * (w * 0.84) / (count - 1).max(1) as f32;
            match (k + t) % 4 {
                0 => {
                    // A tall candle (its flame is world.rs's, lit by the
                    // players): the wick dark till then.
                    let hgt = r.range(0.16, 0.3);
                    part.tube(
                        Vec3::new(x, top, zf),
                        Vec3::new(x, top + hgt, zf),
                        0.034,
                        0.032,
                        8,
                        rgba(lin(0.95, 0.9, 0.78), class::PAINT),
                    );
                    part.tube(
                        Vec3::new(x, top + hgt, zf),
                        Vec3::new(x, top + hgt + 0.025, zf),
                        0.005,
                        0.004,
                        4,
                        rgba(lin(0.03, 0.03, 0.03), class::IRON),
                    );
                    local.push(Vec3::new(x, top + hgt + 0.06, zf));
                }
                1 => clump(&mut part, r, Vec3::new(x, top, zf - 0.05), 0.09),
                2 => {
                    // A sugar skull: white, coloured dots for its eyes.
                    let sk = rgba(lin(0.96, 0.94, 0.9), class::PAINT);
                    part.blob(
                        Vec3::new(x, top + 0.07, zf),
                        Vec3::new(0.065, 0.07, 0.06),
                        Quat::IDENTITY,
                        10,
                        6,
                        &move |_, _| sk,
                    );
                    for s in [-1.0f32, 1.0] {
                        let c = rgba(flags[(k + 1 + s as usize) % flags.len()], class::PAINT);
                        part.blob(
                            Vec3::new(x + s * 0.024, top + 0.08, zf + 0.054),
                            Vec3::splat(0.017),
                            Quat::IDENTITY,
                            6,
                            4,
                            &move |_, _| c,
                        );
                    }
                }
                _ => {
                    if t == 2 || k % 2 == 1 {
                        // A framed picture leaning back on the tier above.
                        let fr = rgba(lin(0.55, 0.38, 0.12), class::BRASS);
                        let (fw, fh) = (0.17, 0.23);
                        let tilt = Quat::from_rotation_x(-0.2);
                        let c = Vec3::new(x, top + fh * 0.5 + 0.01, zf - 0.08);
                        let mut f = Mb::new();
                        f.cuboid(
                            Vec3::new(-fw * 0.5, -fh * 0.5, -0.012),
                            Vec3::new(fw * 0.5, fh * 0.5, 0.0),
                            Vec2::ZERO,
                            fr,
                        );
                        let sepia = rgba(lin(0.55, 0.44, 0.3), class::PAINT);
                        f.quad(
                            [
                                Vec3::new(-fw * 0.38, -fh * 0.4, 0.002),
                                Vec3::new(fw * 0.38, -fh * 0.4, 0.002),
                                Vec3::new(fw * 0.38, fh * 0.4, 0.002),
                                Vec3::new(-fw * 0.38, fh * 0.4, 0.002),
                            ],
                            Vec3::Z,
                            [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                            Vec2::ZERO,
                            sepia,
                        );
                        let soft = rgba(lin(0.75, 0.66, 0.5), class::PAINT);
                        f.blob(
                            Vec3::new(0.0, fh * 0.06, 0.004),
                            Vec3::new(fw * 0.18, fh * 0.2, 0.002),
                            Quat::IDENTITY,
                            8,
                            4,
                            &move |_, _| soft,
                        );
                        for v in f.m.pos.iter_mut() {
                            *v = (c + tilt * Vec3::from(*v)).to_array();
                        }
                        for n in f.m.nrm.iter_mut() {
                            *n = (tilt * Vec3::from(*n)).to_array();
                        }
                        part.append(&f);
                    } else {
                        // Pan de muerto: a round loaf with dough bones.
                        let bread = rgba(lin(0.62, 0.36, 0.14), class::WOOD);
                        part.blob(
                            Vec3::new(x, top + 0.035, zf),
                            Vec3::new(0.075, 0.045, 0.075),
                            Quat::IDENTITY,
                            10,
                            6,
                            &move |_, _| bread,
                        );
                        for a in [0.0f32, PI / 2.0] {
                            let d = Vec3::new(a.cos(), 0.0, a.sin()) * 0.07;
                            part.tube(
                                Vec3::new(x, top + 0.07, zf) - d,
                                Vec3::new(x, top + 0.07, zf) + d,
                                0.009,
                                0.009,
                                5,
                                bread,
                            );
                        }
                    }
                }
            }
        }
    }
    // Glass candle jars on the ground in front (veladoras), their flames
    // lit with the rest.
    let jars = [
        lin(0.85, 0.08, 0.2),
        lin(0.95, 0.4, 0.6),
        lin(0.9, 0.5, 0.1),
        lin(0.55, 0.15, 0.6),
    ];
    for k in 0..7 {
        let x = -0.84 + k as f32 * 0.28;
        let z = 0.78 + if k % 2 == 0 { 0.0 } else { 0.14 };
        part.tube(
            Vec3::new(x, 0.0, z),
            Vec3::new(x, 0.15, z),
            0.05,
            0.05,
            8,
            rgba(jars[k % jars.len()], class::PAINT),
        );
        local.push(Vec3::new(x, 0.2, z));
    }
    // Its back (seen from the parade round the kiosk): a draped cloth in
    // deep rose behind the tiers, papel picado flags along its top and a
    // band of marigolds at its foot, never a bare white block.
    let drape = rgba(lin(0.62, 0.08, 0.3), class::CLOTH);
    part.cuboid(
        Vec3::new(-0.98, 0.0, -0.03),
        Vec3::new(0.98, 1.62, 0.04),
        Vec2::ZERO,
        drape,
    );
    for k in 0..12 {
        let x = -0.9 + (k as f32 + 0.5) * 1.8 / 12.0;
        let c = rgba(flags[k % flags.len()], class::CLOTH);
        part.quad(
            [
                Vec3::new(x - 0.065, 1.6, -0.035),
                Vec3::new(x + 0.065, 1.6, -0.035),
                Vec3::new(x + 0.065, 1.38, -0.035),
                Vec3::new(x - 0.065, 1.38, -0.035),
            ],
            -Vec3::Z,
            [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
            Vec2::ZERO,
            c,
        );
    }
    for k in 0..7 {
        clump(
            &mut part,
            r,
            Vec3::new(-0.84 + k as f32 * 0.28, 0.0, -0.12),
            0.1,
        );
    }
    // A marigold arch over it.
    let mut a = Mb::new();
    arch(&mut a, r, Vec3::new(0.0, 0.0, 0.25), 1.05, 1.5);
    part.append(&a);
    for p in local {
        flames.push(at + side * p.x + Vec3::Y * p.y + face * p.z);
    }
    // Turned to face out from its wall.
    for v in part.m.pos.iter_mut() {
        let p = Vec3::from(*v);
        *v = (at + side * p.x + Vec3::Y * p.y + face * p.z).to_array();
    }
    for n in part.m.nrm.iter_mut() {
        let p = Vec3::from(*n);
        *n = (side * p.x + Vec3::Y * p.y + face * p.z).to_array();
    }
    m.append(&part);
}

/// The colonial church's façade beyond the kiosk: painted plaster, two
/// bell towers with arched openings and tiled domes, a carved stone
/// doorway with its dark door, a round window, cornices, finials.
fn church(out: &mut Mb, at: Vec3, scale: f32) {
    let mut m = Mb::new();
    church_at(&mut m, Vec3::ZERO);
    for v in m.m.pos.iter_mut() {
        *v = (at + Vec3::from(*v) * scale).to_array();
    }
    out.append(&m);
}

fn church_at(m: &mut Mb, at: Vec3) {
    let wall = rgba(lin(0.86, 0.6, 0.42), class::STONE);
    let stone = rgba(lin(0.72, 0.66, 0.56), class::STONE);
    let dark = rgba(lin(0.04, 0.03, 0.03), class::IRON);
    let dome = rgba(lin(0.95, 0.7, 0.2), class::COPPER);
    let (hw, h) = (6.5, 13.0);
    // The body, its pediment, the cornice.
    m.cuboid(
        at + Vec3::new(-hw, 0.0, -8.0),
        at + Vec3::new(hw, h, 0.0),
        Vec2::ZERO,
        wall,
    );
    m.cuboid(
        at + Vec3::new(-hw - 0.3, h, -8.2),
        at + Vec3::new(hw + 0.3, h + 0.5, 0.3),
        Vec2::ZERO,
        stone,
    );
    let (pa, pb, pc) = (
        at + Vec3::new(-hw * 0.7, h + 0.5, 0.05),
        at + Vec3::new(hw * 0.7, h + 0.5, 0.05),
        at + Vec3::new(0.0, h + 4.0, 0.05),
    );
    let ia = m.v(pa, Vec3::Z, Vec2::ZERO, Vec2::ZERO, wall);
    let ib = m.v(pb, Vec3::Z, Vec2::ZERO, Vec2::ZERO, wall);
    let ic = m.v(pc, Vec3::Z, Vec2::ZERO, Vec2::ZERO, wall);
    m.tri_out(ia, ib, ic);
    // The doorway: carved stone round an arched dark door.
    m.cuboid(
        at + Vec3::new(-2.2, 0.0, 0.0),
        at + Vec3::new(2.2, 6.4, 0.35),
        Vec2::ZERO,
        stone,
    );
    for s in [-1.0f32, 1.0] {
        m.tube(
            at + Vec3::new(s * 1.8, 0.0, 0.5),
            at + Vec3::new(s * 1.8, 5.6, 0.5),
            0.22,
            0.2,
            10,
            stone,
        );
    }
    let door_w = 1.3;
    m.quad(
        [
            at + Vec3::new(-door_w, 0.0, 0.37),
            at + Vec3::new(door_w, 0.0, 0.37),
            at + Vec3::new(door_w, 3.6, 0.37),
            at + Vec3::new(-door_w, 3.6, 0.37),
        ],
        Vec3::Z,
        [Vec2::ZERO; 4],
        Vec2::ZERO,
        dark,
    );
    let n = 12;
    let c = at + Vec3::new(0.0, 3.6, 0.37);
    let mid = m.v(c, Vec3::Z, Vec2::ZERO, Vec2::ZERO, dark);
    let ring: Vec<u32> = (0..=n)
        .map(|k| {
            let a = k as f32 / n as f32 * PI;
            m.v(
                c + Vec3::new(a.cos() * door_w, a.sin() * door_w, 0.0),
                Vec3::Z,
                Vec2::ZERO,
                Vec2::ZERO,
                dark,
            )
        })
        .collect();
    for k in 0..n {
        m.tri_out(mid, ring[k], ring[k + 1]);
    }
    // The round window (lit warm inside: the props' glass).
    let glass = rgba(lin(1.0, 0.7, 0.35), class::GLASS);
    let wc = at + Vec3::new(0.0, 9.0, 0.02);
    let mid = m.v(wc, Vec3::Z, Vec2::splat(0.5), Vec2::ZERO, glass);
    let ring: Vec<u32> = (0..=16)
        .map(|k| {
            let a = k as f32 / 16.0 * TAU;
            m.v(
                wc + Vec3::new(a.cos() * 1.1, a.sin() * 1.1, 0.0),
                Vec3::Z,
                Vec2::new(0.5, 1.0),
                Vec2::ZERO,
                glass,
            )
        })
        .collect();
    for k in 0..16 {
        m.tri_out(mid, ring[k], ring[k + 1]);
    }
    m.lathe(wc, &[(1.1, -0.05), (1.4, 0.0), (1.4, 0.2)], 16, stone);
    // The bell towers, their arched openings, domes and finials.
    for s in [-1.0f32, 1.0] {
        let tc = at + Vec3::new(s * (hw + 1.6), 0.0, -1.6);
        m.cuboid(
            tc + Vec3::new(-1.8, 0.0, -1.8),
            tc + Vec3::new(1.8, h + 2.0, 1.8),
            Vec2::ZERO,
            wall,
        );
        m.cuboid(
            tc + Vec3::new(-2.0, h + 2.0, -2.0),
            tc + Vec3::new(2.0, h + 2.4, 2.0),
            Vec2::ZERO,
            stone,
        );
        m.cuboid(
            tc + Vec3::new(-1.6, h + 2.4, -1.6),
            tc + Vec3::new(1.6, h + 6.2, 1.6),
            Vec2::ZERO,
            wall,
        );
        for (dx, dz, n) in [
            (0.0, 1.62, Vec3::Z),
            (1.62, 0.0, Vec3::X),
            (-1.62, 0.0, -Vec3::X),
        ] {
            let o = tc + Vec3::new(dx, h + 3.0, dz);
            let along = n.cross(Vec3::Y);
            m.quad(
                [
                    o - along * 0.7,
                    o + along * 0.7,
                    o + along * 0.7 + Vec3::Y * 2.0,
                    o - along * 0.7 + Vec3::Y * 2.0,
                ],
                n,
                [Vec2::ZERO; 4],
                Vec2::ZERO,
                dark,
            );
            m.blob(
                o + Vec3::Y * 2.0 + n * 0.01,
                along.abs() * 0.7 + Vec3::Y * 0.55 + n.abs() * 0.03,
                Quat::IDENTITY,
                8,
                4,
                &move |_, _| dark,
            );
        }
        m.cuboid(
            tc + Vec3::new(-1.8, h + 6.2, -1.8),
            tc + Vec3::new(1.8, h + 6.5, 1.8),
            Vec2::ZERO,
            stone,
        );
        m.lathe(
            tc + Vec3::Y * (h + 6.5),
            &[(1.5, 0.0), (1.45, 0.6), (1.1, 1.4), (0.5, 2.0), (0.0, 2.15)],
            16,
            dome,
        );
        m.lathe(
            tc + Vec3::Y * (h + 8.6),
            &[(0.12, 0.0), (0.2, 0.3), (0.06, 0.7), (0.0, 0.8)],
            8,
            stone,
        );
    }
}

/// The portales: an arcade of rose stone along a frontage from `a` to `b`
/// (on the ground), `out` the way it faces (into the square): round
/// arches on slim columns, the entablature, a flat roof back to the wall
/// `depth` behind.
fn arcade(m: &mut Mb, a: Vec3, b: Vec3, out: Vec3, depth: f32) {
    let stone = rgba(lin(0.82, 0.6, 0.5), class::STONE);
    let pale = rgba(lin(0.9, 0.82, 0.72), class::STONE);
    let len = a.distance(b);
    let along = (b - a) / len;
    let bays = (len / 3.4).round().max(1.0) as usize;
    let step = len / bays as f32;
    let (spring, top) = (3.0, 4.6);
    let half = step * 0.5 - 0.22;
    for k in 0..=bays {
        let p = a + along * (k as f32 * step);
        m.lathe(
            p,
            &[
                (0.34, 0.0),
                (0.34, 0.3),
                (0.24, 0.36),
                (0.21, spring - 0.25),
                (0.3, spring - 0.12),
                (0.3, spring),
            ],
            8,
            pale,
        );
    }
    for k in 0..bays {
        let c = a + along * ((k as f32 + 0.5) * step);
        // The arch, and the wall's face filled round it up to the top.
        let n = 10;
        let arc: Vec<Vec3> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32 * PI;
                c - along * (t.cos() * half) + Vec3::Y * (spring + t.sin() * half)
            })
            .collect();
        for w in arc.windows(2) {
            m.tube(w[0], w[1], 0.12, 0.12, 4, pale);
        }
        let tl = c - along * (step * 0.5) + Vec3::Y * top;
        let tr = c + along * (step * 0.5) + Vec3::Y * top;
        let bl = c - along * (step * 0.5) + Vec3::Y * spring;
        let br = c + along * (step * 0.5) + Vec3::Y * spring;
        let i_tl = m.v(tl, out, Vec2::ZERO, Vec2::ZERO, stone);
        let i_tr = m.v(tr, out, Vec2::ZERO, Vec2::ZERO, stone);
        let i_bl = m.v(bl, out, Vec2::ZERO, Vec2::ZERO, stone);
        let i_br = m.v(br, out, Vec2::ZERO, Vec2::ZERO, stone);
        let ids: Vec<u32> = arc
            .iter()
            .map(|&p| m.v(p, out, Vec2::ZERO, Vec2::ZERO, stone))
            .collect();
        m.tri_out(i_bl, ids[0], i_tl);
        for i in 0..n {
            let corner = if i < n / 2 { i_tl } else { i_tr };
            m.tri_out(ids[i], ids[i + 1], corner);
        }
        m.tri_out(ids[n / 2], i_tr, i_tl);
        m.tri_out(ids[n], i_br, i_tr);
    }
    // The entablature and the roof back to the houses.
    let back = -out * depth;
    let lo = a.min(b + back) - Vec3::Y * 0.0;
    let hi = a.max(b + back);
    m.cuboid(
        Vec3::new(lo.x - 0.25, top, lo.z - 0.25),
        Vec3::new(hi.x + 0.25, top + 0.55, hi.z + 0.25),
        Vec2::ZERO,
        stone,
    );
    m.cuboid(
        Vec3::new(lo.x - 0.3, top + 0.55, lo.z - 0.3),
        Vec3::new(hi.x + 0.3, top + 0.7, hi.z + 0.3),
        Vec2::ZERO,
        pale,
    );
}

/// A laurel clipped square, its trunk whitewashed at the foot.
fn laurel(m: &mut Mb, r: &mut Rand, at: Vec3) {
    let bark = rgba(lin(0.3, 0.22, 0.15), class::WOOD);
    let lime = rgba(lin(0.92, 0.9, 0.84), class::PAINT);
    let leaf = rgba(lin(0.1, 0.26, 0.08), class::LEAF);
    m.tube(at, at + Vec3::Y * 1.1, 0.2, 0.17, 8, lime);
    m.tube(at + Vec3::Y * 1.1, at + Vec3::Y * 2.6, 0.17, 0.13, 8, bark);
    let c = at + Vec3::Y * 3.6;
    m.cuboid(
        c - Vec3::new(1.5, 1.05, 1.5),
        c + Vec3::new(1.5, 1.05, 1.5),
        Vec2::new(0.0, 0.4),
        leaf,
    );
    for _ in 0..6 {
        let p = c + Vec3::new(r.range(-1.2, 1.2), r.range(0.7, 1.05), r.range(-1.2, 1.2));
        m.blob(
            p,
            Vec3::new(0.55, 0.25, 0.55),
            Quat::IDENTITY,
            8,
            3,
            &move |_, _| leaf,
        );
    }
    // A round bench of painted iron round the foot.
    let iron = rgba(lin(0.12, 0.25, 0.2), class::IRON);
    m.lathe(
        at,
        &[(1.0, 0.42), (1.05, 0.46), (0.6, 0.46), (0.6, 0.42)],
        12,
        iron,
    );
}

/// Where the ofrendas stand at each spot: facing the players, a little
/// inwards, either side of the dancers.
pub fn ofrendas(spot: usize) -> [(Vec3, Vec3); 2] {
    let o = crate::town::spot(spot).origin;
    let (x, z) = match spot {
        0 => (8.6, -11.8),
        1 => (5.4, -12.5),
        _ => (8.5, -8.0),
    };
    std::array::from_fn(|k| {
        let s = if k == 0 { -1.0 } else { 1.0 };
        let at = o + Vec3::new(s * x, 0.0, z);
        let face = (Vec3::new(o.x, 0.0, o.z + 6.0) - at)
            .with_y(0.0)
            .normalize();
        (at, face)
    })
}

/// The mojiganga's height to its hat's crown (m), and where its arms hang
/// from (each shoulder, its +X side; the -X one mirrored).
pub const MOJIGANGA_H: f32 = 2.95;
pub const MOJIGANGA_SHOULDER: Vec3 = Vec3::new(0.36, 2.08, 0.0);

/// The Day of the Dead's Big Sleeper: a mojiganga, the giant papier-mâché
/// fiesta puppet carried by a dancer hidden inside its long skirt, dressed
/// as an elegant catrina - a painted calavera with flowers round its eyes,
/// a wide hat heaped with marigolds and a plume, a lace collar, a long
/// flounced gown in magenta, gold and turquoise bands, a marigold rebozo
/// over the shoulders. Its arms are separate (`mojiganga_arm`): they swing
/// loosely as it's carried. Facing +Z, its feet (the skirt's hem) at the
/// origin.
///
/// `catrin`: her partner instead, the catrín - the same painted calavera
/// with a curled moustache, a long black frock coat with gold buttons and
/// braid, a white shirt front and bow tie, a tall top hat with a band of
/// marigolds (a procession mixes its giants).
pub fn mojiganga(catrin: bool) -> Mesh3 {
    let mut m = Mb::new();
    let mut r = Rand::new(404);
    let magenta = lin(0.78, 0.1, 0.42);
    let gold = lin(0.95, 0.68, 0.12);
    let teal = lin(0.05, 0.55, 0.55);
    let cream = lin(0.95, 0.92, 0.84);
    if catrin {
        catrin_body(&mut m, &mut r);
        return m.m;
    }
    // The gown: a long bell of a skirt in flounces, each with a band of
    // colour at its hem, to a fitted bodice.
    let tiers: [(f32, f32, f32, Vec3); 4] = [
        (0.0, 0.78, 0.42, magenta),
        (0.42, 0.66, 0.84, teal),
        (0.84, 0.52, 1.24, magenta),
        (1.24, 0.38, 1.56, gold),
    ];
    for (y0, r0, y1, col) in tiers {
        m.lathe(
            Vec3::ZERO,
            &[(r0, y0), (r0 * 0.97, y0 + 0.06), (r0 * 0.86, y1)],
            20,
            rgba(col, class::CLOTH),
        );
        // The flounce's hem: a ruffle of little puffs.
        for k in 0..18 {
            let a = k as f32 / 18.0 * TAU;
            let p = Vec3::new(a.sin() * r0 * 0.99, y0 + 0.05, a.cos() * r0 * 0.99);
            m.blob(
                p,
                Vec3::new(0.08, 0.05, 0.05) * (r0 / 0.6),
                Quat::from_rotation_y(a),
                6,
                3,
                &move |_, n| rgba(cream * (0.75 + 0.25 * n.y.max(0.0)), class::CLOTH),
            );
        }
    }
    // The bodice and its gold trim, the shoulders.
    m.lathe(
        Vec3::ZERO,
        &[
            (0.3, 1.5),
            (0.27, 1.62),
            (0.3, 1.82),
            (0.36, 2.0),
            (0.34, 2.1),
            (0.16, 2.16),
        ],
        16,
        rgba(magenta * 0.85, class::CLOTH),
    );
    m.lathe(
        Vec3::ZERO,
        &[(0.31, 1.56), (0.31, 1.62)],
        16,
        rgba(gold, class::BRASS),
    );
    // The rebozo: a marigold shawl round the shoulders, its fringe hanging
    // down the back.
    m.lathe(
        Vec3::ZERO,
        &[(0.39, 1.96), (0.42, 2.03), (0.37, 2.12), (0.2, 2.17)],
        16,
        rgba(lin(0.98, 0.52, 0.06), class::CLOTH),
    );
    for k in 0..7 {
        let x = (k as f32 - 3.0) * 0.1;
        m.tube(
            Vec3::new(x, 1.98, -0.33),
            Vec3::new(x * 1.1, 1.62, -0.31),
            0.025,
            0.02,
            4,
            rgba(lin(0.98, 0.6, 0.12), class::CLOTH),
        );
    }
    // The lace collar, white.
    m.lathe(
        Vec3::ZERO,
        &[(0.2, 2.13), (0.27, 2.16), (0.12, 2.22)],
        14,
        rgba(cream, class::CLOTH),
    );
    let hc = Vec3::new(0.0, 2.48, 0.0);
    calavera(&mut m, hc, false);
    // The wide hat, tilted a touch, heaped with marigolds, a plume.
    let hat = hc + Vec3::new(0.0, 0.25, -0.02);
    let tilt = Quat::from_rotation_z(0.08);
    let felt = rgba(lin(0.12, 0.06, 0.16), class::CLOTH);
    let mut brim = Mb::new();
    brim.lathe(
        Vec3::ZERO,
        &[
            (0.72, 0.0),
            (0.7, 0.04),
            (0.3, 0.06),
            (0.26, 0.2),
            (0.0, 0.22),
        ],
        22,
        felt,
    );
    for p in brim.m.pos.iter_mut() {
        *p = (hat + tilt * Vec3::from(*p)).to_array();
    }
    for n in brim.m.nrm.iter_mut() {
        *n = (tilt * Vec3::from(*n)).to_array();
    }
    m.append(&brim);
    for k in 0..14 {
        let a = k as f32 / 14.0 * TAU + r.range(-0.1, 0.1);
        let rad = r.range(0.32, 0.5);
        let p = hat + tilt * Vec3::new(a.sin() * rad, 0.1 + r.range(0.0, 0.06), a.cos() * rad);
        let c = marigold(&mut r);
        m.blob(
            p,
            Vec3::splat(r.range(0.06, 0.085)),
            Quat::IDENTITY,
            7,
            4,
            &move |_, n| rgba(c * (0.7 + 0.3 * n.y.max(0.0)), class::LEAF),
        );
    }
    for k in 0..3 {
        let a = 2.3 + k as f32 * 0.25;
        let base = hat + tilt * Vec3::new(a.sin() * 0.22, 0.16, a.cos() * 0.22);
        m.tube(
            base,
            base + Vec3::new(-0.2 - 0.05 * k as f32, 0.12, -0.16),
            0.05,
            0.015,
            5,
            rgba(if k == 1 { cream } else { magenta }, class::CLOTH),
        );
    }
    m.m
}

/// The catrín's body, head and hat (`mojiganga`).
fn catrin_body(m: &mut Mb, r: &mut Rand) {
    let coat = lin(0.07, 0.06, 0.09);
    let gold = lin(0.95, 0.68, 0.12);
    let cream = lin(0.95, 0.92, 0.84);
    // The frock coat: long to the ground (the dancer inside), flaring a
    // little, a gold band at its hem; gold buttons down its front.
    m.lathe(
        Vec3::ZERO,
        &[
            (0.64, 0.0),
            (0.62, 0.05),
            (0.5, 0.9),
            (0.36, 1.5),
            (0.33, 1.62),
            (0.38, 2.0),
            (0.34, 2.1),
            (0.16, 2.16),
        ],
        18,
        rgba(coat, class::CLOTH),
    );
    m.lathe(
        Vec3::ZERO,
        &[(0.66, 0.06), (0.65, 0.14)],
        18,
        rgba(gold, class::BRASS),
    );
    for k in 0..6 {
        let y = 1.05 + k as f32 * 0.17;
        let rad = 0.5 - (y - 0.9) * (0.14 / 0.6);
        m.blob(
            Vec3::new(0.0, y, rad.min(0.42) + 0.01),
            Vec3::splat(0.03),
            Quat::IDENTITY,
            6,
            3,
            &move |_, _| rgba(gold, class::BRASS),
        );
    }
    // The shirt front, the collar, a black bow tie; a marigold in the
    // lapel.
    m.blob(
        Vec3::new(0.0, 1.9, 0.27),
        Vec3::new(0.13, 0.2, 0.07),
        Quat::IDENTITY,
        10,
        6,
        &move |_, _| rgba(cream, class::CLOTH),
    );
    m.lathe(
        Vec3::ZERO,
        &[(0.2, 2.13), (0.24, 2.16), (0.12, 2.22)],
        14,
        rgba(cream, class::CLOTH),
    );
    for s in [-1.0f32, 1.0] {
        m.blob(
            Vec3::new(s * 0.06, 2.1, 0.25),
            Vec3::new(0.06, 0.035, 0.025),
            Quat::IDENTITY,
            6,
            3,
            &|_, _| rgba(lin(0.03, 0.03, 0.04), class::CLOTH),
        );
    }
    let c = marigold(r);
    m.blob(
        Vec3::new(0.2, 1.95, 0.29),
        Vec3::splat(0.06),
        Quat::IDENTITY,
        7,
        4,
        &move |_, _| rgba(c, class::LEAF),
    );
    let hc = Vec3::new(0.0, 2.48, 0.0);
    calavera(m, hc, true);
    // The top hat: a brim, a tall crown, a band of marigolds.
    let hat = hc + Vec3::new(0.0, 0.22, -0.01);
    m.lathe(
        hat,
        &[
            (0.4, 0.0),
            (0.38, 0.03),
            (0.22, 0.04),
            (0.21, 0.36),
            (0.23, 0.4),
            (0.0, 0.41),
        ],
        18,
        rgba(coat, class::CLOTH),
    );
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU;
        let c = marigold(r);
        m.blob(
            hat + Vec3::new(a.sin() * 0.23, 0.09, a.cos() * 0.23),
            Vec3::splat(0.05),
            Quat::IDENTITY,
            6,
            3,
            &move |_, n| rgba(c * (0.7 + 0.3 * n.y.max(0.0)), class::LEAF),
        );
    }
}

/// The mojiganga's painted papier-mâché calavera round `hc`: white, a
/// little wider than tall, deep blue eye sockets ringed with petals, a
/// heart nose, a smile stitched across, a flower on the brow (and the
/// catrín's curled moustache).
fn calavera(m: &mut Mb, hc: Vec3, moustache: bool) {
    let magenta = lin(0.78, 0.1, 0.42);
    let gold = lin(0.95, 0.68, 0.12);
    let teal = lin(0.05, 0.55, 0.55);
    let bone = lin(0.97, 0.95, 0.9);
    if moustache {
        for s in [-1.0f32, 1.0] {
            m.tube(
                hc + Vec3::new(s * 0.02, -0.135, 0.285),
                hc + Vec3::new(s * 0.14, -0.11, 0.25),
                0.022,
                0.01,
                5,
                rgba(lin(0.06, 0.05, 0.08), class::PAINT),
            );
        }
    }
    m.blob(
        hc,
        Vec3::new(0.3, 0.32, 0.29),
        Quat::IDENTITY,
        14,
        10,
        &move |_, n| rgba(bone * (0.8 + 0.2 * n.y.max(0.0)), class::STONE),
    );
    m.blob(
        hc + Vec3::new(0.0, -0.16, 0.08),
        Vec3::new(0.2, 0.13, 0.2),
        Quat::IDENTITY,
        10,
        6,
        &move |_, _| rgba(bone, class::STONE),
    );
    // Its painted face: deep blue eye sockets ringed with petals, a heart
    // nose, a smile stitched across, a flower on the brow.
    for s in [-1.0f32, 1.0] {
        let eye = hc + Vec3::new(s * 0.11, 0.02, 0.255);
        m.blob(
            eye,
            Vec3::new(0.075, 0.08, 0.025),
            Quat::IDENTITY,
            8,
            4,
            &move |_, _| rgba(lin(0.08, 0.1, 0.35), class::PAINT),
        );
        for k in 0..8 {
            let a = k as f32 / 8.0 * TAU;
            let p = eye + Vec3::new(a.cos() * 0.1, a.sin() * 0.105, -0.006);
            let col = if k % 2 == 0 { magenta } else { teal };
            m.blob(
                p,
                Vec3::new(0.026, 0.026, 0.012),
                Quat::IDENTITY,
                5,
                3,
                &move |_, _| rgba(col, class::PAINT),
            );
        }
    }
    m.blob(
        hc + Vec3::new(0.0, -0.09, 0.275),
        Vec3::new(0.035, 0.03, 0.015),
        Quat::IDENTITY,
        6,
        3,
        &move |_, _| rgba(lin(0.12, 0.08, 0.2), class::PAINT),
    );
    for k in 0..9 {
        let x = (k as f32 - 4.0) * 0.032;
        let y = -0.2 + 0.012 * (x * 9.0).powi(2) * 0.1;
        m.blob(
            hc + Vec3::new(x, y, 0.255 - x.abs() * 0.2),
            Vec3::new(0.013, 0.022, 0.01),
            Quat::IDENTITY,
            4,
            3,
            &move |_, _| rgba(lin(0.1, 0.08, 0.15), class::PAINT),
        );
    }
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        m.blob(
            hc + Vec3::new(a.cos() * 0.04, 0.2 + a.sin() * 0.04, 0.25),
            Vec3::new(0.03, 0.03, 0.012),
            Quat::IDENTITY,
            5,
            3,
            &move |_, _| rgba(gold, class::PAINT),
        );
    }
}

/// One of the mojiganga's arms, hanging from its shoulder (the origin)
/// down -Y: a long sleeve of cloth with a lace cuff and a white glove.
pub fn mojiganga_arm(catrin: bool) -> Mesh3 {
    let sleeve = if catrin {
        lin(0.08, 0.07, 0.1)
    } else {
        lin(0.78, 0.1, 0.42) * 0.85
    };
    giant_arm(sleeve, lin(0.95, 0.92, 0.84), lin(0.97, 0.96, 0.92))
}

/// A giant puppet's arm: a long sleeve, a cuff, a hand.
pub fn giant_arm(sleeve: Vec3, cuff: Vec3, hand: Vec3) -> Mesh3 {
    let mut m = Mb::new();
    m.tube(
        Vec3::ZERO,
        Vec3::new(0.05, -0.62, 0.02),
        0.12,
        0.09,
        8,
        rgba(sleeve, class::CLOTH),
    );
    m.tube(
        Vec3::new(0.05, -0.62, 0.02),
        Vec3::new(0.06, -1.05, 0.08),
        0.09,
        0.07,
        8,
        rgba(sleeve, class::CLOTH),
    );
    m.lathe(
        Vec3::new(0.06, -1.07, 0.08),
        &[(0.11, 0.0), (0.08, 0.06)],
        10,
        rgba(cuff, class::BRASS),
    );
    m.blob(
        Vec3::new(0.06, -1.17, 0.09),
        Vec3::new(0.07, 0.1, 0.05),
        Quat::IDENTITY,
        8,
        5,
        &move |_, n| rgba(hand * (0.8 + 0.2 * n.y.max(0.0)), class::CLOTH),
    );
    m.m
}

/// The tomb's Big Sleeper: a giant pharaoh puppet in the mojiganga's spirit
/// (carried by a dancer inside its long robe): a smiling painted face of
/// gold, kohl-lined eyes, a striped blue and gold headcloth, a broad
/// jewelled collar, a long white linen robe with a gold sash. Facing +Z,
/// its hem at the origin, as tall as the mojiganga.
pub fn giant_pharaoh() -> Mesh3 {
    let mut m = Mb::new();
    let linen = lin(0.93, 0.9, 0.82);
    let gold = lin(0.95, 0.7, 0.2);
    let blue = lin(0.08, 0.18, 0.55);
    let teal = lin(0.1, 0.6, 0.62);
    // The robe, in long pleats, a gold sash; the bodice.
    m.lathe(
        Vec3::ZERO,
        &[
            (0.66, 0.0),
            (0.64, 0.05),
            (0.5, 0.8),
            (0.36, 1.5),
            (0.31, 1.6),
            (0.36, 1.98),
            (0.33, 2.1),
            (0.16, 2.16),
        ],
        22,
        rgba(linen, class::CLOTH),
    );
    for k in 0..16 {
        let a = k as f32 / 16.0 * TAU;
        let (x, z) = (a.sin(), a.cos());
        m.tube(
            Vec3::new(x * 0.66, 0.02, z * 0.66),
            Vec3::new(x * 0.37, 1.48, z * 0.37),
            0.02,
            0.012,
            4,
            rgba(linen * 0.85, class::CLOTH),
        );
    }
    m.lathe(
        Vec3::ZERO,
        &[(0.33, 1.5), (0.33, 1.64)],
        18,
        rgba(gold, class::BRASS),
    );
    m.tube(
        Vec3::new(0.0, 1.52, 0.33),
        Vec3::new(0.0, 0.9, 0.48),
        0.06,
        0.05,
        6,
        rgba(gold, class::BRASS),
    );
    // The broad collar: rings of gold, turquoise and blue beads.
    for (k, col) in [gold, teal, blue, gold].into_iter().enumerate() {
        let rr = 0.25 + k as f32 * 0.045;
        m.lathe(
            Vec3::ZERO,
            &[
                (rr + 0.05, 2.14 - k as f32 * 0.05),
                (rr, 2.17 - k as f32 * 0.05),
            ],
            18,
            rgba(col, class::BRASS),
        );
    }
    // The face: a golden mask, round and smiling, kohl-lined eyes.
    let hc = Vec3::new(0.0, 2.48, 0.0);
    m.blob(
        hc,
        Vec3::new(0.27, 0.31, 0.27),
        Quat::IDENTITY,
        14,
        10,
        &move |_, n| rgba(gold * (0.75 + 0.25 * n.y.max(0.0)), class::BRASS),
    );
    for s in [-1.0f32, 1.0] {
        let eye = hc + Vec3::new(s * 0.1, 0.03, 0.245);
        m.blob(
            eye,
            Vec3::new(0.06, 0.035, 0.02),
            Quat::IDENTITY,
            8,
            4,
            &|_, _| rgba(lin(0.97, 0.95, 0.9), class::PAINT),
        );
        m.blob(
            eye + Vec3::new(0.0, 0.0, 0.012),
            Vec3::new(0.025, 0.028, 0.012),
            Quat::IDENTITY,
            6,
            3,
            &|_, _| rgba(lin(0.05, 0.04, 0.08), class::PAINT),
        );
        m.tube(
            eye + Vec3::new(-0.06 * s, 0.03, 0.012),
            eye + Vec3::new(0.09 * s, 0.035, -0.01),
            0.008,
            0.006,
            4,
            rgba(lin(0.05, 0.04, 0.08), class::PAINT),
        );
        m.blob(
            hc + Vec3::new(s * 0.14, -0.08, 0.2),
            Vec3::new(0.045, 0.03, 0.015),
            Quat::IDENTITY,
            6,
            3,
            &|_, _| rgba(lin(0.95, 0.5, 0.4), class::PAINT),
        );
    }
    for k in 0..7 {
        let x = (k as f32 - 3.0) * 0.03;
        m.blob(
            hc + Vec3::new(x, -0.15 - 0.012 * (3.0 - (k as f32 - 3.0).abs()), 0.245),
            Vec3::new(0.016, 0.01, 0.01),
            Quat::IDENTITY,
            4,
            3,
            &|_, _| rgba(lin(0.55, 0.15, 0.15), class::PAINT),
        );
    }
    // The nemes: the striped headcloth over the crown and the back of the
    // head, its two lappets falling forward beside the face to the chest,
    // a gold band across the brow with the cobra at its middle. (Never
    // over the face: `a_giants_face_is_never_covered`.)
    let stripe = move |p: Vec3, _n: Vec3| {
        rgba(
            if ((p.y * 16.0).floor() as i32).rem_euclid(2) == 0 {
                blue
            } else {
                gold
            },
            class::CLOTH,
        )
    };
    m.blob(
        hc + Vec3::new(0.0, 0.1, -0.08),
        Vec3::new(0.33, 0.27, 0.3),
        Quat::IDENTITY,
        14,
        8,
        &stripe,
    );
    m.blob(
        hc + Vec3::new(0.0, -0.14, -0.2),
        Vec3::new(0.3, 0.32, 0.1),
        Quat::IDENTITY,
        12,
        6,
        &stripe,
    );
    for s in [-1.0f32, 1.0] {
        m.blob(
            hc + Vec3::new(s * 0.27, -0.22, 0.05),
            Vec3::new(0.075, 0.28, 0.05),
            Quat::from_rotation_z(s * 0.06),
            8,
            6,
            &stripe,
        );
    }
    m.blob(
        hc + Vec3::new(0.0, 0.14, 0.15),
        Vec3::new(0.27, 0.035, 0.1),
        Quat::IDENTITY,
        12,
        4,
        &move |_, _| rgba(gold, class::BRASS),
    );
    m.blob(
        hc + Vec3::new(0.0, 0.2, 0.24),
        Vec3::new(0.025, 0.05, 0.02),
        Quat::IDENTITY,
        6,
        4,
        &move |_, _| rgba(gold, class::BRASS),
    );
    m.m
}

/// A golden scarab amulet with turquoise wings (the tomb's gift: drawn at
/// the bunch's size).
pub fn scarab() -> Mesh3 {
    let mut m = Mb::new();
    let gold = lin(0.95, 0.7, 0.2);
    let teal = lin(0.1, 0.6, 0.62);
    m.blob(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.04, 0.025, 0.055),
        Quat::IDENTITY,
        10,
        6,
        &move |_, n| rgba(gold * (0.7 + 0.3 * n.y.max(0.0)), class::BRASS),
    );
    m.blob(
        Vec3::new(0.0, 0.005, 0.06),
        Vec3::new(0.025, 0.018, 0.02),
        Quat::IDENTITY,
        8,
        5,
        &move |_, _| rgba(gold, class::BRASS),
    );
    for s in [-1.0f32, 1.0] {
        m.blob(
            Vec3::new(s * 0.06, 0.005, -0.005),
            Vec3::new(0.05, 0.008, 0.04),
            Quat::from_rotation_y(s * 0.3),
            8,
            4,
            &move |_, _| rgba(teal, class::PAINT),
        );
    }
    m.m
}

/// A white moonflower on a short stem (the garden's gift: drawn at the
/// bunch's size).
pub fn moonflower() -> Mesh3 {
    let mut m = Mb::new();
    let leaf = rgba(lin(0.15, 0.4, 0.15), class::LEAF);
    m.tube(
        Vec3::new(0.0, -0.1, 0.0),
        Vec3::new(0.0, 0.02, 0.0),
        0.007,
        0.006,
        6,
        leaf,
    );
    m.blob(
        Vec3::new(0.02, -0.05, 0.0),
        Vec3::new(0.025, 0.006, 0.014),
        Quat::from_rotation_z(-0.4),
        6,
        3,
        &move |_, _| leaf,
    );
    let white = lin(0.97, 0.97, 1.0);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        m.blob(
            Vec3::new(a.cos() * 0.035, 0.03, a.sin() * 0.035),
            Vec3::new(0.03, 0.008, 0.02),
            Quat::from_rotation_y(-a),
            6,
            3,
            &move |_, n| rgba(white * (0.8 + 0.2 * n.y.max(0.0)), class::CLOTH),
        );
    }
    m.blob(
        Vec3::new(0.0, 0.035, 0.0),
        Vec3::splat(0.014),
        Quat::IDENTITY,
        6,
        3,
        &|_, _| rgba(lin(1.0, 0.85, 0.3), class::PAINT),
    );
    m.m
}

/// The garden's Big Sleeper: a giant friendly ghost puppet in the
/// mojiganga's spirit (a dancer inside its long sheet): a round smiling
/// face with big dark eyes and rosy cheeks, a sheet falling in soft folds
/// to the ground, a little lantern-flower crown. Facing +Z, its hem at the
/// origin, as tall as the mojiganga.
pub fn giant_ghost() -> Mesh3 {
    let mut m = Mb::new();
    let sheet = lin(0.96, 0.95, 0.92);
    // The sheet: a bell to the ground, soft folds round its hem.
    m.lathe(
        Vec3::ZERO,
        &[
            (0.72, 0.0),
            (0.7, 0.05),
            (0.56, 0.8),
            (0.44, 1.5),
            (0.42, 1.95),
            (0.36, 2.15),
        ],
        22,
        rgba(sheet, class::CLOTH),
    );
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        m.blob(
            Vec3::new(a.sin() * 0.68, 0.08, a.cos() * 0.68),
            Vec3::new(0.12, 0.1, 0.07),
            Quat::from_rotation_y(a),
            6,
            3,
            &move |_, n| rgba(sheet * (0.8 + 0.2 * n.y.max(0.0)), class::CLOTH),
        );
    }
    // The round head, the face.
    let hc = Vec3::new(0.0, 2.45, 0.0);
    m.blob(
        hc,
        Vec3::new(0.42, 0.42, 0.4),
        Quat::IDENTITY,
        16,
        10,
        &move |_, n| rgba(sheet * (0.82 + 0.18 * n.y.max(0.0)), class::CLOTH),
    );
    for s in [-1.0f32, 1.0] {
        m.blob(
            hc + Vec3::new(s * 0.13, 0.06, 0.36),
            Vec3::new(0.065, 0.085, 0.03),
            Quat::IDENTITY,
            8,
            5,
            &|_, _| rgba(lin(0.08, 0.08, 0.14), class::PAINT),
        );
        m.blob(
            hc + Vec3::new(s * 0.115, 0.1, 0.39),
            Vec3::new(0.02, 0.02, 0.01),
            Quat::IDENTITY,
            5,
            3,
            &|_, _| rgba(lin(1.0, 1.0, 1.0), class::PAINT),
        );
        m.blob(
            hc + Vec3::new(s * 0.22, -0.06, 0.32),
            Vec3::new(0.06, 0.035, 0.02),
            Quat::IDENTITY,
            6,
            3,
            &|_, _| rgba(lin(1.0, 0.6, 0.65), class::PAINT),
        );
    }
    for k in 0..7 {
        let x = (k as f32 - 3.0) * 0.035;
        m.blob(
            hc + Vec3::new(x, -0.12 - 0.015 * (3.0 - (k as f32 - 3.0).abs()), 0.37),
            Vec3::new(0.02, 0.012, 0.01),
            Quat::IDENTITY,
            4,
            3,
            &|_, _| rgba(lin(0.12, 0.08, 0.14), class::PAINT),
        );
    }
    // A crown of little glowing flowers.
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU;
        let c = if k % 2 == 0 {
            lin(1.0, 0.85, 0.45)
        } else {
            lin(0.85, 0.8, 1.0)
        };
        m.blob(
            hc + Vec3::new(a.sin() * 0.3, 0.33, a.cos() * 0.3),
            Vec3::splat(0.055),
            Quat::IDENTITY,
            6,
            4,
            &move |_, _| rgba(c, class::PAINT),
        );
    }
    m.m
}

/// A cupcake with pink icing and a cherry (the block party's gift, from
/// the bakery: drawn at the bunch's size).
pub fn cupcake() -> Mesh3 {
    let mut m = Mb::new();
    m.lathe(
        Vec3::new(0.0, -0.05, 0.0),
        &[(0.03, 0.0), (0.045, 0.05), (0.0, 0.05)],
        12,
        rgba(lin(0.95, 0.75, 0.3), class::PAINT),
    );
    m.blob(
        Vec3::new(0.0, 0.015, 0.0),
        Vec3::new(0.05, 0.035, 0.05),
        Quat::IDENTITY,
        10,
        6,
        &|_, n| {
            rgba(
                lin(1.0, 0.6, 0.8) * (0.8 + 0.2 * n.y.max(0.0)),
                class::CLOTH,
            )
        },
    );
    m.blob(
        Vec3::new(0.0, 0.055, 0.0),
        Vec3::splat(0.015),
        Quat::IDENTITY,
        6,
        4,
        &|_, _| rgba(lin(0.85, 0.05, 0.1), class::PAINT),
    );
    m.m
}

/// The block party's Big Sleeper: a giant tuba player puppet in the
/// mojiganga's spirit (a dancer inside its long coat): the party zombie's
/// round green head with sleepy, smiling eyes and a striped party hat, a
/// red bandsman's coat with gold frogging down to the ground, a big brass
/// tuba hugged to its chest. Facing +Z, its hem at the origin, as tall as
/// the mojiganga.
pub fn giant_tuba_player() -> Mesh3 {
    let mut m = Mb::new();
    let red = lin(0.75, 0.2, 0.25);
    let gold = lin(0.95, 0.8, 0.3);
    let green = lin(0.55, 0.78, 0.45);
    m.lathe(
        Vec3::ZERO,
        &[
            (0.66, 0.0),
            (0.64, 0.05),
            (0.5, 0.9),
            (0.38, 1.55),
            (0.4, 1.95),
            (0.36, 2.08),
            (0.16, 2.14),
        ],
        20,
        rgba(red, class::CLOTH),
    );
    m.lathe(
        Vec3::ZERO,
        &[(0.67, 0.05), (0.66, 0.13)],
        20,
        rgba(gold, class::BRASS),
    );
    for k in 0..5 {
        let y = 1.2 + k as f32 * 0.17;
        m.tube(
            Vec3::new(-0.16, y, 0.37),
            Vec3::new(0.16, y, 0.37),
            0.018,
            0.018,
            4,
            rgba(gold, class::BRASS),
        );
    }
    // The head: round and green, sleepy smiling eyes, rosy cheeks.
    let hc = Vec3::new(0.0, 2.45, 0.0);
    m.blob(
        hc,
        Vec3::new(0.36, 0.34, 0.33),
        Quat::IDENTITY,
        14,
        10,
        &move |_, n| rgba(green * (0.78 + 0.22 * n.y.max(0.0)), class::CLOTH),
    );
    for s in [-1.0f32, 1.0] {
        m.tube(
            hc + Vec3::new(s * 0.05, 0.05, 0.31),
            hc + Vec3::new(s * 0.17, 0.06, 0.28),
            0.018,
            0.018,
            4,
            rgba(lin(0.1, 0.12, 0.1), class::PAINT),
        );
        m.blob(
            hc + Vec3::new(s * 0.2, -0.06, 0.26),
            Vec3::new(0.05, 0.03, 0.02),
            Quat::IDENTITY,
            6,
            3,
            &|_, _| rgba(lin(1.0, 0.55, 0.55), class::PAINT),
        );
    }
    for k in 0..7 {
        let x = (k as f32 - 3.0) * 0.032;
        m.blob(
            hc + Vec3::new(x, -0.12 - 0.014 * (3.0 - (k as f32 - 3.0).abs()), 0.3),
            Vec3::new(0.018, 0.011, 0.01),
            Quat::IDENTITY,
            4,
            3,
            &|_, _| rgba(lin(0.2, 0.08, 0.1), class::PAINT),
        );
    }
    // The striped party hat, a pompom, a little tilted.
    let tip = hc + Vec3::new(0.06, 0.3, -0.02);
    let mut hat = Mb::new();
    for k in 0..4 {
        let (y0, y1) = (k as f32 * 0.07, (k + 1) as f32 * 0.07);
        let col = if k % 2 == 0 {
            lin(0.2, 0.55, 0.95)
        } else {
            lin(1.0, 0.85, 0.3)
        };
        hat.lathe(
            Vec3::ZERO,
            &[(0.17 * (1.0 - y0 / 0.3), y0), (0.17 * (1.0 - y1 / 0.3), y1)],
            12,
            rgba(col, class::CLOTH),
        );
    }
    hat.blob(
        Vec3::new(0.0, 0.3, 0.0),
        Vec3::splat(0.04),
        Quat::IDENTITY,
        6,
        4,
        &|_, _| rgba(lin(1.0, 0.4, 0.6), class::CLOTH),
    );
    let tilt = Quat::from_rotation_z(-0.15);
    for p in hat.m.pos.iter_mut() {
        *p = (tip - Vec3::Y * 0.02 + tilt * Vec3::from(*p)).to_array();
    }
    m.append(&hat);
    // The tuba, hugged to the chest.
    let mut t = Mb {
        m: crate::art::tuba(),
    };
    let place = Quat::from_rotation_y(0.0);
    for p in t.m.pos.iter_mut() {
        // (Low on the belly and to its left, its bell beside the face,
        // never over it: `a_giants_face_is_never_covered`.)
        *p = (Vec3::new(0.3, 1.05, 0.42) + place * Vec3::from(*p) * 1.6).to_array();
    }
    for c in t.m.col.iter_mut() {
        *c = rgba(gold, class::BRASS);
    }
    m.append(&t);
    m.m
}

/// A long-stemmed red rose with a ribbon (the Monster Ball's gift: drawn
/// at the bunch's size).
pub fn rose() -> Mesh3 {
    let mut m = Mb::new();
    let stem = rgba(lin(0.12, 0.32, 0.08), class::LEAF);
    m.tube(
        Vec3::new(0.0, -0.11, 0.0),
        Vec3::new(0.0, 0.02, 0.0),
        0.007,
        0.006,
        6,
        stem,
    );
    m.blob(
        Vec3::new(0.022, -0.04, 0.0),
        Vec3::new(0.022, 0.008, 0.012),
        Quat::from_rotation_z(-0.5),
        6,
        3,
        &move |_, _| stem,
    );
    let ribbon = rgba(lin(0.95, 0.85, 0.4), class::CLOTH);
    m.blob(
        Vec3::new(0.0, -0.06, 0.0),
        Vec3::new(0.014, 0.01, 0.014),
        Quat::IDENTITY,
        6,
        3,
        &move |_, _| ribbon,
    );
    // The bloom: a cup of petals round a tight heart.
    let red = lin(0.78, 0.04, 0.1);
    m.blob(
        Vec3::new(0.0, 0.045, 0.0),
        Vec3::new(0.026, 0.03, 0.026),
        Quat::IDENTITY,
        8,
        5,
        &move |_, n| rgba(red * (0.55 + 0.45 * n.y.max(0.0)), class::CLOTH),
    );
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        let p = Vec3::new(a.cos() * 0.022, 0.04, a.sin() * 0.022);
        m.blob(
            p,
            Vec3::new(0.018, 0.024, 0.012),
            Quat::from_rotation_y(-a),
            6,
            4,
            &move |_, n| rgba(red * (0.7 + 0.3 * n.y.max(0.0)), class::CLOTH),
        );
    }
    m.m
}

/// A bunch of marigolds wrapped in paper (a gift sleeper tosses it to its
/// player to catch: world.rs, drawn about twice this size).
pub fn bunch() -> Mesh3 {
    let mut m = Mb::new();
    let mut r = Rand::new(77);
    let paper = rgba(lin(0.85, 0.2, 0.55), class::CLOTH);
    m.tube(
        Vec3::new(0.0, -0.09, 0.0),
        Vec3::ZERO,
        0.012,
        0.05,
        7,
        paper,
    );
    let leaf = rgba(lin(0.12, 0.3, 0.08), class::LEAF);
    m.blob(
        Vec3::new(0.0, 0.02, 0.0),
        Vec3::new(0.055, 0.035, 0.055),
        Quat::IDENTITY,
        6,
        3,
        &move |_, _| leaf,
    );
    for k in 0..7 {
        let a = k as f32 / 7.0 * TAU;
        let (rad, y) = if k == 0 { (0.0, 0.07) } else { (0.042, 0.045) };
        let c = rgba(marigold(&mut r), class::LEAF);
        let p = Vec3::new(a.cos() * rad, y, a.sin() * rad);
        m.blob(p, Vec3::splat(0.03), Quat::IDENTITY, 6, 3, &move |_, n| {
            [
                c[0] * (0.75 + 0.25 * n.y.max(0.0)),
                c[1] * (0.75 + 0.25 * n.y.max(0.0)),
                c[2],
                c[3],
            ]
        });
    }
    m.m
}

/// All of it, for the props shader, with each spot's candle flames (in
/// the order they light: the two ofrendas' in turn).
/// (And apart, the pieces the parade's camera passes close to, so it can
/// hide them: the arch into the park, the park's ofrendas.)
pub fn fiesta() -> (Mesh3, [Vec<Vec3>; 3], Vec<Mesh3>) {
    let mut near: Vec<Mesh3> = Vec::new();
    let mut m = Mb::new();
    let mut r = Rand::new(31);
    // Borders: round the square, along the street, along the park's path.
    for s in [-1.0f32, 1.0] {
        border(
            &mut m,
            &mut r,
            Vec3::new(s * (SQUARE_HALF - 0.7), 0.0, SQUARE_NEAR - 2.0),
            Vec3::new(s * (SQUARE_HALF - 0.7), 0.0, SQUARE_FAR + 1.0),
        );
        border(
            &mut m,
            &mut r,
            Vec3::new(s * (STREET_HALF - 0.45), 0.0, SQUARE_FAR - 1.0),
            Vec3::new(s * (STREET_HALF - 0.45), 0.0, PARK_NEAR + 1.0),
        );
        border(
            &mut m,
            &mut r,
            Vec3::new(s * 2.2, 0.0, PARK_NEAR - 1.0),
            Vec3::new(s * 2.2, 0.0, PARK_NEAR - 20.0),
        );
    }
    // Arches: into the street, out of it, into the park.
    arch(
        &mut m,
        &mut r,
        Vec3::new(0.0, 0.0, SQUARE_FAR - 1.5),
        STREET_HALF - 0.9,
        3.2,
    );
    arch(
        &mut m,
        &mut r,
        Vec3::new(0.0, 0.0, PARK_NEAR + 2.0),
        STREET_HALF - 0.9,
        3.2,
    );
    let mut a = Mb::new();
    arch(
        &mut a,
        &mut r,
        Vec3::new(0.0, 0.0, PARK_NEAR - 8.0),
        2.6,
        2.6,
    );
    near.push(a.m);
    // Two ofrendas at each spot, facing the players (never where they
    // stand or the skeletons come), their candles in lighting order.
    let candles: [Vec<Vec3>; 3] = std::array::from_fn(|spot| {
        let mut each = [Vec::new(), Vec::new()];
        for (k, (at, face)) in ofrendas(spot).into_iter().enumerate() {
            if spot == 2 {
                let mut o = Mb::new();
                ofrenda(&mut o, &mut r, at, face, &mut each[k]);
                near.push(o.m);
            } else {
                ofrenda(&mut m, &mut r, at, face, &mut each[k]);
            }
        }
        let n = each[0].len().max(each[1].len());
        (0..n)
            .flat_map(|i| [each[0].get(i).copied(), each[1].get(i).copied()])
            .flatten()
            .collect()
    });
    // The portales round the square: both long sides and the far side
    // either side of the street.
    for s in [-1.0f32, 1.0] {
        let x = s * (SQUARE_HALF - 3.4);
        arcade(
            &mut m,
            Vec3::new(x, 0.0, SQUARE_NEAR + 7.0),
            Vec3::new(x, 0.0, SQUARE_FAR + 1.4),
            Vec3::new(-s, 0.0, 0.0),
            3.4,
        );
        arcade(
            &mut m,
            Vec3::new(s * (STREET_HALF + 0.2), 0.0, SQUARE_FAR + 1.4),
            Vec3::new(x, 0.0, SQUARE_FAR + 1.4),
            Vec3::Z,
            1.4,
        );
    }
    // Laurels clipped square in the plaza.
    for p in [
        Vec3::new(-11.8, 0.0, -4.5),
        Vec3::new(11.8, 0.0, -6.0),
        Vec3::new(-11.8, 0.0, 4.0),
        Vec3::new(11.8, 0.0, 3.0),
    ] {
        laurel(&mut m, &mut r, p);
    }
    // The church beyond the park, big enough to rise over the street's
    // roofs from the plaza.
    church(&mut m, Vec3::new(0.0, 0.0, -116.5), 1.3);
    (m.m, candles, near)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fiesta_dressing_builds_within_budget() {
        let (m, candles, near) = fiesta();
        assert_eq!(near.len(), 3);
        let tris = m.idx.len() / 3;
        assert!(tris > 1000 && tris < 70_000, "{tris}");
        assert!(m.pos.iter().all(|p| p.iter().all(|c| c.is_finite())));
        // Each spot's ofrendas have their candles, near the ground.
        for (spot, c) in candles.iter().enumerate() {
            assert!(c.len() >= 16, "{spot}: {}", c.len());
            let o = crate::town::spot(spot).origin;
            assert!(
                c.iter()
                    .all(|p| p.y > 0.1 && p.y < 2.0 && p.distance(o) < 20.0),
                "{spot}"
            );
        }
    }

    /// M2b: the mojiganga stands as tall as the Big Sleeper the cameras
    /// are fitted to (wake.rs: FIGURE_H x BIG_SIZE, within a little), on
    /// its hem, its arms reaching about halfway down; a modest mesh.
    /// M2d: every giant's painted face is seen from the front: nothing (a
    /// headdress, a hat) stands in front of it at eye height.
    #[test]
    fn a_giants_face_is_never_covered() {
        // (Each with its face's own front: the round heads stand further out.)
        for (name, g, face) in [
            ("catrina", mojiganga(false), 0.33),
            ("catrín", mojiganga(true), 0.33),
            ("pharaoh", giant_pharaoh(), 0.33),
            ("ghost", giant_ghost(), 0.43),
            ("tuba player", giant_tuba_player(), 0.36),
        ] {
            // Nothing in front of the eyes and nose: the face's middle,
            // from the brow to the chin, across the eyes.
            let front = g
                .pos
                .iter()
                .filter(|p| p[0].abs() < 0.2 && p[1] > 2.3 && p[1] < 2.6)
                .map(|p| p[2])
                .fold(f32::MIN, f32::max);
            assert!(front > 0.24 && front < face, "{name}: {front}");
        }
    }

    #[test]
    fn the_mojiganga_is_the_big_sleepers_size() {
        let m = mojiganga(false);
        let top = m.pos.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        let low = m.pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let big = crate::wake::FIGURE_H * crate::wake::BIG_SIZE;
        assert!(
            (top - big).abs() < 0.25 && (top - MOJIGANGA_H).abs() < 0.25,
            "{top} {big}"
        );
        assert!(low.abs() < 0.02, "{low}");
        assert!(m.idx.len() / 3 < 20_000, "{}", m.idx.len() / 3);
        for g in [
            mojiganga(true),
            giant_pharaoh(),
            giant_ghost(),
            giant_tuba_player(),
        ] {
            let top = g.pos.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            assert!((top - big).abs() < 0.25, "{top}");
        }
        let arm = mojiganga_arm(false);
        let reach = arm.pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(
            MOJIGANGA_SHOULDER.y + reach > 0.7 && MOJIGANGA_SHOULDER.y + reach < 1.1,
            "{reach}"
        );
        assert!(
            m.pos
                .iter()
                .chain(arm.pos.iter())
                .all(|p| p.iter().all(|c| c.is_finite()))
        );
    }

    #[test]
    fn the_ofrendas_stand_clear_of_the_players_and_the_procession() {
        for spot in 0..3 {
            let o = crate::town::spot(spot).origin;
            for (at, face) in ofrendas(spot) {
                // Facing the players, beside the dancers.
                assert!(face.z > 0.4, "{face:?}");
                assert!((at.x - o.x).abs() > 4.5, "{at:?}");
            }
        }
        // The procession goes round the kiosk inside the ofrendas.
        for (at, _) in ofrendas(2) {
            assert!(at.distance(crate::town::BANDSTAND) > 9.0, "{at:?}");
        }
    }
}
