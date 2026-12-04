//! A small kit for building the camp's meshes in code (Holiday Cheer's
//! kit): every mesh here carries uvs and vertex colours (so pieces merge
//! into one draw), and the colours bake the light that doesn't move (a soft
//! occlusion low down). `facet` gives the Northern Pine look its crisp
//! low-poly planes (pines, rocks).

use dadtainment_sdk::scene3d::{Mesh3, Quat, Tf3, Vec3};
use dadtainment_sdk::{Color, Vec2};

use std::f32::consts::{PI, TAU};

/// Triangles in a mesh.
pub fn tris(m: &Mesh3) -> usize {
    m.idx.len() / 3
}

/// Every mesh of the kit has uvs and colours for each vertex.
pub fn fix(mut m: Mesh3, c: Color) -> Mesh3 {
    if m.col.len() != m.pos.len() {
        m.col = vec![c.to_linear_array(); m.pos.len()];
    }
    if m.uv.len() != m.pos.len() {
        m.uv = vec![[0.0, 0.0]; m.pos.len()];
    }
    m
}

/// Appends `other` placed by `tf` (both from this kit).
pub fn add(dst: &mut Mesh3, other: &Mesh3, tf: Tf3) {
    dst.extend(other, &tf);
}

pub fn at(x: f32, y: f32, z: f32) -> Tf3 {
    Tf3::at(x, y, z)
}

pub fn lin(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

/// A cheap smooth value noise (2D), 0..1.
pub fn vnoise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let h = |a: f32, b: f32| -> f32 {
        let n = (a * 127.1 + b * 311.7).sin() * 43_758.547;
        n - n.floor()
    };
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = h(ix, iy);
    let b = h(ix + 1.0, iy);
    let c = h(ix, iy + 1.0);
    let d = h(ix + 1.0, iy + 1.0);
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}

/// A hash 0..1 of an integer.
pub fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0x00FF_FFFF) as f32 / 16_777_216.0
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A box, flat shaded, one colour.
pub fn cube(size: Vec3, c: Color) -> Mesh3 {
    fix(Mesh3::cuboid(size), c)
}

/// A sphere (or an ellipsoid by `radii`).
pub fn ball(radii: Vec3, segs: u32, rings: u32, c: Color) -> Mesh3 {
    let mut m = Mesh3::sphere(1.0, segs, rings);
    for (p, n) in m.pos.iter_mut().zip(m.nrm.iter_mut()) {
        let v = Vec3::from(*p);
        *p = (v * radii).to_array();
        *n = (Vec3::from(*n) / radii).normalize_or_zero().to_array();
    }
    fix(m, c)
}

/// A capped upright cylinder, base at y = 0.
pub fn tube(r: f32, h: f32, segs: u32, c: Color) -> Mesh3 {
    fix(Mesh3::cylinder(r, h, segs), c)
}

/// A surface of revolution round +Y from a profile of (radius, height),
/// bottom to top; `color` by (profile t 0..1, angle).
pub fn lathe(profile: &[(f32, f32)], segs: u32, color: impl Fn(f32, f32) -> Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = profile.len();
    for (j, &(r, y)) in profile.iter().enumerate() {
        let t = j as f32 / (n - 1).max(1) as f32;
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * TAU;
            let p = Vec3::new(a.cos() * r, y, a.sin() * r);
            m.vertex(
                p,
                Vec3::Y,
                Some(Vec2::new(i as f32 / segs as f32, t)),
                Some(color(t, a)),
            );
        }
    }
    let w = segs + 1;
    for j in 0..(n as u32 - 1) {
        for i in 0..segs {
            let (a, b) = (j * w + i, (j + 1) * w + i);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m.compute_normals();
    m
}

/// A cone (base at y = 0), closed at the bottom.
#[cfg_attr(not(test), allow(dead_code))]
pub fn cone(r: f32, h: f32, segs: u32, c: Color) -> Mesh3 {
    lathe(
        &[(0.0, 0.0), (r, 0.0), (r * 0.02, h * 0.98), (0.0, h)],
        segs,
        |_, _| c,
    )
}

/// A tube along a path of points (radius each), open ends.
pub fn sweep(
    path: &[Vec3],
    radius: &dyn Fn(f32) -> f32,
    segs: u32,
    color: &dyn Fn(f32, f32) -> Color,
) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = path.len();
    if n < 2 {
        return fix(m, Color::WHITE);
    }
    let mut up = Vec3::Y;
    for (j, &p) in path.iter().enumerate() {
        let t = j as f32 / (n - 1) as f32;
        let fwd = if j + 1 < n {
            path[j + 1] - p
        } else {
            p - path[j - 1]
        }
        .normalize_or_zero();
        if fwd.cross(up).length_squared() < 1e-4 {
            up = Vec3::X;
        }
        let side = fwd.cross(up).normalize();
        let up2 = side.cross(fwd).normalize();
        let r = radius(t);
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * TAU;
            let d = side * a.cos() + up2 * a.sin();
            m.vertex(
                p + d * r,
                d,
                Some(Vec2::new(i as f32 / segs as f32, t)),
                Some(color(t, a)),
            );
        }
    }
    let w = segs + 1;
    for j in 0..(n as u32 - 1) {
        for i in 0..segs {
            let (a, b) = (j * w + i, (j + 1) * w + i);
            m.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    m
}

/// A torus in the XZ plane.
pub fn torus(
    r: f32,
    thick: f32,
    segs: u32,
    sides: u32,
    color: &dyn Fn(f32, f32) -> Color,
) -> Mesh3 {
    let mut m = Mesh3::new();
    for j in 0..=segs {
        let a = j as f32 / segs as f32 * TAU;
        let c = Vec3::new(a.cos(), 0.0, a.sin());
        for i in 0..=sides {
            let b = i as f32 / sides as f32 * TAU;
            let n = c * b.cos() + Vec3::Y * b.sin();
            m.vertex(
                c * r + n * thick,
                n,
                Some(Vec2::new(j as f32 / segs as f32, i as f32 / sides as f32)),
                Some(color(a, b)),
            );
        }
    }
    let w = sides + 1;
    for j in 0..segs {
        for i in 0..sides {
            let (a, b) = (j * w + i, (j + 1) * w + i);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m
}

/// A five-pointed star, extruded (faces +Z), `r` to the tips.
pub fn star(r: f32, depth: f32, c: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let pts: Vec<Vec2> = (0..10)
        .map(|i| {
            let a = PI * 0.5 + i as f32 * PI / 5.0;
            let rr = if i % 2 == 0 { r } else { r * 0.45 };
            Vec2::new(a.cos() * rr, a.sin() * rr)
        })
        .collect();
    for (z, n) in [(depth * 0.5, Vec3::Z), (-depth * 0.5, -Vec3::Z)] {
        let ctr = m.vertex(
            Vec3::new(0.0, 0.0, z * 2.2),
            n,
            Some(Vec2::splat(0.5)),
            Some(c),
        );
        let base = m.pos.len() as u32;
        for p in &pts {
            m.vertex(
                Vec3::new(p.x, p.y, z),
                n,
                Some(Vec2::new(0.5 + p.x / r * 0.5, 0.5 - p.y / r * 0.5)),
                Some(c),
            );
        }
        for i in 0..10u32 {
            let (a, b) = (base + i, base + (i + 1) % 10);
            if n.z > 0.0 {
                m.tri(ctr, a, b)
            } else {
                m.tri(ctr, b, a)
            }
        }
    }
    // The rim.
    for i in 0..10usize {
        let (a, b) = (pts[i], pts[(i + 1) % 10]);
        let e = b - a;
        let n = Vec3::new(e.y, -e.x, 0.0).normalize();
        let k = m.pos.len() as u32;
        for (p, z) in [
            (a, depth * 0.5),
            (b, depth * 0.5),
            (b, -depth * 0.5),
            (a, -depth * 0.5),
        ] {
            m.vertex(Vec3::new(p.x, p.y, z), n, Some(Vec2::ZERO), Some(c));
        }
        m.idx.extend([k, k + 2, k + 1, k, k + 3, k + 2]);
    }
    m.compute_normals();
    m
}

/// Moves every vertex along its normal by `f(position)` and re-smooths
/// (lumpy snow, soft clumps).
pub fn displace(mut m: Mesh3, f: impl Fn(Vec3) -> f32) -> Mesh3 {
    for (p, n) in m.pos.iter_mut().zip(m.nrm.iter()) {
        let v = Vec3::from(*p);
        *p = (v + Vec3::from(*n) * f(v)).to_array();
    }
    weld_normals(&mut m);
    m
}

/// Smooth normals that ignore uv seams (vertices at the same place share).
pub fn weld_normals(m: &mut Mesh3) {
    m.compute_normals();
    let mut keys: Vec<(i64, i64, i64, usize)> = m
        .pos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            (
                (p[0] * 2000.0) as i64,
                (p[1] * 2000.0) as i64,
                (p[2] * 2000.0) as i64,
                i,
            )
        })
        .collect();
    keys.sort_unstable();
    let mut k = 0;
    while k < keys.len() {
        let mut e = k + 1;
        while e < keys.len()
            && keys[e].0 == keys[k].0
            && keys[e].1 == keys[k].1
            && keys[e].2 == keys[k].2
        {
            e += 1;
        }
        if e - k > 1 {
            let sum: Vec3 = keys[k..e].iter().map(|q| Vec3::from(m.nrm[q.3])).sum();
            let n = sum.normalize_or(Vec3::Y).to_array();
            for q in &keys[k..e] {
                m.nrm[q.3] = n;
            }
        }
        k = e;
    }
}

/// Recolours by a function of (position, normal, old colour): settled
/// snow, occlusion, warm bounce.
pub fn paint(mut m: Mesh3, f: impl Fn(Vec3, Vec3, Color) -> Color) -> Mesh3 {
    let n = m.pos.len();
    if m.col.len() != n {
        m.col = vec![[1.0; 4]; n];
    }
    for i in 0..n {
        let c = m.col[i];
        let old = Color::linear_rgba(c[0], c[1], c[2], c[3]);
        m.col[i] = f(Vec3::from(m.pos[i]), Vec3::from(m.nrm[i]), old).to_linear_array();
    }
    m
}

/// Flat-shaded: every triangle its own three vertices with the face's
/// normal (the crisp low-poly planes of the pines and rocks).
pub fn facet(m: &Mesh3) -> Mesh3 {
    let mut o = Mesh3::new();
    for t in m.idx.chunks(3) {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let p = [
            Vec3::from(m.pos[a]),
            Vec3::from(m.pos[b]),
            Vec3::from(m.pos[c]),
        ];
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let base = o.pos.len() as u32;
        for (k, &i) in [a, b, c].iter().enumerate() {
            let uv = m.uv.get(i).map(|u| Vec2::new(u[0], u[1]));
            let col = m
                .col
                .get(i)
                .map(|c| Color::linear_rgba(c[0], c[1], c[2], c[3]));
            o.vertex(p[k], n, uv, col);
        }
        o.tri(base, base + 1, base + 2);
    }
    fix(o, Color::WHITE)
}

/// A soft occlusion: darker towards y = `floor` (within `reach` m).
pub fn ground_ao(m: Mesh3, floor: f32, reach: f32, depth: f32) -> Mesh3 {
    paint(m, |p, _, c| {
        let k = 1.0 - depth * (1.0 - smoothstep(floor, floor + reach, p.y));
        dadtainment_sdk::shade(c, k)
    })
}

/// A rotation about Y.
pub fn yaw(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kit_meshes_have_full_streams_and_finite_values() {
        let meshes = [
            cube(Vec3::ONE, Color::WHITE),
            ball(Vec3::new(1.0, 0.5, 1.0), 10, 6, Color::WHITE),
            tube(0.2, 1.0, 8, Color::WHITE),
            cone(1.0, 2.0, 10, Color::WHITE),
            star(0.4, 0.1, Color::WHITE),
            torus(0.5, 0.1, 12, 6, &|_, _| Color::WHITE),
            sweep(
                &[Vec3::ZERO, Vec3::X, Vec3::new(2.0, 1.0, 0.0)],
                &|_| 0.1,
                6,
                &|_, _| Color::WHITE,
            ),
        ];
        for m in meshes {
            let m = fix(m, Color::WHITE);
            assert_eq!(m.col.len(), m.pos.len());
            assert_eq!(m.uv.len(), m.pos.len());
            assert_eq!(m.nrm.len(), m.pos.len());
            assert!(m.idx.iter().all(|&i| (i as usize) < m.pos.len()));
            assert!(
                m.pos
                    .iter()
                    .chain(m.nrm.iter())
                    .all(|p| p.iter().all(|v| v.is_finite()))
            );
        }
    }

    #[test]
    fn noise_and_hash_stay_in_range() {
        for i in 0..500 {
            let v = vnoise(i as f32 * 0.37, i as f32 * 0.11);
            assert!((0.0..=1.0).contains(&v));
            assert!((0.0..1.0).contains(&hash(i)));
        }
    }
}
